//! Download verification and the swap of `angru.exe`. Never touches `data/`.

use std::fs;
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use windows::core::{w, PCWSTR};
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Registry::{
    RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

use super::{fetch_newer_release, http, Asset, UpdateError, Version};
use crate::model::generate_id;
use crate::platform::to_wide_null;

const NEW_PREFIX: &str = "angru-update-";
const OLD_PREFIX: &str = "angru-old-";
const LOCK_NAME: &str = "angru-update.lock";
/// Written by `installer/angru.iss`; keep the GUID in sync with its `AppId`.
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0B6B0F-6C1B-4B0B-9C59-3F0D0B7A5E21}_is1";

const ERROR_SHARING_VIOLATION: i32 = 32;
const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;

/// Held while the files are swapped, so the process does not exit between the two renames.
/// Contains the path of a downloaded file that is not installed yet.
static SWAP_LOCK: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Called right before the process exits. Waits for a swap in progress (two renames), lets no new
/// one start and removes a file that was downloaded but not installed.
pub fn cancel_before_exit() {
    let mut pending = lock_swap();
    if let Some(path) = pending.take() {
        let _ = fs::remove_file(path);
    }
    std::mem::forget(pending);
}

fn lock_swap() -> MutexGuard<'static, Option<PathBuf>> {
    SWAP_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn install_latest(exe: &Path) -> Result<Option<Version>, UpdateError> {
    let dir = exe
        .parent()
        .ok_or_else(|| UpdateError::Install("no parent folder".into()))?;
    // Also proves that the folder is writable before anything is downloaded.
    let _lock = lock_folder(dir)?;
    let Some(release) = fetch_newer_release()? else {
        return Ok(None);
    };
    let bytes = http::get(&release.asset.url, release.asset.size)?.ok_or(UpdateError::Network)?;
    let new_exe = dir.join(format!("{NEW_PREFIX}{}.tmp", generate_id()));
    *lock_swap() = Some(new_exe.clone());
    let result = write_new(&new_exe, &bytes)
        .map_err(io_error)
        .and_then(|_| verify_file(&new_exe, &release.asset))
        .and_then(|_| swap_exe(exe, &new_exe, |a, b| fs::rename(a, b)));
    if result.is_err() {
        let _ = fs::remove_file(&new_exe);
    }
    result?;
    set_installed_version(dir, release.version);
    Ok(Some(release.version))
}

fn io_error(e: io::Error) -> UpdateError {
    match e.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            UpdateError::NoWriteAccess
        }
        _ => UpdateError::Install(e.to_string()),
    }
}

/// Exclusive lock file; Windows removes it when the handle closes, even after a crash.
fn lock_folder(dir: &Path) -> Result<fs::File, UpdateError> {
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(dir.join(LOCK_NAME))
        .map_err(|e| match e.raw_os_error() {
            Some(ERROR_SHARING_VIOLATION) => UpdateError::Busy,
            _ => io_error(e),
        })
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Checks the bytes that really are on disk against the published size and digest.
fn verify_file(path: &Path, asset: &Asset) -> Result<(), UpdateError> {
    let bytes = fs::read(path).map_err(io_error)?;
    let ok = bytes.len() == asset.size
        && bytes.starts_with(b"MZ")
        && sha256_hex(&bytes).is_some_and(|h| h == asset.sha256);
    if ok {
        Ok(())
    } else {
        Err(UpdateError::Verification)
    }
}

fn sha256_hex(bytes: &[u8]) -> Option<String> {
    let mut hash = [0u8; 32];
    unsafe {
        // Delay-loaded like winhttp.dll; see `http::get`.
        LoadLibraryExW(w!("bcrypt.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut hash)
            .ok()
            .ok()?;
    }
    Some(hash.iter().map(|b| format!("{b:02x}")).collect())
}

/// Renames the running exe aside and puts the new one in its place. Windows allows renaming a
/// running exe, also when several angru windows are open. If the second step fails, the old exe
/// is moved back.
fn swap_exe(
    exe: &Path,
    new_exe: &Path,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<(), UpdateError> {
    let mut pending = lock_swap();
    let old_exe = exe.with_file_name(format!("{OLD_PREFIX}{}.tmp", generate_id()));
    retry(|| rename(exe, &old_exe)).map_err(io_error)?;
    let Err(e) = retry(|| rename(new_exe, exe)) else {
        *pending = None;
        return Ok(());
    };
    match retry(|| rename(&old_exe, exe)) {
        Ok(()) => Err(UpdateError::Install(e.to_string())),
        Err(back) => Err(UpdateError::Install(format!(
            "{e}; {back}. Rename this file back to angru.exe: {}",
            old_exe.display()
        ))),
    }
}

/// Antivirus scanners briefly hold new files open.
fn retry(op: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..20 {
        if op().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    op()
}

/// Deletes files of finished or interrupted updates next to the exe. A previous exe that another
/// window still runs cannot be deleted yet and is removed by a later start.
pub fn remove_leftovers(exe: &Path) {
    let Some(dir) = exe.parent() else { return };
    let candidates: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                (n.starts_with(NEW_PREFIX) || n.starts_with(OLD_PREFIX)) && n.ends_with(".tmp")
            })
        })
        .collect();
    // Skip the folder while another window is installing, or if the exe itself is missing.
    if candidates.is_empty() || !exe.exists() {
        return;
    }
    if let Ok(_lock) = lock_folder(dir) {
        for path in candidates {
            let _ = fs::remove_file(path);
        }
    }
}

/// Keeps the version in Windows "Installed apps" right, if this copy came from the installer.
fn set_installed_version(dir: &Path, version: Version) {
    let key = to_wide_null(UNINSTALL_KEY);
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    unsafe {
        let found = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            w!("InstallLocation"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        );
        if found.is_err() {
            return;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        if !is_same_folder(&String::from_utf16_lossy(&buf[..end]), dir) {
            return;
        }
        let value = to_wide_null(&version.to_string());
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            w!("DisplayVersion"),
            REG_SZ.0,
            Some(value.as_ptr() as *const _),
            (value.len() * 2) as u32,
        );
    }
}

fn is_same_folder(install_location: &str, dir: &Path) -> bool {
    let trim = |s: &str| s.trim_end_matches('\\').to_lowercase();
    !install_location.is_empty() && trim(install_location) == trim(&dir.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        /// A program folder with an "installed" exe, a downloaded one and user data.
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("angru_update_{}", generate_id()));
            fs::create_dir_all(dir.join("data/groups")).expect("mkdir");
            fs::write(dir.join("angru.exe"), b"MZ old").expect("write");
            fs::write(dir.join("angru-update-1.tmp"), b"MZ new").expect("write");
            fs::write(dir.join("data/groups/main.json"), b"user data").expect("write");
            Self(dir)
        }
        fn exe(&self) -> PathBuf {
            self.0.join("angru.exe")
        }
        fn new_exe(&self) -> PathBuf {
            self.0.join("angru-update-1.tmp")
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .expect("read dir")
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            names.sort();
            names
        }
        fn assert_data_untouched(&self) {
            let data = fs::read(self.0.join("data/groups/main.json")).expect("data");
            assert_eq!(data, b"user data");
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn asset(bytes: &[u8]) -> Asset {
        Asset {
            url: String::new(),
            size: bytes.len(),
            sha256: sha256_hex(bytes).expect("hash"),
        }
    }

    #[test]
    fn sha256_matches_known_value() {
        assert_eq!(
            sha256_hex(b"abc").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }

    #[test]
    fn changed_download_is_rejected() {
        let f = Folder::new();
        assert_eq!(verify_file(&f.new_exe(), &asset(b"MZ new")), Ok(()));
        for other in [&b"MZ nex"[..], b"MZ new+", b""] {
            assert_eq!(verify_file(&f.new_exe(), &asset(other)), Err(UpdateError::Verification));
        }
        fs::write(f.new_exe(), b"<html>").expect("write");
        let not_an_exe = verify_file(&f.new_exe(), &asset(b"<html>"));
        assert_eq!(not_an_exe, Err(UpdateError::Verification));
    }

    #[test]
    fn swap_replaces_the_exe_and_cleans_up() {
        let f = Folder::new();
        swap_exe(&f.exe(), &f.new_exe(), |a, b| fs::rename(a, b)).expect("swap");
        assert_eq!(fs::read(f.exe()).expect("exe"), b"MZ new");
        assert_eq!(f.names().len(), 3, "old exe is kept until the next start");
        remove_leftovers(&f.exe());
        assert_eq!(f.names(), ["angru.exe", "data"]);
        f.assert_data_untouched();
    }

    #[test]
    fn failed_swap_is_rolled_back() {
        let f = Folder::new();
        let new_exe = f.new_exe();
        let result = swap_exe(&f.exe(), &new_exe, |a, b| {
            if a == new_exe {
                return Err(io::Error::other("blocked"));
            }
            fs::rename(a, b)
        });
        assert!(matches!(result, Err(UpdateError::Install(_))));
        assert_eq!(fs::read(f.exe()).expect("exe"), b"MZ old");
        f.assert_data_untouched();

        let result = swap_exe(&f.exe(), &new_exe, |_, _| {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        });
        assert_eq!(result, Err(UpdateError::NoWriteAccess));
        assert_eq!(fs::read(f.exe()).expect("exe"), b"MZ old");
    }

    #[test]
    fn running_exe_can_be_swapped() {
        let f = Folder::new();
        let ping = Path::new(r"C:\Windows\System32\PING.EXE");
        fs::copy(ping, f.exe()).expect("copy");
        let mut child = std::process::Command::new(f.exe())
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("spawn");
        let result = swap_exe(&f.exe(), &f.new_exe(), |a, b| fs::rename(a, b));
        let new_content = fs::read(f.exe());
        remove_leftovers(&f.exe());
        let names_while_running = f.names();
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(result, Ok(()));
        assert_eq!(new_content.expect("exe"), b"MZ new");
        assert_eq!(names_while_running.len(), 3, "running old exe stays");
        remove_leftovers(&f.exe());
        assert_eq!(f.names(), ["angru.exe", "data"]);
    }

    #[test]
    fn only_one_update_runs_at_a_time() {
        let f = Folder::new();
        let first = lock_folder(&f.0).expect("lock");
        assert_eq!(lock_folder(&f.0).map(|_| ()), Err(UpdateError::Busy));
        remove_leftovers(&f.exe());
        assert!(f.new_exe().exists(), "files of a running update stay");
        drop(first);
        assert!(!f.0.join(LOCK_NAME).exists());
        assert!(lock_folder(&f.0).is_ok());
    }

    #[test]
    fn installed_version_belongs_to_the_same_folder_only() {
        let dir = Path::new(r"C:\Users\x\AppData\Local\Programs\angru");
        assert!(is_same_folder(r"c:\users\x\appdata\local\programs\ANGRU\", dir));
        assert!(!is_same_folder(r"C:\Other\angru\", dir));
        assert!(!is_same_folder("", dir));
        let script = include_str!("../../installer/angru.iss");
        let guid = UNINSTALL_KEY.rsplit('\\').next().and_then(|k| k.strip_suffix("_is1")).expect("guid");
        assert!(script.contains(&format!("AppId={{{guid}")), "AppId in angru.iss differs");
    }
}
