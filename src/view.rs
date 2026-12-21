use crate::input::{Submit, TextInput};
use crate::setup::{self, InstallPlan};
use crate::state::{SpeedTest, WarpState};
use crate::theme::*;
use crate::warp::{self, Details};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, ClipboardItem, Context, ElementId,
    Entity, SharedString, Subscription, Window, div, ease_out_quint, prelude::*, px, rgb,
};
use std::time::Duration;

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
pub enum Tab {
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

    /// `RAT_WARP_TAB=network` opens a specific tab.
    pub fn from_env() -> Self {
        let wanted = std::env::var("RAT_WARP_TAB")
            .unwrap_or_default()
            .to_lowercase();
        Self::ALL
            .into_iter()
            .find(|t| t.label().to_lowercase() == wanted)
            .unwrap_or(Tab::Status)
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

pub struct MainView {
    state: Entity<WarpState>,
    tab: Tab,
    show_all_rules: bool,
    copied: Option<&'static str>,
    split_input: Entity<TextInput>,
    fallback_input: Entity<TextInput>,
    ssid_input: Entity<TextInput>,
    team_input: Entity<TextInput>,
    show_install_script: bool,
    confirm_delete: bool,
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
            tab: Tab::from_env(),
            show_all_rules: false,
            copied: None,
            split_input,
            fallback_input,
            ssid_input,
            team_input,
            show_install_script: false,
            confirm_delete: false,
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

    fn render_switch(&self, s: &WarpState) -> impl IntoElement {
        let on = s.is_on();
        let locked = s.details.as_ref().is_some_and(|d| d.switch_locked);
        let anim = || Animation::new(Duration::from_millis(280)).with_easing(ease_out_quint());
        let inset = (SWITCH_H - KNOB) / 2.;
        let travel = SWITCH_W - KNOB - 2. * inset;
        let state = self.state.clone();

        let knob = div()
            .absolute()
            .top(px(inset))
            .size(px(KNOB))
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
            .w(px(SWITCH_W))
            .h(px(SWITCH_H))
            .rounded_full()
            .when(!locked, |d| {
                d.cursor_pointer()
                    .active(|s| s.opacity(0.85))
                    .on_click(move |_, _, cx| state.update(cx, |s, cx| s.toggle(cx)))
            })
            .when(locked, |d| d.opacity(0.5))
            .child(knob)
            .with_animation(
                ElementId::from(SharedString::from(format!("track-{on}"))),
                anim(),
                move |el, t| el.bg(mix(TRACK_OFF, ORANGE, if on { t } else { 1. - t })),
            )
    }

    fn render_hero(&self, s: &WarpState) -> impl IntoElement {
        let (title, subtitle, color): (&str, String, u32) = match (&s.live, s.pending_on) {
            (None, _) if s.error.is_some() => {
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
                let sub = match s.details.as_ref().and_then(|d| d.mode.as_deref()) {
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
            .child(self.render_switch(s))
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

    fn render_status(&self, s: &WarpState, cx: &Context<Self>) -> AnyElement {
        let tunnel = match s.live.as_ref().and_then(|l| l.tunnel.clone()) {
            Some(t) => section("Tunnel")
                .child(
                    div()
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
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(tile(
                            "Latency",
                            t.latency_ms.map_or("–".into(), |ms| format!("{ms} ms")),
                            "to Cloudflare edge",
                        ))
                        .child(tile(
                            "Packet loss",
                            t.loss.map_or("–".into(), |l| format!("{:.2}%", l * 100.)),
                            "estimated",
                        )),
                )
                .when_some(t.protocol, |d, p| d.child(row("Protocol", p)))
                .when_some(t.endpoint, |d, e| d.child(mono_row("Edge", e)))
                .when_some(t.secs_since_handshake, |d, secs| {
                    d.child(row("Last handshake", format!("{secs}s ago")))
                }),
            None => section("Tunnel").child(empty(
                "Turn WARP on to see live traffic, latency and packet loss.",
            )),
        };

        let state = self.state.clone();
        let running = matches!(s.speed, SpeedTest::Running);
        let mut speed = section("Speed test").child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(rgb(MUTED))
                        .child("Measures through the tunnel and your network."),
                )
                .child(
                    button("speed", if running { "Running…" } else { "Run" }, !running)
                        .when(!running, |b| {
                            b.on_click(move |_, _, cx| state.update(cx, |s, cx| s.speed_test(cx)))
                        }),
                ),
        );
        speed = match &s.speed {
            SpeedTest::Done(rows) => {
                speed.children(rows.iter().map(|(k, v)| row(k.clone(), v.clone())))
            }
            SpeedTest::Failed(err) => {
                speed.child(div().text_sm().text_color(rgb(RED)).child(err.clone()))
            }
            _ => speed,
        };

        let mode = s
            .details
            .as_ref()
            .and_then(|d| d.mode.clone())
            .unwrap_or_default();
        let summary = section("Mode").child(
            div()
                .id("mode-summary")
                .flex()
                .justify_between()
                .items_center()
                .cursor_pointer()
                .child(div().text_sm().child(mode_title(&mode).to_string()))
                .child(div().text_sm().text_color(rgb(MUTED)).child("Change ›"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.tab = Tab::Mode;
                    cx.notify();
                })),
        );

        stack()
            .child(tunnel)
            .child(summary)
            .child(speed)
            .into_any_element()
    }

    fn render_modes(&self, s: &WarpState) -> AnyElement {
        let d = s.details.as_ref();
        let current = d.and_then(|d| d.mode.clone());
        let allowed = d.is_none_or(|d| d.mode_switch_allowed);

        let modes = section("Connection mode")
            .when(!allowed, |sec| {
                sec.child(notice(format!(
                    "Managed by {}. Ask your admin to change the mode.",
                    s.org_label()
                )))
            })
            .children(MODES.iter().map(|m| {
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
                    .border_color(rgb(if active { ORANGE } else { BORDER }))
                    .when(active, |d| d.bg(rgb(SELECTED_BG)))
                    .when(!allowed && !active, |d| d.opacity(0.45))
                    .when(allowed && !active && !s.busy, |d| {
                        d.cursor_pointer()
                            .hover(|st| st.bg(rgb(SURFACE_HOVER)))
                            .active(|st| st.bg(rgb(SURFACE_PRESS)))
                            .on_click(act(&self.state, move || warp::set_mode(id)))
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
            }));

        let consumer = d.is_some_and(Details::is_consumer);
        let protocol = d
            .and_then(|d| d.protocol.clone())
            .unwrap_or_default()
            .to_lowercase();
        let tunnel = section("Tunnel protocol")
            .when(!consumer, |sec| sec.child(notice("Set by your organization on Zero Trust accounts.")))
            .child(segmented(
                "protocol",
                &[("masque", "MASQUE"), ("wireguard", "WireGuard")],
                &protocol,
                consumer,
                |v| act(&self.state, move || warp::set_protocol(if v == "masque" { "MASQUE" } else { "WireGuard" })),
            ))
            .child(div().text_xs().text_color(rgb(FAINT)).child("MASQUE runs over HTTP/3 and passes most firewalls. WireGuard is the older UDP protocol."));

        stack().child(modes).child(tunnel).into_any_element()
    }

    fn render_network(&self, s: &WarpState, cx: &Context<Self>) -> AnyElement {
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

        let rules: Vec<_> = d.split_hosts.iter().chain(&d.split_ips).collect();
        let hidden = rules.len().saturating_sub(COLLAPSED_RULES);
        let shown = if self.show_all_rules {
            rules.len()
        } else {
            COLLAPSED_RULES
        };
        let verb = if d.split_mode.as_deref() == Some("include") {
            "Only these go through WARP."
        } else {
            "These bypass WARP."
        };
        let split = section("Split tunnel")
            .child(div().text_sm().text_color(rgb(MUTED)).child(verb))
            .child(add_row(&self.split_input, "Add"))
            .when(rules.is_empty(), |sec| sec.child(empty("No rules.")))
            .children(rules.iter().take(shown).map(|e| {
                let v = e.value.clone();
                removable_row(
                    &e.value,
                    &e.description,
                    act(&self.state, move || warp::remove_split(&v)),
                )
            }))
            .when(hidden > 0, |sec| {
                let label = if self.show_all_rules {
                    "Show fewer".to_string()
                } else {
                    format!("Show {hidden} more")
                };
                sec.child(
                    link("more-rules", label).on_click(cx.listener(|this, _, _, cx| {
                        this.show_all_rules = !this.show_all_rules;
                        cx.notify();
                    })),
                )
            });

        let families = d.families.clone().unwrap_or_default();
        let dns = section("DNS")
            .child(row(
                "Queries this session",
                format!("{} ok of {}", d.dns_success, d.dns_total),
            ))
            .child(caption("Families filter"))
            .when(!consumer, |sec| {
                sec.child(notice(
                    "Personal accounts only. Your organization sets DNS filtering.",
                ))
            })
            .child(segmented(
                "families",
                &[
                    ("off", "Off"),
                    ("malware", "Block malware"),
                    ("full", "Malware + adult"),
                ],
                &families,
                consumer,
                |v| act(&self.state, move || warp::set_families(v)),
            ))
            .child(caption("Fallback domains"))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(FAINT))
                    .child("These resolve with your local DNS instead of Cloudflare."),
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

        let trusted = section("Trusted networks")
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(FAINT))
                    .child("WARP turns itself off on these networks."),
            )
            .when(!consumer, |sec| {
                sec.child(notice("Personal accounts only."))
            })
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
            .when(consumer, |sec| sec.child(add_row(&self.ssid_input, "Add")))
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
            .child(split)
            .child(dns)
            .child(trusted)
            .into_any_element()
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
            .child(self.copy_row("pubkey", "Public key", d.public_key.clone(), cx))
            .child(self.delete_registration_row(cx));

        stack().child(account).child(device).into_any_element()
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
            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
            .active(|s| s.bg(rgb(SURFACE_PRESS)))
            .child(div().text_color(rgb(MUTED)).child(label))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().font_family(mono_font()).child(short(&value)))
                    .child(
                        div()
                            .text_color(rgb(if copied { ORANGE } else { FAINT }))
                            .child(if copied { "Copied" } else { "Copy" }),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.copy(key, value.clone(), cx)))
    }

    fn render_setup(&self, s: &WarpState, cx: &Context<Self>) -> AnyElement {
        let Some(setup) = s.setup.clone() else {
            return empty("Checking…").into_any_element();
        };
        let busy = s.setup_busy;
        let state = &self.state;

        let plan = setup::install_plan(setup.distro);
        let mut install = step(1, "Install the WARP client", setup.installed, true);
        if !setup.installed {
            install = match &plan {
                InstallPlan::Root(script) => install
                    .child(hint("Adds Cloudflare's package repository and installs cloudflare-warp. Your system asks for your password."))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(primary_button("install", if busy { "Installing…" } else { "Install" }, !busy).when(!busy, |b| {
                                let plan = plan.clone();
                                b.on_click(setup_act(state, move || setup::install(&plan)))
                            }))
                            .child(link("show-script", if self.show_install_script { "Hide commands" } else { "Show commands" }).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.show_install_script = !this.show_install_script;
                                    cx.notify();
                                }),
                            )),
                    )
                    .when(self.show_install_script, |d| d.child(code_block(script))),
                InstallPlan::Terminal(cmd) => install
                    .child(hint("The AUR package builds as your user, so this opens a terminal. Follow the prompts there and come back."))
                    .child(code_block(cmd))
                    .child(primary_button("install", "Open terminal", !busy).when(!busy, |b| {
                        let plan = plan.clone();
                        b.on_click(setup_act(state, move || setup::install(&plan)))
                    })),
                InstallPlan::Manual => install.child(notice(
                    "Install the cloudflare-warp package for your distribution from pkg.cloudflareclient.com, then come back.",
                )),
            };
        }

        let service = step(
            2,
            "Start the WARP service",
            setup.service_running,
            setup.installed,
        )
        .when(setup.installed && !setup.service_running, |d| {
            d.child(hint(
                "Starts warp-svc now and at every boot. Your system asks for your password.",
            ))
            .child(code_block("systemctl enable --now warp-svc"))
            .child(
                primary_button(
                    "service",
                    if busy { "Starting…" } else { "Start service" },
                    !busy,
                )
                .when(!busy, |b| {
                    b.on_click(setup_act(state, setup::start_service))
                }),
            )
        });

        let register = step(
            3,
            "Register this device",
            setup.registered,
            setup.service_running,
        )
        .when(setup.service_running && !setup.registered, |d| {
            d.child(hint("Free WARP needs no account."))
                .child(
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
                .child(caption("Or join a Zero Trust organization"))
                .child(hint("Your browser opens to sign in."))
                .child(add_row(&self.team_input, "Join"))
        });

        stack()
            .child(install)
            .child(service)
            .child(register)
            .into_any_element()
    }

    fn delete_registration_row(&self, cx: &Context<Self>) -> impl IntoElement {
        let confirm = self.confirm_delete;
        let state = self.state.clone();
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(hint(if confirm {
                "This signs the device out. You can register again from setup."
            } else {
                "Remove this device's registration."
            }))
            .child(
                button(
                    "delete-reg",
                    if confirm { "Confirm delete" } else { "Delete" },
                    true,
                )
                .when(confirm, |b| b.text_color(rgb(RED)).border_color(rgb(RED)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.confirm_delete {
                        this.confirm_delete = false;
                        state.update(cx, |s, cx| s.run_setup(setup::delete_registration, cx));
                    } else {
                        this.confirm_delete = true;
                    }
                    cx.notify();
                })),
            )
    }

    fn render_tabs(&self, cx: &Context<Self>) -> impl IntoElement {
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

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let s = state.read(cx);
        let (header, body) = if s.needs_setup() {
            (setup_header().into_any_element(), self.render_setup(s, cx))
        } else {
            let body = match self.tab {
                Tab::Status => self.render_status(s, cx),
                Tab::Mode => self.render_modes(s),
                Tab::Network => self.render_network(s, cx),
                Tab::Account => self.render_account(s, cx),
            };
            let header = div()
                .child(self.render_hero(s))
                .child(div().px_5().pb_3().child(self.render_tabs(cx)));
            (header.into_any_element(), body)
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(ui_font())
            .child(header)
            .when_some(s.error.clone(), |d, err| {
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

const LOGO: &str = include_str!("../assets/logo.txt");

fn setup_header() -> impl IntoElement {
    const CELL_W: f32 = 7.;
    const CELL_H: f32 = 12.;
    let art = div()
        .flex()
        .flex_col()
        .font_family(mono_font())
        .text_size(px(11.))
        .text_color(rgb(ORANGE))
        .children(LOGO.lines().map(|line| {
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
        .pt_6()
        .pb_5()
        .child(art)
        .child(
            div()
                .text_2xl()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("Set up WARP"),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(MUTED))
                .child("rat-warp drives Cloudflare's official client. Three steps."),
        )
}

/// One numbered setup step. Steps after an unfinished one are dimmed.
fn step(n: u8, title: &'static str, done: bool, reachable: bool) -> gpui::Div {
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

fn hint(text: impl Into<SharedString>) -> gpui::Div {
    div().text_sm().text_color(rgb(MUTED)).child(text.into())
}

fn stack() -> gpui::Div {
    div().flex().flex_col().gap_3()
}

fn radio(on: bool) -> impl IntoElement {
    div()
        .mt(px(2.))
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
