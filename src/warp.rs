//! Runs the official `warp-cli` and reads its JSON output. The parser is lenient. A missing
//! field becomes `None` or a default, so other client versions show less data but still work.

use anyhow::{Context as _, Result, bail};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::net::IpAddr;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub status: String,
    pub reason: Option<String>,
    pub tunnel: Option<Tunnel>,
}

impl Live {
    pub fn connected(&self) -> bool {
        self.status.eq_ignore_ascii_case("connected")
    }

    pub fn connecting(&self) -> bool {
        self.status.eq_ignore_ascii_case("connecting")
    }

    pub fn disconnecting(&self) -> bool {
        self.status.eq_ignore_ascii_case("disconnecting")
    }

    pub fn wants_on(&self) -> bool {
        self.connected() || self.connecting()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tunnel {
    pub latency_ms: Option<u64>,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub protocol: Option<String>,
    pub endpoint: Option<String>,
    pub loss: Option<f64>,
    pub tls: Option<String>,
    pub post_quantum: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub value: String,
    pub description: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetIface {
    pub name: String,
    pub kind: Option<String>,
    pub ssid: Option<String>,
    pub address: Option<String>,
    pub gateway: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub mode: Option<String>,
    pub mode_switch_allowed: bool,
    pub switch_locked: bool,
    pub always_on: bool,
    pub account_type: Option<String>,
    pub organization: Option<String>,
    pub device_id: Option<String>,
    pub public_key: Option<String>,
    pub managed: bool,
    pub iface: Option<NetIface>,
    pub split_mode: Option<String>,
    pub split_ips: Vec<Entry>,
    pub split_hosts: Vec<Entry>,
    pub fallback_domains: Vec<Entry>,
    pub dns_total: u64,
    pub dns_success: u64,
    pub override_active: bool,
    pub protocol: Option<String>,
    pub families: Option<String>,
    pub trusted_wifi: bool,
    pub trusted_ethernet: bool,
    pub trusted_ssids: Vec<String>,
    /// Whether Cloudflare's own tray app may run. `None` when it is not installed.
    pub official_app: Option<bool>,
    pub vnets: Vec<Entry>,
    pub active_vnet: Option<String>,
    pub lan_access: bool,
}

impl Details {
    /// Zero Trust (team) registrations cannot use consumer-only settings.
    pub fn is_consumer(&self) -> bool {
        self.account_type.as_deref() != Some("team")
    }
}

/// Families filter values and their labels.
pub const FAMILIES: &[(&str, &str)] = &[("off", "Off"), ("malware", "Malware"), ("full", "Strict")];

pub struct Mode {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
}

pub const MODES: &[Mode] = &[
    Mode {
        id: "warp+doh",
        title: "WARP + DNS over HTTPS",
        blurb: "Everything goes through Cloudflare, and website lookups are encrypted. Best for most people.",
    },
    Mode {
        id: "warp+dot",
        title: "WARP + DNS over TLS",
        blurb: "Like WARP + DNS over HTTPS, with a different encryption for lookups. Try it if that one is blocked.",
    },
    Mode {
        id: "warp",
        title: "WARP",
        blurb: "Everything goes through Cloudflare, including website lookups.",
    },
    Mode {
        id: "tunnel_only",
        title: "Tunnel only",
        blurb: "Traffic goes through Cloudflare, but website lookups use your own DNS server.",
    },
    Mode {
        id: "doh",
        title: "DNS only (HTTPS)",
        blurb: "Only website lookups are protected, through 1.1.1.1. Other traffic goes out as usual.",
    },
    Mode {
        id: "dot",
        title: "DNS only (TLS)",
        blurb: "Like DNS only (HTTPS), with a different encryption for lookups.",
    },
    Mode {
        id: "proxy",
        title: "Local proxy",
        blurb: "Only apps you set to use the proxy on 127.0.0.1 go through WARP. Everything else is unchanged.",
    },
];

#[derive(Debug)]
pub struct Poll {
    pub live: Live,
    pub details: Option<Details>,
}

fn cli(args: &[&str]) -> Result<String> {
    let out = Command::new("warp-cli")
        .args(["--accept-tos", "--no-paginate"])
        .args(args)
        .output()
        .context("warp-cli not found. Install the cloudflare-warp package")?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        bail!("{}", if stderr.is_empty() { stdout } else { stderr });
    }
    Ok(stdout)
}

pub fn run(args: &[&str]) -> Result<()> {
    cli(args).map(drop)
}

pub fn json(args: &[&str]) -> Result<Value> {
    let mut full = vec!["-j"];
    full.extend_from_slice(args);
    let text = cli(&full)?;
    let value: Value = serde_json::from_str(&text)
        .with_context(|| format!("unexpected warp-cli output: {text}"))?;
    // Some failures exit with code 0 and report {"code": ..., "error": ...}.
    if let Some(err) = value.get("error").and_then(Value::as_str) {
        bail!("{err}");
    }
    Ok(value)
}

fn str_at(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn bool_at(v: &Value, ptr: &str) -> bool {
    v.pointer(ptr).and_then(Value::as_bool).unwrap_or(false)
}

fn u64_at(v: &Value, ptr: &str) -> Option<u64> {
    v.pointer(ptr).and_then(Value::as_u64)
}

fn entries(v: Option<&Value>) -> Vec<Entry> {
    let Some(items) = v.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            let value = it.as_str().or_else(|| it.get("value")?.as_str())?;
            Some(Entry {
                value: value.to_owned(),
                description: it
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
        .collect()
}

fn live() -> Result<Live> {
    let status = json(&["status"])?;
    let mut live = Live {
        status: str_at(&status, "/status").unwrap_or_else(|| "Unknown".into()),
        reason: str_at(&status, "/reason"),
        tunnel: None,
    };
    if live.connected()
        && let Ok(t) = json(&["tunnel", "stats"])
    {
        live.tunnel = Some(Tunnel {
            latency_ms: u64_at(&t, "/estimated_latency_ms"),
            bytes_sent: u64_at(&t, "/bytes_sent").unwrap_or(0),
            bytes_received: u64_at(&t, "/bytes_received").unwrap_or(0),
            protocol: str_at(&t, "/protocol"),
            endpoint: ["/v4_endpoint", "/v6_endpoint"]
                .iter()
                .filter_map(|p| str_at(&t, p))
                .find(|e| !e.starts_with("0.0.0.0") && e != "::"),
            loss: t.pointer("/estimated_loss").and_then(Value::as_f64),
            tls: str_at(&t, "/tls/version"),
            post_quantum: bool_at(&t, "/tls/post_quantum_enabled"),
        });
    }
    Ok(live)
}

fn details() -> Details {
    let get = |args: &[&str]| json(args).unwrap_or(Value::Null);
    let settings = get(&["settings", "list"]);
    let reg = get(&["registration", "show"]);
    let switch = get(&["settings", "mode-switch-allowed"]);
    let net = get(&["debug", "network"]);
    let ips = get(&["tunnel", "ip", "list"]);
    let hosts = get(&["tunnel", "host", "list"]);
    let fallback = get(&["dns", "fallback", "list"]);
    let dns = get(&["dns", "stats"]);
    let ovr = get(&["override", "show"]);
    let ssids = get(&["trusted", "ssid", "list"]);
    let vnet = get(&["vnet"]);
    let s = settings.get("settings").unwrap_or(&Value::Null);

    let iface = ["v4_iface", "v6_iface"]
        .iter()
        .find_map(|k| net.get(k).filter(|v| !v.is_null()))
        .map(|i| NetIface {
            name: str_at(i, "/name").unwrap_or_else(|| "unknown".into()),
            kind: str_at(i, "/kind"),
            ssid: str_at(i, "/ssid"),
            address: str_at(i, "/address"),
            gateway: str_at(i, "/gateway"),
        });

    let families = cli(&["settings", "list"])
        .ok()
        .map(|text| families_from(&text).to_string());

    Details {
        mode: str_at(s, "/operation_mode"),
        mode_switch_allowed: switch
            .pointer("/allowed")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        switch_locked: bool_at(s, "/switch_locked"),
        always_on: bool_at(s, "/always_on"),
        account_type: str_at(&reg, "/account/type"),
        organization: str_at(&reg, "/account/organization"),
        device_id: str_at(&reg, "/device_id").or_else(|| str_at(&reg, "/id")),
        public_key: str_at(&reg, "/public_key"),
        managed: bool_at(&reg, "/managed"),
        iface,
        split_mode: str_at(&ips, "/mode").or_else(|| str_at(&hosts, "/mode")),
        split_ips: entries(ips.get("routes")),
        split_hosts: entries(hosts.get("hosts")),
        fallback_domains: entries(Some(&fallback)),
        dns_total: u64_at(&dns, "/total").unwrap_or(0),
        dns_success: u64_at(&dns, "/success").unwrap_or(0),
        override_active: bool_at(&ovr, "/set"),
        protocol: str_at(s, "/warp_tunnel_protocol"),
        families,
        trusted_wifi: bool_at(s, "/disable_for_wifi"),
        trusted_ethernet: bool_at(s, "/disable_for_ethernet"),
        trusted_ssids: entries(Some(&ssids)).into_iter().map(|e| e.value).collect(),
        official_app: official_app(),
        vnets: vnet
            .get("virtual_networks")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| {
                Some(Entry {
                    value: str_at(v, "/id").or_else(|| str_at(v, "/vnet_id"))?,
                    description: str_at(v, "/name").unwrap_or_default(),
                })
            })
            .collect(),
        active_vnet: str_at(&vnet, "/active_vnet_id"),
        lan_access: cli(&["override", "local-network", "show"])
            .is_ok_and(|t| !t.to_lowercase().starts_with("no ")),
    }
}

/// The JSON settings leave out the families filter, so read it from the resolver in the
/// plain `settings list` output.
fn families_from(settings: &str) -> &'static str {
    let resolver = settings
        .lines()
        .find_map(|l| l.split_once("Resolve via:").map(|(_, r)| r))
        .unwrap_or_default();
    if resolver.contains("family.cloudflare-dns.com") {
        "full"
    } else if resolver.contains("security.cloudflare-dns.com") {
        "malware"
    } else {
        "off"
    }
}

const OFFICIAL_APP: &str = "warp-taskbar.service";

fn official_app() -> Option<bool> {
    let out = Command::new("systemctl")
        .args(["--user", "is-enabled", OFFICIAL_APP])
        .output()
        .ok()?;
    match String::from_utf8_lossy(&out.stdout).trim() {
        "not-found" | "" => None,
        state => Some(!state.starts_with("masked")),
    }
}

/// Cloudflare's tray app opens its window each time WARP connects or disconnects, and
/// D-Bus starts it again after you quit it. Masking the user unit is the only way to keep
/// it closed, and unmasking undoes that.
pub fn set_official_app(on: bool) -> Result<()> {
    let args: &[&str] = if on {
        &["--user", "unmask", OFFICIAL_APP]
    } else {
        &["--user", "mask", "--now", OFFICIAL_APP]
    };
    let out = Command::new("systemctl").args(args).output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    if on {
        Command::new("systemctl")
            .args(["--user", "start", OFFICIAL_APP])
            .status()?;
    }
    Ok(())
}

pub fn poll(with_details: bool) -> Result<Poll> {
    let live = live()?;
    let details = with_details.then(details);
    Ok(Poll { live, details })
}

/// Blocks forever. Calls `on_event` each time warp-svc reports a status change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Changed,
    /// Zero Trust asks the user to sign in again (`true`), or the sign-in finished (`false`).
    SignIn(bool),
}

fn classify(line: &str) -> Event {
    let l = line.to_lowercase().replace([' ', '_', '-'], "");
    match (l.contains("teamsreauth"), l.contains("complete")) {
        (true, false) => Event::SignIn(true),
        (true, true) => Event::SignIn(false),
        _ => Event::Changed,
    }
}

pub fn listen(on_event: impl Fn(Event)) {
    loop {
        let mut cmd = Command::new("warp-cli");
        cmd.args(["--accept-tos", "-l", "status"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // Ends the listener with Rat WARP, so restarts don't leave it running.
        // SAFETY: prctl is async-signal-safe and touches only the child.
        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let child = cmd.spawn();
        if let Ok(mut child) = child {
            if let Some(out) = child.stdout.take() {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    on_event(classify(&line));
                }
            }
            let _ = child.wait();
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

pub fn connect() -> Result<()> {
    run(&["connect"])
}

pub fn disconnect() -> Result<()> {
    run(&["disconnect"])
}

pub fn set_mode(mode: &str) -> Result<()> {
    run(&["mode", mode])
}

/// IPs and CIDR ranges go to `tunnel ip`, everything else to `tunnel host`.
pub fn is_ip_rule(value: &str) -> bool {
    let (addr, prefix) = value.split_once('/').unwrap_or((value, "0"));
    addr.parse::<IpAddr>().is_ok() && prefix.parse::<u8>().is_ok()
}

fn split(op: &str, value: &str) -> Result<()> {
    let kind = if is_ip_rule(value) { "ip" } else { "host" };
    run(&["tunnel", kind, op, value])
}

pub fn add_split(value: &str) -> Result<()> {
    split("add", value)
}

pub fn remove_split(value: &str) -> Result<()> {
    split("remove", value)
}

pub fn add_fallback(domain: &str) -> Result<()> {
    run(&["dns", "fallback", "add", domain])
}

pub fn remove_fallback(domain: &str) -> Result<()> {
    run(&["dns", "fallback", "remove", domain])
}

pub fn set_protocol(protocol: &str) -> Result<()> {
    run(&["tunnel", "protocol", "set", protocol])
}

pub fn set_families(mode: &str) -> Result<()> {
    run(&["dns", "families", mode])
}

/// `kind` is `wifi` or `ethernet`.
pub fn set_trusted(kind: &str, on: bool) -> Result<()> {
    run(&["trusted", kind, if on { "enable" } else { "disable" }])
}

pub fn set_vnet(id: &str) -> Result<()> {
    run(&["vnet", id])
}

/// Opens the local network for the time your organization allows, or closes it again.
pub fn set_lan_access(on: bool) -> Result<()> {
    run(&[
        "override",
        "local-network",
        if on { "allow" } else { "stop" },
    ])
}

/// Opens the browser to sign in to Cloudflare Access again.
pub fn reauth() -> Result<()> {
    run(&["debug", "access-reauth"])
}

/// Moves this device to the WARP+ account that owns `key`.
pub fn set_license(key: &str) -> Result<()> {
    run(&["registration", "license", key.trim()])
}

/// Applies a temporary admin override code from the Zero Trust dashboard.
pub fn apply_override(code: &str) -> Result<()> {
    run(&["override", code.trim()])
}

/// Saves a `warp-diag` zip to Downloads and opens the folder.
pub fn collect_diag() -> Result<()> {
    let dir = Command::new("xdg-user-dir")
        .arg("DOWNLOAD")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|d| !d.is_empty())
        .or_else(|| std::env::var("HOME").ok())
        .context("no folder to save diagnostics in")?;
    let out = Command::new("warp-diag")
        .args(["--no-ansi", "--output", &dir])
        .output()
        .context("warp-diag not found. It comes with the cloudflare-warp package")?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Command::new("xdg-open").arg(&dir).spawn()?;
    Ok(())
}

pub fn add_trusted_ssid(ssid: &str) -> Result<()> {
    run(&["trusted", "ssid", "add", ssid])
}

pub fn remove_trusted_ssid(ssid: &str) -> Result<()> {
    run(&["trusted", "ssid", "remove", ssid])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_listener_lines() {
        assert_eq!(classify("Status update: Connected"), Event::Changed);
        assert_eq!(classify("Teams Reauth"), Event::SignIn(true));
        assert_eq!(
            classify("TeamsReauthComplete { callback_url_host: x }"),
            Event::SignIn(false)
        );
    }

    #[test]
    fn reads_families_from_resolver() {
        let line = |r: &str| format!("(default)\tMode: Warp\n(user set)\tResolve via: {r}\n");
        assert_eq!(
            families_from(&line("cloudflare-dns.com @ [162.159.36.1]")),
            "off"
        );
        assert_eq!(
            families_from(&line("security.cloudflare-dns.com @ [1.1.1.2]")),
            "malware"
        );
        assert_eq!(
            families_from(&line("family.cloudflare-dns.com @ [1.1.1.3]")),
            "full"
        );
        assert_eq!(families_from(""), "off");
    }

    #[test]
    fn classifies_split_rules() {
        assert!(is_ip_rule("10.0.0.0/8"));
        assert!(is_ip_rule("192.168.1.1"));
        assert!(is_ip_rule("fe80::/10"));
        assert!(!is_ip_rule("example.com"));
        assert!(!is_ip_rule("10.0.0.0/x"));
    }

    #[test]
    fn parses_string_and_object_entries() {
        let v: Value = serde_json::json!(["a", {"value": "b", "description": "d"}]);
        let e = entries(Some(&v));
        assert_eq!(e[0].value, "a");
        assert_eq!(e[1].description, "d");
    }
}
