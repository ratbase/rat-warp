mod warp;

use gpui::{
    App, Bounds, Context, Hsla, SharedString, Task, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, rgb, size,
};
use std::time::Duration;
use warp::Snapshot;

const ORANGE: u32 = 0xf6821f;
const BG: u32 = 0x0f1115;
const CARD: u32 = 0x181b22;
const CARD_HOVER: u32 = 0x222632;
const MUTED: u32 = 0x8b90a0;
const TEXT: u32 = 0xeceef3;
const RED: u32 = 0xff6b6b;

const MODES: &[(&str, &str)] = &[
    ("warp+doh", "WARP + DoH"),
    ("warp", "WARP"),
    ("doh", "DoH only"),
    ("tunnel_only", "Tunnel only"),
    ("proxy", "Proxy"),
];

const POLL: Duration = Duration::from_secs(2);

struct WarpApp {
    snap: Option<Snapshot>,
    error: Option<SharedString>,
    busy: bool,
    _poll: Task<()>,
}

impl WarpApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx| {
            loop {
                let res = cx.background_executor().spawn(async { warp::snapshot() }).await;
                let alive = this
                    .update(cx, |app, cx| {
                        if !app.busy {
                            app.apply(res, cx);
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
                cx.background_executor().timer(POLL).await;
            }
        });
        Self {
            snap: None,
            error: None,
            busy: false,
            _poll: poll,
        }
    }

    fn apply(&mut self, res: anyhow::Result<Snapshot>, cx: &mut Context<Self>) {
        match res {
            Ok(snap) => {
                if self.error.take().is_some() {
                    cx.notify();
                }
                if self.snap.as_ref() != Some(&snap) {
                    self.snap = Some(snap);
                    cx.notify();
                }
            }
            Err(err) => {
                self.error = Some(format!("{err:#}").into());
                cx.notify();
            }
        }
    }

    fn run(
        &mut self,
        action: impl FnOnce() -> anyhow::Result<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    action()?;
                    warp::snapshot()
                })
                .await;
            this.update(cx, |app, cx| {
                app.busy = false;
                app.apply(res, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        let connected = self.snap.as_ref().is_some_and(|s| s.connected() || s.transitioning());
        if connected {
            self.run(warp::disconnect, cx);
        } else {
            self.run(warp::connect, cx);
        }
    }

    fn set_mode(&mut self, mode: &'static str, cx: &mut Context<Self>) {
        self.run(move || warp::set_mode(mode), cx);
    }
}

fn status_copy(snap: Option<&Snapshot>, busy: bool) -> (SharedString, SharedString, Hsla) {
    let Some(s) = snap else {
        return ("Loading…".into(), "Talking to warp-svc".into(), rgb(MUTED).into());
    };
    if busy || s.transitioning() {
        return ("Working…".into(), s.status.clone().into(), rgb(0xffb84d).into());
    }
    if s.connected() {
        (
            "Connected".into(),
            "Your Internet is private.".into(),
            rgb(ORANGE).into(),
        )
    } else {
        let reason = s.reason.clone().unwrap_or_else(|| "Not protected".into());
        ("Disconnected".into(), reason.into(), rgb(MUTED).into())
    }
}

impl Render for WarpApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snap = self.snap.as_ref();
        let on = snap.is_some_and(|s| s.connected() || s.transitioning());
        let locked = snap.is_some_and(|s| s.switch_locked);
        let (title, subtitle, accent) = status_copy(snap, self.busy);

        let switch = div()
            .id("toggle")
            .w(px(96.))
            .h(px(52.))
            .p(px(5.))
            .rounded_full()
            .flex()
            .when(on, |d| d.justify_end())
            .bg(if on { rgb(ORANGE) } else { rgb(0x2c3040) })
            .when(!locked, |d| {
                d.cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| this.toggle(cx)))
            })
            .when(self.busy, |d| d.opacity(0.6))
            .child(div().size(px(42.)).rounded_full().bg(rgb(0xffffff)).shadow_md());

        let hero = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .py_8()
            .child(
                div()
                    .text_3xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(TEXT))
                    .child("WARP"),
            )
            .child(switch)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(accent)
                            .child(title),
                    )
                    .child(div().text_sm().text_color(rgb(MUTED)).child(subtitle)),
            );

        let current_mode = snap.and_then(|s| s.mode.clone());
        let modes = div().flex().flex_wrap().gap_2().children(MODES.iter().map(|(id, label)| {
            let active = current_mode.as_deref() == Some(*id);
            div()
                .id(SharedString::from(*id))
                .px_3()
                .py_1p5()
                .rounded_md()
                .text_sm()
                .border_1()
                .cursor_pointer()
                .when(active, |d| {
                    d.bg(rgb(ORANGE))
                        .border_color(rgb(ORANGE))
                        .text_color(rgb(0x1a0d00))
                })
                .when(!active, |d| {
                    d.bg(rgb(CARD))
                        .border_color(rgb(0x2c3040))
                        .text_color(rgb(TEXT))
                        .hover(|d| d.bg(rgb(CARD_HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| this.set_mode(id, cx)))
                })
                .child(*label)
        }));

        let account = snap
            .map(|s| match (&s.account_type, &s.organization) {
                (Some(t), Some(org)) => format!("{t} · {org}"),
                (Some(t), None) => t.clone(),
                _ => "Unregistered".into(),
            })
            .unwrap_or_default();

        let card = |label: &'static str, body: gpui::AnyElement| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .rounded_lg()
                .bg(rgb(CARD))
                .child(div().text_xs().text_color(rgb(MUTED)).child(label))
                .child(body)
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .child(hero)
            .child(card("MODE", modes.into_any_element()))
            .child(card(
                "ACCOUNT",
                div().text_sm().child(account).into_any_element(),
            ))
            .when_some(self.error.clone(), |d, err| {
                d.child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(0x2a1517))
                        .text_xs()
                        .text_color(rgb(RED))
                        .child(err),
                )
            })
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(400.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Cloudflare WARP".into()),
                    ..Default::default()
                }),
                app_id: Some("warp-gpui".into()),
                window_min_size: Some(size(px(360.), px(520.))),
                ..Default::default()
            },
            |_, cx| cx.new(WarpApp::new),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
