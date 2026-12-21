//! First-run setup: install the official client, start its service, register the device.
//! Steps that need root run through `pkexec`, so the desktop's polkit agent asks for the password.

use crate::warp;
use anyhow::{Context as _, Result, bail};
use std::path::Path;
use std::process::{Command, Stdio};

/// Package family, which decides how step 1 installs the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Arch,
    Debian,
    Rhel,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Distro {
    /// `PRETTY_NAME` from os-release, for example "CachyOS Linux".
    pub name: String,
    pub family: Family,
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
    /// Command for a terminal window. AUR builds must not run as root.
    Terminal(String),
    Manual,
}

pub const PACKAGE_PAGE: &str = "https://pkg.cloudflareclient.com/";

/// Cloudflare's APT steps (pkg.cloudflareclient.com). Releases the repository does not list yet
/// fall back to the newest one it has for their base, so derivatives such as Mint also work.
const DEBIAN_SCRIPT: &str = r#"set -e
export DEBIAN_FRONTEND=noninteractive
. /etc/os-release
if ! command -v curl >/dev/null || ! command -v gpg >/dev/null; then
  apt-get update
  apt-get install -y curl gpg
fi
codename="${UBUNTU_CODENAME:-${DEBIAN_CODENAME:-$VERSION_CODENAME}}"
if ! curl -fsI "https://pkg.cloudflareclient.com/dists/$codename/Release" >/dev/null; then
  case " $ID $ID_LIKE " in
    *" ubuntu "*) codename=noble ;;
    *) codename=bookworm ;;
  esac
fi
curl -fsSL https://pkg.cloudflareclient.com/pubkey.gpg \
  | gpg --yes --dearmor --output /usr/share/keyrings/cloudflare-warp-archive-keyring.gpg
echo "deb [signed-by=/usr/share/keyrings/cloudflare-warp-archive-keyring.gpg] https://pkg.cloudflareclient.com/ $codename main" \
  > /etc/apt/sources.list.d/cloudflare-client.list
apt-get update
apt-get install -y cloudflare-warp
systemctl enable --now warp-svc"#;

/// Cloudflare's DNF steps. RHEL and its rebuilds need EPEL for the client's dependencies.
const RHEL_SCRIPT: &str = r#"set -e
. /etc/os-release
pm="$(command -v dnf || command -v yum)"
case "$ID" in
  fedora) ;;
  *)
    case " $ID $ID_LIKE " in
      *" rhel "*|*" centos "*)
        "$pm" install -y epel-release \
          || "$pm" install -y "https://dl.fedoraproject.org/pub/epel/epel-release-latest-${VERSION_ID%%.*}.noarch.rpm" \
          || true ;;
    esac ;;
esac
curl -fsSL https://pkg.cloudflareclient.com/cloudflare-warp-ascii.repo \
  -o /etc/yum.repos.d/cloudflare-warp.repo
"$pm" install -y cloudflare-warp
systemctl enable --now warp-svc"#;

/// Builds the AUR package without a helper.
const AUR_MAKEPKG: &str = "sudo pacman -S --needed --noconfirm git base-devel \
    && d=\"$(mktemp -d)\" \
    && git clone https://aur.archlinux.org/cloudflare-warp-bin.git \"$d\" \
    && cd \"$d\" && makepkg -si --noconfirm";

fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|p| p.join(bin).is_file()))
}

fn distro() -> Distro {
    parse_os_release(&std::fs::read_to_string("/etc/os-release").unwrap_or_default())
}

fn parse_os_release(text: &str) -> Distro {
    let field = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim().trim_matches('"').to_string())
    };
    let ids = format!(
        " {} {} ",
        field("ID").unwrap_or_default(),
        field("ID_LIKE").unwrap_or_default()
    );
    let has = |names: &[&str]| names.iter().any(|n| ids.contains(&format!(" {n} ")));
    let family = if has(&[
        "arch",
        "archlinux",
        "cachyos",
        "manjaro",
        "endeavouros",
        "garuda",
        "artix",
    ]) {
        Family::Arch
    } else if has(&[
        "debian",
        "ubuntu",
        "linuxmint",
        "pop",
        "elementary",
        "zorin",
        "kali",
        "raspbian",
        "neon",
    ]) {
        Family::Debian
    } else if has(&[
        "fedora",
        "rhel",
        "centos",
        "rocky",
        "almalinux",
        "ol",
        "nobara",
    ]) {
        Family::Rhel
    } else {
        Family::Unknown
    };
    Distro {
        name: field("PRETTY_NAME")
            .or_else(|| field("NAME"))
            .unwrap_or_else(|| "Linux".into()),
        family,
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
    let registered = service_running && warp::json(&["registration", "show"]).is_ok();
    Setup {
        distro: distro(),
        installed,
        service_running,
        registered,
    }
}

pub fn install_plan(family: Family) -> InstallPlan {
    match family {
        Family::Debian => InstallPlan::Root(DEBIAN_SCRIPT),
        Family::Rhel => InstallPlan::Root(RHEL_SCRIPT),
        Family::Arch => {
            let build = ["paru", "yay"]
                .into_iter()
                .find(|h| on_path(h))
                .map_or(AUR_MAKEPKG.to_string(), |helper| {
                    format!("{helper} -S --needed --noconfirm cloudflare-warp-bin")
                });
            InstallPlan::Terminal(format!("{build} && sudo systemctl enable --now warp-svc"))
        }
        Family::Unknown => InstallPlan::Manual,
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
            bail!("Not authorized. Your user may not have admin rights on this machine.")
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
            "({cmd}) && echo 'Done. You can close this window.' \
             || echo 'Something went wrong. Read the messages above.'; read _"
        )),
        InstallPlan::Manual => {
            bail!("Install the cloudflare-warp package with your package manager.")
        }
    }
}

pub fn start_service() -> Result<()> {
    pkexec(&["systemctl", "enable", "--now", "warp-svc"])
}

/// Registers for free WARP and connects, or joins a Zero Trust team. A team sign-in opens the
/// browser, and WARP connects after it finishes.
pub fn register(team: Option<&str>) -> Result<()> {
    let mut args = vec!["registration", "new"];
    args.extend(team);
    warp::run(&args)?;
    if team.is_none() {
        warp::connect()?;
    }
    Ok(())
}

pub fn delete_registration() -> Result<()> {
    warp::run(&["registration", "delete"])
}

/// Opens the user's terminal with `sh -c cmd` and does not wait for it.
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
        if DASH_DASH.contains(&name) {
            c.arg("--");
        } else if !BARE.contains(&name) {
            c.arg("-e");
        }
        c.args(["sh", "-c", cmd]);
        c.spawn()
            .with_context(|| format!("could not start {name}"))?;
        return Ok(());
    }
    bail!("No terminal found. Run this command yourself: {cmd}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_is_complete_only_when_every_step_is_done() {
        let mut s = Setup {
            distro: parse_os_release(""),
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
        assert!(RHEL_SCRIPT.ends_with("systemctl enable --now warp-svc"));
    }

    #[test]
    fn detects_families_from_os_release() {
        let cases = [
            (
                "ID=cachyos\nID_LIKE=arch\nPRETTY_NAME=\"CachyOS Linux\"",
                Family::Arch,
            ),
            ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"", Family::Debian),
            ("ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"", Family::Rhel),
            ("ID=fedora", Family::Rhel),
            (
                "ID=opensuse-tumbleweed\nID_LIKE=\"opensuse suse\"",
                Family::Unknown,
            ),
        ];
        for (text, family) in cases {
            assert_eq!(parse_os_release(text).family, family, "{text}");
        }
        assert_eq!(parse_os_release(cases[0].0).name, "CachyOS Linux");
    }
}
