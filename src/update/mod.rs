//! Opt-out update check and user-confirmed in-place update.
//!
//! Runs only while the flyout is open, on a worker thread started after the first frame. Nothing
//! is installed without a click. The only server contacted is GitHub, and no user data is sent.

mod http;
mod install;

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::model::storage::{read_json, write_json_atomic};
use crate::model::unix_now_secs;

pub use install::cancel_before_exit;

/// Posted to a window when the updater has something to show.
pub const WM_APP_UPDATE: u32 = 0x8005;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_PAGE: &str = "https://github.com/aliyamakali/angru/releases/latest";
const LATEST_RELEASE_API: &str = "https://api.github.com/repos/aliyamakali/angru/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/aliyamakali/angru/releases/download/";
const ASSET_NAME: &str = "angru.exe";
const MAX_API_BYTES: usize = 2 * 1024 * 1024;
const MAX_EXE_BYTES: usize = 32 * 1024 * 1024;
const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u64, u64, u64);

impl Version {
    /// Accepts exactly `1.2.3` or `v1.2.3`. Pre-release suffixes are not offered as updates.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.').map(|p| {
            let digits = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| p.parse::<u64>().ok()).flatten()
        });
        let version = Version(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }

    pub fn current() -> Self {
        Self::parse(CURRENT_VERSION).unwrap_or(Version(u64::MAX, 0, 0))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// No connection, or the server did not answer as expected.
    Network,
    /// The asset has no published digest, or the downloaded bytes do not match it.
    Verification,
    /// The folder of `angru.exe` is not writable for this user.
    NoWriteAccess,
    /// Another angru window is installing right now.
    Busy,
    /// The files could not be swapped.
    Install(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Asset {
    url: String,
    size: usize,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Release {
    version: Version,
    asset: Asset,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    size: usize,
    digest: Option<String>,
    browser_download_url: String,
}

/// Reads GitHub's "latest release" answer. `Ok(None)` means there is nothing to offer.
fn parse_release(json: &[u8]) -> Result<Option<Release>, UpdateError> {
    let api: ApiRelease = serde_json::from_slice(json).map_err(|_| UpdateError::Network)?;
    if api.draft || api.prerelease {
        return Ok(None);
    }
    let Some(version) = Version::parse(&api.tag_name) else {
        return Ok(None);
    };
    if version <= Version::current() {
        return Ok(None);
    }
    let asset = api
        .assets
        .into_iter()
        .find(|a| a.name == ASSET_NAME)
        .ok_or(UpdateError::Verification)?;
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(UpdateError::Verification)?
        .to_ascii_lowercase();
    let url_ok = asset
        .browser_download_url
        .strip_prefix(DOWNLOAD_PREFIX)
        .is_some_and(|rest| rest.ends_with(&format!("/{ASSET_NAME}")) && !rest.contains(".."));
    if !url_ok || asset.size == 0 || asset.size > MAX_EXE_BYTES {
        return Err(UpdateError::Verification);
    }
    Ok(Some(Release {
        version,
        asset: Asset {
            url: asset.browser_download_url,
            size: asset.size,
            sha256,
        },
    }))
}

fn fetch_newer_release() -> Result<Option<Release>, UpdateError> {
    match http::get(LATEST_RELEASE_API, MAX_API_BYTES)? {
        // GitHub answers 404 while the project has no published release.
        None => Ok(None),
        Some(body) => parse_release(&body),
    }
}

/// Stored in `data/cache/update.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct UpdateState {
    last_check: u64,
    latest_version: Option<String>,
}

impl UpdateState {
    fn is_due(&self, now: u64) -> bool {
        // A last check in the future means the clock was changed.
        now < self.last_check || now - self.last_check >= CHECK_INTERVAL_SECS
    }

    fn newer_version(&self) -> Option<Version> {
        self.latest_version
            .as_deref()
            .and_then(Version::parse)
            .filter(|v| *v > Version::current())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateEvent {
    /// Result of "check now". `available` tells whether there is a newer version.
    Checked(Result<Option<Version>, UpdateError>),
    /// Result of an installation. `Ok(None)`: the release is no longer newer.
    Installed(Result<Option<Version>, UpdateError>),
}

/// State shared between the UI thread and the worker threads.
pub struct Updater {
    state_file: PathBuf,
    main_hwnd: isize,
    /// A check or installation started by the user is running.
    user_job: AtomicBool,
    available: Mutex<Option<Version>>,
    event: Mutex<Option<UpdateEvent>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Updater {
    pub fn new(state_file: PathBuf, main_hwnd: HWND) -> Arc<Self> {
        Arc::new(Self {
            state_file,
            main_hwnd: main_hwnd.0 as isize,
            user_job: AtomicBool::new(false),
            available: Mutex::new(None),
            event: Mutex::new(None),
        })
    }

    /// The newer version to show in the notice, if one is known.
    pub fn available(&self) -> Option<Version> {
        *lock(&self.available)
    }

    pub fn is_user_job_running(&self) -> bool {
        self.user_job.load(Ordering::Acquire)
    }

    pub fn take_event(&self) -> Option<UpdateEvent> {
        lock(&self.event).take()
    }

    /// Daily check. Silent on failure; posts a message only when there is a notice to show.
    pub fn start_daily_check(self: &Arc<Self>, enabled: bool) {
        self.spawn(HWND(self.main_hwnd as *mut _), move |this| {
            if let Ok(exe) = std::env::current_exe() {
                install::remove_leftovers(&exe);
            }
            if !enabled {
                return false;
            }
            let state: UpdateState = read_json(&this.state_file).unwrap_or_default();
            if state.is_due(unix_now_secs()) {
                let _ = this.check();
            } else {
                *lock(&this.available) = state.newer_version();
            }
            this.available().is_some()
        });
    }

    /// "Check now" from Settings. Always ends in an `UpdateEvent::Checked`.
    pub fn start_manual_check(self: &Arc<Self>, hwnd: HWND) {
        self.start_user_job(hwnd, |this| UpdateEvent::Checked(this.check()));
    }

    /// Downloads, verifies and swaps the executable. Only called after the user confirmed.
    pub fn start_install(self: &Arc<Self>, hwnd: HWND) {
        self.start_user_job(hwnd, |this| {
            let result = std::env::current_exe()
                .map_err(|e| UpdateError::Install(e.to_string()))
                .and_then(|exe| install::install_latest(&exe));
            if result.is_ok() {
                *lock(&this.available) = None;
            }
            UpdateEvent::Installed(result)
        });
    }

    fn start_user_job(self: &Arc<Self>, hwnd: HWND, job: fn(&Self) -> UpdateEvent) {
        if self.user_job.swap(true, Ordering::AcqRel) {
            return;
        }
        self.spawn(hwnd, move |this| {
            let event = job(this);
            *lock(&this.event) = Some(event);
            this.user_job.store(false, Ordering::Release);
            true
        });
    }

    fn check(&self) -> Result<Option<Version>, UpdateError> {
        // Recorded before the request, so an unreachable server is not asked again all day.
        let mut state: UpdateState = read_json(&self.state_file).unwrap_or_default();
        state.last_check = unix_now_secs();
        let _ = write_json_atomic(&self.state_file, &state);
        let version = fetch_newer_release()?.map(|r| r.version);
        state.latest_version = version.map(|v| v.to_string());
        let _ = write_json_atomic(&self.state_file, &state);
        *lock(&self.available) = version;
        Ok(version)
    }

    /// Runs `work` on a detached thread. The process never waits for it when the window closes.
    fn spawn<F>(self: &Arc<Self>, hwnd: HWND, work: F)
    where
        F: FnOnce(&Self) -> bool + Send + 'static,
    {
        let this = Arc::clone(self);
        let raw_hwnd = hwnd.0 as isize;
        let _ = std::thread::Builder::new().spawn(move || {
            if work(&this) {
                // If the dialog that asked is closed by now, the main window shows the result.
                for target in [raw_hwnd, this.main_hwnd] {
                    let target = HWND(target as *mut _);
                    if unsafe { PostMessageW(target, WM_APP_UPDATE, WPARAM(0), LPARAM(0)) }.is_ok() {
                        break;
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release_json(tag: &str, extra: &str, digest: &str, url: &str) -> Vec<u8> {
        format!(
            r#"{{"tag_name":"{tag}",{extra},"assets":[
                {{"name":"angru-setup.exe","size":9,"digest":null,"browser_download_url":"x"}},
                {{"name":"angru.exe","size":924160,"digest":{digest},"browser_download_url":"{url}"}}]}}"#
        )
        .into_bytes()
    }

    const FINAL: &str = r#""draft":false,"prerelease":false"#;
    const URL: &str = "https://github.com/aliyamakali/angru/releases/download/v99.0.0/angru.exe";

    fn digest() -> String {
        format!("\"sha256:{}\"", "Ab".repeat(32))
    }

    #[test]
    fn versions_compare_as_numbers() {
        let v = |s| Version::parse(s).expect(s);
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("v1.0.0") > v("0.99.99"));
        assert_eq!(v("v1.2.3").to_string(), "1.2.3");
        for bad in ["", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta", "vv1.2.3", "+1.2.3", "1..3", "99999999999999999999.0.0"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        assert_eq!(Version::current().to_string(), CURRENT_VERSION);
    }

    #[test]
    fn release_answer_is_parsed() {
        let release = parse_release(&release_json("v99.0.0", FINAL, &digest(), URL))
            .expect("valid")
            .expect("newer");
        assert_eq!(release.version, Version(99, 0, 0));
        assert_eq!(release.asset.sha256, "ab".repeat(32));
        assert_eq!(release.asset.size, 924160);
    }

    #[test]
    fn unusable_releases_are_not_offered() {
        let d = digest();
        for (tag, extra) in [
            ("v99.0.0", r#""draft":true,"prerelease":false"#),
            ("v99.0.0", r#""draft":false,"prerelease":true"#),
            ("v0.0.1", FINAL),
            (CURRENT_VERSION, FINAL),
            ("nightly", FINAL),
        ] {
            assert_eq!(parse_release(&release_json(tag, extra, &d, URL)), Ok(None), "{tag}");
        }
        for digest in ["null", "\"sha256:abc\"", "\"md5:00\""] {
            let json = release_json("v99.0.0", FINAL, digest, URL);
            assert_eq!(parse_release(&json), Err(UpdateError::Verification), "{digest}");
        }
        for url in [
            "http://github.com/aliyamakali/angru/releases/download/v99.0.0/angru.exe",
            "https://github.com/someone/angru/releases/download/v99.0.0/angru.exe",
            "https://evil.example/angru.exe",
            "https://github.com/aliyamakali/angru/releases/download/../../../x/angru.exe",
        ] {
            let json = release_json("v99.0.0", FINAL, &d, url);
            assert_eq!(parse_release(&json), Err(UpdateError::Verification), "{url}");
        }
        assert_eq!(parse_release(b"<html>"), Err(UpdateError::Network));
    }

    #[test]
    fn check_runs_at_most_once_a_day() {
        let state = UpdateState { last_check: 1_000_000, latest_version: Some("99.0.0".into()) };
        assert!(!state.is_due(1_000_000 + CHECK_INTERVAL_SECS - 1));
        assert!(state.is_due(1_000_000 + CHECK_INTERVAL_SECS));
        assert!(state.is_due(999_999));
        assert!(UpdateState::default().is_due(unix_now_secs()));
        assert_eq!(state.newer_version(), Some(Version(99, 0, 0)));
        // After an update the remembered version is no longer newer.
        let updated = UpdateState { latest_version: Some(CURRENT_VERSION.into()), ..state };
        assert_eq!(updated.newer_version(), None);
    }
}
