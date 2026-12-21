mod theme;
mod warp;

use gpui::{
    Animation, AnimationExt, App, Bounds, ClipboardItem, Context, ElementId, SharedString, Task,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, ease_out_quint, prelude::*, px, rgb,
    rgba, size,
};
use std::time::{Duration, Instant};
use theme::*;
use warp::{Details, Live};

const TICK: Duration = Duration::from_secs(1);
/// Slow-changing details (settings, account, network) refresh every N ticks.
const DETAILS_EVERY: u32 = 5;
const SWITCH_W: f32 = 104.;
const SWITCH_H: f32 = 56.;
const KNOB: f32 = 46.;
const COLLAPSED_RULES: usize = 6;

struct Mode {
    id: &'static str,
    title: &'static str,
    blurb: &'static str,
}

const MODES: &[Mode] = &[
    Mode {
        id: "warp+doh",
        title: "WARP + DNS over HTTPS",
        blurb: "Route all traffic through Cloudflare. Encrypt DNS with HTTPS.",
    },
    Mode {
        id: "warp+dot",
        title: "WARP + DNS over TLS",
        blurb: "Route all traffic through Cloudflare. Encrypt DNS with TLS.",
    },
    Mode {
        id: "warp",
        title: "WARP",
        blurb: "Route all traffic through Cloudflare. DNS goes through the tunnel.",
    },
    Mode {
        id: "tunnel_only",
        title: "Tunnel only",
        blurb: "Route traffic through Cloudflare. Keep your own DNS.",
    },
    Mode {
        id: "doh",
        title: "DNS only (HTTPS)",
        blurb: "No tunnel. Only encrypt DNS lookups with 1.1.1.1.",
    },
    Mode {
        id: "dot",
        title: "DNS only (TLS)",
        blurb: "No tunnel. Only encrypt DNS lookups over TLS.",
    },
    Mode {
        id: "proxy",
        title: "Local proxy",
        blurb: "SOCKS5 proxy on 127.0.0.1. Only apps you point at it use WARP.",
    },
];

fn mode_title(id: &str) -> &str {
    MODES.iter().find(|m| m.id == id).map_or(id, |m| m.title)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Status,
    Mode,
    Network,
    Account,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Status, Tab::Mode, Tab::Network, Tab::Account];

    fn label(self) -> &'static str {
        match self {
            Tab::Status => "Status",
            Tab::Mode => "Mode",
            Tab::Network => "Network",
            Tab::Account => "Account",
        }
    }
}

/// Download/upload rate derived from successive byte counters.
#[derive(Default)]
struct Throughput {
    last: Option<(Instant, u64, u64)>,
    down: f64,
    up: f64,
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

    fn reset(&mut self) {
        *self = Self::default();
    }
}

struct WarpApp {
    tab: Tab,
    live: Option<Live>,
    details: Option<Details>,
    throughput: Throughput,
    /// Optimistic target while a connect/disconnect is in flight.
    pending_on: Option<bool>,
    busy: bool,
    error: Option<SharedString>,
    copied: Option<&'static str>,
    show_all_rules: bool,
    _poll: Task<()>,
}

impl WarpApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx| {
            let mut tick = 0u32;
            loop {
                let full = tick % DETAILS_EVERY == 0;
                let res = cx
                    .background_executor()
                    .spawn(async move { warp::poll(full) })
                    .await;
                if this.update(cx, |app, cx| app.apply(res, cx)).is_err() {
                    break;
                }
                tick = tick.wrapping_add(1);
                cx.background_executor().timer(TICK).await;
            }
        });
        Self {
            tab: initial_tab(),
            live: None,
            details: None,
            throughput: Throughput::default(),
            pending_on: None,
            busy: false,
            error: None,
            copied: None,
            show_all_rules: false,
            _poll: poll,
        }
    }

    fn apply(&mut self, res: anyhow::Result<warp::Poll>, cx: &mut Context<Self>) {
        match res {
            Ok(p) => {
                match &p.live.tunnel {
                    Some(t) => self.throughput.sample(t.bytes_sent, t.bytes_received),
                    None => self.throughput.reset(),
                }
                if !self.busy {
                    self.error = None;
                }
                self.live = Some(p.live);
                if let Some(d) = p.details {
                    self.details = Some(d);
                }
            }
            Err(err) => self.error = Some(format!("{err:#}").into()),
        }
        cx.notify();
    }

    /// Run a warp-cli action off the UI thread, then refresh everything.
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
                    let acted = action();
                    let polled = warp::poll(true);
                    (acted, polled)
                })
                .await;
            this.update(cx, |app, cx| {
                let (acted, polled) = res;
                app.busy = false;
                app.pending_on = None;
                app.apply(polled, cx);
                if let Err(err) = acted {
                    app.error = Some(format!("{err:#}").into());
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn is_on(&self) -> bool {
        self.pending_on
            .unwrap_or_else(|| self.live.as_ref().is_some_and(Live::wants_on))
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        let target = !self.is_on();
        // Respond instantly: the switch flips before warp-cli answers.
        self.pending_on = Some(target);
        if target {
            self.run(warp::connect, cx);
        } else {
            self.run(warp::disconnect, cx);
        }
    }

    fn copy(&mut self, key: &'static str, value: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value));
        self.copied = Some(key);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1400))
                .await;
            this.update(cx, |app, cx| {
                if app.copied == Some(key) {
                    app.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn org_label(&self) -> String {
        self.details
            .as_ref()
            .and_then(|d| d.organization.clone())
            .unwrap_or_else(|| "your organization".into())
    }

    // ---------- views ----------

    fn render_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.is_on();
        let locked = self.details.as_ref().is_some_and(|d| d.switch_locked);
        let anim = || Animation::new(Duration::from_millis(280)).with_easing(ease_out_quint());
        let travel = SWITCH_W - KNOB - (SWITCH_H - KNOB);
        let inset = (SWITCH_H - KNOB) / 2.;

        let knob = div()
            .absolute()
            .top(px(inset))
            .size(px(KNOB))
            .rounded_full()
            .bg(rgb(0xffffff))
            .shadow_md()
            .with_animation(
                ElementId::from(SharedString::from(format!("knob-{on}"))),
                anim(),
                move |el, t| {
                    let p = if on { t } else { 1. - t };
                    el.left(px(inset + travel * p))
                },
            );

        div()
            .id("switch")
            .relative()
            .w(px(SWITCH_W))
            .h(px(SWITCH_H))
            .rounded_full()
            .when(!locked, |d| {
                d.cursor_pointer()
                    .active(|s| s.opacity(0.85))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle(cx)))
            })
            .when(locked, |d| d.opacity(0.5))
            .child(knob)
            .with_animation(
                ElementId::from(SharedString::from(format!("track-{on}"))),
                anim(),
                move |el, t| {
                    let p = if on { t } else { 1. - t };
                    el.bg(mix(TRACK_OFF, ORANGE, p))
                },
            )
    }

    fn render_hero(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let live = self.live.as_ref();
        let (title, subtitle, color): (&str, String, u32) = match (live, self.pending_on) {
            (None, _) if self.error.is_some() => {
                ("Unavailable", "warp-svc is not responding".into(), RED)
            }
            (None, _) => ("Checking…", "Asking warp-svc for status".into(), MUTED),
            (_, Some(true)) => (
                "Connecting…",
                "Opening a tunnel to Cloudflare".into(),
                AMBER,
            ),
            (_, Some(false)) => ("Disconnecting…", "Closing the tunnel".into(), AMBER),
            (Some(l), None) if l.connected() => {
                let mode = self.details.as_ref().and_then(|d| d.mode.as_deref());
                let sub = match mode {
                    Some("doh" | "dot") => "Your DNS lookups are private.",
                    Some("proxy") => "Proxy is ready on 127.0.0.1.",
                    _ => "Your Internet is private.",
                };
                ("Connected", sub.into(), ORANGE)
            }
            (Some(l), None) if l.connecting() => {
                ("Connecting…", humanize(l.reason.as_deref()), AMBER)
            }
            (Some(l), None) if l.disconnecting() => {
                ("Disconnecting…", humanize(l.reason.as_deref()), AMBER)
            }
            (Some(l), None) => ("Disconnected", humanize(l.reason.as_deref()), MUTED),
        };

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_5()
            .pt_6()
            .pb_4()
            .child(self.render_switch(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(color))
                            .child(title),
                    )
                    .child(div().text_sm().text_color(rgb(MUTED)).child(subtitle)),
            )
    }

    fn render_status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tunnel = self.live.as_ref().and_then(|l| l.tunnel.clone());
        let stats = match tunnel {
            Some(t) => {
                let latency = t.latency_ms.map_or("–".into(), |ms| format!("{ms} ms"));
                let loss = t.loss.map_or("–".into(), |l| format!("{:.2}%", l * 100.));
                section("Tunnel")
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(tile(
                                "Download",
                                rate(self.throughput.down),
                                format!("{} total", bytes(t.bytes_received)),
                            ))
                            .child(tile(
                                "Upload",
                                rate(self.throughput.up),
                                format!("{} total", bytes(t.bytes_sent)),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(tile("Latency", latency, "to Cloudflare edge"))
                            .child(tile("Packet loss", loss, "estimated")),
                    )
                    .when_some(t.protocol.clone(), |s, p| s.child(row("Protocol", p)))
                    .when_some(t.endpoint.clone(), |s, e| s.child(mono_row("Edge", e)))
                    .when_some(t.secs_since_handshake, |s, secs| {
                        s.child(row("Last handshake", format!("{secs}s ago")))
                    })
                    .into_any_element()
            }
            None => section("Tunnel")
                .child(empty(
                    "Turn WARP on to see live traffic, latency and packet loss.",
                ))
                .into_any_element(),
        };

        let d = self.details.as_ref();
        let mode = d.and_then(|d| d.mode.clone()).unwrap_or_default();
        let summary = section("Mode").child(
            div()
                .id("mode-summary")
                .flex()
                .justify_between()
                .items_center()
                .cursor_pointer()
                .rounded_md()
                .child(div().text_sm().child(mode_title(&mode).to_string()))
                .child(div().text_sm().text_color(rgb(MUTED)).child("Change ›"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.tab = Tab::Mode;
                    cx.notify();
                })),
        );

        div().flex().flex_col().gap_3().child(stats).child(summary)
    }

    fn render_modes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let d = self.details.as_ref();
        let current = d.and_then(|d| d.mode.clone());
        let allowed = d.is_none_or(|d| d.mode_switch_allowed);

        let mut list = section("Connection mode");
        if !allowed {
            list = list.child(
                div()
                    .p_3()
                    .rounded_lg()
                    .bg(rgba(0xf6821f1a))
                    .text_sm()
                    .text_color(rgb(AMBER))
                    .child(format!(
                        "Managed by {}. Ask your admin to change the mode.",
                        self.org_label()
                    )),
            );
        }
        list.children(MODES.iter().map(|m| {
            let active = current.as_deref() == Some(m.id);
            let id = m.id;
            div()
                .id(m.id)
                .flex()
                .gap_3()
                .items_start()
                .p_3()
                .rounded_lg()
                .border_1()
                .border_color(if active { rgb(ORANGE) } else { rgb(BORDER) })
                .when(active, |d| d.bg(rgba(0xf6821f14)))
                .when(!allowed && !active, |d| d.opacity(0.45))
                .when(allowed && !active && !self.busy, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                        .active(|s| s.bg(rgb(SURFACE_PRESS)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.run(move || warp::set_mode(id), cx)
                        }))
                })
                .child(radio(active))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(m.title),
                        )
                        .child(div().text_xs().text_color(rgb(MUTED)).child(m.blurb)),
                )
        }))
    }

    fn render_network(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(d) = self.details.as_ref() else {
            return div().child(empty("Loading…")).into_any_element();
        };

        let mut iface = section("This device");
        match &d.iface {
            Some(i) => {
                let kind = match (i.kind.as_deref(), i.ssid.as_deref()) {
                    (Some("wifi"), Some(ssid)) => format!("Wi-Fi · {ssid}"),
                    (Some(k), _) => k.to_string(),
                    _ => "Unknown".into(),
                };
                iface = iface
                    .child(row("Network", kind))
                    .child(mono_row("Interface", i.name.clone()))
                    .when_some(i.address.clone(), |s, a| s.child(mono_row("Local IP", a)))
                    .when_some(i.gateway.clone(), |s, g| s.child(mono_row("Gateway", g)));
            }
            None => iface = iface.child(empty("No active network interface.")),
        }

        let verb = match d.split_mode.as_deref() {
            Some("include") => "Only these go through WARP",
            _ => "These bypass WARP",
        };
        let mut split =
            section("Split tunnel").child(div().text_sm().text_color(rgb(MUTED)).child(verb));
        if d.split_ips.is_empty() && d.split_hosts.is_empty() {
            split = split.child(empty("No rules."));
        }
        let rules: Vec<_> = d.split_hosts.iter().chain(d.split_ips.iter()).collect();
        let hidden = rules.len().saturating_sub(COLLAPSED_RULES);
        let shown = if self.show_all_rules {
            rules.len()
        } else {
            COLLAPSED_RULES
        };
        split = split.children(
            rules
                .iter()
                .take(shown)
                .map(|e| entry_row(&e.value, &e.description)),
        );
        if hidden > 0 {
            let label = if self.show_all_rules {
                "Show fewer".to_string()
            } else {
                format!("Show {hidden} more")
            };
            split = split.child(
                div()
                    .id("more-rules")
                    .text_sm()
                    .text_color(rgb(ORANGE))
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.8))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_all_rules = !this.show_all_rules;
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        let dns = section("DNS")
            .child(row(
                "Queries this session",
                format!("{} ok of {}", d.dns_success, d.dns_total),
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child("Fallback domains use your local resolver"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1p5()
                    .children(d.fallback_domains.iter().map(|e| {
                        pill(e.value.clone(), MUTED, rgb(BG).into()).font_family(mono_font())
                    })),
            );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(iface)
            .child(split)
            .child(dns)
            .into_any_element()
    }

    fn render_account(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(d) = self.details.as_ref() else {
            return div().child(empty("Loading…")).into_any_element();
        };
        let plan = match d.account_type.as_deref() {
            Some("team") => "Zero Trust",
            Some("free") => "WARP (free)",
            Some("limited" | "unlimited" | "plus") => "WARP+",
            Some(other) => other,
            None => "Not registered",
        };

        let account = section("Account")
            .child(row("Plan", plan))
            .when_some(d.organization.clone(), |s, o| {
                s.child(row("Organization", o))
            })
            .child(row("Managed device", if d.managed { "Yes" } else { "No" }))
            .child(row("Always on", if d.always_on { "Yes" } else { "No" }))
            .when(d.override_active, |s| {
                s.child(row("Admin override", "Active"))
            });

        let copyable = |key: &'static str,
                        label: &'static str,
                        value: Option<String>,
                        cx: &mut Context<Self>| {
            let value = value.unwrap_or_default();
            let shown = short(&value);
            let copied = self.copied == Some(key);
            div()
                .id(key)
                .flex()
                .justify_between()
                .items_center()
                .gap_4()
                .px_2()
                .py_1p5()
                .mx(px(-8.))
                .rounded_md()
                .text_sm()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                .active(|s| s.bg(rgb(SURFACE_PRESS)))
                .on_click(cx.listener(move |this, _, _, cx| this.copy(key, value.clone(), cx)))
                .child(div().text_color(rgb(MUTED)).child(label))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().font_family(mono_font()).child(shown))
                        .child(
                            div()
                                .text_color(rgb(if copied { ORANGE } else { FAINT }))
                                .child(if copied { "Copied" } else { "Copy" }),
                        ),
                )
        };

        let device = section("Device")
            .child(copyable("device", "Device ID", d.device_id.clone(), cx))
            .child(copyable("pubkey", "Public key", d.public_key.clone(), cx));

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(account)
            .child(device)
            .into_any_element()
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .p_1()
            .gap_1()
            .rounded_lg()
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .children(Tab::ALL.into_iter().map(|tab| {
                let active = self.tab == tab;
                div()
                    .id(tab.label())
                    .flex_1()
                    .flex()
                    .justify_center()
                    .py_1p5()
                    .rounded_md()
                    .text_sm()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .cursor_pointer()
                    .when(active, |d| d.bg(rgb(SURFACE_PRESS)).text_color(rgb(TEXT)))
                    .when(!active, |d| {
                        d.text_color(rgb(MUTED))
                            .hover(|s| s.text_color(rgb(TEXT)))
                            .active(|s| s.bg(rgb(SURFACE_HOVER)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = tab;
                        cx.notify();
                    }))
                    .child(tab.label())
            }))
    }
}

/// `RAT_WARP_TAB=network` opens a specific tab (handy for screenshots).
fn initial_tab() -> Tab {
    let wanted = std::env::var("RAT_WARP_TAB")
        .unwrap_or_default()
        .to_lowercase();
    Tab::ALL
        .into_iter()
        .find(|t| t.label().to_lowercase() == wanted)
        .unwrap_or(Tab::Status)
}

fn radio(on: bool) -> impl IntoElement {
    div()
        .mt(px(2.))
        .size(px(16.))
        .flex_none()
        .rounded_full()
        .border_2()
        .border_color(if on { rgb(ORANGE) } else { rgb(FAINT) })
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| {
            d.child(div().size(px(6.)).rounded_full().bg(rgb(ORANGE)))
        })
}

fn entry_row(value: &str, description: &str) -> impl IntoElement {
    div()
        .flex()
        .justify_between()
        .gap_4()
        .text_sm()
        .child(div().font_family(mono_font()).child(value.to_string()))
        .child(div().text_color(rgb(FAINT)).child(description.to_string()))
}

fn short(s: &str) -> String {
    if s.len() > 18 {
        format!("{}…{}", &s[..8], &s[s.len() - 6..])
    } else if s.is_empty() {
        "–".into()
    } else {
        s.to_string()
    }
}

/// Turn warp-svc reason codes like `NetworkHealthy` into plain words.
fn humanize(reason: Option<&str>) -> String {
    match reason {
        None => "Your traffic is not protected.".into(),
        Some("Manual") => "Turned off.".into(),
        Some("NetworkHealthy") => "Network is healthy.".into(),
        Some(r) => {
            let mut out = String::new();
            for (i, ch) in r.chars().enumerate() {
                if ch.is_uppercase() && i > 0 {
                    out.push(' ');
                    out.extend(ch.to_lowercase());
                } else {
                    out.push(ch);
                }
            }
            out.push('.');
            out
        }
    }
}

impl Render for WarpApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.tab {
            Tab::Status => self.render_status(cx).into_any_element(),
            Tab::Mode => self.render_modes(cx).into_any_element(),
            Tab::Network => self.render_network(cx).into_any_element(),
            Tab::Account => self.render_account(cx).into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(ui_font())
            .child(self.render_hero(cx))
            .child(div().px_5().pb_3().child(self.render_tabs(cx)))
            .when_some(self.error.clone(), |d, err| {
                d.child(
                    div().px_5().pb_3().child(
                        div()
                            .p_3()
                            .rounded_lg()
                            .bg(rgb(RED_BG))
                            .text_sm()
                            .text_color(rgb(RED))
                            .child(err),
                    ),
                )
            })
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_5()
                    .pb_5()
                    .child(body),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        theme::init_fonts(cx);
        let bounds = Bounds::centered(None, size(px(420.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Cloudflare WARP".into()),
                    ..Default::default()
                }),
                app_id: Some(env!("CARGO_PKG_NAME").into()),
                window_min_size: Some(size(px(380.), px(560.))),
                ..Default::default()
            },
            |_, cx| cx.new(WarpApp::new),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanizes_reasons() {
        assert_eq!(humanize(Some("NetworkHealthy")), "Network is healthy.");
        assert_eq!(
            humanize(Some("CaptivePortalDetected")),
            "Captive portal detected."
        );
        assert_eq!(humanize(None), "Your traffic is not protected.");
    }

    #[test]
    fn shortens_ids() {
        assert_eq!(
            short("b594d12c-13bc-11f1-b64e-7abfabfd708c"),
            "b594d12c…fd708c"
        );
        assert_eq!(short(""), "–");
    }
}
