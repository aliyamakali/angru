use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop,
    SHGetKnownFolderPath, KF_FLAG_DEFAULT,
};

use crate::model::storage::{read_json, write_json_atomic};
use crate::model::ShortcutItem;
use crate::platform::apps::scan_installed_shortcuts;
use crate::platform::shell::resolve_dropped_path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct IndexCacheFile {
    signature: u64,
    items: Vec<ShortcutItem>,
}

/// Returns true only for actual shortcut files (`.lnk` / `.url`) on the Desktop.
/// Excludes standalone `.exe` installers/setups, scripts, regular files, and folders.
pub fn is_desktop_app_shortcut(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("lnk" | "url")
    )
}

/// Lazy-loaded Desktop tab cache. Never touches the filesystem until `load_if_needed` is called.
#[derive(Default)]
pub struct DesktopCache {
    loaded: bool,
    last_show_all: bool,
    items: Vec<ShortcutItem>,
}

impl DesktopCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn items(&self) -> &[ShortcutItem] {
        &self.items
    }

    pub fn load_if_needed(
        &mut self,
        cache_file: &Path,
        show_all_files: bool,
        force_refresh: bool,
    ) -> &[ShortcutItem] {
        if self.loaded && !force_refresh && self.last_show_all == show_all_files {
            return &self.items;
        }

        let dirs = known_folders(&[&FOLDERID_Desktop, &FOLDERID_PublicDesktop]);
        let mut sig = compute_dirs_signature(&dirs);
        sig ^= if show_all_files {
            0x55AA_55AA_55AA_55AB
        } else {
            0x3344_5566_7788_99AB
        };

        if !force_refresh {
            if let Some(cached) = read_json::<IndexCacheFile>(cache_file) {
                if cached.signature == sig {
                    self.items = cached.items;
                    self.last_show_all = show_all_files;
                    self.loaded = true;
                    return &self.items;
                }
            }
        }

        let mut scanned: Vec<ShortcutItem> = Vec::new();
        for dir in &dirs {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name_lower = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.to_ascii_lowercase())
                        .unwrap_or_default();
                    if name_lower == "desktop.ini" || name_lower.starts_with('.') {
                        continue;
                    }
                    if !show_all_files && !is_desktop_app_shortcut(&path) {
                        continue;
                    }
                    let mut item = resolve_dropped_path(&path, None);
                    item.id = format!("desk:{}", path.to_string_lossy().to_lowercase());
                    scanned.push(item);
                }
            }
        }

        scanned.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        let _ = write_json_atomic(
            cache_file,
            &IndexCacheFile {
                signature: sig,
                items: scanned.clone(),
            },
        );

        self.items = scanned;
        self.last_show_all = show_all_files;
        self.loaded = true;
        &self.items
    }
}

/// Lazy-loaded Start Menu tab cache. Only scans when the Start Menu tab is selected.
#[derive(Default)]
pub struct StartMenuCache {
    loaded: bool,
    items: Vec<ShortcutItem>,
}

impl StartMenuCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    pub fn items(&self) -> &[ShortcutItem] {
        &self.items
    }

    pub fn load_if_needed(&mut self, cache_file: &Path, force_refresh: bool) -> &[ShortcutItem] {
        if self.loaded && !force_refresh {
            return &self.items;
        }

        let dirs = known_folders(&[&FOLDERID_Programs, &FOLDERID_CommonPrograms]);
        let sig = compute_dirs_signature(&dirs) ^ 0x4455_6677_8899_AABC;

        if !force_refresh {
            if let Some(cached) = read_json::<IndexCacheFile>(cache_file) {
                if cached.signature == sig {
                    self.items = cached.items;
                    self.loaded = true;
                    return &self.items;
                }
            }
        }

        let apps = scan_installed_shortcuts();
        let mut scanned: Vec<ShortcutItem> = Vec::with_capacity(apps.len());
        for entry in apps {
            let mut item = resolve_dropped_path(&entry.path, None);
            item.name = entry.name;
            item.id = format!("start:{}", entry.path.to_string_lossy().to_lowercase());
            scanned.push(item);
        }

        let _ = write_json_atomic(
            cache_file,
            &IndexCacheFile {
                signature: sig,
                items: scanned.clone(),
            },
        );

        self.items = scanned;
        self.loaded = true;
        &self.items
    }
}

fn known_folders(ids: &[&windows::core::GUID]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for folder_id in ids {
        unsafe {
            if let Ok(pwstr) = SHGetKnownFolderPath(*folder_id, KF_FLAG_DEFAULT, None) {
                if let Ok(s) = pwstr.to_string() {
                    let p = PathBuf::from(s);
                    if p.is_dir() && !out.contains(&p) {
                        out.push(p);
                    }
                }
                CoTaskMemFree(Some(pwstr.0 as *const _));
            }
        }
    }
    out
}

fn compute_dirs_signature(dirs: &[PathBuf]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for dir in dirs {
        if let Ok(meta) = fs::metadata(dir) {
            let secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            for b in secs.to_le_bytes() {
                hash ^= b as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
        let count = fs::read_dir(dir).map(|rd| rd.count() as u64).unwrap_or(0);
        for b in count.to_le_bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_app_shortcut_filter() {
        let dir = std::env::temp_dir().join(format!("angru_desk_flt_{}", crate::model::generate_id()));
        fs::create_dir_all(dir.join("MyFolder")).expect("mkdir");
        let lnk = dir.join("App.lnk");
        let url = dir.join("Game.url");
        let exe = dir.join("Setup.exe");
        let bat = dir.join("Run.bat");
        let pdf = dir.join("Doc.pdf");
        let txt = dir.join("Notes.txt");
        let png = dir.join("Pic.png");
        for f in [&lnk, &url, &exe, &bat, &pdf, &txt, &png] {
            fs::write(f, b"").expect("write");
        }

        assert!(is_desktop_app_shortcut(&lnk));
        assert!(is_desktop_app_shortcut(&url));
        assert!(!is_desktop_app_shortcut(&exe));
        assert!(!is_desktop_app_shortcut(&bat));
        assert!(!is_desktop_app_shortcut(&pdf));
        assert!(!is_desktop_app_shortcut(&txt));
        assert!(!is_desktop_app_shortcut(&png));
        assert!(!is_desktop_app_shortcut(&dir.join("MyFolder")));

        let _ = fs::remove_dir_all(dir);
    }
}
