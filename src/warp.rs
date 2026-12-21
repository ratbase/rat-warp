//! Thin wrapper around the official `warp-cli` binary.
//!
//! Every call shells out to `warp-cli -j ...` and parses the JSON output.
//! Parsing is deliberately lenient: missing fields become `None`/defaults so a
//! newer or older client never crashes the UI.

use anyhow::{Context as _, Result, bail};
use serde_json::Value;
use std::process::Command;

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

    /// Whether the user's intent is "on" (connected or on the way there).
    pub fn wants_on(&self) -> bool {
        self.connected() || self.connecting()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tunnel {
    pub endpoint: Option<String>,
    pub protocol: Option<String>,
    pub latency_ms: Option<u64>,
    pub loss: Option<f64>,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub secs_since_handshake: Option<u64>,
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
}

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
        let msg = if stderr.is_empty() { stdout } else { stderr };
        bail!("{msg}");
    }
    Ok(stdout)
}

fn json(args: &[&str]) -> Result<Value> {
    let mut full = vec!["-j"];
    full.extend_from_slice(args);
    let text = cli(&full)?;
    serde_json::from_str(&text).with_context(|| format!("unexpected warp-cli output: {text}"))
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
    v.and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|it| {
                    Some(Entry {
                        value: it.get("value")?.as_str()?.to_owned(),
                        description: it
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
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
        let endpoint = str_at(&t, "/v4_endpoint")
            .filter(|e| e != "0.0.0.0")
            .or_else(|| str_at(&t, "/v6_endpoint").filter(|e| e != "::"));
        live.tunnel = Some(Tunnel {
            endpoint,
            protocol: str_at(&t, "/protocol"),
            latency_ms: u64_at(&t, "/estimated_latency_ms"),
            loss: t.pointer("/estimated_loss").and_then(Value::as_f64),
            bytes_sent: u64_at(&t, "/bytes_sent").unwrap_or(0),
            bytes_received: u64_at(&t, "/bytes_received").unwrap_or(0),
            secs_since_handshake: u64_at(&t, "/secs_since_last_handshake"),
        });
    }
    Ok(live)
}

fn details() -> Details {
    let or_null = |r: Result<Value>| r.unwrap_or(Value::Null);
    let settings = or_null(json(&["settings", "list"]));
    let reg = or_null(json(&["registration", "show"]));
    let switch = or_null(json(&["settings", "mode-switch-allowed"]));
    let net = or_null(json(&["debug", "network"]));
    let ips = or_null(json(&["tunnel", "ip", "list"]));
    let hosts = or_null(json(&["tunnel", "host", "list"]));
    let fallback = or_null(json(&["dns", "fallback", "list"]));
    let dns = or_null(json(&["dns", "stats"]));
    let ovr = or_null(json(&["override", "show"]));

    let iface = net
        .get("v4_iface")
        .filter(|v| !v.is_null())
        .or_else(|| net.get("v6_iface").filter(|v| !v.is_null()))
        .map(|i| NetIface {
            name: str_at(i, "/name").unwrap_or_else(|| "unknown".into()),
            kind: str_at(i, "/kind"),
            ssid: str_at(i, "/ssid"),
            address: str_at(i, "/address"),
            gateway: str_at(i, "/gateway"),
        });

    Details {
        mode: str_at(&settings, "/settings/operation_mode"),
        // Older clients lack the subcommand; assume allowed unless told otherwise.
        mode_switch_allowed: switch
            .pointer("/allowed")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        switch_locked: bool_at(&settings, "/settings/switch_locked"),
        always_on: bool_at(&settings, "/settings/always_on"),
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
    }
}

pub fn poll(with_details: bool) -> Result<Poll> {
    let live = live()?;
    let details = with_details.then(details);
    Ok(Poll { live, details })
}

pub fn connect() -> Result<()> {
    cli(&["connect"]).map(drop)
}

pub fn disconnect() -> Result<()> {
    cli(&["disconnect"]).map(drop)
}

pub fn set_mode(mode: &str) -> Result<()> {
    cli(&["mode", mode]).map(drop)
}
