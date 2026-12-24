//! Update checks shared by the native shell (GitHub / Gitee releases).
//!
//! The old Tauri shell used `tauri-plugin-updater` for GitHub and a dedicated
//! Gitee command. The native app only needs the *check* side for M5: fetch the
//! release list, pick the highest semver and the best installer asset for this
//! platform. Download/install stays a manual-page link until M6.

use std::time::Duration;

use chrono::Local;
use semver::Version;
use serde::{Deserialize, Serialize};

pub const GITHUB_RELEASES_API: &str =
  "https://api.github.com/repos/tansen87/easy-csv/releases?per_page=20";
pub const GITEE_RELEASES_API: &str =
  "https://gitee.com/api/v5/repos/tansen87/easy-csv/releases?per_page=20&page=1";
pub const GITHUB_RELEASES_PAGE: &str = "https://github.com/tansen87/easy-csv/releases";
pub const GITEE_RELEASES_PAGE: &str = "https://gitee.com/tansen87/easy-csv/releases";
pub const LAST_UPDATE_CHECK_KEY: &str = "auto_update_last_check_date";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateInfo {
  pub available: bool,
  /// Offered version without a leading `v`; equals current when none.
  pub version: String,
  pub current_version: String,
  pub notes: String,
  pub date: Option<String>,
  pub download_url: Option<String>,
  pub asset_name: Option<String>,
  /// Release list/download page for the manual fallback link.
  pub page_url: String,
  pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RemoteAsset {
  name: String,
  browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RemoteRelease {
  tag_name: String,
  #[serde(default)]
  body: String,
  #[serde(default)]
  created_at: Option<String>,
  #[serde(default)]
  published_at: Option<String>,
  #[serde(default)]
  html_url: Option<String>,
  #[serde(default)]
  assets: Vec<RemoteAsset>,
}

fn parse_release_version(tag: &str) -> Option<Version> {
  Version::parse(tag.trim().trim_start_matches(['v', 'V'])).ok()
}

fn host_allowed(url: &str, source: &str) -> bool {
  let Ok(parsed) = reqwest::Url::parse(url) else {
    return false;
  };
  if parsed.scheme() != "https" {
    return false;
  }
  let Some(host) = parsed.host_str() else {
    return false;
  };
  match source {
    "gitee" => host == "gitee.com" || host.ends_with(".gitee.com"),
    _ => {
      host == "github.com"
        || host == "objects.githubusercontent.com"
        || host.ends_with(".githubusercontent.com")
    }
  }
}

fn rank_asset(name: &str, platform: &str) -> u8 {
  let lower = name.to_ascii_lowercase();
  if lower.contains("uninstall") {
    return 0;
  }
  match platform {
    "windows" => {
      if lower.ends_with("-setup.exe") {
        3
      } else if lower.ends_with(".msi") {
        2
      } else if lower.ends_with(".exe") {
        1
      } else {
        0
      }
    }
    "macos" => {
      if lower.ends_with(".dmg") {
        3
      } else if lower.ends_with(".app.tar.gz") {
        2
      } else if lower.ends_with(".tar.gz") && !lower.starts_with('v') {
        1
      } else {
        0
      }
    }
    "linux" => {
      if lower.ends_with(".appimage") {
        3
      } else if lower.ends_with(".deb") {
        2
      } else if lower.ends_with(".tar.gz") && !lower.starts_with('v') {
        1
      } else {
        0
      }
    }
    _ => 0,
  }
}

fn pick_installer_asset<'a>(
  assets: &'a [RemoteAsset],
  platform: &str,
  source: &str,
) -> Option<&'a RemoteAsset> {
  assets
    .iter()
    .filter(|asset| host_allowed(&asset.browser_download_url, source))
    .map(|asset| (rank_asset(&asset.name, platform), asset))
    .filter(|(score, _)| *score > 0)
    .max_by_key(|(score, _)| *score)
    .map(|(_, asset)| asset)
}

fn evaluate_releases(
  releases: &[RemoteRelease],
  current: &Version,
  platform: &str,
  source: &str,
) -> UpdateInfo {
  let current_str = current.to_string();
  let page_url = match source {
    "gitee" => GITEE_RELEASES_PAGE.to_string(),
    _ => GITHUB_RELEASES_PAGE.to_string(),
  };
  let latest = releases
    .iter()
    .filter_map(|release| parse_release_version(&release.tag_name).map(|v| (v, release)))
    .max_by(|(a, _), (b, _)| a.cmp(b));

  let Some((version, release)) = latest.filter(|(version, _)| version > current) else {
    return UpdateInfo {
      available: false,
      version: current_str.clone(),
      current_version: current_str,
      notes: String::new(),
      date: None,
      download_url: None,
      asset_name: None,
      page_url,
      source: source.to_string(),
    };
  };

  let asset = pick_installer_asset(&release.assets, platform, source);
  UpdateInfo {
    available: true,
    version: version.to_string(),
    current_version: current_str,
    notes: release.body.clone(),
    date: release
      .published_at
      .clone()
      .or_else(|| release.created_at.clone()),
    download_url: asset.map(|asset| asset.browser_download_url.clone()),
    asset_name: asset.map(|asset| asset.name.clone()),
    page_url: release.html_url.clone().unwrap_or(page_url),
    source: source.to_string(),
  }
}

pub fn normalize_source(source: &str) -> &'static str {
  if source.trim().eq_ignore_ascii_case("gitee") {
    "gitee"
  } else {
    "github"
  }
}

async fn fetch_releases(source: &str) -> Result<Vec<RemoteRelease>, String> {
  let url = match source {
    "gitee" => GITEE_RELEASES_API,
    _ => GITHUB_RELEASES_API,
  };
  let client = reqwest::Client::builder()
    .connect_timeout(CONNECT_TIMEOUT)
    .timeout(REQUEST_TIMEOUT)
    .user_agent("EasyCSV-Native")
    .build()
    .map_err(|error| error.to_string())?;
  let response = client
    .get(url)
    .header("Accept", "application/json")
    .send()
    .await
    .map_err(|error| match error.is_timeout() {
      true => "request timed out".to_string(),
      false => error.to_string(),
    })?;
  let status = response.status();
  if !status.is_success() {
    return Err(match status.as_u16() {
      403 => "access denied or rate limited (HTTP 403)".to_string(),
      429 => "rate limit exceeded (HTTP 429)".to_string(),
      code => format!("HTTP {code}"),
    });
  }
  response
    .json::<Vec<RemoteRelease>>()
    .await
    .map_err(|error| error.to_string())
}

/// Checks for an update against `source` (`"github"` or `"gitee"`).
pub async fn check_update(source: &str, current_version: &str) -> Result<UpdateInfo, String> {
  let source = normalize_source(source);
  let current = Version::parse(current_version.trim().trim_start_matches(['v', 'V']))
    .map_err(|error| format!("invalid current version: {error}"))?;
  let releases = fetch_releases(source).await?;
  Ok(evaluate_releases(
    &releases,
    &current,
    std::env::consts::OS,
    source,
  ))
}

/// Local calendar day key (`YYYY-MM-DD`), matching design 092's local-time rule.
pub fn local_today() -> String {
  Local::now().format("%Y-%m-%d").to_string()
}

/// Whether the startup silent check should run: switch on and not yet checked
/// on the current local calendar day. Any check (manual or silent) records the
/// date at initiation, so a failed first check does not retry all day.
pub fn should_auto_check(enabled: bool, last_check: Option<&str>, today: &str) -> bool {
  enabled && last_check != Some(today)
}

/// Opens a release/download URL in the system browser after checking its host.
pub fn open_release_url(url: &str) -> Result<(), String> {
  let parsed = reqwest::Url::parse(url).map_err(|error| error.to_string())?;
  let host = parsed.host_str().unwrap_or_default();
  if parsed.scheme() != "https"
    || !(host == "github.com"
      || host.ends_with(".github.com")
      || host == "gitee.com"
      || host.ends_with(".gitee.com"))
  {
    return Err("refusing to open an unknown URL host".to_string());
  }
  #[cfg(target_os = "windows")]
  {
    std::process::Command::new("cmd")
      .args(["/C", "start", "", url])
      .spawn()
      .map_err(|error| error.to_string())?;
  }
  #[cfg(target_os = "macos")]
  {
    std::process::Command::new("open")
      .arg(url)
      .spawn()
      .map_err(|error| error.to_string())?;
  }
  #[cfg(all(unix, not(target_os = "macos")))]
  {
    std::process::Command::new("xdg-open")
      .arg(url)
      .spawn()
      .map_err(|error| error.to_string())?;
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  fn release(tag: &str, assets: &[(&str, &str)]) -> RemoteRelease {
    RemoteRelease {
      tag_name: tag.to_string(),
      body: format!("notes {tag}"),
      created_at: Some("2026-01-01T00:00:00Z".to_string()),
      published_at: None,
      html_url: None,
      assets: assets
        .iter()
        .map(|(name, url)| RemoteAsset {
          name: name.to_string(),
          browser_download_url: url.to_string(),
        })
        .collect(),
    }
  }

  #[test]
  fn picks_highest_semver_not_first_and_ignores_bad_tags() {
    let releases = vec![
      release("v0.9.0", &[]),
      release("nightly", &[]),
      release("v0.10.0", &[]),
    ];
    let info = evaluate_releases(
      &releases,
      &Version::parse("0.8.9").unwrap(),
      "windows",
      "github",
    );
    assert!(info.available);
    assert_eq!(info.version, "0.10.0");
    assert_eq!(info.source, "github");
  }

  #[test]
  fn same_or_older_version_is_unavailable() {
    let releases = vec![release("v0.8.9", &[])];
    let info = evaluate_releases(
      &releases,
      &Version::parse("0.8.9").unwrap(),
      "windows",
      "github",
    );
    assert!(!info.available);
    assert_eq!(info.version, "0.8.9");
    assert!(info.download_url.is_none());
  }

  #[test]
  fn installer_asset_prefers_setup_and_checks_host() {
    let releases = vec![release(
      "v0.10.0",
      &[
        (
          "EasyCsv_0.10.0_x64-setup.exe",
          "https://github.com/tansen87/easy-csv/releases/download/v0.10.0/EasyCsv_0.10.0_x64-setup.exe",
        ),
        (
          "easycsv_0.10.0_amd64.deb",
          "https://github.com/tansen87/easy-csv/releases/download/v0.10.0/easycsv_0.10.0_amd64.deb",
        ),
        (
          "uninstall-setup.exe",
          "https://github.com/tansen87/easy-csv/releases/download/v0.10.0/uninstall-setup.exe",
        ),
        ("evil.exe", "https://evil.example/evil.exe"),
        (
          "v0.10.0.tar.gz",
          "https://github.com/tansen87/easy-csv/archive/v0.10.0.tar.gz",
        ),
      ],
    )];
    let win = evaluate_releases(
      &releases,
      &Version::parse("0.8.9").unwrap(),
      "windows",
      "github",
    );
    assert_eq!(
      win.asset_name.as_deref(),
      Some("EasyCsv_0.10.0_x64-setup.exe")
    );
    let linux = evaluate_releases(
      &releases,
      &Version::parse("0.8.9").unwrap(),
      "linux",
      "github",
    );
    assert_eq!(
      linux.asset_name.as_deref(),
      Some("easycsv_0.10.0_amd64.deb")
    );
  }

  #[test]
  fn gitee_only_accepts_gitee_assets() {
    let releases = vec![release(
      "v0.10.0",
      &[
        (
          "EasyCsv_0.10.0_x64-setup.exe",
          "https://github.com/tansen87/easy-csv/releases/download/v0.10.0/EasyCsv_0.10.0_x64-setup.exe",
        ),
        (
          "EasyCsv_0.10.0_x64-setup.exe",
          "https://gitee.com/tansen87/easy-csv/releases/download/v0.10.0/EasyCsv_0.10.0_x64-setup.exe",
        ),
      ],
    )];
    let info = evaluate_releases(
      &releases,
      &Version::parse("0.8.9").unwrap(),
      "windows",
      "gitee",
    );
    assert_eq!(info.page_url, GITEE_RELEASES_PAGE);
    assert!(
      info
        .download_url
        .as_deref()
        .unwrap()
        .starts_with("https://gitee.com/")
    );
  }

  #[test]
  fn daily_schedule_allows_once_per_local_day_and_any_manual_check_records() {
    assert!(should_auto_check(true, None, "2026-12-24"));
    assert!(!should_auto_check(true, Some("2026-12-24"), "2026-12-24"));
    assert!(should_auto_check(true, Some("2026-12-23"), "2026-12-24"));
    assert!(!should_auto_check(false, None, "2026-12-24"));
  }

  #[test]
  fn open_url_rejects_non_release_hosts() {
    assert!(open_release_url("http://github.com/x").is_err());
    assert!(open_release_url("https://evil.example/x").is_err());
  }
}
