//! WARP state for the whole app. It outlives the window, so the tray works when the window is closed.

use crate::setup::{self, Setup};
use crate::speedtest::{self, Speed, Trace};
use crate::tray::{TrayHandle, TrayStatus};
use crate::warp::{self, Details, Live};
use gpui::{Context, SharedString, SystemNotification, Task};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_secs(1);
const DETAILS_EVERY: u32 = 10;
const IDLE_POLL_EVERY: u32 = 5;
const SETUP_RECHECK_PENDING: Duration = Duration::from_secs(3);
const SETUP_RECHECK_DONE: Duration = Duration::from_secs(30);
/// A status change this soon after a user action is expected and gets no notification.
const QUIET_AFTER_ACTION: Duration = Duration::from_secs(20);
/// Longest time the switch shows a target that warp-svc has not reached.
const PENDING_LIMIT: Duration = Duration::from_secs(15);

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
pub enum SpeedTest {
    #[default]
    Idle,
    Running,
    Done(Speed),
    Failed(SharedString),
}

pub struct WarpState {
    pub live: Option<Live>,
    pub details: Option<Details>,
    pub throughput: Throughput,
    /// Target of the last connect or disconnect until warp-svc reaches it.
    pub pending_on: Option<bool>,
    pub busy: bool,
    pub error: Option<SharedString>,
    pub speed: SpeedTest,
    pub setup: Option<Setup>,
    pub trace: Trace,
    /// Zero Trust asked to sign in again.
    pub needs_sign_in: bool,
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
                if connected || full || tick.is_multiple_of(IDLE_POLL_EVERY) {
                    let res = cx
                        .background_executor()
                        .spawn(async move { warp::poll(full) })
                        .await;
                    if this
                        .update(cx, |s, cx| {
                            s.apply(res, cx);
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                tick = tick.wrapping_add(1);
                cx.background_executor().timer(TICK).await;
            }
        });

        let (tx, rx) = async_channel::bounded::<warp::Event>(4);
        std::thread::spawn(move || {
            warp::listen(|ev| {
                let _ = tx.try_send(ev);
            })
        });
        let listener = cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv().await {
                if let warp::Event::SignIn(needed) = ev {
                    let _ = this.update(cx, |s, cx| {
                        s.needs_sign_in = needed;
                        cx.notify();
                    });
                }
                if !this.read_with(cx, |s, _| s.is_ready()).unwrap_or(false) {
                    continue;
                }
                let res = cx
                    .background_executor()
                    .spawn(async { warp::poll(true) })
                    .await;
                if this
                    .update(cx, |s, cx| {
                        s.apply(res, cx);
                        cx.notify();
                    })
                    .is_err()
                {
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
                if this
                    .update(cx, |s, cx| {
                        s.set_setup(setup, cx);
                        cx.notify();
                    })
                    .is_err()
                {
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
            trace: Trace::new(),
            needs_sign_in: false,
            last_action: None,
            tray,
            _tasks: vec![ticker, listener, setup_watch],
        }
    }

    pub fn is_on(&self) -> bool {
        self.pending_on
            .unwrap_or_else(|| self.live.as_ref().is_some_and(Live::wants_on))
    }

    /// True when setup is complete, so warp-cli calls can succeed.
    pub fn is_ready(&self) -> bool {
        self.setup.as_ref().is_some_and(Setup::complete)
    }

    pub fn needs_setup(&self) -> bool {
        self.setup.as_ref().is_some_and(|s| !s.complete())
    }

    fn set_setup(&mut self, setup: Setup, cx: &mut Context<Self>) {
        if self.setup.as_ref() == Some(&setup) {
            return;
        }
        if setup.complete() {
            self.error = None;
            Self::background(cx, || warp::poll(true), |s, res, cx| s.apply(res, cx));
            self.refresh_trace(cx);
        }
        self.setup = Some(setup);
    }

    /// Runs `work` off the UI thread, then hands its result to `done` on the UI thread.
    fn background<T: Send + 'static>(
        cx: &mut Context<Self>,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        cx.spawn(async move |this, cx| {
            let out = cx.background_executor().spawn(async move { work() }).await;
            this.update(cx, |s, cx| {
                done(s, out, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Runs a warp-cli or setup action, then re-checks setup and status.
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
        self.sync_tray(cx);
        cx.notify();
        Self::background(
            cx,
            move || {
                let acted = action();
                let setup = detect_setup();
                let polled = setup.complete().then(|| warp::poll(true));
                (acted, setup, polled)
            },
            |s, (acted, setup, polled), cx| {
                s.busy = false;
                s.set_setup(setup, cx);
                if let Some(polled) = polled {
                    s.apply(polled, cx);
                }
                if let Err(err) = acted {
                    s.pending_on = None;
                    s.error = Some(err_text(err));
                }
                s.sync_tray(cx);
            },
        );
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let target = !self.is_on();
        self.pending_on = Some(target);
        self.run(
            if target {
                warp::connect
            } else {
                warp::disconnect
            },
            cx,
        );
    }

    pub fn org_label(&self) -> String {
        self.details
            .as_ref()
            .and_then(|d| d.organization.clone())
            .unwrap_or_else(|| "your organization".into())
    }

    pub fn refresh_trace(&mut self, cx: &mut Context<Self>) {
        Self::background(cx, speedtest::trace, |s, res, _| {
            if let Ok(trace) = res {
                s.trace = trace;
            }
        });
    }

    /// Opens the Zero Trust sign-in page in the browser.
    pub fn sign_in(&mut self, cx: &mut Context<Self>) {
        self.needs_sign_in = false;
        self.run(warp::reauth, cx);
    }

    pub fn speed_test(&mut self, cx: &mut Context<Self>) {
        if matches!(self.speed, SpeedTest::Running) {
            return;
        }
        self.speed = SpeedTest::Running;
        self.refresh_trace(cx);
        Self::background(cx, speedtest::run, |s, res, _| {
            s.speed = match res {
                Ok(speed) => SpeedTest::Done(speed),
                Err(err) => SpeedTest::Failed(err_text(err)),
            };
        });
    }

    fn apply(&mut self, res: anyhow::Result<warp::Poll>, cx: &mut Context<Self>) {
        let p = match res {
            Ok(p) => p,
            Err(err) => {
                self.error = Some(err_text(err));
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
        if was.is_some_and(|was| was != now) {
            let quiet = self
                .last_action
                .is_some_and(|t| t.elapsed() < QUIET_AFTER_ACTION);
            if !quiet {
                self.notify_change(now, &p.live, cx);
            }
            self.refresh_trace(cx);
        }
        // Keep the target until warp-svc reaches it, so the switch never bounces back while
        // the status passes through Disconnected or Connecting.
        if let Some(target) = self.pending_on {
            let reached = if target {
                p.live.connected()
            } else {
                !p.live.wants_on() && !p.live.disconnecting()
            };
            let gave_up = self.last_action.is_none_or(|t| t.elapsed() > PENDING_LIMIT);
            if reached || gave_up {
                self.pending_on = None;
            }
        }
        self.live = Some(p.live);
        if let Some(d) = p.details {
            self.details = Some(d);
        }
        self.sync_tray(cx);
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
                crate::view::humanize(live.reason.as_deref()).unwrap_or_default(),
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
        let (title, _, reason) = crate::view::status_line(self);
        let d = self.details.as_ref();
        let mode = d.and_then(|d| d.mode.clone());
        let connected = self.live.as_ref().is_some_and(Live::connected);
        let latency = self
            .live
            .as_ref()
            .and_then(|l| l.tunnel.as_ref()?.latency_ms);
        let detail = match (&mode, latency) {
            (Some(m), Some(ms)) if connected => {
                Some(format!("{} · {ms} ms", crate::view::mode_title(m)))
            }
            (Some(m), None) if connected => Some(crate::view::mode_title(m).to_string()),
            _ => reason,
        };
        let status = TrayStatus {
            on: self.is_on(),
            connected,
            busy: self.busy || self.pending_on.is_some(),
            title: title.into(),
            detail,
            mode,
            mode_locked: d.is_some_and(|d| !d.mode_switch_allowed),
            switch_locked: d.is_some_and(|d| d.switch_locked),
            families: d
                .filter(|d| d.is_consumer())
                .and_then(|d| d.families.clone()),
        };
        cx.background_executor()
            .spawn(async move { tray.set_status(status) })
            .detach();
    }
}

fn err_text(err: anyhow::Error) -> SharedString {
    format!("{err:#}").into()
}

/// With `RAT_WARP_PREVIEW_SETUP=1`, the app acts as if nothing is installed and shows setup.
fn detect_setup() -> Setup {
    let mut setup = setup::detect();
    if std::env::var_os("RAT_WARP_PREVIEW_SETUP").is_some() {
        setup.installed = false;
        setup.service_running = false;
        setup.registered = false;
    }
    setup
}
