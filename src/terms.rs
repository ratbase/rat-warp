use anyhow::{Context, Result};
use std::path::PathBuf;

pub const TERMS_URL: &str = "https://www.cloudflare.com/application/terms/";
pub const PRIVACY_URL: &str = "https://www.cloudflare.com/application/privacypolicy/";

fn marker() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("rat-warp/terms-accepted"))
}

/// True once the user has accepted Cloudflare's terms in Rat WARP. Until then, no
/// `warp-cli` command runs, because each one passes `--accept-tos`.
pub fn accepted() -> bool {
    std::env::var_os("RAT_WARP_PREVIEW_TERMS").is_none() && marker().is_some_and(|p| p.exists())
}

pub fn accept() -> Result<()> {
    let path = marker().context("Cannot find your config folder")?;
    std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    std::fs::write(
        &path,
        format!("{TERMS_URL}\n{PRIVACY_URL}\naccepted_at={now}\n"),
    )
    .with_context(|| format!("Cannot write {}", path.display()))
}
