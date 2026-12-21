//! Speed test and connection trace with `curl` against Cloudflare's public endpoints.
//! The traffic follows the system route, so while WARP is on, the test measures the tunnel.

use anyhow::{Context as _, Result, bail};
use std::io::Write as _;
use std::process::{Command, Stdio};

const TRACE_URL: &str = "https://www.cloudflare.com/cdn-cgi/trace";
const DOWN_URL: &str = "https://speed.cloudflare.com/__down";
const UP_URL: &str = "https://speed.cloudflare.com/__up";
const LATENCY_SAMPLES: usize = 7;
const DOWNLOAD_BYTES: usize = 25_000_000;
const UPLOAD_BYTES: usize = 8_000_000;

/// Trace fields that the app shows. The other fields do not help a person.
pub const TRACE_KEYS: [&str; 7] = ["warp", "colo", "loc", "ip", "gateway", "http", "tls"];

/// What Cloudflare's edge sees, as `key=value` pairs.
pub type Trace = Vec<(String, String)>;

pub struct Speed {
    pub latency_ms: f64,
    pub down_bps: f64,
    pub up_bps: f64,
}

impl Speed {
    pub fn latency(&self) -> String {
        format!("{:.0} ms", self.latency_ms)
    }

    pub fn down(&self) -> String {
        mbps(self.down_bps)
    }

    pub fn up(&self) -> String {
        mbps(self.up_bps)
    }

    /// Plain-text summary for the clipboard.
    pub fn report(&self, trace: &Trace) -> String {
        let mut out = format!(
            "Latency: {}\nDownload: {}\nUpload: {}\n",
            self.latency(),
            self.down(),
            self.up()
        );
        for key in TRACE_KEYS {
            if let Some(v) = get(trace, key) {
                out += &format!("{key}: {v}\n");
            }
        }
        out
    }
}

pub fn run() -> Result<Speed> {
    Ok(Speed {
        latency_ms: latency_ms()?,
        down_bps: transfer(
            &[&format!("{DOWN_URL}?bytes={DOWNLOAD_BYTES}")],
            "speed_download",
            None,
        )?,
        up_bps: transfer(
            &["--data-binary", "@-", UP_URL],
            "speed_upload",
            Some(&vec![0; UPLOAD_BYTES]),
        )?,
    })
}

pub fn trace() -> Result<Trace> {
    Ok(parse_trace(&curl(&[TRACE_URL], None)?))
}

pub fn get<'a>(trace: &'a Trace, key: &str) -> Option<&'a str> {
    trace
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn curl(args: &[&str], stdin: Option<&[u8]>) -> Result<String> {
    let mut child = Command::new("curl")
        .args(["--silent", "--show-error", "--max-time", "30"])
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("curl not found")?;
    if let (Some(data), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(data)?;
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Median time to first byte of an empty response.
fn latency_ms() -> Result<f64> {
    let url = format!("{DOWN_URL}?bytes=0");
    let mut samples = Vec::new();
    for _ in 0..LATENCY_SAMPLES {
        let out = curl(
            &[
                "-o",
                "/dev/null",
                "-w",
                "%{time_pretransfer} %{time_starttransfer}",
                &url,
            ],
            None,
        )?;
        if let Some((pre, start)) = out.split_once(' ')
            && let (Ok(pre), Ok(start)) = (pre.parse::<f64>(), start.trim().parse::<f64>())
        {
            samples.push((start - pre) * 1000.0);
        }
    }
    median(&mut samples).context("no latency samples")
}

/// Runs one transfer and returns curl's measured speed in bits per second.
fn transfer(args: &[&str], metric: &str, body: Option<&[u8]>) -> Result<f64> {
    let format = format!("%{{{metric}}}");
    let mut full = vec!["-o", "/dev/null", "-w", &format];
    full.extend_from_slice(args);
    let bytes_per_sec: f64 = curl(&full, body)?
        .trim()
        .parse()
        .context("unexpected curl output")?;
    Ok(bytes_per_sec * 8.0)
}

fn parse_trace(body: &str) -> Trace {
    body.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn median(v: &mut [f64]) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

fn mbps(bps: f64) -> String {
    format!("{:.1} Mbps", bps / 1_000_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_trace() {
        let t = parse_trace("ip=1.2.3.4\ncolo=HKG\nwarp=plus\n");
        assert_eq!(get(&t, "colo"), Some("HKG"));
        assert_eq!(get(&t, "nope"), None);
    }

    #[test]
    fn takes_median() {
        assert_eq!(median(&mut [30.0, 10.0, 20.0]), Some(20.0));
        assert_eq!(median(&mut []), None);
    }
}
