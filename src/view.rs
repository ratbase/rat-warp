use crate::assets::Icon;
use crate::input::{Submit, TextInput};
use crate::motion::{
    KNOB, KNOB_INSET, KNOB_TRAVEL, Phase, SWITCH_H, SWITCH_W, Tween, dot_field, enter, out_expo,
    slide, stagger,
};
use crate::setup::{self, InstallPlan};
use crate::speedtest::{self, TRACE_KEYS};
use crate::state::{SpeedTest, WarpState};
use crate::terms;
use crate::theme::*;
use crate::warp::{self, Details, MODES};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, ClipboardItem, Context, Div, Entity,
    FontWeight, Pixels, SharedString, Size, Stateful, Subscription, Window, div, prelude::*, px,
    rgb, size,
};
use std::time::{Duration, Instant};

const SIDEBAR_W: f32 = 200.;
/// Below this window width the sidebar shows only icons.
const COMPACT_BELOW: f32 = 640.;
const CONTENT_MAX_W: f32 = 640.;
const HOME_MAX_W: f32 = 460.;
const FIELD_H: f32 = 190.;
const SETUP_MAX_W: f32 = 480.;

const LOGO_TXT: &str = include_str!("../assets/logo.txt");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Mode,
    Split,
    Dns,
    Networks,
    Diagnostics,
    Account,
    About,
}

impl Page {
    const ALL: [Page; 7] = [
        Page::Mode,
        Page::Split,
        Page::Dns,
        Page::Networks,
        Page::Diagnostics,
        Page::Account,
        Page::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Mode => "Mode",
            Page::Split => "Split tunnel",
            Page::Dns => "DNS",
            Page::Networks => "Networks",
            Page::Diagnostics => "Diagnostics",
            Page::Account => "Account",
            Page::About => "About",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Mode => Icon::Route,
            Page::Split => Icon::Split,
            Page::Dns => Icon::Globe,
            Page::Networks => Icon::Wifi,
            Page::Diagnostics => Icon::Activity,
            Page::Account => Icon::User,
            Page::About => Icon::Info,
        }
    }

    /// `RAT_WARP_PAGE=split-tunnel` opens a settings page. Anything else opens home.
    fn from_env() -> Option<Self> {
        let wanted = std::env::var("RAT_WARP_PAGE").unwrap_or_default();
        Self::ALL
            .into_iter()
            .find(|p| p.label().to_lowercase().replace(' ', "-") == wanted)
    }
}

/// Click handler that runs `f` on the shared state.
fn on_state(
    state: &Entity<WarpState>,
    f: impl Fn(&mut WarpState, &mut Context<WarpState>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let state = state.clone();
    move |_, _, cx| state.update(cx, |s, cx| f(s, cx))
}

/// Click handler that runs a warp-cli or setup action.
fn act<F>(state: &Entity<WarpState>, f: F) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static
where
    F: Fn() -> anyhow::Result<()> + Send + Clone + 'static,
{
    on_state(state, move |s, cx| s.run(f.clone(), cx))
}

pub struct MainView {
    state: Entity<WarpState>,
    /// `None` is the home screen.
    page: Option<Page>,
    phase: Phase,
    phase_changed: Instant,
    /// Knob position, 0 off and 1 on.
    knob: Tween,
    copied: Option<&'static str>,
    show_install_script: bool,
    confirm_delete: bool,
    split_input: Entity<TextInput>,
    fallback_input: Entity<TextInput>,
    ssid_input: Entity<TextInput>,
    team_input: Entity<TextInput>,
    license_input: Entity<TextInput>,
    override_input: Entity<TextInput>,
    _subs: Vec<Subscription>,
}

impl MainView {
    pub fn new(state: Entity<WarpState>, cx: &mut Context<Self>) -> Self {
        let mut subs = vec![cx.observe(&state, |_, _, cx| cx.notify())];
        let mut input = |placeholder: &'static str, submit: fn(&str) -> anyhow::Result<()>| {
            let input = cx.new(|cx| TextInput::new(placeholder, cx));
            subs.push(
                cx.subscribe(&input, move |this: &mut Self, _, ev: &Submit, cx| {
                    let value = ev.0.clone();
                    this.state
                        .update(cx, |s, cx| s.run(move || submit(&value), cx));
                }),
            );
            input
        };
        let split_input = input("IP, CIDR or hostname", warp::add_split);
        let fallback_input = input("example.internal", warp::add_fallback);
        let ssid_input = input("Wi-Fi name (SSID)", warp::add_trusted_ssid);
        let team_input = input("Zero Trust team name", |team| setup::register(Some(team)));
        let license_input = input("WARP+ key", warp::set_license);
        let override_input = input("Override code", warp::apply_override);

        Self {
            state,
            page: Page::from_env(),
            phase: Phase::Off,
            phase_changed: Instant::now(),
            knob: Tween::new(0.),
            copied: None,
            show_install_script: false,
            confirm_delete: false,
            split_input,
            fallback_input,
            ssid_input,
            team_input,
            license_input,
            override_input,
            _subs: subs,
        }
    }

    pub fn window_size() -> Size<Pixels> {
        size(px(440.), px(700.))
    }

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        if self.page.is_none() {
            self.go(Some(Page::Mode), cx);
        }
    }

    fn go(&mut self, page: Option<Page>, cx: &mut Context<Self>) {
        self.page = page;
        self.confirm_delete = false;
        cx.notify();
    }

    fn copy_button(&self, key: &'static str, value: String, cx: &Context<Self>) -> Stateful<Div> {
        let (icon, label) = if self.copied == Some(key) {
            (Icon::Check, "Copied")
        } else {
            (Icon::Copy, "Copy")
        };
        button(
            SharedString::from(format!("copy-{key}")),
            Some(icon),
            label,
            true,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
            this.copied = Some(key);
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
        }))
    }

    fn render_switch(&self, s: &WarpState) -> impl IntoElement {
        let locked = s.details.as_ref().is_some_and(|d| d.switch_locked);
        let pos = self.knob.value();
        div()
            .id("switch")
            .relative()
            .w(px(SWITCH_W))
            .h(px(SWITCH_H))
            .rounded_full()
            .bg(mix(TRACK_OFF, ORANGE, out_expo(pos.clamp(0., 1.))))
            .when(!locked, |d| {
                d.cursor_pointer()
                    .active(|st| st.opacity(0.85))
                    .on_click(on_state(&self.state, |s, cx| s.toggle(cx)))
            })
            .when(locked, |d| {
                d.opacity(0.5).tooltip(tip(
                    "Your organization keeps WARP on. You cannot turn it off here.",
                ))
            })
            .child(
                div()
                    .absolute()
                    .top(px(KNOB_INSET))
                    .left(px(KNOB_INSET + KNOB_TRAVEL * pos))
                    .size(px(KNOB))
                    .rounded_full()
                    .bg(rgb(WHITE))
                    .shadow_md(),
            )
    }

    fn render_home(&self, s: &WarpState, cx: &Context<Self>) -> impl IntoElement {
        let (title, color, detail) = status_line(s);

        let top = div().flex().justify_end().child(
            icon_button("open-settings", Icon::Settings, "Settings")
                .on_click(cx.listener(|this, _, _, cx| this.go(Some(Page::Mode), cx))),
        );

        let hero = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(FIELD_H))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().absolute().inset_0().child(dot_field(
                        self.phase,
                        self.phase_changed,
                        self.knob.value(),
                        FIELD_H,
                    )))
                    .child(self.render_switch(s)),
            )
            .child(
                div()
                    .font_family(PIXEL_FONT)
                    .text_size(px(30.))
                    .text_color(rgb(color))
                    .child(title),
            )
            .child(
                div()
                    .h(px(20.))
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .children(detail),
            );

        let tunnel = s.live.as_ref().and_then(|l| l.tunnel.as_ref());
        let latency = tunnel
            .and_then(|t| t.latency_ms)
            .map_or("–".into(), |ms| format!("{ms} ms"));
        let traffic = stats([
            ("Down", rate(s.throughput.down)),
            ("Up", rate(s.throughput.up)),
            ("Latency", latency),
        ])
        .when(tunnel.is_none(), |d| d.opacity(0.5));

        let get = |k| speedtest::get(&s.trace, k).map(str::to_owned);
        let seen = match get("warp").as_deref() {
            Some("plus") => "WARP+",
            Some("on") => "WARP",
            Some("off") => "Not through WARP",
            _ => "–",
        };
        let mode = s
            .details
            .as_ref()
            .and_then(|d| d.mode.as_deref())
            .map(mode_title);
        let connection = section("Connection")
            .when_some(mode, |d, m| d.child(row("Mode", m)))
            .child(row("Cloudflare sees", seen))
            .when_some(get("colo"), |d, c| d.child(row("Data center", c)))
            .when_some(get("ip"), |d, ip| d.child(mono_row("Exit IP", ip)));

        scroll_page(
            "home",
            HOME_MAX_W,
            stack()
                .child(top)
                .child(enter(hero, "hero", 0))
                .when_some(s.error.clone(), |d, err| d.child(error_box(err)))
                .when(s.needs_sign_in, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded_lg()
                            .bg(rgb(SURFACE))
                            .border_1()
                            .border_color(rgb(AMBER))
                            .child(
                                div()
                                    .flex_1()
                                    .text_sm()
                                    .child("Your organization asks you to sign in again."),
                            )
                            .child(
                                primary_button("banner-sign-in", "Sign in", true)
                                    .on_click(on_state(&self.state, |s, cx| s.sign_in(cx))),
                            ),
                    )
                })
                .child(enter(traffic, "traffic", stagger(1)))
                .child(enter(connection, "connection", stagger(2))),
        )
    }

    fn render_sidebar(
        &self,
        current: Page,
        account: Option<(&'static str, Option<String>)>,
        compact: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let item = |id: &'static str, icon_name: Icon, label: &'static str, active: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_2p5()
                .h(px(32.))
                .px(px(9.))
                .rounded_lg()
                .text_sm()
                .cursor_pointer()
                .group("nav")
                .child(
                    icon(icon_name, 16., if active { ORANGE } else { MUTED }).when(!active, |i| {
                        i.group_hover("nav", |st| st.text_color(rgb(TEXT)))
                    }),
                )
                .when(compact, |d| d.tooltip(tip(label)))
                .when(!compact, |d| d.child(label))
                .when(active, |d| {
                    d.bg(rgb(SURFACE_HOVER))
                        .text_color(rgb(TEXT))
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!active, |d| {
                    d.text_color(rgb(MUTED))
                        .hover(|st| st.bg(rgb(SURFACE)).text_color(rgb(TEXT)))
                })
        };

        div()
            .w(px(if compact { 58. } else { SIDEBAR_W }))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_0p5()
            .p_3()
            .bg(rgb(BG))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                item("back", Icon::Back, "Back", false)
                    .on_click(cx.listener(|this, _, _, cx| this.go(None, cx))),
            )
            .child(
                div()
                    .h(px(1.))
                    .my_3()
                    .bg(rgb(BORDER))
                    .when(!compact, |d| d.invisible()),
            )
            .children(
                Page::ALL
                    .into_iter()
                    .filter(|&p| p != Page::About)
                    .map(|page| {
                        item(page.label(), page.icon(), page.label(), page == current)
                            .on_click(cx.listener(move |this, _, _, cx| this.go(Some(page), cx)))
                    }),
            )
            .child(div().flex_1())
            .child(
                item("about", Icon::Info, "About", current == Page::About)
                    .mb_2()
                    .on_click(cx.listener(|this, _, _, cx| this.go(Some(Page::About), cx))),
            )
            .when(!compact, |d| {
                d.children(account.map(|(plan, org)| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px(px(9.))
                        .pt_3()
                        .border_t_1()
                        .border_color(rgb(BORDER))
                        .child(label(plan))
                        .children(org.map(|o| {
                            div()
                                .text_sm()
                                .text_color(rgb(MUTED))
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(o)
                        }))
                }))
            })
    }

    fn render_mode(&self, s: &WarpState, d: &Details) -> AnyElement {
        let current = d.mode.as_deref();
        let locked = !d.mode_switch_allowed;
        let modes = if d.mode_switch_allowed {
            section("Connection mode")
        } else {
            section_info(
                "Connection mode",
                format!("Set by {}. Ask your admin to change it.", s.org_label()),
            )
        }
        .children(MODES.iter().map(|m| {
            let id = m.id;
            option_row(
                m.id,
                m.title,
                current == Some(m.id),
                locked,
                s.busy,
                act(&self.state, move || warp::set_mode(id)),
            )
            .tooltip(tip(m.blurb))
        }));

        let protocol = ["MASQUE", "WireGuard"]
            .into_iter()
            .find(|p| {
                d.protocol
                    .as_deref()
                    .is_some_and(|cur| cur.eq_ignore_ascii_case(p))
            })
            .unwrap_or_default();
        let about = if d.is_consumer() {
            "How WARP talks to Cloudflare. MASQUE gets through most networks. Try WireGuard if WARP is slow or will not connect.".into()
        } else {
            format!("Set by {}. Ask your admin to change it.", s.org_label())
        };
        let tunnel = section_info("Tunnel protocol", about).child(segmented(
            "protocol",
            &[("MASQUE", "MASQUE"), ("WireGuard", "WireGuard")],
            protocol,
            d.is_consumer(),
            |v| act(&self.state, move || warp::set_protocol(v)),
        ));

        stack().child(modes).child(tunnel).into_any_element()
    }

    fn render_split(&self, d: &Details) -> AnyElement {
        let title = if d.split_mode.as_deref() == Some("include") {
            "Only these use WARP"
        } else {
            "These bypass WARP"
        };
        let rules: Vec<_> = d.split_hosts.iter().chain(&d.split_ips).collect();
        section_info(
            title,
            "Add a website, an IP address, or a range like 10.0.0.0/8.",
        )
        .child(input_row(&self.split_input, Some(Icon::Plus), "Add"))
        .when(rules.is_empty(), |sec| sec.child(empty("No rules.")))
        .children(rules.into_iter().map(|e| {
            let v = e.value.clone();
            removable_row(
                &e.value,
                &e.description,
                act(&self.state, move || warp::remove_split(&v)),
            )
        }))
        .into_any_element()
    }

    fn render_dns(&self, d: &Details) -> AnyElement {
        let families = section_info(
            "Families filter",
            "Malware blocks harmful websites. Strict also blocks adult websites. WARP reconnects for a moment when you change it.",
        )
        .child(segmented(
            "families",
            warp::FAMILIES,
            d.families.as_deref().unwrap_or_default(),
            true,
            |v| act(&self.state, move || warp::set_families(v)),
        ));

        let fallback = section_info(
            "Fallback domains",
            "Names that your local network looks up instead of Cloudflare, such as printers or office servers.",
        )
        .child(input_row(&self.fallback_input, Some(Icon::Plus), "Add"))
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
            .child(section("Queries").child(row(
                "Answered",
                format!("{} of {}", d.dns_success, d.dns_total),
            )))
            .when(d.is_consumer(), |p| p.child(families))
            .child(fallback)
            .into_any_element()
    }

    fn render_networks(&self, s: &WarpState, d: &Details) -> AnyElement {
        let device = section("This device").child(match &d.iface {
            Some(i) => {
                let kind = match (i.kind.as_deref(), i.ssid.as_deref()) {
                    (Some("wifi"), Some(ssid)) => format!("Wi-Fi · {ssid}"),
                    (kind, _) => kind.unwrap_or("Unknown").to_string(),
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(row("Network", kind))
                    .child(mono_row("Interface", i.name.clone()))
                    .when_some(i.address.clone(), |d, a| d.child(mono_row("Local IP", a)))
                    .when_some(i.gateway.clone(), |d, g| d.child(mono_row("Gateway", g)))
            }
            None => empty("No active network interface."),
        });

        let trust = |kind: &'static str, label: &'static str, on: bool| {
            toggle_row(
                kind,
                label,
                on,
                act(&self.state, move || warp::set_trusted(kind, !on)),
            )
        };
        let trusted = section_info(
            "Trusted networks",
            "WARP pauses on these networks, for example at home, and turns back on when you leave.",
        )
        .child(trust("wifi", "All Wi-Fi networks", d.trusted_wifi))
        .child(trust(
            "ethernet",
            "All Ethernet networks",
            d.trusted_ethernet,
        ))
        .child(input_row(&self.ssid_input, Some(Icon::Plus), "Trust"))
        .children(d.trusted_ssids.iter().map(|ssid| {
            let v = ssid.clone();
            removable_row(
                ssid,
                "",
                act(&self.state, move || warp::remove_trusted_ssid(&v)),
            )
        }));

        let on = d.lan_access;
        let lan = section_info(
            "Local network",
            "Lets you reach printers and other devices on this network for a while. Your organization decides if this is allowed and for how long.",
        )
        .child(toggle_row(
            "lan",
            "Reach local devices",
            on,
            act(&self.state, move || warp::set_lan_access(!on)),
        ));

        let vnets = section_info(
            "Virtual network",
            "Your organization offers more than one private network. Pick the one to reach.",
        )
        .children(d.vnets.iter().map(|v| {
            let id = v.value.clone();
            let label = if v.description.is_empty() {
                short(&v.value)
            } else {
                v.description.clone()
            };
            option_row(
                SharedString::from(format!("vnet-{id}")),
                label,
                d.active_vnet.as_deref() == Some(id.as_str()),
                false,
                s.busy,
                act(&self.state, move || warp::set_vnet(&id)),
            )
        }));

        stack()
            .child(device)
            .when(d.is_consumer(), |p| p.child(trusted))
            .when(!d.is_consumer(), |p| p.child(lan))
            .when(d.vnets.len() > 1, |p| p.child(vnets))
            .into_any_element()
    }

    fn render_diagnostics(&self, s: &WarpState, cx: &Context<Self>) -> AnyElement {
        let running = matches!(s.speed, SpeedTest::Running);
        let speed = section_info(
            "Speed test",
            "Measures your speed with Cloudflare. It uses about 33 MB of data. With WARP on, it measures your speed through WARP.",
        )
        .child(
            div()
                .flex()
                .gap_2()
                .child(
                    primary_button("speed-run", if running { "Running…" } else { "Run test" }, !running)
                        .when(!running, |b| b.on_click(on_state(&self.state, |s, cx| s.speed_test(cx)))),
                )
                .when_some(
                    match &s.speed {
                        SpeedTest::Done(r) => Some(r.report(&s.trace)),
                        _ => None,
                    },
                    |d, report| d.child(self.copy_button("speed", report, cx)),
                ),
        )
        .map(|sec| match &s.speed {
            SpeedTest::Done(r) => sec.child(
                stats([("Latency", r.latency()), ("Down", r.down()), ("Up", r.up())]).bg(rgb(BG))),
            SpeedTest::Failed(err) => sec.child(div().text_sm().text_color(rgb(RED)).child(err.clone())),
            _ => sec,
        });

        let trace_text: String = s.trace.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let edge = section_info(
            "What Cloudflare sees",
            "What Cloudflare sees when you visit it. If warp says on or plus, WARP is working.",
        )
        .child(
            div()
                .flex()
                .gap_2()
                .child(
                    button("trace-refresh", Some(Icon::Refresh), "Refresh", true)
                        .on_click(on_state(&self.state, |s, cx| s.refresh_trace(cx))),
                )
                .child(self.copy_button("trace", trace_text, cx)),
        )
        .children(
            TRACE_KEYS
                .iter()
                .filter_map(|&k| speedtest::get(&s.trace, k).map(|v| mono_row(k, v.to_string()))),
        );

        let tunnel = s.live.as_ref().and_then(|l| l.tunnel.clone());
        let link =
            tunnel.map(|t| {
                section_info(
                "Tunnel",
                "How this device talks to Cloudflare right now. Useful when you report a problem.",
            )
            .when_some(t.protocol, |d, p| d.child(row("Protocol", p)))
            .when_some(t.endpoint, |d, e| d.child(mono_row("Endpoint", e)))
            .when_some(t.loss, |d, l| d.child(row("Packet loss", format!("{:.2}%", l * 100.))))
            .when_some(t.tls, |d, v| {
                let pq = if t.post_quantum { " · post-quantum" } else { "" };
                d.child(row("Encryption", format!("{v}{pq}")))
            })
            });

        stack()
            .child(speed)
            .children(link)
            .child(edge)
            .child(
            section_info(
                "Diagnostics file",
                "Collects WARP logs into a zip in your Downloads folder, for a bug report or Cloudflare support. It can take a minute.",
            )
            .child(
                div().flex().child(
                    button("diag", None, "Collect", !s.busy)
                        .on_click(act(&self.state, warp::collect_diag)),
                ),
            ),
        )
        .into_any_element()
    }

    fn render_account(&self, d: &Details, cx: &Context<Self>) -> AnyElement {
        let plan = match d.account_type.as_deref() {
            Some("team") => "Zero Trust",
            Some("free") => "WARP (free)",
            Some("limited" | "unlimited" | "plus") => "WARP+",
            Some(other) => other,
            None => "Not registered",
        };
        let yes_no = |b: bool| if b { "Yes" } else { "No" };
        let copy_row = |key: &'static str, label: &'static str, value: &Option<String>| {
            let value = value.clone().unwrap_or_default();
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(mono_row(label, short(&value)).flex_1())
                .child(self.copy_button(key, value, cx))
        };

        let confirm = self.confirm_delete;
        let state = self.state.clone();
        let delete = button(
            "delete-reg",
            None,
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
                state.update(cx, |s, cx| s.run(setup::delete_registration, cx));
            }
            this.confirm_delete = !this.confirm_delete;
            cx.notify();
        }));

        stack()
            .child(
                section("Plan")
                    .child(row("Type", plan))
                    .when_some(d.organization.clone(), |sec, o| {
                        sec.child(row("Organization", o))
                    })
                    .child(row("Managed device", yes_no(d.managed)))
                    .child(row("Always on", yes_no(d.always_on)))
                    .when(d.override_active, |sec| {
                        sec.child(row("Admin override", "Active"))
                    }),
            )
            .child(
                section("Device")
                    .child(copy_row("device", "Device ID", &d.device_id))
                    .child(copy_row("pubkey", "Public key", &d.public_key)),
            )
            .when_some(d.official_app, |page, on| {
                page.child(
                    section_info(
                        "Cloudflare One app",
                        "Cloudflare's own app opens its window every time WARP connects or disconnects. Turn it off to use only Rat WARP.",
                    )
                    .child(toggle_row(
                        "official-app",
                        "Allow it to run",
                        on,
                        act(&self.state, move || warp::set_official_app(!on)),
                    )),
                )
            })
            .when(d.is_consumer(), |page| {
                page.child(
                    section_info(
                        "WARP+",
                        "Paste a WARP+ key from the 1.1.1.1 app on your phone to use your WARP+ plan on this device.",
                    )
                    .child(input_row(&self.license_input, None, "Apply")),
                )
            })
            .when(!d.is_consumer(), |page| {
                page.child(
                    section_info(
                        "Sign in",
                        "If your organization asks you to sign in again, this opens the sign-in page in your browser.",
                    )
                    .child(
                        div().flex().child(
                            button("reauth", Some(Icon::Refresh), "Sign in again", true)
                                .on_click(on_state(&self.state, |s, cx| s.sign_in(cx))),
                        ),
                    ),
                )
                .child(
                    section_info(
                        "Admin code",
                        "Your admin can give you a one-time code that unlocks a setting for a while, for example to turn WARP off.",
                    )
                    .child(input_row(&self.override_input, None, "Apply")),
                )
            })
            .child(
                section_info(
                    "Registration",
                    "Signs this device out of WARP. You can sign in again from the setup screen.",
                )
                .child(div().flex().child(delete)),
            )
            .into_any_element()
    }

    fn render_settings(
        &self,
        s: &WarpState,
        page: Page,
        compact: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let body = match (page, s.details.as_ref()) {
            (Page::Diagnostics, _) => self.render_diagnostics(s, cx),
            (Page::About, _) => render_about(cx),
            (_, None) => loading("Loading…").into_any_element(),
            (Page::Mode, Some(d)) => self.render_mode(s, d),
            (Page::Split, Some(d)) => self.render_split(d),
            (Page::Dns, Some(d)) => self.render_dns(d),
            (Page::Networks, Some(d)) => self.render_networks(s, d),
            (Page::Account, Some(d)) => self.render_account(d, cx),
        };
        let account = s.details.as_ref().map(|d| {
            let plan = if d.is_consumer() {
                "WARP"
            } else {
                "Zero Trust"
            };
            (plan, d.organization.clone())
        });

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .child(self.render_sidebar(page, account, compact, cx))
            .child(scroll_page(
                "content",
                CONTENT_MAX_W,
                stack()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(icon(page.icon(), 20., ORANGE))
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(page.label()),
                            ),
                    )
                    .when_some(s.error.clone(), |d, err| d.child(error_box(err)))
                    .child(enter(div().child(body), page.label(), 0)),
            ))
    }

    fn action_button<F>(
        &self,
        id: &'static str,
        label: &'static str,
        busy_label: &'static str,
        busy: bool,
        f: F,
    ) -> Stateful<Div>
    where
        F: Fn() -> anyhow::Result<()> + Send + Clone + 'static,
    {
        primary_button(id, if busy { busy_label } else { label }, !busy)
            .when(!busy, |b| b.on_click(act(&self.state, f)))
    }

    fn render_setup(&self, s: &WarpState, cx: &Context<Self>) -> impl IntoElement {
        let page = stack().child(setup_header());
        let Some(setup) = s.setup.clone() else {
            return scroll_page("setup", SETUP_MAX_W, page.child(loading("Checking…")));
        };
        let busy = s.busy;
        let plan = setup::install_plan(setup.distro.family);
        let about = match &plan {
            InstallPlan::Root(_) => {
                "Installs the official WARP client from Cloudflare and starts it. Your system asks for your password once."
            }
            InstallPlan::Terminal(_) => {
                "Opens a terminal that installs WARP from the AUR. Type your password there when it asks."
            }
            InstallPlan::Manual => {
                "Rat WARP cannot install WARP on this system for you. Install cloudflare-warp yourself, then come back."
            }
        };
        let script = match &plan {
            InstallPlan::Root(script) => Some(script.to_string()),
            InstallPlan::Terminal(cmd) => Some(cmd.clone()),
            InstallPlan::Manual => None,
        };
        let action = match &plan {
            InstallPlan::Manual => button(
                "install-guide",
                Some(Icon::Globe),
                "Open install guide",
                true,
            )
            .on_click(cx.listener(|_, _, _, cx| cx.open_url(setup::PACKAGE_PAGE))),
            _ => {
                let plan = plan.clone();
                let label = if matches!(plan, InstallPlan::Terminal(_)) {
                    "Install in terminal"
                } else {
                    "Install"
                };
                self.action_button("install", label, "Installing…", busy, move || {
                    setup::install(&plan)
                })
            }
        };
        let toggle = if self.show_install_script {
            "Hide commands"
        } else {
            "Show commands"
        };

        let install = step(1, "Install the WARP client", about, setup.installed, true).when(
            !setup.installed,
            |d| {
                d.child(label_owned(format!("Found {}.", setup.distro.name).into()))
                    .child(div().flex().items_center().gap_3().child(action).when(
                        script.is_some(),
                        |d| {
                            d.child(link("show-script", toggle).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.show_install_script = !this.show_install_script;
                                    cx.notify();
                                },
                            )))
                        },
                    ))
                    .when_some(script.filter(|_| self.show_install_script), |d, s| {
                        d.child(code_block(&s))
                    })
            },
        );

        let service = step(
            2,
            "Start the WARP service",
            "Starts the WARP background service and keeps it on after a restart. Your system asks for your password.",
            setup.service_running,
            setup.installed,
        )
        .when(setup.installed && !setup.service_running, |d| {
            d.child(self.action_button("service", "Start service", "Starting…", busy, setup::start_service))
        });

        let register = step(
            3,
            "Register this device",
            "Free WARP needs no account and connects right away. For a work or school team, you sign in with your browser.",
            setup.registered,
            setup.service_running,
        )
        .when(setup.service_running && !setup.registered, |d| {
            d.child(div().flex().child(self.action_button(
                "register",
                "Use free WARP",
                "Registering…",
                busy,
                || setup::register(None),
            )))
            .child(label("Or join a Zero Trust team").pt_1())
            .child(input_row(&self.team_input, None, "Join"))
        });

        scroll_page(
            "setup",
            SETUP_MAX_W,
            page.when_some(s.error.clone(), |d, err| d.child(error_box(err)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .p_5()
                        .rounded_xl()
                        .bg(rgb(SURFACE))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .child(timeline_row(1, setup.installed, true, false, install))
                        .child(timeline_row(
                            2,
                            setup.service_running,
                            setup.installed,
                            false,
                            service,
                        ))
                        .child(timeline_row(
                            3,
                            setup.registered,
                            setup.service_running,
                            true,
                            register,
                        )),
                ),
        )
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let s = state.read(cx);
        self.knob.set(if s.is_on() { 1. } else { 0. });
        if self.knob.moving() {
            window.request_animation_frame();
        }
        let phase = match status_line(s).1 {
            ORANGE => Phase::On,
            AMBER => Phase::Busy,
            _ => Phase::Off,
        };
        if phase != self.phase {
            self.phase = phase;
            self.phase_changed = Instant::now();
        }
        let (view, body) = if s.needs_setup() {
            ("setup-view", self.render_setup(s, cx).into_any_element())
        } else if let Some(page) = self.page {
            let compact = window.viewport_size().width < px(COMPACT_BELOW);
            (
                "settings-view",
                self.render_settings(s, page, compact, cx)
                    .into_any_element(),
            )
        } else {
            ("home-view", self.render_home(s, cx).into_any_element())
        };
        div()
            .size_full()
            .flex()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(UI_FONT)
            .child(slide(
                div().size_full().flex().child(body),
                view,
                if view == "home-view" { -32. } else { 48. },
            ))
    }
}

/// Scrollable area that centers `column` at a width of at most `max_w`.
fn scroll_page(id: &'static str, max_w: f32, column: Div) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .items_center()
        .p_6()
        .child(column.flex_none().w_full().min_w_0().max_w(px(max_w)))
}

/// Title, color and a plain explanation of the current state.
pub(crate) fn status_line(s: &WarpState) -> (&'static str, u32, Option<String>) {
    let reason = |l: &warp::Live| humanize(l.reason.as_deref());
    match (&s.live, s.pending_on) {
        (None, _) if s.error.is_some() => (
            "Unavailable",
            RED,
            Some("warp-svc is not responding.".into()),
        ),
        (None, _) => ("Checking…", MUTED, None),
        (_, Some(true)) => ("Connecting…", AMBER, None),
        (_, Some(false)) => ("Disconnecting…", AMBER, None),
        (Some(l), None) if l.connected() => ("Connected", ORANGE, None),
        (Some(l), None) if l.connecting() => ("Connecting…", AMBER, reason(l)),
        (Some(l), None) if l.disconnecting() => ("Disconnecting…", AMBER, reason(l)),
        (Some(l), None) => ("Disconnected", MUTED, reason(l)),
    }
}

pub(crate) fn mode_title(id: &str) -> &str {
    MODES.iter().find(|m| m.id == id).map_or(id, |m| m.title)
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

/// The rat logo drawn as dots that sweep in.
fn pixel_logo() -> impl IntoElement {
    div().id("pixel-rat").with_animation(
        "pixel-rat",
        Animation::new(Duration::from_millis(1100)),
        |el, t| el.child(pixel_rat(t)),
    )
}

fn render_about(cx: &Context<MainView>) -> AnyElement {
    const REPO: &str = env!("CARGO_PKG_REPOSITORY");
    let open = |id: &'static str, icon_name: Icon, label: &'static str, url: String| {
        button(id, Some(icon_name), label, true).on_click(cx.listener(move |_, _, _, cx| {
            cx.open_url(&url);
        }))
    };
    stack()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .py_4()
                .child(pixel_logo())
                .child(
                    div()
                        .font_family(PIXEL_FONT)
                        .text_size(px(28.))
                        .text_color(rgb(ORANGE))
                        .child("Rat WARP"),
                )
                .child(
                    div()
                        .font_family(MONO_FONT)
                        .text_xs()
                        .text_color(rgb(FAINT))
                        .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                ),
        )
        .child(
            div().px_2().text_center().child(
                div()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child("Cloudflare WARP for your Linux desktop. No terminal needed."),
            ),
        )
        .child(
            section("Project")
                .child(row("License", "MIT"))
                .child(row("Built with", "Rust and GPUI"))
                .child(row("Fonts", "Geist"))
                .child(row("Icons", "Lucide"))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(open(
                            "about-source",
                            Icon::Globe,
                            "Source code",
                            REPO.into(),
                        ))
                        .child(open(
                            "about-issues",
                            Icon::Info,
                            "Report a problem",
                            format!("{REPO}/issues"),
                        )),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(FAINT))
                .child("Rat WARP is not affiliated with Cloudflare, Inc."),
        )
        .into_any_element()
}

fn setup_header() -> impl IntoElement {
    header("Set up Rat WARP", "Three quick steps to get WARP running.")
}

fn header(title: &'static str, subtitle: &'static str) -> impl IntoElement {
    let art = pixel_logo();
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
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().text_sm().text_color(rgb(MUTED)).child(subtitle))
}

/// First screen. Asks the user to accept Cloudflare's terms before any `warp-cli` call.
pub struct TermsView {
    start: fn(&mut App) -> Entity<WarpState>,
    error: Option<SharedString>,
}

impl TermsView {
    pub fn new(start: fn(&mut App) -> Entity<WarpState>) -> Self {
        Self { start, error: None }
    }

    fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = terms::accept() {
            self.error = Some(format!("{e:#}").into());
            cx.notify();
            return;
        }
        let state = (self.start)(cx);
        window.replace_root(cx, |_, cx| MainView::new(state, cx));
    }
}

impl Render for TermsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = |id: &'static str, label: &'static str, url: &'static str| {
            button(id, Some(Icon::Globe), label, true)
                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(url)))
        };
        let body = stack()
            .child(header("Welcome to Rat WARP", "Before you start"))
            .child(
                section("Cloudflare terms")
                    .child(div().text_sm().text_color(rgb(MUTED)).child(
                        "Rat WARP runs Cloudflare's WARP client for you. To use WARP, you need to accept Cloudflare's Terms of Service and Privacy Policy.",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(open("terms-tos", "Terms of Service", terms::TERMS_URL))
                            .child(open("terms-privacy", "Privacy Policy", terms::PRIVACY_URL)),
                    )
                    .child(div().text_xs().text_color(rgb(FAINT)).child(
                        "Rat WARP is not made by Cloudflare and collects no data of its own.",
                    )),
            )
            .when_some(self.error.clone(), |d, e| d.child(error_box(e)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        button("terms-quit", None, "Quit", true)
                            .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                    )
                    .child(
                        primary_button("terms-accept", "Accept", true)
                            .on_click(cx.listener(|this, _, window, cx| this.accept(window, cx))),
                    ),
            );
        div()
            .size_full()
            .flex()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(UI_FONT)
            .child(scroll_page("terms", SETUP_MAX_W, body))
    }
}

/// The logo grid as round dots. Columns reveal left to right as `t` goes from 0 to 1,
/// so the rat dashes in behind its warp streaks.
fn pixel_rat(t: f32) -> impl IntoElement {
    const CELL: f32 = 10.;
    let lines: Vec<&str> = LOGO_TXT.lines().collect();
    let cols = lines.iter().map(|l| l.len()).max().unwrap_or(1) as f32;
    div()
        .flex()
        .flex_col()
        .children(lines.into_iter().map(move |line| {
            div()
                .flex()
                .children(line.chars().enumerate().map(move |(c, ch)| {
                    let local = out_expo((t * 1.6 - c as f32 / cols * 0.6).clamp(0., 1.));
                    let (dot, color) = match ch {
                        '#' => (CELL * 0.8, ORANGE),
                        'o' => (CELL * 0.8, AMBER),
                        '=' | '-' | '~' => (CELL * 0.4, FAINT),
                        _ => (0., BG),
                    };
                    div()
                        .size(px(CELL))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .size(px(dot * local))
                                .rounded_full()
                                .bg(rgb(color))
                                .opacity(local),
                        )
                }))
        }))
}

/// Title row of setup step `n`. Callers add the actions below it.
fn step(n: u8, title: &'static str, about: &'static str, done: bool, reachable: bool) -> Div {
    let color = match (done, reachable) {
        (true, _) => MUTED,
        (_, true) => TEXT,
        _ => FAINT,
    };
    div().flex_1().min_w_0().flex().flex_col().gap_3().child(
        div()
            .h(px(24.))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(color))
                    .child(title),
            )
            .child(info(SharedString::from(format!("step-{n}")), about)),
    )
}

/// Places a step on the setup timeline: a marker, a line down to the next step, and the step.
fn timeline_row(n: u8, done: bool, reachable: bool, last: bool, content: Div) -> Div {
    let current = reachable && !done;
    let marker = div()
        .size(px(24.))
        .flex_none()
        .rounded_full()
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .font_family(MONO_FONT)
        .text_xs()
        .map(|d| match (done, current) {
            (true, _) => d
                .bg(rgb(SELECTED_BG))
                .border_color(rgb(SELECTED_EDGE))
                .child(icon(Icon::Check, 13., ORANGE)),
            (_, true) => d
                .border_color(rgb(ORANGE))
                .text_color(rgb(ORANGE))
                .child(n.to_string()),
            _ => d
                .border_color(rgb(BORDER_STRONG))
                .text_color(rgb(FAINT))
                .child(n.to_string()),
        });
    let rail = div()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .child(marker)
        .when(!last, |d| {
            d.child(div().w(px(1.)).flex_1().min_h(px(12.)).bg(rgb(if done {
                SELECTED_EDGE
            } else {
                BORDER_STRONG
            })))
        });
    div()
        .flex()
        .gap_3()
        .child(rail)
        .child(content.when(!last, |d| d.pb_4()))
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

/// A selectable row with a radio dot, as in the mode list.
fn option_row(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    locked: bool,
    busy: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .h(px(40.))
        .px_3()
        .rounded_lg()
        .border_1()
        .text_sm()
        .when(active, |d| {
            d.bg(rgb(SELECTED_BG))
                .border_color(rgb(SELECTED_EDGE))
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!active, |d| {
            d.border_color(gpui::transparent_black())
                .text_color(rgb(MUTED))
        })
        .when(!active && locked, |d| d.opacity(0.4))
        .when(!active && !locked && !busy, |d| {
            d.cursor_pointer()
                .hover(|st| st.bg(rgb(SURFACE_HOVER)).text_color(rgb(TEXT)))
                .on_click(on_click)
        })
        .child(radio(active))
        .child(label.into())
}

fn input_row(
    input: &Entity<TextInput>,
    icon: Option<Icon>,
    label: &'static str,
) -> impl IntoElement {
    let target = input.clone();
    div().flex().gap_2().child(input.clone()).child(
        button(
            SharedString::from(format!("add-{}", input.entity_id())),
            icon,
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

/// Turns a warp-svc reason code like `CaptivePortalDetected` into plain words. Codes that
/// only repeat the status (a manual switch, a healthy network) give `None`.
pub fn humanize(reason: Option<&str>) -> Option<String> {
    let r = reason.filter(|r| !matches!(*r, "Manual" | "NetworkHealthy"))?;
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
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanizes_reasons() {
        assert_eq!(humanize(Some("NetworkHealthy")), None);
        assert_eq!(humanize(Some("Manual")), None);
        assert_eq!(
            humanize(Some("CaptivePortalDetected")).as_deref(),
            Some("Captive portal detected.")
        );
        assert_eq!(humanize(None), None);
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
