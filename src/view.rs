use crate::input::{Submit, TextInput};
use crate::setup::{self, InstallPlan};
use crate::speedtest::{self, trace_get};
use crate::state::WarpState;
use crate::theme::*;
use crate::warp::{self, Details};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, ClipboardItem, Context, Div, ElementId,
    Entity, Image, ImageFormat, SharedString, Subscription, Window, div, ease_out_quint, img,
    prelude::*, px, rgb,
};
use std::sync::Arc;
use std::time::Duration;

const SIDEBAR_W: f32 = 216.;
const CONTENT_MAX_W: f32 = 640.;
const HOME_MAX_W: f32 = 460.;

const LOGO_TXT: &str = include_str!("../assets/logo.txt");
const LOGO_PNG: &[u8] = include_bytes!("../assets/icons/rat-warp-64.png");

struct Mode {
    id: &'static str,
    title: &'static str,
    short: &'static str,
    blurb: &'static str,
}

const MODES: &[Mode] = &[
    Mode {
        id: "warp+doh",
        title: "WARP + DNS over HTTPS",
        short: "WARP + DoH",
        blurb: "Route all traffic through Cloudflare. Encrypt DNS with HTTPS.",
    },
    Mode {
        id: "warp+dot",
        title: "WARP + DNS over TLS",
        short: "WARP + DoT",
        blurb: "Route all traffic through Cloudflare. Encrypt DNS with TLS.",
    },
    Mode {
        id: "warp",
        title: "WARP",
        short: "WARP",
        blurb: "Route all traffic through Cloudflare. DNS goes through the tunnel.",
    },
    Mode {
        id: "tunnel_only",
        title: "Tunnel only",
        short: "Tunnel only",
        blurb: "Route traffic through Cloudflare. Keep your own DNS.",
    },
    Mode {
        id: "doh",
        title: "DNS only (HTTPS)",
        short: "DNS only (DoH)",
        blurb: "No tunnel. Only encrypt DNS lookups with 1.1.1.1.",
    },
    Mode {
        id: "dot",
        title: "DNS only (TLS)",
        short: "DNS only (DoT)",
        blurb: "No tunnel. Only encrypt DNS lookups over TLS.",
    },
    Mode {
        id: "proxy",
        title: "Local proxy",
        short: "Local proxy",
        blurb: "SOCKS5 proxy on 127.0.0.1. Only apps you point at it use WARP.",
    },
];

fn mode_short(id: &str) -> &str {
    MODES.iter().find(|m| m.id == id).map_or(id, |m| m.short)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Mode,
    Split,
    Dns,
    Networks,
    Diagnostics,
    Account,
}

impl Page {
    const ALL: [Page; 6] = [
        Page::Mode,
        Page::Split,
        Page::Dns,
        Page::Networks,
        Page::Diagnostics,
        Page::Account,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Mode => "Mode",
            Page::Split => "Split tunnel",
            Page::Dns => "DNS",
            Page::Networks => "Networks",
            Page::Diagnostics => "Diagnostics",
            Page::Account => "Account",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Page::Mode => "What WARP protects: all traffic, only DNS, or a local proxy.",
            Page::Split => "Choose which addresses skip the tunnel or are the only ones in it.",
            Page::Dns => "Filtering and domains that resolve on your local network.",
            Page::Networks => "This device's network and the networks where WARP turns off.",
            Page::Diagnostics => "Speed test and what Cloudflare sees from this device.",
            Page::Account => "Registration and device identity.",
        }
    }

    /// `RAT_WARP_PAGE=dns` opens a settings page. Anything else opens the home screen.
    pub fn from_env() -> Option<Self> {
        let wanted = std::env::var("RAT_WARP_PAGE")
            .unwrap_or_default()
            .to_lowercase();
        Self::ALL
            .into_iter()
            .find(|p| p.label().to_lowercase().replace(' ', "-") == wanted)
    }
}

/// Click handler that runs a warp-cli action through the shared state.
fn act<F>(state: &Entity<WarpState>, f: F) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static
where
    F: Fn() -> anyhow::Result<()> + Send + Clone + 'static,
{
    let state = state.clone();
    move |_, _, cx| {
        let f = f.clone();
        state.update(cx, |s, cx| s.run(f, cx));
    }
}

/// Click handler that runs a setup step through the shared state.
fn setup_act<F>(
    state: &Entity<WarpState>,
    f: F,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static
where
    F: Fn() -> anyhow::Result<()> + Send + Clone + 'static,
{
    let state = state.clone();
    move |_, _, cx| {
        let f = f.clone();
        state.update(cx, |s, cx| s.run_setup(f, cx));
    }
}

pub struct MainView {
    state: Entity<WarpState>,
    /// `None` is the home screen, `Some` a settings page.
    page: Option<Page>,
    copied: Option<&'static str>,
    show_install_script: bool,
    confirm_delete: bool,
    logo: Arc<Image>,
    split_input: Entity<TextInput>,
    fallback_input: Entity<TextInput>,
    ssid_input: Entity<TextInput>,
    team_input: Entity<TextInput>,
    _subs: Vec<Subscription>,
}

impl MainView {
    pub fn new(state: Entity<WarpState>, cx: &mut Context<Self>) -> Self {
        let split_input = cx.new(|cx| TextInput::new("IP, CIDR or hostname", cx));
        let fallback_input = cx.new(|cx| TextInput::new("example.internal", cx));
        let ssid_input = cx.new(|cx| TextInput::new("Wi-Fi name (SSID)", cx));
        let team_input = cx.new(|cx| TextInput::new("Zero Trust team name", cx));

        let on_submit = |f: fn(&str) -> anyhow::Result<()>| {
            move |this: &mut Self, _: Entity<TextInput>, ev: &Submit, cx: &mut Context<Self>| {
                let value = ev.0.clone();
                this.state.update(cx, |s, cx| s.run(move || f(&value), cx));
            }
        };
        let subs = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe(&split_input, on_submit(warp::add_split)),
            cx.subscribe(&fallback_input, on_submit(warp::add_fallback)),
            cx.subscribe(&ssid_input, on_submit(warp::add_trusted_ssid)),
            cx.subscribe(&team_input, |this, _, ev: &Submit, cx| {
                let team = ev.0.clone();
                this.state.update(cx, |s, cx| {
                    s.run_setup(move || setup::register(Some(&team)), cx)
                });
            }),
        ];

        Self {
            state,
            page: Page::from_env(),
            copied: None,
            show_install_script: false,
            confirm_delete: false,
            logo: Arc::new(Image::from_bytes(ImageFormat::Png, LOGO_PNG.to_vec())),
            split_input,
            fallback_input,
            ssid_input,
            team_input,
            _subs: subs,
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
            this.update(cx, |v, cx| {
                if v.copied == Some(key) {
                    v.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn copy_button(
        &self,
        key: &'static str,
        value: String,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let copied = self.copied == Some(key);
        button(
            SharedString::from(format!("copy-{key}")),
            if copied { "Copied" } else { "Copy" },
            true,
        )
        .on_click(cx.listener(move |this, _, _, cx| this.copy(key, value.clone(), cx)))
    }

    fn go(&mut self, page: Option<Page>, cx: &mut Context<Self>) {
        self.page = page;
        self.confirm_delete = false;
        cx.notify();
    }

    // ----- home -----

    fn render_home(&self, s: &WarpState, cx: &Context<Self>) -> impl IntoElement {
        let (title, color, detail) = status_line(s);
        let mode = s
            .details
            .as_ref()
            .and_then(|d| d.mode.clone())
            .map(|m| mode_short(&m).to_string());

        let top = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(img(self.logo.clone()).w(px(28.)).h(px(28.)))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Rat WARP"),
                    ),
            )
            .child(
                button("open-settings", "Settings", true)
                    .tooltip(tip(
                        "Mode, split tunnel, DNS, networks, diagnostics and account",
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.go(Some(Page::Mode), cx))),
            );

        let hero = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .py_6()
            .child(self.render_switch(s, 96., 52.))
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
                    .child(div().text_sm().text_color(rgb(MUTED)).child(detail)),
            );

        let body = match s.live.as_ref().and_then(|l| l.tunnel.clone()) {
            Some(t) => {
                let trace = s.trace.as_ref();
                let get = |k: &str| trace.and_then(|t| trace_get(t, k)).map(str::to_owned);
                let seen = match get("warp").as_deref() {
                    Some("plus") => "WARP+",
                    Some("on") => "WARP",
                    Some("off") => "Not through WARP",
                    _ => "–",
                };
                let tiles = div()
                    .flex()
                    .gap_2()
                    .child(tile(
                        "Download",
                        rate(s.throughput.down),
                        format!("{} total", bytes(t.bytes_received)),
                    ))
                    .child(tile(
                        "Upload",
                        rate(s.throughput.up),
                        format!("{} total", bytes(t.bytes_sent)),
                    ))
                    .child(tile(
                        "Latency",
                        t.latency_ms.map_or("–".into(), |ms| format!("{ms} ms")),
                        "to the edge",
                    ));
                let info = section("Connection")
                    .when_some(mode, |d, m| d.child(row("Mode", m)))
                    .child(row("Cloudflare sees", seen))
                    .when_some(get("colo"), |d, c| d.child(row("Data center", c)))
                    .when_some(get("ip"), |d, ip| d.child(mono_row("Exit IP", ip)));
                stack().child(tiles).child(info).into_any_element()
            }
            None => div().into_any_element(),
        };

        div()
            .id("home")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .p_5()
            .child(
                div()
                    .w_full()
                    .max_w(px(HOME_MAX_W))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(top)
                    .child(hero)
                    .when_some(s.error.clone(), |d, err| d.child(error_box(err)))
                    .child(body),
            )
    }

    fn render_switch(&self, s: &WarpState, w: f32, h: f32) -> impl IntoElement {
        let on = s.is_on();
        let locked = s.details.as_ref().is_some_and(|d| d.switch_locked);
        let anim = || Animation::new(Duration::from_millis(280)).with_easing(ease_out_quint());
        let inset = h * 0.1;
        let knob_size = h - 2. * inset;
        let travel = w - knob_size - 2. * inset;
        let state = self.state.clone();

        let knob = div()
            .absolute()
            .top(px(inset))
            .size(px(knob_size))
            .rounded_full()
            .bg(rgb(WHITE))
            .shadow_md()
            .with_animation(
                ElementId::from(SharedString::from(format!("knob-{on}"))),
                anim(),
                move |el, t| el.left(px(inset + travel * if on { t } else { 1. - t })),
            );

        div()
            .id("switch")
            .relative()
            .flex_none()
            .w(px(w))
            .h(px(h))
            .rounded_full()
            .when(!locked, |d| {
                d.cursor_pointer()
                    .active(|st| st.opacity(0.85))
                    .on_click(move |_, _, cx| state.update(cx, |s, cx| s.toggle(cx)))
            })
            .when(locked, |d| {
                d.opacity(0.5)
                    .tooltip(tip("Your organization keeps WARP on."))
            })
            .child(knob)
            .with_animation(
                ElementId::from(SharedString::from(format!("track-{on}"))),
                anim(),
                move |el, t| el.bg(mix(TRACK_OFF, ORANGE, if on { t } else { 1. - t })),
            )
    }

    // ----- settings -----

    fn render_sidebar(&self, s: &WarpState, current: Page, cx: &Context<Self>) -> impl IntoElement {
        let back = div()
            .id("back")
            .flex()
            .items_center()
            .gap_2()
            .h(px(32.))
            .px_2()
            .rounded_lg()
            .text_sm()
            .text_color(rgb(MUTED))
            .cursor_pointer()
            .hover(|st| st.bg(rgb(SURFACE)).text_color(rgb(TEXT)))
            .on_click(cx.listener(|this, _, _, cx| this.go(None, cx)))
            .child("‹")
            .child("Back");

        let nav = div()
            .flex()
            .flex_col()
            .gap_0p5()
            .children(Page::ALL.into_iter().map(|page| {
                let active = current == page;
                div()
                    .id(page.label())
                    .flex()
                    .items_center()
                    .h(px(32.))
                    .px_3()
                    .rounded_lg()
                    .text_sm()
                    .cursor_pointer()
                    .when(active, |d| {
                        d.bg(rgb(SURFACE_HOVER))
                            .text_color(rgb(TEXT))
                            .font_weight(gpui::FontWeight::MEDIUM)
                    })
                    .when(!active, |d| {
                        d.text_color(rgb(MUTED))
                            .hover(|st| st.bg(rgb(SURFACE)).text_color(rgb(TEXT)))
                            .active(|st| st.bg(rgb(SURFACE_HOVER)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.go(Some(page), cx)))
                    .child(page.label())
            }));

        let account = s
            .details
            .as_ref()
            .map(|d| match (&d.account_type, &d.organization) {
                (_, Some(org)) => format!("Zero Trust · {org}"),
                (Some(t), None) if t == "team" => "Zero Trust".to_string(),
                (Some(_), None) => "WARP".to_string(),
                _ => "Not registered".to_string(),
            });

        div()
            .w(px(SIDEBAR_W))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(back)
            .child(
                div()
                    .px_3()
                    .pt_1()
                    .text_xs()
                    .text_color(rgb(FAINT))
                    .child("SETTINGS"),
            )
            .child(nav)
            .child(div().flex_1())
            .when_some(account, |d, a| {
                d.child(
                    div()
                        .px_3()
                        .text_xs()
                        .text_color(rgb(FAINT))
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(a),
                )
            })
    }

    fn render_mode(&self, s: &WarpState) -> AnyElement {
        let d = s.details.as_ref();
        let current = d.and_then(|d| d.mode.clone());
        let allowed = d.is_none_or(|d| d.mode_switch_allowed);

        let modes = if allowed {
            section("Connection mode")
        } else {
            section_info(
                "Connection mode",
                format!(
                    "Managed by {}. Only your admin can change it.",
                    s.org_label()
                ),
            )
        };
        let modes = modes.children(
            MODES
                .iter()
                .filter(|m| allowed || current.as_deref() == Some(m.id))
                .map(|m| {
                    let active = current.as_deref() == Some(m.id);
                    let id = m.id;
                    div()
                        .id(m.id)
                        .flex()
                        .items_center()
                        .gap_3()
                        .h(px(40.))
                        .px_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(if active { ORANGE } else { BORDER }))
                        .when(active, |d| d.bg(rgb(SELECTED_BG)))
                        .tooltip(tip(m.blurb))
                        .when(allowed && !active && !s.busy, |d| {
                            d.cursor_pointer()
                                .hover(|st| st.bg(rgb(SURFACE_HOVER)))
                                .active(|st| st.bg(rgb(SURFACE_PRESS)))
                                .on_click(act(&self.state, move || warp::set_mode(id)))
                        })
                        .child(radio(active))
                        .child(div().text_sm().child(m.title))
                }),
        );

        let consumer = d.is_some_and(Details::is_consumer);
        let protocol = d
            .and_then(|d| d.protocol.clone())
            .unwrap_or_default()
            .to_lowercase();
        let tunnel = section_info(
            "Tunnel protocol",
            "MASQUE runs over HTTP/3 and passes most firewalls. WireGuard is the older UDP protocol.",
        )
        .child(segmented(
            "protocol",
            &[("masque", "MASQUE"), ("wireguard", "WireGuard")],
            &protocol,
            consumer,
            |v| act(&self.state, move || warp::set_protocol(if v == "masque" { "MASQUE" } else { "WireGuard" })),
        ));

        stack()
            .child(modes)
            .when(consumer, |d| d.child(tunnel))
            .into_any_element()
    }

    fn render_split(&self, s: &WarpState) -> AnyElement {
        let Some(d) = s.details.as_ref() else {
            return empty("Loading…").into_any_element();
        };
        let include = d.split_mode.as_deref() == Some("include");
        let title = if include {
            "Only these use WARP"
        } else {
            "These bypass WARP"
        };
        let rules: Vec<_> = d.split_hosts.iter().chain(&d.split_ips).collect();
        section_info(
            title,
            "Add an IP, a CIDR range like 10.0.0.0/8, or a hostname. Your organization may override these rules.",
        )
        .child(add_row(&self.split_input, "Add"))
        .when(rules.is_empty(), |sec| sec.child(empty("No rules.")))
        .children(rules.into_iter().map(|e| {
            let v = e.value.clone();
            removable_row(&e.value, &e.description, act(&self.state, move || warp::remove_split(&v)))
        }))
        .into_any_element()
    }

    fn render_dns(&self, s: &WarpState) -> AnyElement {
        let Some(d) = s.details.as_ref() else {
            return empty("Loading…").into_any_element();
        };
        let consumer = d.is_consumer();
        let families = d.families.clone().unwrap_or_default();

        let stats = section("Queries").child(row(
            "Answered",
            format!("{} of {}", d.dns_success, d.dns_total),
        ));

        let filter = section_info(
            "Families filter",
            "Block malware, or malware and adult content, at the DNS level.",
        )
        .child(segmented(
            "families",
            &[
                ("off", "Off"),
                ("malware", "Malware"),
                ("full", "Malware + adult"),
            ],
            &families,
            consumer,
            |v| act(&self.state, move || warp::set_families(v)),
        ));

        let fallback = section_info(
            "Fallback domains",
            "These domains resolve with your local DNS instead of Cloudflare, for intranet names.",
        )
        .child(add_row(&self.fallback_input, "Add"))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .children(d.fallback_domains.iter().map(|e| {
                    let v = e.value.clone();
                    chip(
                        &e.value,
                        act(&self.state, move || warp::remove_fallback(&v)),
                    )
                })),
        );

        stack()
            .child(stats)
            .when(consumer, |d| d.child(filter))
            .child(fallback)
            .into_any_element()
    }

    fn render_networks(&self, s: &WarpState) -> AnyElement {
        let Some(d) = s.details.as_ref() else {
            return empty("Loading…").into_any_element();
        };
        let consumer = d.is_consumer();

        let device = match &d.iface {
            Some(i) => {
                let kind = match (i.kind.as_deref(), i.ssid.as_deref()) {
                    (Some("wifi"), Some(ssid)) => format!("Wi-Fi · {ssid}"),
                    (Some(k), _) => k.to_string(),
                    _ => "Unknown".into(),
                };
                section("This device")
                    .child(row("Network", kind))
                    .child(mono_row("Interface", i.name.clone()))
                    .when_some(i.address.clone(), |sec, a| {
                        sec.child(mono_row("Local IP", a))
                    })
                    .when_some(i.gateway.clone(), |sec, g| {
                        sec.child(mono_row("Gateway", g))
                    })
            }
            None => section("This device").child(empty("No active network interface.")),
        };

        let trusted = section_info(
            "Trusted networks",
            "WARP turns itself off while you are on these networks.",
        )
        .child(toggle_row(
            "trust-wifi",
            "All Wi-Fi networks",
            d.trusted_wifi,
            consumer,
            {
                let on = !d.trusted_wifi;
                act(&self.state, move || warp::set_trusted_wifi(on))
            },
        ))
        .child(toggle_row(
            "trust-eth",
            "All Ethernet networks",
            d.trusted_ethernet,
            consumer,
            {
                let on = !d.trusted_ethernet;
                act(&self.state, move || warp::set_trusted_ethernet(on))
            },
        ))
        .child(add_row(&self.ssid_input, "Trust"))
        .children(d.trusted_ssids.iter().map(|ssid| {
            let v = ssid.clone();
            removable_row(
                ssid,
                "",
                act(&self.state, move || warp::remove_trusted_ssid(&v)),
            )
        }));

        stack()
            .child(device)
            .when(consumer, |d| d.child(trusted))
            .into_any_element()
    }

    fn render_diagnostics(&self, s: &WarpState, cx: &Context<Self>) -> AnyElement {
        let sp = &s.speed;
        let running = sp.running();
        let state = self.state.clone();
        let fmt = |v: Option<f64>, f: fn(f64) -> String| v.map_or("–".to_string(), f);

        let mut speed = section_info(
            "Speed test",
            "Downloads 25 MB and uploads 8 MB from speed.cloudflare.com. While WARP is on, this measures the tunnel.",
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    primary_button("speed-run", if running { "Running…" } else { "Run test" }, !running)
                        .when(!running, |b| b.on_click(move |_, _, cx| state.update(cx, |s, cx| s.speed_test(cx)))),
                )
                .when(sp.has_results() && !running, |d| {
                    d.child(self.copy_button("speed", sp.report(s.trace.as_ref()), cx))
                })
                .when_some(sp.stage, |d, stage| d.child(div().text_sm().text_color(rgb(MUTED)).child(stage))),
        );
        if running || sp.has_results() {
            speed = speed.child(
                div()
                    .flex()
                    .gap_2()
                    .child(tile(
                        "Latency",
                        fmt(sp.latency_ms, |ms| format!("{ms:.0} ms")),
                        "median of 7",
                    ))
                    .child(tile("Download", fmt(sp.down_bps, speedtest::mbps), "25 MB"))
                    .child(tile("Upload", fmt(sp.up_bps, speedtest::mbps), "8 MB")),
            );
        }
        if let Some(err) = &sp.error {
            speed = speed.child(div().text_sm().text_color(rgb(RED)).child(err.clone()));
        }

        let trace = s.trace.clone().unwrap_or_default();
        let trace_text = trace
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("\n");
        let refresh = self.state.clone();
        let edge = section_info(
            "What Cloudflare sees",
            "From cloudflare.com/cdn-cgi/trace. warp=on or plus means traffic reaches Cloudflare through WARP.",
        )
        .child(
            div()
                .flex()
                .gap_2()
                .child(button("trace-refresh", "Refresh", true).on_click(move |_, _, cx| {
                    refresh.update(cx, |s, cx| s.refresh_trace(cx))
                }))
                .when(!trace.is_empty(), |d| d.child(self.copy_button("trace", trace_text, cx))),
        )
        .when(trace.is_empty(), |d| d.child(empty("No answer yet.")))
        .children(
            trace
                .iter()
                .filter(|(k, _)| ["ip", "colo", "loc", "warp", "gateway", "http", "tls", "kex"].contains(&k.as_str()))
                .map(|(k, v)| mono_row(k.clone(), v.clone())),
        );

        let mut page = stack().child(speed).child(edge);
        if let Some(lib) = s.warp_dex_missing.clone() {
            let fixer = self.state.clone();
            page = page.child(
                section_info(
                    "Cloudflare's speed tool",
                    "warp-dex runs the speed test in Cloudflare's own apps and DEX. It is not needed for the test above.",
                )
                .child(notice(format!("warp-dex cannot start because {lib} is missing.")))
                .child(code_block("sudo ln -sf /usr/lib/libpcap.so.1 /usr/lib/libpcap.so.0.8"))
                .child(
                    primary_button("fix-dex", "Fix", true)
                        .tooltip(tip("Creates the link above. Your system asks for your password."))
                        .on_click(move |_, _, cx| fixer.update(cx, |s, cx| s.fix_warp_dex(cx))),
                ),
            );
        }
        page.into_any_element()
    }

    fn render_account(&self, s: &WarpState, cx: &Context<Self>) -> AnyElement {
        let Some(d) = s.details.as_ref() else {
            return empty("Loading…").into_any_element();
        };
        let plan = match d.account_type.as_deref() {
            Some("team") => "Zero Trust",
            Some("free") => "WARP (free)",
            Some("limited" | "unlimited" | "plus") => "WARP+",
            Some(other) => other,
            None => "Not registered",
        };
        let yes_no = |b: bool| if b { "Yes" } else { "No" };

        let account = section("Account")
            .child(row("Plan", plan))
            .when_some(d.organization.clone(), |sec, o| {
                sec.child(row("Organization", o))
            })
            .child(row("Managed device", yes_no(d.managed)))
            .child(row("Always on", yes_no(d.always_on)))
            .when(d.override_active, |sec| {
                sec.child(row("Admin override", "Active"))
            });

        let device = section("Device")
            .child(self.copy_row("device", "Device ID", d.device_id.clone(), cx))
            .child(self.copy_row("pubkey", "Public key", d.public_key.clone(), cx));

        let confirm = self.confirm_delete;
        let state = self.state.clone();
        let danger = section_info(
            "Registration",
            "Deleting signs this device out. Setup opens so you can register again.",
        )
        .child(
            div().flex().child(
                button(
                    "delete-reg",
                    if confirm {
                        "Click again to delete"
                    } else {
                        "Delete registration"
                    },
                    true,
                )
                .text_color(rgb(RED))
                .when(confirm, |b| b.border_color(rgb(RED)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.confirm_delete {
                        this.confirm_delete = false;
                        state.update(cx, |s, cx| s.run_setup(setup::delete_registration, cx));
                    } else {
                        this.confirm_delete = true;
                    }
                    cx.notify();
                })),
            ),
        );

        stack()
            .child(account)
            .child(device)
            .child(danger)
            .into_any_element()
    }

    fn copy_row(
        &self,
        key: &'static str,
        label: &'static str,
        value: Option<String>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let value = value.unwrap_or_default();
        let copied = self.copied == Some(key);
        div()
            .id(key)
            .flex()
            .justify_between()
            .items_center()
            .gap_4()
            .px_2()
            .py_1()
            .mx(px(-8.))
            .rounded_md()
            .text_sm()
            .cursor_pointer()
            .tooltip(tip(if copied {
                "Copied".to_string()
            } else {
                format!("Copy {value}")
            }))
            .hover(|st| st.bg(rgb(SURFACE_HOVER)))
            .active(|st| st.bg(rgb(SURFACE_PRESS)))
            .child(div().text_color(rgb(MUTED)).child(label))
            .child(
                div()
                    .font_family(mono_font())
                    .text_color(rgb(if copied { ORANGE } else { TEXT }))
                    .child(if copied {
                        "Copied".to_string()
                    } else {
                        short(&value)
                    }),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.copy(key, value.clone(), cx)))
    }

    // ----- setup -----

    fn render_setup(&self, s: &WarpState, cx: &Context<Self>) -> AnyElement {
        let Some(setup) = s.setup.clone() else {
            return empty("Checking…").into_any_element();
        };
        let busy = s.setup_busy;
        let state = &self.state;
        let plan = setup::install_plan(setup.distro);

        let install_about = match &plan {
            InstallPlan::Root(_) => {
                "Adds Cloudflare's package repository and installs cloudflare-warp. Your system asks for your password."
            }
            InstallPlan::Terminal(_) => {
                "The AUR package builds as your user, so this opens a terminal. Follow the prompts there, then come back."
            }
            InstallPlan::Manual => {
                "Install cloudflare-warp for your distribution from pkg.cloudflareclient.com, then come back."
            }
        };
        let mut install = step(
            1,
            "Install the WARP client",
            install_about,
            setup.installed,
            true,
        );
        if !setup.installed {
            install = match &plan {
                InstallPlan::Root(script) => install
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                primary_button(
                                    "install",
                                    if busy { "Installing…" } else { "Install" },
                                    !busy,
                                )
                                .when(!busy, |b| {
                                    let plan = plan.clone();
                                    b.on_click(setup_act(state, move || setup::install(&plan)))
                                }),
                            )
                            .child(
                                link(
                                    "show-script",
                                    if self.show_install_script {
                                        "Hide commands"
                                    } else {
                                        "Show commands"
                                    },
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.show_install_script = !this.show_install_script;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .when(self.show_install_script, |d| d.child(code_block(script))),
                InstallPlan::Terminal(cmd) => install.child(code_block(cmd)).child(
                    primary_button("install", "Open terminal", !busy).when(!busy, |b| {
                        let plan = plan.clone();
                        b.on_click(setup_act(state, move || setup::install(&plan)))
                    }),
                ),
                InstallPlan::Manual => install,
            };
        }

        let service = step(
            2,
            "Start the WARP service",
            "Runs systemctl enable --now warp-svc, so it also starts at boot. Your system asks for your password.",
            setup.service_running,
            setup.installed,
        )
        .when(setup.installed && !setup.service_running, |d| {
            d.child(primary_button("service", if busy { "Starting…" } else { "Start service" }, !busy).when(!busy, |b| {
                b.on_click(setup_act(state, setup::start_service))
            }))
        });

        let register = step(
            3,
            "Register this device",
            "Free WARP needs no account. Joining a Zero Trust team opens your browser to sign in.",
            setup.registered,
            setup.service_running,
        )
        .when(setup.service_running && !setup.registered, |d| {
            d.child(
                primary_button(
                    "register",
                    if busy {
                        "Registering…"
                    } else {
                        "Use free WARP"
                    },
                    !busy,
                )
                .when(!busy, |b| {
                    b.on_click(setup_act(state, || setup::register(None)))
                }),
            )
            .child(add_row(&self.team_input, "Join team"))
        });

        stack()
            .child(install)
            .child(service)
            .child(register)
            .into_any_element()
    }
}

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let s = state.read(cx);

        let root = div()
            .size_full()
            .flex()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(ui_font());

        if s.needs_setup() {
            let body = self.render_setup(s, cx);
            return root
                .child(
                    div()
                        .id("setup")
                        .size_full()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .items_center()
                        .p_6()
                        .child(
                            div()
                                .w_full()
                                .max_w(px(480.))
                                .flex()
                                .flex_col()
                                .gap_4()
                                .child(setup_header())
                                .when_some(s.error.clone(), |d, err| d.child(error_box(err)))
                                .child(body),
                        ),
                )
                .into_any_element();
        }

        let Some(page) = self.page else {
            return root.child(self.render_home(s, cx)).into_any_element();
        };
        let body = match page {
            Page::Mode => self.render_mode(s),
            Page::Split => self.render_split(s),
            Page::Dns => self.render_dns(s),
            Page::Networks => self.render_networks(s),
            Page::Diagnostics => self.render_diagnostics(s, cx),
            Page::Account => self.render_account(s, cx),
        };

        root.child(self.render_sidebar(s, page, cx))
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .max_w(px(CONTENT_MAX_W))
                            .flex()
                            .flex_col()
                            .gap_4()
                            .p_6()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child(page.label()),
                                    )
                                    .child(info("page-info", page.about())),
                            )
                            .when_some(s.error.clone(), |d, err| d.child(error_box(err)))
                            .child(body),
                    ),
            )
            .into_any_element()
    }
}

/// Title, color and a plain-language explanation of the current state.
fn status_line(s: &WarpState) -> (&'static str, u32, String) {
    match (&s.live, s.pending_on) {
        (None, _) if s.error.is_some() => {
            ("Unavailable", RED, "warp-svc is not responding.".into())
        }
        (None, _) => ("Checking…", MUTED, "Asking warp-svc for status.".into()),
        (_, Some(true)) => (
            "Connecting…",
            AMBER,
            "Opening a tunnel to Cloudflare.".into(),
        ),
        (_, Some(false)) => ("Disconnecting…", AMBER, "Closing the tunnel.".into()),
        (Some(l), None) if l.connected() => {
            let detail = match s.details.as_ref().and_then(|d| d.mode.as_deref()) {
                Some("doh" | "dot") => "Your DNS lookups are private.",
                Some("proxy") => "The proxy is ready on 127.0.0.1.",
                _ => "Your Internet is private.",
            };
            ("Connected", ORANGE, detail.into())
        }
        (Some(l), None) if l.connecting() => ("Connecting…", AMBER, humanize(l.reason.as_deref())),
        (Some(l), None) if l.disconnecting() => {
            ("Disconnecting…", AMBER, humanize(l.reason.as_deref()))
        }
        (Some(l), None) => ("Disconnected", MUTED, humanize(l.reason.as_deref())),
    }
}

fn error_box(err: SharedString) -> impl IntoElement {
    div()
        .p_3()
        .rounded_lg()
        .bg(rgb(RED_BG))
        .text_sm()
        .text_color(rgb(RED))
        .child(err)
}

fn setup_header() -> impl IntoElement {
    const CELL_W: f32 = 7.;
    const CELL_H: f32 = 12.;
    let art = div()
        .flex()
        .flex_col()
        .font_family(mono_font())
        .text_size(px(11.))
        .text_color(rgb(ORANGE))
        .children(LOGO_TXT.lines().map(|line| {
            div().flex().h(px(CELL_H)).children(line.chars().map(|ch| {
                div()
                    .w(px(CELL_W))
                    .flex()
                    .justify_center()
                    .when(ch != '.', |d| d.child(ch.to_string()))
            }))
        }));
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .pb_2()
        .child(art)
        .child(
            div()
                .text_2xl()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("Set up Rat WARP"),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(MUTED))
                .child("Three steps to get Cloudflare's client running."),
        )
}

/// One numbered setup step. Steps after an unfinished one are dimmed.
fn step(n: u8, title: &'static str, about: &'static str, done: bool, reachable: bool) -> Div {
    let badge = div()
        .size(px(24.))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .when(done, |d| d.bg(rgb(ORANGE)).text_color(rgb(BG)).child("✓"))
        .when(!done, |d| {
            d.border_1()
                .border_color(rgb(if reachable { ORANGE } else { FAINT }))
                .text_color(rgb(if reachable { ORANGE } else { FAINT }))
                .child(n.to_string())
        });
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(if reachable && !done { ORANGE } else { BORDER }))
        .when(!reachable && !done, |d| d.opacity(0.5))
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(badge)
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(title),
                )
                .child(info(SharedString::from(format!("step-{n}")), about))
                .when(done, |d| {
                    d.child(
                        div()
                            .ml_auto()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child("Done"),
                    )
                }),
        )
}

fn stack() -> Div {
    div().flex().flex_col().gap_4()
}

fn radio(on: bool) -> impl IntoElement {
    div()
        .size(px(16.))
        .flex_none()
        .rounded_full()
        .border_2()
        .border_color(rgb(if on { ORANGE } else { FAINT }))
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| {
            d.child(div().size(px(6.)).rounded_full().bg(rgb(ORANGE)))
        })
}

fn add_row(input: &Entity<TextInput>, label: &'static str) -> impl IntoElement {
    let target = input.clone();
    div().flex().gap_2().child(input.clone()).child(
        button(
            SharedString::from(format!("add-{}", input.entity_id())),
            label,
            true,
        )
        .on_click(move |_, _, cx| target.update(cx, |i, cx| i.submit(cx))),
    )
}

pub fn short(s: &str) -> String {
    match s.len() {
        0 => "–".into(),
        n if n > 18 => format!("{}…{}", &s[..8], &s[n - 6..]),
        _ => s.to_string(),
    }
}

/// Turns warp-svc reason codes like `NetworkHealthy` into plain words.
pub fn humanize(reason: Option<&str>) -> String {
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
