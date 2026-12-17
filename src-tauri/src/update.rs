use std::path::Path;
#[cfg(target_os = "windows")]
use std::path::PathBuf;
use std::time::{Duration, Instant};

use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// How the running build is installed.
///
/// Decides whether the in-app updater can replace this installation in place —
/// i.e. whether "Download and install" may be offered, or whether the user has
/// to fall back to the manual download link. See
/// `docs/design/022_github-auto-update-and-admin-free-install.md` §3.4–§3.6, §5.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallForm {
  /// Windows, NSIS install for the current user (`%LOCALAPPDATA%`). The
  /// installer runs in the user's own context, so updates never prompt for
  /// elevation.
  UserScoped,
  /// Windows, install under a machine-wide path (`Program Files`). Updating
  /// still works, but Windows may ask for administrator rights.
  MachineScoped,
  /// macOS `.app` under the user's home (e.g. `~/Applications`): writable in
  /// place, so the updater replaces it without elevation.
  AppBundleUser,
  /// macOS `.app` in `/Applications` or elsewhere outside the home directory:
  /// replacing it requires administrator rights.
  AppBundleSystem,
  /// Linux AppImage: a single writable file that the updater replaces.
  AppImage,
  /// Linux package install (deb) or a manually unpacked build: the application
  /// directory is not writable by the user.
  DebOrUnpacked,
  /// Unrecognised layout; treated as not self-updatable.
  Unknown,
}

impl InstallForm {
  /// Whether the updater can install in place without the user having to do
  /// anything outside the app.
  ///
  /// `MachineScoped` counts as updatable on purpose: the passive installer
  /// still runs in the user's session, it only *may* raise an elevation prompt.
  pub fn can_self_update(self) -> bool {
    match self {
      InstallForm::UserScoped
      | InstallForm::MachineScoped
      | InstallForm::AppBundleUser
      | InstallForm::AppImage => true,
      InstallForm::AppBundleSystem | InstallForm::DebOrUnpacked | InstallForm::Unknown => false,
    }
  }
}

/// Reported to the frontend together with the executable path, so a support
/// request can be answered without asking the user to hunt for it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallFormInfo {
  pub form: InstallForm,
  pub can_self_update: bool,
  pub exe_path: Option<String>,
}

/// Detect how this build is installed.
///
/// The frontend cannot work this out on its own (no access to `current_exe()`
/// or the process environment), so the rule lives here — one source of truth
/// for "may we offer the one-click update".
#[tauri::command]
pub fn get_install_form() -> InstallFormInfo {
  let exe = std::env::current_exe().ok();
  let form = detect_install_form(exe.as_deref());
  InstallFormInfo {
    form,
    can_self_update: form.can_self_update(),
    exe_path: exe.map(|p| p.to_string_lossy().into_owned()),
  }
}

fn detect_install_form(exe: Option<&Path>) -> InstallForm {
  #[cfg(target_os = "linux")]
  {
    let _ = exe;
    // AppImages export APPIMAGE pointing at themselves. Anything else is a
    // distro package (deb) or a manually unpacked build, neither of which the
    // updater can write to.
    if std::env::var_os("APPIMAGE").is_some_and(|v| !v.is_empty()) {
      return InstallForm::AppImage;
    }
    InstallForm::DebOrUnpacked
  }

  #[cfg(target_os = "macos")]
  {
    let Some(exe) = exe else {
      return InstallForm::Unknown;
    };
    // `.../EasyCsv.app/Contents/MacOS/EasyCsv`
    let Some(bundle) = exe
      .ancestors()
      .find(|a| a.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
    else {
      return InstallForm::Unknown;
    };
    match dirs::home_dir() {
      Some(home) if bundle.starts_with(&home) => InstallForm::AppBundleUser,
      _ => InstallForm::AppBundleSystem,
    }
  }

  #[cfg(target_os = "windows")]
  {
    let Some(exe) = exe else {
      return InstallForm::Unknown;
    };
    if is_under_program_files(exe) {
      InstallForm::MachineScoped
    } else {
      InstallForm::UserScoped
    }
  }

  #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
  {
    let _ = exe;
    InstallForm::Unknown
  }
}

#[cfg(target_os = "windows")]
fn is_under_program_files(exe: &Path) -> bool {
  // Prefer the environment (it reflects relocated / non-C: installs), and fall
  // back to the two conventional roots. `Path::starts_with` compares components
  // case-sensitively, which is fine here because both the environment and
  // `current_exe()` report the on-disk casing.
  ["ProgramFiles", "ProgramFiles(x86)"]
    .iter()
    .filter_map(|key| std::env::var_os(key).map(PathBuf::from))
    .chain([
      PathBuf::from(r"C:\Program Files"),
      PathBuf::from(r"C:\Program Files (x86)"),
    ])
    .any(|root| exe.starts_with(root))
}

// ---------------------------------------------------------------------------
// Gitee update source
// ---------------------------------------------------------------------------
//
// GitHub Releases is the primary source and goes through `tauri-plugin-updater`
// (minisign signature + NSIS updater package). Gitee is the mirror for users
// whose network cannot reach GitHub: it publishes the same installers as plain
// release attachments, so the check asks the Gitee API for releases and the
// install path downloads the platform installer and hands it to the NSIS
// installer in update mode.
//
// Design: `docs/design/090_gitee-update-source.md`.

/// Owner/repo of the Gitee mirror. Fixed to the project's own repository, in
/// the same way the GitHub endpoint in `tauri.conf.json` is fixed.
const GITEE_OWNER: &str = "tansen87";
const GITEE_REPO: &str = "easy-csv";
const GITEE_RELEASES_PAGE: &str = "https://gitee.com/tansen87/easy-csv/releases";

/// Event carrying download progress for a Gitee installer.
pub const GITEE_PROGRESS_EVENT: &str = "gitee-update-progress";

const GITEE_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const GITEE_REQUEST_TIMEOUT: Duration = Duration::from_secs(25);
/// Between chunks: a large installer on a slow line must still finish.
const GITEE_CHUNK_TIMEOUT: Duration = Duration::from_secs(30);
const GITEE_PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Deserialize)]
struct GiteeAsset {
  #[serde(default)]
  name: String,
  #[serde(default)]
  browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct GiteeRelease {
  #[serde(default)]
  tag_name: String,
  #[serde(default)]
  body: String,
  #[serde(default)]
  created_at: Option<String>,
  #[serde(default)]
  assets: Vec<GiteeAsset>,
}

/// Result of a Gitee update check, shaped for the update dialog.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GiteeUpdateInfo {
  pub available: bool,
  /// Offered version (no leading `v`); equals the current version when none.
  pub version: String,
  pub current_version: String,
  pub notes: String,
  pub date: Option<String>,
  /// Installer attachment for this platform, when the release carries one.
  pub download_url: Option<String>,
  pub asset_name: Option<String>,
  /// Release list page, used for the manual-download fallback link.
  pub page_url: String,
  /// Whether the in-app installer path can run for this check.
  pub can_self_update: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GiteeInstallProgress {
  /// `started` | `downloading` | `installing`
  phase: String,
  downloaded: u64,
  total: Option<u64>,
}

fn emit_gitee_progress(app: &AppHandle, phase: &str, downloaded: u64, total: Option<u64>) {
  let _ = app.emit(
    GITEE_PROGRESS_EVENT,
    GiteeInstallProgress {
      phase: phase.to_string(),
      downloaded,
      total,
    },
  );
}

fn parse_release_version(tag: &str) -> Option<Version> {
  let trimmed = tag.trim().trim_start_matches(['v', 'V']);
  Version::parse(trimmed).ok()
}

fn gitee_url_allowed(url: &str) -> bool {
  let Ok(parsed) = reqwest::Url::parse(url) else {
    return false;
  };
  if parsed.scheme() != "https" {
    return false;
  }
  match parsed.host_str() {
    Some(host) => host == "gitee.com" || host.ends_with(".gitee.com"),
    None => false,
  }
}

/// Picks the installer attachment for `platform` from a release.
///
/// Gitee automatically adds source archives (`<tag>.zip`, `<tag>.tar.gz`) to
/// every release, so extensions are matched explicitly and ranked: a plain
/// `.tar.gz` is only taken for macOS/Linux when nothing better exists.
fn pick_installer_asset<'a>(assets: &'a [GiteeAsset], platform: &str) -> Option<&'a GiteeAsset> {
  fn rank(name: &str, platform: &str) -> u8 {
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

  assets
    .iter()
    .filter(|asset| gitee_url_allowed(&asset.browser_download_url))
    .map(|asset| (rank(&asset.name, platform), asset))
    .filter(|(score, _)| *score > 0)
    .max_by_key(|(score, _)| *score)
    .map(|(_, asset)| asset)
}

/// Pure evaluation of a release list against the running version.
///
/// The highest semver wins (not the first array element: Gitee's ordering is
/// creation time, and a backported release would be newest by date but older by
/// version). Tags that do not parse as semver are ignored rather than treated
/// as an update, so a malformed tag can never offer itself.
fn evaluate_gitee_releases(
  releases: &[GiteeRelease],
  current: &Version,
  platform: &str,
  allow_self_update: bool,
) -> GiteeUpdateInfo {
  let current_str = current.to_string();
  let latest = releases
    .iter()
    .filter_map(|release| parse_release_version(&release.tag_name).map(|version| (version, release)))
    .max_by(|(a, _), (b, _)| a.cmp(b));

  let Some((version, release)) = latest.filter(|(version, _)| version > current) else {
    return GiteeUpdateInfo {
      available: false,
      version: current_str.clone(),
      current_version: current_str,
      notes: String::new(),
      date: None,
      download_url: None,
      asset_name: None,
      page_url: GITEE_RELEASES_PAGE.to_string(),
      can_self_update: false,
    };
  };

  let asset = pick_installer_asset(&release.assets, platform);
  let download_url = asset.map(|asset| asset.browser_download_url.clone());
  let asset_name = asset.map(|asset| asset.name.clone());
  // Only the Windows installer path is implemented; other platforms keep the
  // manual download action.
  let can_self_update = allow_self_update && download_url.is_some();

  GiteeUpdateInfo {
    available: true,
    version: version.to_string(),
    current_version: current_str,
    notes: release.body.clone(),
    date: release.created_at.clone(),
    download_url,
    asset_name,
    page_url: GITEE_RELEASES_PAGE.to_string(),
    can_self_update,
  }
}

/// Asks the public Gitee API for the release list (no credential needed).
async fn fetch_gitee_releases() -> Result<Vec<GiteeRelease>, String> {
  let client = reqwest::Client::builder()
    .connect_timeout(GITEE_CONNECT_TIMEOUT)
    .timeout(GITEE_REQUEST_TIMEOUT)
    .user_agent(concat!("EasyCsv/", env!("CARGO_PKG_VERSION")))
    .build()
    .map_err(|error| format!("could not create the HTTP client: {error}"))?;

  let url = format!(
    "https://gitee.com/api/v5/repos/{GITEE_OWNER}/{GITEE_REPO}/releases?per_page=20&page=1"
  );

  let response = client
    .get(url)
    .send()
    .await
    .map_err(|error| format!("could not reach Gitee: {error}"))?;

  let status = response.status();
  if !status.is_success() {
    return match status.as_u16() {
      403 => Err("Gitee refused the request (403); the rate limit may be exceeded".to_string()),
      429 => Err("Gitee rate limit reached (429); retry later".to_string()),
      code => Err(format!("Gitee API returned HTTP {code}")),
    };
  }

  response
    .json::<Vec<GiteeRelease>>()
    .await
    .map_err(|error| format!("could not parse the Gitee release list: {error}"))
}

/// Checks Gitee for a release newer than the running build.
#[tauri::command]
pub async fn check_gitee_update(app: AppHandle) -> Result<GiteeUpdateInfo, String> {
  let current = app.package_info().version.clone();
  let releases = fetch_gitee_releases().await?;
  Ok(evaluate_gitee_releases(
    &releases,
    &current,
    std::env::consts::OS,
    cfg!(target_os = "windows"),
  ))
}

/// The downloaded attachment becomes a path component, so it is checked
/// strictly: a bare file name (no separators) ending in `.exe` or `.msi`.
fn safe_installer_name(raw: &str) -> Option<String> {
  let trimmed = raw.trim();
  if trimmed.is_empty() || trimmed.contains(['/', '\\', ':', '\0']) {
    return None;
  }
  let lower = trimmed.to_ascii_lowercase();
  if lower.ends_with(".exe") || lower.ends_with(".msi") {
    Some(trimmed.to_string())
  } else {
    None
  }
}

/// Downloads a Gitee release attachment and starts the installer.
///
/// Only Windows is wired up: the NSIS installer accepts `/P /UPDATE`, which
/// installs in passive mode over the existing directory (same argument shape
/// `tauri-plugin-updater` uses). Other platforms report a clear error so the
/// dialog falls back to its manual download action.
#[tauri::command]
pub async fn install_gitee_update(
  app: AppHandle,
  url: String,
  file_name: String,
) -> Result<(), String> {
  #[cfg(target_os = "windows")]
  {
    install_gitee_update_windows(app, url, file_name).await
  }
  #[cfg(not(target_os = "windows"))]
  {
    let _ = (app, url, file_name);
    Err("in-app installation from Gitee is only available on Windows; open the release page to download manually".to_string())
  }
}

#[cfg(target_os = "windows")]
async fn install_gitee_update_windows(
  app: AppHandle,
  url: String,
  file_name: String,
) -> Result<(), String> {
  if !gitee_url_allowed(&url) {
    return Err("refusing to download an update from a host other than Gitee".to_string());
  }
  let name = safe_installer_name(&file_name)
    .ok_or_else(|| format!("refusing to run an unexpected installer file: {file_name}"))?;

  let client = reqwest::Client::builder()
    .connect_timeout(Duration::from_secs(15))
    // No total timeout here: a large installer on a slow line must be allowed
    // to finish; only a stalled connection is cut off.
    .read_timeout(GITEE_CHUNK_TIMEOUT)
    .user_agent(concat!("EasyCsv/", env!("CARGO_PKG_VERSION")))
    .build()
    .map_err(|error| format!("could not create the HTTP client: {error}"))?;

  let response = client
    .get(&url)
    .send()
    .await
    .map_err(|error| format!("could not reach Gitee: {error}"))?;
  let status = response.status();
  if !status.is_success() {
    return Err(format!("Gitee returned HTTP {status} while downloading the installer"));
  }
  // Gitee answers downloads with a redirect to its CDN (`*.gitee.com`); make
  // sure a redirect never leaves the host family.
  if !gitee_url_allowed(response.url().as_str()) {
    return Err("the download redirected away from Gitee".to_string());
  }

  let dir = std::env::temp_dir().join("EasyCsv").join("updates");
  tokio::fs::create_dir_all(&dir)
    .await
    .map_err(|error| format!("could not create the update folder: {error}"))?;
  let path = dir.join(&name);
  let _ = std::fs::remove_file(&path);

  let total = response.content_length();
  emit_gitee_progress(&app, "started", 0, total);

  let mut file = tokio::fs::File::create(&path)
    .await
    .map_err(|error| format!("could not create the installer file: {error}"))?;
  let mut response = response;
  let mut downloaded: u64 = 0;
  let mut last_emit = Instant::now();
  while let Some(chunk) = response
    .chunk()
    .await
    .map_err(|error| format!("the download was interrupted: {error}"))?
  {
    downloaded += chunk.len() as u64;
    tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
      .await
      .map_err(|error| format!("could not write the installer file: {error}"))?;
    if last_emit.elapsed() >= GITEE_PROGRESS_INTERVAL {
      last_emit = Instant::now();
      emit_gitee_progress(&app, "downloading", downloaded, total);
    }
  }
  tokio::io::AsyncWriteExt::flush(&mut file)
    .await
    .map_err(|error| format!("could not finish writing the installer file: {error}"))?;
  drop(file);

  if downloaded == 0 {
    let _ = std::fs::remove_file(&path);
    return Err("Gitee returned an empty installer".to_string());
  }
  if let Some(expected) = total {
    if downloaded != expected {
      let _ = std::fs::remove_file(&path);
      return Err(format!(
        "the installer download is incomplete ({downloaded} of {expected} bytes)"
      ));
    }
  }

  emit_gitee_progress(&app, "installing", downloaded, total);

  // `/P` passive + `/UPDATE` installs over the existing directory without
  // showing the uninstall page — the same arguments the Tauri updater passes.
  let mut command = std::process::Command::new(&path);
  command.arg("/P").arg("/UPDATE");
  command
    .spawn()
    .map_err(|error| format!("could not start the installer: {error}"))?;

  // The installer replaces this executable in place, so this process has to
  // let go of it now; same hand-off the Tauri updater performs on Windows.
  std::process::exit(0);
}

#[cfg(test)]
mod tests {
  use super::*;

  fn asset(name: &str) -> GiteeAsset {
    GiteeAsset {
      name: name.to_string(),
      browser_download_url: format!("https://gitee.com/tansen87/easy-csv/releases/download/v0.9.0/{name}"),
    }
  }

  fn release(tag: &str, assets: Vec<GiteeAsset>) -> GiteeRelease {
    GiteeRelease {
      tag_name: tag.to_string(),
      body: format!("notes for {tag}"),
      created_at: Some("2026-12-01T10:00:00+08:00".to_string()),
      assets,
    }
  }

  #[test]
  fn chooses_the_highest_semver_not_the_first_release() {
    let releases = vec![
      release("v0.8.0", vec![asset("EasyCsv_0.8.0_x64-setup.exe")]),
      release("v0.10.0", vec![asset("EasyCsv_0.10.0_x64-setup.exe")]),
      release("v0.9.0", vec![asset("EasyCsv_0.9.0_x64-setup.exe")]),
    ];
    let current = Version::parse("0.8.7").unwrap();
    let info = evaluate_gitee_releases(&releases, &current, "windows", true);

    assert!(info.available);
    assert_eq!(info.version, "0.10.0");
    assert_eq!(info.current_version, "0.8.7");
    assert_eq!(info.notes, "notes for v0.10.0");
    assert_eq!(info.asset_name.as_deref(), Some("EasyCsv_0.10.0_x64-setup.exe"));
    assert!(info.can_self_update);
  }

  #[test]
  fn reports_up_to_date_when_no_release_is_newer() {
    let releases = vec![release("v0.7.0", vec![asset("EasyCsv_0.7.0_x64-setup.exe")])];
    let current = Version::parse("0.8.7").unwrap();
    let info = evaluate_gitee_releases(&releases, &current, "windows", true);

    assert!(!info.available);
    assert_eq!(info.version, "0.8.7");
    assert!(info.download_url.is_none());
    assert!(!info.can_self_update);
  }

  #[test]
  fn ignores_unparsable_tags_and_accepts_tags_without_v() {
    let releases = vec![
      release("nightly", vec![asset("EasyCsv_9.0.0_x64-setup.exe")]),
      release("0.9.0", vec![asset("EasyCsv_0.9.0_x64-setup.exe")]),
    ];
    let current = Version::parse("0.8.7").unwrap();
    let info = evaluate_gitee_releases(&releases, &current, "windows", true);

    assert_eq!(info.version, "0.9.0");
  }

  #[test]
  fn picks_the_installer_and_skips_source_archives() {
    let assets = vec![
      asset("v0.9.0.zip"),
      asset("v0.9.0.tar.gz"),
      asset("EasyCsv_0.9.0_x64-setup.exe"),
    ];
    let picked = pick_installer_asset(&assets, "windows").unwrap();
    assert_eq!(picked.name, "EasyCsv_0.9.0_x64-setup.exe");
  }

  #[test]
  fn picks_platform_specific_assets() {
    let assets = vec![
      asset("v0.9.0.tar.gz"),
      asset("EasyCsv_0.9.0_aarch64.dmg"),
      asset("EasyCsv_0.9.0_amd64.AppImage"),
    ];
    assert_eq!(pick_installer_asset(&assets, "macos").unwrap().name, "EasyCsv_0.9.0_aarch64.dmg");
    assert_eq!(pick_installer_asset(&assets, "linux").unwrap().name, "EasyCsv_0.9.0_amd64.AppImage");
    assert!(pick_installer_asset(&assets, "windows").is_none());
  }

  #[test]
  fn no_asset_for_platform_keeps_update_available_without_self_update() {
    let releases = vec![release("v0.9.0", vec![asset("EasyCsv_0.9.0_amd64.AppImage")])];
    let current = Version::parse("0.8.7").unwrap();
    let info = evaluate_gitee_releases(&releases, &current, "windows", true);

    assert!(info.available);
    assert!(info.download_url.is_none());
    assert!(!info.can_self_update);
  }

  #[test]
  fn self_update_is_withheld_on_non_windows() {
    let releases = vec![release("v0.9.0", vec![asset("EasyCsv_0.9.0_x64-setup.exe")])];
    let current = Version::parse("0.8.7").unwrap();
    let info = evaluate_gitee_releases(&releases, &current, "windows", false);
    assert!(!info.can_self_update);
  }

  #[test]
  fn only_gitee_https_urls_are_accepted() {
    assert!(gitee_url_allowed("https://gitee.com/tansen87/easy-csv/releases/download/v0.9.0/a.exe"));
    assert!(gitee_url_allowed("https://foruda.gitee.com/attach_file/x/a.exe"));
    assert!(!gitee_url_allowed("http://gitee.com/a.exe"));
    assert!(!gitee_url_allowed("https://github.com/tansen87/easy-csv/releases/download/v0.9.0/a.exe"));
    assert!(!gitee_url_allowed("https://gitee.com.evil.example/a.exe"));
    assert!(!gitee_url_allowed("https://evilgitee.com/a.exe"));
  }

  #[test]
  fn installer_file_name_must_be_a_bare_installer_name() {
    assert_eq!(safe_installer_name("EasyCsv_0.9.0_x64-setup.exe").as_deref(), Some("EasyCsv_0.9.0_x64-setup.exe"));
    assert_eq!(safe_installer_name("EasyCsv_0.9.0_x64.msi").as_deref(), Some("EasyCsv_0.9.0_x64.msi"));
    assert!(safe_installer_name("../evil.exe").is_none());
    assert!(safe_installer_name("sub/evil.exe").is_none());
    assert!(safe_installer_name("notes.txt").is_none());
  }

  #[test]
  fn parses_the_gitee_release_payload_shape() {
    // Field names are Gitee's snake_case payload, including fields the app
    // ignores (id / author / prerelease) and the auto-added source archive.
    let json = r#"[
      {
        "id": 949882,
        "tag_name": "v0.9.0",
        "prerelease": true,
        "name": "EasyCsv v0.9.0",
        "body": "release notes",
        "created_at": "2026-12-16T13:05:52+08:00",
        "author": { "login": "tansen87" },
        "assets": [
          {
            "browser_download_url": "https://gitee.com/tansen87/easy-csv/releases/download/v0.9.0/EasyCsv_0.9.0_x64-setup.exe",
            "name": "EasyCsv_0.9.0_x64-setup.exe"
          },
          {
            "browser_download_url": "https://gitee.com/tansen87/easy-csv/archive/refs/tags/v0.9.0.zip",
            "name": "v0.9.0.zip"
          }
        ]
      }
    ]"#;
    let releases: Vec<GiteeRelease> = serde_json::from_str(json).unwrap();
    let info = evaluate_gitee_releases(&releases, &Version::parse("0.8.7").unwrap(), "windows", true);

    assert!(info.available);
    assert_eq!(info.version, "0.9.0");
    assert_eq!(info.current_version, "0.8.7");
    assert_eq!(info.notes, "release notes");
    assert_eq!(info.date.as_deref(), Some("2026-12-16T13:05:52+08:00"));
    assert_eq!(info.asset_name.as_deref(), Some("EasyCsv_0.9.0_x64-setup.exe"));
    assert_eq!(
      info.download_url.as_deref(),
      Some("https://gitee.com/tansen87/easy-csv/releases/download/v0.9.0/EasyCsv_0.9.0_x64-setup.exe")
    );
    assert!(info.can_self_update);
  }
}
