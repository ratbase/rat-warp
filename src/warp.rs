//! Thin wrapper around the official `warp-cli` binary.

use anyhow::{Context as _, Result, bail};
use serde_json::Value;
use std::process::Command;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub status: String,
    pub reason: Option<String>,
    pub mode: Option<String>,
    pub account_type: Option<String>,
    pub organization: Option<String>,
    pub switch_locked: bool,
}

impl Snapshot {
    pub fn connected(&self) -> bool {
        self.status.eq_ignore_ascii_case("connected")
    }

    pub fn transitioning(&self) -> bool {
        let s = self.status.to_ascii_lowercase();
        s.contains("connecting") || s.contains("disconnecting")
    }
}

fn cli(args: &[&str]) -> Result<String> {
    let out = Command::new("warp-cli")
        .args(["--accept-tos", "--no-paginate"])
        .args(args)
        .output()
        .context("failed to run warp-cli (is cloudflare-warp installed?)")?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let msg = if stderr.is_empty() { stdout } else { stderr };
        bail!("warp-cli {}: {}", args.join(" "), msg);
    }
    Ok(stdout)
}

fn json(args: &[&str]) -> Result<Value> {
    let mut full = vec!["-j"];
    full.extend_from_slice(args);
    let text = cli(&full)?;
    serde_json::from_str(&text).with_context(|| format!("unexpected output: {text}"))
}

fn string(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr).and_then(Value::as_str).map(str::to_owned)
}

pub fn snapshot() -> Result<Snapshot> {
    let status = json(&["status"])?;
    let settings = json(&["settings", "list"]).unwrap_or(Value::Null);
    let reg = json(&["registration", "show"]).unwrap_or(Value::Null);
    Ok(Snapshot {
        status: string(&status, "/status").unwrap_or_else(|| "Unknown".into()),
        reason: string(&status, "/reason"),
        mode: string(&settings, "/settings/operation_mode"),
        account_type: string(&reg, "/account/type"),
        organization: string(&reg, "/account/organization"),
        switch_locked: settings
            .pointer("/settings/switch_locked")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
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
