//! First-run setup: install the official client, start its service, register the device.
//! Root steps go through `pkexec`, so the desktop's polkit agent shows the password prompt.

use anyhow::{Context as _, Result, bail};
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distro {
    Arch,
    Debian,
    Fedora,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    pub distro: Distro,
    pub installed: bool,
    pub service_running: bool,
    pub registered: bool,
}

impl Setup {
    pub fn complete(&self) -> bool {
        self.installed && self.service_running && self.registered
    }
}

/// How step 1 runs on this machine.
#[derive(Clone, Debug)]
pub enum InstallPlan {
    /// Shell script run as root through pkexec.
    Root(&'static str),
    /// AUR helper command run in a terminal window, since it must not run as root.
    Terminal(String),
    Manual,
}

const DEBIAN_SCRIPT: &str = r#"set -e
. /etc/os-release
codename="${UBUNTU_CODENAME:-$VERSION_CODENAME}"
curl -fsSL https://pkg.cloudflareclient.com/pubkey.gpg \
  | gpg --yes --dearmor --output /usr/share/keyrings/cloudflare-warp-archive-keyring.gpg
echo "deb [signed-by=/usr/share/keyrings/cloudflare-warp-archive-keyring.gpg] https://pkg.cloudflareclient.com/ $codename main" \
  > /etc/apt/sources.list.d/cloudflare-client.list
apt-get update
apt-get install -y cloudflare-warp
systemctl enable --now warp-svc"#;

const FEDORA_SCRIPT: &str = r#"set -e
curl -fsSL https://pkg.cloudflareclient.com/cloudflare-warp-ascii.repo \
  -o /etc/yum.repos.d/cloudflare-warp.repo
dnf install -y cloudflare-warp
systemctl enable --now warp-svc"#;

fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|p| p.join(bin).is_file()))
}

fn distro() -> Distro {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let ids: Vec<&str> = release
        .lines()
        .filter_map(|l| l.strip_prefix("ID=").or_else(|| l.strip_prefix("ID_LIKE=")))
        .flat_map(|v| v.trim_matches('"').split_whitespace())
        .collect();
    let has = |names: &[&str]| ids.iter().any(|id| names.contains(id));
    if has(&["arch", "cachyos", "manjaro", "endeavouros"]) {
        Distro::Arch
    } else if has(&["debian", "ubuntu"]) {
        Distro::Debian
    } else if has(&["fedora", "rhel", "centos"]) {
        Distro::Fedora
    } else {
        Distro::Unknown
    }
}

fn succeeds(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn detect() -> Setup {
    let installed = on_path("warp-cli");
    let service_running = installed && succeeds("systemctl", &["is-active", "--quiet", "warp-svc"]);
    let registered = service_running
        && Command::new("warp-cli")
            .args(["--accept-tos", "-j", "registration", "show"])
            .output()
            .is_ok_and(|o| {
                o.status.success() && !String::from_utf8_lossy(&o.stdout).contains("\"error\"")
            });
    Setup {
        distro: distro(),
        installed,
        service_running,
        registered,
    }
}

pub fn install_plan(distro: Distro) -> InstallPlan {
    match distro {
        Distro::Debian => InstallPlan::Root(DEBIAN_SCRIPT),
        Distro::Fedora => InstallPlan::Root(FEDORA_SCRIPT),
        Distro::Arch => ["paru", "yay"]
            .into_iter()
            .find(|h| on_path(h))
            .map_or(InstallPlan::Manual, |helper| {
                InstallPlan::Terminal(format!("{helper} -S --needed cloudflare-warp-bin"))
            }),
        Distro::Unknown => InstallPlan::Manual,
    }
}

fn pkexec(args: &[&str]) -> Result<()> {
    let out = Command::new("pkexec")
        .args(args)
        .output()
        .context("pkexec not found. Install polkit")?;
    match out.status.code() {
        Some(0) => Ok(()),
        Some(126) => bail!("Authentication was cancelled."),
        Some(127) => {
            bail!("Not authorized. Your user may not be allowed to administer this machine.")
        }
        _ => {
            let err = String::from_utf8_lossy(&out.stderr);
            let last = err
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("unknown error");
            bail!("{last}")
        }
    }
}

pub fn install(plan: &InstallPlan) -> Result<()> {
    match plan {
        InstallPlan::Root(script) => pkexec(&["sh", "-c", script]),
        InstallPlan::Terminal(cmd) => open_terminal(&format!(
            "{cmd}; echo; echo 'Done. Close this window and return to rat-warp.'; read _"
        )),
        InstallPlan::Manual => {
            bail!("Install the cloudflare-warp package with your package manager.")
        }
    }
}

pub fn start_service() -> Result<()> {
    pkexec(&["systemctl", "enable", "--now", "warp-svc"])
}

/// Consumer registration, or a Zero Trust enrollment that opens the browser to sign in.
pub fn register(team: Option<&str>) -> Result<()> {
    let mut args = vec!["--accept-tos", "registration", "new"];
    args.extend(team);
    let out = Command::new("warp-cli").args(&args).output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

pub fn delete_registration() -> Result<()> {
    let out = Command::new("warp-cli")
        .args(["--accept-tos", "registration", "delete"])
        .output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

/// Opens the user's terminal running `sh -c cmd`, without waiting for it.
fn open_terminal(cmd: &str) -> Result<()> {
    const DASH_DASH: &[&str] = &["gnome-terminal", "ptyxis", "kgx", "wezterm"];
    const BARE: &[&str] = &["kitty", "foot"];
    let preferred = std::env::var("TERMINAL").ok();
    let candidates = preferred.iter().map(String::as_str).chain([
        "konsole",
        "gnome-terminal",
        "ptyxis",
        "kgx",
        "kitty",
        "alacritty",
        "foot",
        "wezterm",
        "xfce4-terminal",
        "xterm",
    ]);
    for term in candidates {
        let name = Path::new(term)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(term);
        if !on_path(name) && !Path::new(term).is_file() {
            continue;
        }
        let mut c = Command::new(term);
        if name == "wezterm" {
            c.arg("start");
        }
        if DASH_DASH.contains(&name) || name == "wezterm" {
            c.arg("--");
        } else if !BARE.contains(&name) {
            c.arg("-e");
        }
        c.args(["sh", "-c", cmd]);
        c.spawn()
            .with_context(|| format!("could not start {name}"))?;
        return Ok(());
    }
    bail!("No terminal found. Run this yourself: {cmd}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_is_complete_only_when_every_step_is_done() {
        let mut s = Setup {
            distro: Distro::Arch,
            installed: true,
            service_running: true,
            registered: true,
        };
        assert!(s.complete());
        s.registered = false;
        assert!(!s.complete());
    }

    #[test]
    fn scripts_enable_the_service() {
        assert!(DEBIAN_SCRIPT.ends_with("systemctl enable --now warp-svc"));
        assert!(FEDORA_SCRIPT.ends_with("systemctl enable --now warp-svc"));
    }
}
