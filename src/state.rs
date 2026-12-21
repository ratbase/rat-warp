//! App-wide WARP state. Outlives the window so the tray keeps working when it is closed.

use crate::setup::{self, Setup};
use crate::speedtest::{self, Trace};
use crate::tray::{TrayHandle, TrayStatus};
use crate::warp::{self, Details, Live};
use gpui::{Context, SharedString, SystemNotification, Task};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_secs(1);
const DETAILS_EVERY: u32 = 10;
const TRACE_EVERY: u32 = 60;
const IDLE_POLL_EVERY: u32 = 5;
/// Status changes this soon after a user action are expected, not worth a notification.
const SETUP_RECHECK_PENDING: Duration = Duration::from_secs(3);
const SETUP_RECHECK_DONE: Duration = Duration::from_secs(30);
const QUIET_AFTER_ACTION: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Throughput {
    last: Option<(Instant, u64, u64)>,
    pub down: f64,
    pub up: f64,
}

impl Throughput {
    fn sample(&mut self, sent: u64, recv: u64) {
        let now = Instant::now();
        if let Some((t, s, r)) = self.last {
            let dt = now.duration_since(t).as_secs_f64().max(0.001);
            self.up = sent.saturating_sub(s) as f64 / dt;
            self.down = recv.saturating_sub(r) as f64 / dt;
        }
        self.last = Some((now, sent, recv));
    }
}

#[derive(Default)]
pub struct SpeedTest {
    pub stage: Option<&'static str>,
    pub latency_ms: Option<f64>,
    pub down_bps: Option<f64>,
    pub up_bps: Option<f64>,
    pub error: Option<SharedString>,
}

impl SpeedTest {
    pub fn running(&self) -> bool {
        self.stage.is_some()
    }

    pub fn has_results(&self) -> bool {
        self.latency_ms.is_some() || self.error.is_some()
    }

    /// Plain-text report for the clipboard.
    pub fn report(&self, trace: Option<&Trace>) -> String {
        let mut out = String::from("Rat WARP speed test\n");
        let fmt = |v: Option<f64>, f: fn(f64) -> String| v.map_or("–".into(), f);
        out += &format!(
            "Latency:  {}\n",
            fmt(self.latency_ms, |ms| format!("{ms:.0} ms"))
        );
        out += &format!("Download: {}\n", fmt(self.down_bps, speedtest::mbps));
        out += &format!("Upload:   {}\n", fmt(self.up_bps, speedtest::mbps));
        if let Some(err) = &self.error {
            out += &format!("Error:    {err}\n");
        }
        if let Some(trace) = trace {
            for key in ["colo", "loc", "ip", "warp", "gateway", "http", "tls"] {
                if let Some(v) = speedtest::trace_get(trace, key) {
                    out += &format!("{key}: {v}\n");
                }
            }
        }
        out
    }
}

pub struct WarpState {
    pub live: Option<Live>,
    pub details: Option<Details>,
    pub throughput: Throughput,
    /// Target state while connect/disconnect runs, so the UI answers instantly.
    pub pending_on: Option<bool>,
    pub busy: bool,
    pub error: Option<SharedString>,
    pub speed: SpeedTest,
    pub setup: Option<Setup>,
    pub setup_busy: bool,
    pub trace: Option<Trace>,
    /// Shared library Cloudflare's `warp-dex` cannot load, if any.
    pub warp_dex_missing: Option<String>,
    last_action: Option<Instant>,
    tray: Option<TrayHandle>,
    _tasks: Vec<Task<()>>,
}

impl WarpState {
    pub fn new(tray: Option<TrayHandle>, cx: &mut Context<Self>) -> Self {
        let ticker = cx.spawn(async move |this, cx| {
            let mut tick = 0u32;
            loop {
                let Ok((connected, ready)) = this.read_with(cx, |s, _| (s.is_on(), s.is_ready()))
                else {
                    break;
                };
                if !ready {
                    tick = tick.wrapping_add(1);
                    cx.background_executor().timer(TICK).await;
                    continue;
                }
                let full = tick.is_multiple_of(DETAILS_EVERY);
                if connected && tick.is_multiple_of(TRACE_EVERY) {
                    this.update(cx, |s, cx| s.refresh_trace(cx)).ok();
                }
                if connected || full || tick.is_multiple_of(IDLE_POLL_EVERY) {
                    let res = cx
                        .background_executor()
                        .spawn(async move { warp::poll(full) })
                        .await;
                    if this.update(cx, |s, cx| s.apply(res, cx)).is_err() {
                        break;
                    }
                }
                tick = tick.wrapping_add(1);
                cx.background_executor().timer(TICK).await;
            }
        });

        let (tx, rx) = async_channel::bounded::<()>(1);
        std::thread::spawn(move || {
            warp::listen(|| {
                let _ = tx.try_send(());
            })
        });
        let listener = cx.spawn(async move |this, cx| {
            while rx.recv().await.is_ok() {
                if !this.read_with(cx, |s, _| s.is_ready()).unwrap_or(false) {
                    continue;
                }
                let res = cx
                    .background_executor()
                    .spawn(async { warp::poll(true) })
                    .await;
                if this.update(cx, |s, cx| s.apply(res, cx)).is_err() {
                    break;
                }
            }
        });

        let setup_watch = cx.spawn(async move |this, cx| {
            loop {
                let setup = cx
                    .background_executor()
                    .spawn(async { detect_setup() })
                    .await;
                let done = setup.complete();
                if this.update(cx, |s, cx| s.set_setup(setup, cx)).is_err() {
                    break;
                }
                let wait = if done {
                    SETUP_RECHECK_DONE
                } else {
                    SETUP_RECHECK_PENDING
                };
                cx.background_executor().timer(wait).await;
            }
        });

        Self {
            live: None,
            details: None,
            throughput: Throughput::default(),
            pending_on: None,
            busy: false,
            error: None,
            speed: SpeedTest::default(),
            setup: None,
            setup_busy: false,
            trace: None,
            warp_dex_missing: None,
            last_action: None,
            tray,
            _tasks: vec![ticker, listener, setup_watch],
        }
    }

    pub fn is_on(&self) -> bool {
        self.pending_on
            .unwrap_or_else(|| self.live.as_ref().is_some_and(Live::wants_on))
    }

    /// Setup is known to be complete, so warp-cli calls can succeed.
    pub fn is_ready(&self) -> bool {
        self.setup.as_ref().is_some_and(Setup::complete)
    }

    pub fn needs_setup(&self) -> bool {
        self.setup.as_ref().is_some_and(|s| !s.complete())
    }

    fn set_setup(&mut self, setup: Setup, cx: &mut Context<Self>) {
        if self.setup.as_ref() != Some(&setup) {
            if setup.complete() {
                self.error = None;
                self.refresh(cx);
                self.refresh_trace(cx);
            }
            self.setup = Some(setup);
            cx.notify();
        }
    }

    /// Full poll right away, for when warp-cli just became usable.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async { warp::poll(true) })
                .await;
            this.update(cx, |s, cx| s.apply(res, cx)).ok();
        })
        .detach();
    }

    /// Runs a setup step, then re-detects which steps are done.
    pub fn run_setup(
        &mut self,
        action: impl FnOnce() -> anyhow::Result<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.setup_busy {
            return;
        }
        self.setup_busy = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (acted, setup) = cx
                .background_executor()
                .spawn(async move { (action(), detect_setup()) })
                .await;
            this.update(cx, |s, cx| {
                s.setup_busy = false;
                s.set_setup(setup, cx);
                if let Err(err) = acted {
                    s.error = Some(format!("{err:#}").into());
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn org_label(&self) -> String {
        self.details
            .as_ref()
            .and_then(|d| d.organization.clone())
            .unwrap_or_else(|| "your organization".into())
    }

    fn apply(&mut self, res: anyhow::Result<warp::Poll>, cx: &mut Context<Self>) {
        let p = match res {
            Ok(p) => p,
            Err(err) => {
                self.error = Some(format!("{err:#}").into());
                cx.notify();
                return;
            }
        };
        match &p.live.tunnel {
            Some(t) => self.throughput.sample(t.bytes_sent, t.bytes_received),
            None => self.throughput = Throughput::default(),
        }
        if !self.busy {
            self.error = None;
        }
        let was = self.live.as_ref().map(Live::connected);
        let now = p.live.connected();
        let quiet = self
            .last_action
            .is_some_and(|t| t.elapsed() < QUIET_AFTER_ACTION);
        if was.is_some_and(|was| was != now) {
            if !quiet {
                self.notify_change(now, &p.live, cx);
            }
            self.refresh_trace(cx);
        }
        self.live = Some(p.live);
        if let Some(d) = p.details {
            self.details = Some(d);
        }
        self.sync_tray(cx);
        cx.notify();
    }

    fn notify_change(&self, connected: bool, live: &Live, cx: &mut Context<Self>) {
        let (title, body) = if connected {
            (
                "WARP reconnected",
                "Your traffic is protected again.".to_string(),
            )
        } else {
            (
                "WARP disconnected",
                crate::view::humanize(live.reason.as_deref()),
            )
        };
        cx.show_system_notification(SystemNotification {
            tag: "rat-warp-status".into(),
            title: title.into(),
            body: body.into(),
            actions: Vec::new(),
        });
    }

    fn sync_tray(&self, cx: &mut Context<Self>) {
        let Some(tray) = self.tray.clone() else {
            return;
        };
        let status = TrayStatus {
            connected: self.live.as_ref().is_some_and(Live::connected),
            label: self
                .live
                .as_ref()
                .map_or("Checking".into(), |l| l.status.clone()),
        };
        cx.background_executor()
            .spawn(async move { tray.set_status(status) })
            .detach();
    }

    /// Runs a warp-cli action off the UI thread, then refreshes everything.
    pub fn run(
        &mut self,
        action: impl FnOnce() -> anyhow::Result<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        self.last_action = Some(Instant::now());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (acted, polled) = cx
                .background_executor()
                .spawn(async move { (action(), warp::poll(true)) })
                .await;
            this.update(cx, |s, cx| {
                s.busy = false;
                s.pending_on = None;
                s.apply(polled, cx);
                if let Err(err) = acted {
                    s.error = Some(format!("{err:#}").into());
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        let target = !self.is_on();
        self.pending_on = Some(target);
        if target {
            self.run(warp::connect, cx);
        } else {
            self.run(warp::disconnect, cx);
        }
    }

    pub fn refresh_trace(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let trace = cx
                .background_executor()
                .spawn(async { speedtest::trace() })
                .await;
            this.update(cx, |s, cx| {
                if let Ok(t) = trace {
                    s.trace = Some(t);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn check_warp_dex(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let missing = cx
                .background_executor()
                .spawn(async { speedtest::warp_dex_missing_lib() })
                .await;
            this.update(cx, |s, cx| {
                s.warp_dex_missing = missing;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn fix_warp_dex(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async { speedtest::fix_warp_dex() })
                .await;
            this.update(cx, |s, cx| {
                if let Err(err) = res {
                    s.error = Some(format!("{err:#}").into());
                }
                s.check_warp_dex(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Latency, download, then upload, publishing each result as soon as it lands.
    pub fn speed_test(&mut self, cx: &mut Context<Self>) {
        if self.speed.running() {
            return;
        }
        self.speed = SpeedTest {
            stage: Some("Measuring latency…"),
            ..Default::default()
        };
        self.refresh_trace(cx);
        cx.notify();
        cx.spawn(async move |this, cx| {
            macro_rules! stage {
                ($run:expr, $field:ident, $next:expr) => {{
                    let res = cx.background_executor().spawn(async { $run }).await;
                    let ok = this
                        .update(cx, |s, cx| {
                            let ok = match res {
                                Ok(v) => {
                                    s.speed.$field = Some(v);
                                    s.speed.stage = $next;
                                    true
                                }
                                Err(err) => {
                                    s.speed.error = Some(format!("{err:#}").into());
                                    s.speed.stage = None;
                                    false
                                }
                            };
                            cx.notify();
                            ok
                        })
                        .unwrap_or(false);
                    if !ok {
                        return;
                    }
                }};
            }
            stage!(
                speedtest::latency_ms(),
                latency_ms,
                Some("Measuring download…")
            );
            stage!(
                speedtest::download_bps(),
                down_bps,
                Some("Measuring upload…")
            );
            stage!(speedtest::upload_bps(), up_bps, None);
        })
        .detach();
    }
}

/// `RAT_WARP_PREVIEW_SETUP=1` pretends nothing is installed, to preview the setup screen.
fn detect_setup() -> Setup {
    let mut setup = setup::detect();
    if std::env::var_os("RAT_WARP_PREVIEW_SETUP").is_some() {
        setup.installed = false;
        setup.service_running = false;
        setup.registered = false;
    }
    setup
}
