//! Speed test and connection check against Cloudflare's public endpoints, using `curl`.
//! Traffic follows the system route, so while WARP is on it measures the tunnel.

use anyhow::{Context as _, Result, bail};
use std::io::Write as _;
use std::process::{Command, Stdio};

const TRACE_URL: &str = "https://www.cloudflare.com/cdn-cgi/trace";
const DOWN_URL: &str = "https://speed.cloudflare.com/__down";
const UP_URL: &str = "https://speed.cloudflare.com/__up";
const LATENCY_SAMPLES: usize = 7;
const DOWNLOAD_BYTES: usize = 25_000_000;
const UPLOAD_BYTES: usize = 8_000_000;

/// What Cloudflare's edge sees: `warp=on|plus|off`, `colo`, `ip`, `loc` and more.
pub type Trace = Vec<(String, String)>;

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

pub fn trace() -> Result<Trace> {
    Ok(parse_trace(&curl(&[TRACE_URL], None)?))
}

fn parse_trace(body: &str) -> Trace {
    body.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

pub fn trace_get<'a>(trace: &'a Trace, key: &str) -> Option<&'a str> {
    trace
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// Median time to first byte of an empty response, in milliseconds.
pub fn latency_ms() -> Result<f64> {
    let url = format!("{DOWN_URL}?bytes=0");
    let mut samples = Vec::with_capacity(LATENCY_SAMPLES);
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
        let mut parts = out.split_whitespace().filter_map(|v| v.parse::<f64>().ok());
        if let (Some(pre), Some(start)) = (parts.next(), parts.next()) {
            samples.push((start - pre) * 1000.0);
        }
    }
    median(&mut samples).context("no latency samples")
}

fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    Some(v[v.len() / 2])
}

/// Download speed in bits per second.
pub fn download_bps() -> Result<f64> {
    let url = format!("{DOWN_URL}?bytes={DOWNLOAD_BYTES}");
    let out = curl(&["-o", "/dev/null", "-w", "%{speed_download}", &url], None)?;
    Ok(out
        .trim()
        .parse::<f64>()
        .context("unexpected curl output")?
        * 8.0)
}

/// Upload speed in bits per second.
pub fn upload_bps() -> Result<f64> {
    let data = vec![0u8; UPLOAD_BYTES];
    let out = curl(
        &[
            "-o",
            "/dev/null",
            "-w",
            "%{speed_upload}",
            "--data-binary",
            "@-",
            UP_URL,
        ],
        Some(&data),
    )?;
    Ok(out
        .trim()
        .parse::<f64>()
        .context("unexpected curl output")?
        * 8.0)
}

pub fn mbps(bps: f64) -> String {
    format!("{:.1} Mbps", bps / 1_000_000.0)
}

/// Cloudflare's own `warp-dex` speed tool needs `libpcap.so.0.8`, which Arch names `libpcap.so.1`.
pub fn warp_dex_missing_lib() -> Option<String> {
    let out = Command::new("ldd").arg("/usr/bin/warp-dex").output().ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|l| l.contains("not found"))
        .and_then(|l| l.split_whitespace().next())
        .map(str::to_owned)
}

/// Points the missing libpcap name at the installed one. Runs through pkexec.
pub fn fix_warp_dex() -> Result<()> {
    let target = ["/usr/lib/libpcap.so.1", "/usr/lib64/libpcap.so.1"]
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())
        .context("libpcap is not installed. Install the libpcap package first.")?;
    let link = target.replace("libpcap.so.1", "libpcap.so.0.8");
    let status = Command::new("pkexec")
        .args(["ln", "-sf", target, &link])
        .status()?;
    match status.code() {
        Some(0) => Ok(()),
        Some(126) => bail!("Authentication was cancelled."),
        _ => bail!("Could not create {link}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_trace() {
        let t = parse_trace("ip=1.2.3.4\ncolo=HKG\nwarp=plus\n");
        assert_eq!(trace_get(&t, "colo"), Some("HKG"));
        assert_eq!(trace_get(&t, "warp"), Some("plus"));
        assert_eq!(trace_get(&t, "nope"), None);
    }

    #[test]
    fn takes_median() {
        assert_eq!(median(&mut [30.0, 10.0, 20.0]), Some(20.0));
        assert_eq!(median(&mut []), None);
    }
}
