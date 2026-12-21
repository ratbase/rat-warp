//! App-wide WARP state. Outlives the window so the tray keeps working when it is closed.

use crate::tray::{TrayHandle, TrayStatus};
use crate::warp::{self, Details, Live};
use gpui::{Context, SharedString, SystemNotification, Task};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_secs(1);
const DETAILS_EVERY: u32 = 10;
const IDLE_POLL_EVERY: u32 = 5;
/// Status changes this soon after a user action are expected, not worth a notification.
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

pub enum SpeedTest {
    Idle,
    Running,
    Done(Vec<(String, String)>),
    Failed(SharedString),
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
    last_action: Option<Instant>,
    tray: Option<TrayHandle>,
    _tasks: Vec<Task<()>>,
}

impl WarpState {
    pub fn new(tray: Option<TrayHandle>, cx: &mut Context<Self>) -> Self {
        let ticker = cx.spawn(async move |this, cx| {
            let mut tick = 0u32;
            loop {
                let Ok(connected) = this.read_with(cx, |s, _| s.is_on()) else {
                    break;
                };
                let full = tick.is_multiple_of(DETAILS_EVERY);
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
                let res = cx
                    .background_executor()
                    .spawn(async { warp::poll(true) })
                    .await;
                if this.update(cx, |s, cx| s.apply(res, cx)).is_err() {
                    break;
                }
            }
        });

        Self {
            live: None,
            details: None,
            throughput: Throughput::default(),
            pending_on: None,
            busy: false,
            error: None,
            speed: SpeedTest::Idle,
            last_action: None,
            tray,
            _tasks: vec![ticker, listener],
        }
    }

    pub fn is_on(&self) -> bool {
        self.pending_on
            .unwrap_or_else(|| self.live.as_ref().is_some_and(Live::wants_on))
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
        if was.is_some_and(|was| was != now) && !quiet {
            self.notify_change(now, &p.live, cx);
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

    pub fn speed_test(&mut self, cx: &mut Context<Self>) {
        if matches!(self.speed, SpeedTest::Running) {
            return;
        }
        self.speed = SpeedTest::Running;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async { warp::speed_test() })
                .await;
            this.update(cx, |s, cx| {
                s.speed = match res {
                    Ok(rows) => SpeedTest::Done(rows),
                    Err(err) => SpeedTest::Failed(format!("{err:#}").into()),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
