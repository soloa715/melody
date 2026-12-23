//! Melody updates itself from its GitHub releases.
//!
//! It asks GitHub for the latest release, compares versions, downloads this system's
//! installer, checks it against the release's `SHA256SUMS`, then hands over:
//! * Windows: the installer runs in its "passive" mode: it shows only a progress bar,
//!   closes this Melody if it still runs, installs over it (same per-user folder,
//!   settings kept) and starts the new version.
//! * Linux AppImage: the new AppImage replaces the old file and is started.
//! * Everything else (macOS, .deb, .rpm): the release page opens instead.

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

pub const REPO: &str = "soloa715/melody";

#[derive(Debug, Clone, Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub notes: String,
    pub url: String,
    /// Melody can install it by itself (otherwise the release page opens).
    pub can_install: bool,
    /// Download size in bytes, when known.
    pub size: u64,
}

/// "v1.2.3" or "1.2.3" → [1, 2, 3].
pub fn parse_version(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("")
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let (mut a, mut b) = (parse_version(latest), parse_version(current));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// How this copy of Melody was installed, which decides how it updates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    WindowsSetup,
    AppImage,
    /// The phone app: the browser downloads the new APK and Android installs it.
    Android,
    Manual,
}

pub fn kind() -> Kind {
    if cfg!(target_os = "android") {
        Kind::Android
    } else if cfg!(windows) {
        Kind::WindowsSetup
    } else if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some() {
        Kind::AppImage
    } else {
        Kind::Manual
    }
}

/// The release file for this system, by the names the release workflow gives them.
pub fn asset_suffix(kind: Kind, arch: &str) -> Option<&'static str> {
    match (kind, arch) {
        (Kind::WindowsSetup, "x86_64") => Some("_x64-setup.exe"),
        (Kind::WindowsSetup, "aarch64") => Some("_arm64-setup.exe"),
        (Kind::AppImage, "x86_64") => Some("_amd64.AppImage"),
        (Kind::AppImage, "aarch64") => Some("_aarch64.AppImage"),
        (Kind::Android, _) => Some("_android.apk"),
        _ => None,
    }
}

async fn latest(http: &reqwest::Client) -> Result<Release> {
    let r = http
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(20))
        .send()
        .await?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        bail!("No Melody release has been published yet");
    }
    if !r.status().is_success() {
        bail!("GitHub answered {}", r.status());
    }
    let rel: Release = r.json().await?;
    if rel.draft || rel.prerelease {
        bail!("No Melody release has been published yet");
    }
    Ok(rel)
}

fn pick(rel: &Release) -> Option<&Asset> {
    let suffix = asset_suffix(kind(), std::env::consts::ARCH)?;
    rel.assets.iter().find(|a| a.name.ends_with(suffix))
}

pub async fn check(http: &reqwest::Client, current: &str) -> Result<UpdateInfo> {
    let rel = latest(http).await?;
    let asset = pick(&rel);
    Ok(UpdateInfo {
        current: current.to_string(),
        latest: rel.tag_name.trim_start_matches('v').to_string(),
        available: is_newer(&rel.tag_name, current),
        notes: rel.body.clone().unwrap_or_default(),
        url: rel.html_url.clone(),
        can_install: asset.is_some(),
        size: asset.map(|a| a.size).unwrap_or(0),
    })
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Downloads the new version, checks it, and starts the hand-over. Returns the release
/// page instead when this install can't update itself. The caller quits Melody after
/// `Ok(None)`.
pub async fn install(http: &reqwest::Client, current: &str) -> Result<Option<String>> {
    let rel = latest(http).await?;
    if !is_newer(&rel.tag_name, current) {
        bail!("Melody {current} is already the newest version");
    }
    let Some(asset) = pick(&rel) else {
        return Ok(Some(rel.html_url));
    };
    if kind() == Kind::Android {
        // Android only installs apps through its own installer.
        return Ok(Some(asset.browser_download_url.clone()));
    }
    let sums = rel
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS")
        .ok_or_else(|| {
            anyhow!("The release has no SHA256SUMS file, so the update can't be checked")
        })?;
    let sums = http
        .get(&sums.browser_download_url)
        .timeout(Duration::from_secs(60))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let want = crate::sources::ytdlp::checksum_for(&sums, &asset.name)
        .ok_or_else(|| anyhow!("{} isn't listed in SHA256SUMS", asset.name))?;
    let data = http
        .get(&asset.browser_download_url)
        .timeout(Duration::from_secs(30 * 60))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    if sha256_hex(&data) != want {
        bail!("The download was damaged (checksum mismatch). Try again.");
    }
    match kind() {
        Kind::WindowsSetup => hand_over_windows(&asset.name, &data)?,
        Kind::AppImage => hand_over_appimage(&data)?,
        Kind::Android | Kind::Manual => return Ok(Some(rel.html_url)),
    }
    Ok(None)
}

/// The installer's own switches: only a progress bar, update in place, start Melody
/// afterwards.
const SETUP_ARGS: [&str; 3] = ["/P", "/UPDATE", "/R"];

fn hand_over_windows(name: &str, data: &[u8]) -> Result<()> {
    let dir = std::env::temp_dir().join("melody-update");
    // Earlier downloads are done with; one still in use can stay.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let setup = dir.join(name);
    std::fs::write(&setup, data)?;
    std::process::Command::new(&setup)
        .args(SETUP_ARGS)
        .current_dir(&dir)
        .spawn()
        .map_err(|e| {
            anyhow!(
                "The installer didn't start ({e}). It's saved at {}",
                setup.display()
            )
        })?;
    Ok(())
}

fn hand_over_appimage(data: &[u8]) -> Result<()> {
    let target = PathBuf::from(
        std::env::var_os("APPIMAGE").ok_or_else(|| anyhow!("not running from an AppImage"))?,
    );
    let tmp = target.with_extension("new");
    std::fs::write(&tmp, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&tmp, &target)?;
    std::process::Command::new(&target).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("v0.3.1", "0.3.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(!is_newer("v0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.9", "0.3.0"));
        assert!(is_newer("0.3.0.1", "0.3.0"));
        assert!(!is_newer("0.3", "0.3.0"));
        assert_eq!(parse_version("v1.2.3-beta"), vec![1, 2, 3]);
    }

    #[test]
    fn asset_names() {
        assert_eq!(
            asset_suffix(Kind::WindowsSetup, "x86_64"),
            Some("_x64-setup.exe")
        );
        assert_eq!(
            asset_suffix(Kind::AppImage, "x86_64"),
            Some("_amd64.AppImage")
        );
        assert_eq!(asset_suffix(Kind::Manual, "x86_64"), None);
        let rel = Release {
            tag_name: "v0.4.0".into(),
            html_url: "https://github.com/x".into(),
            body: None,
            draft: false,
            prerelease: false,
            assets: vec![
                Asset {
                    name: "Melody_0.4.0_x64-setup.exe".into(),
                    browser_download_url: "u".into(),
                    size: 5,
                },
                Asset {
                    name: "Melody_0.4.0_amd64.AppImage".into(),
                    browser_download_url: "v".into(),
                    size: 6,
                },
            ],
        };
        let want = asset_suffix(kind(), std::env::consts::ARCH);
        assert_eq!(
            pick(&rel).map(|a| a.name.ends_with(want.unwrap())),
            want.map(|_| true)
        );
    }
}
