use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, SHGetKnownFolderPath,
    KF_FLAG_DEFAULT,
};

use crate::model::storage::normalize_for_search;

#[derive(Debug, Clone)]
pub struct InstalledAppEntry {
    pub name: String,
    pub path: PathBuf,
}

const JUNK_KEYWORDS: &[&str] = &[
    "uninstall",
    "uninst",
    "kaldir",
    "kaldirma",
    "readme",
    "read me",
    "beni oku",
    "license",
    "lisans",
    "help",
    "yardim",
    "manual",
    "documentation",
    "release notes",
    "changelog",
    "faq",
    "register",
    "deinstall",
    "desinstalar",
];

pub fn is_junk_shortcut_name(name: &str) -> bool {
    let norm = normalize_for_search(name);
    let trimmed = norm.trim();
    if trimmed.is_empty() {
        return true;
    }
    if JUNK_KEYWORDS.iter().any(|kw| trimmed.contains(kw)) {
        return true;
    }
    trimmed == "website"
        || trimmed == "web site"
        || trimmed.ends_with(" website")
        || trimmed.ends_with(" web site")
        || trimmed.ends_with(" web sitesi")
}

/// Scans Start Menu (user + common) and user Desktop for installed app shortcuts (`.lnk` / `.url`).
/// Called only on demand when the user opens the Installed Apps picker (zero startup cost).
pub fn scan_installed_shortcuts() -> Vec<InstalledAppEntry> {
    let mut entries: Vec<InstalledAppEntry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for (folder_id, max_depth) in [
        (&FOLDERID_Programs, 4usize),
        (&FOLDERID_CommonPrograms, 4usize),
        (&FOLDERID_Desktop, 1usize),
    ] {
        if let Some(dir) = known_folder(folder_id) {
            scan_dir_recursive(&dir, 0, max_depth, &mut seen, &mut entries);
        }
    }

    entries.sort_by(|a, b| normalize_for_search(&a.name).cmp(&normalize_for_search(&b.name)));
    entries
}

fn known_folder(folder_id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let pwstr = SHGetKnownFolderPath(folder_id, KF_FLAG_DEFAULT, None).ok()?;
        let s = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const _));
        s.map(PathBuf::from).filter(|p| p.is_dir())
    }
}

fn scan_dir_recursive(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<InstalledAppEntry>,
) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth + 1 < max_depth {
                scan_dir_recursive(&path, depth + 1, max_depth, seen, out);
            }
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext != "lnk" && ext != "url" {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let name = name.trim();
        if is_junk_shortcut_name(name) {
            continue;
        }
        let key = normalize_for_search(name);
        if seen.insert(key) {
            out.push(InstalledAppEntry {
                name: name.to_string(),
                path,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_filter_and_dedup() {
        assert!(is_junk_shortcut_name("Uninstall Foo"));
        assert!(is_junk_shortcut_name("Uygulamayı Kaldır"));
        assert!(is_junk_shortcut_name("README"));
        assert!(is_junk_shortcut_name("   "));
        assert!(!is_junk_shortcut_name("Visual Studio Code"));
        assert!(!is_junk_shortcut_name("Firefox"));
        assert!(!is_junk_shortcut_name("WinHTTrack Website Copier"));
        assert!(is_junk_shortcut_name("VideoLAN Website"));
        assert!(is_junk_shortcut_name("Apowersoft Web Sitesi"));

        let temp = std::env::temp_dir().join(format!("angru_apps_test_{}", crate::model::generate_id()));
        let sub = temp.join("Tools");
        fs::create_dir_all(&sub).expect("mkdir");
        fs::write(temp.join("Zebra.lnk"), b"").expect("write");
        fs::write(temp.join("Alpha.lnk"), b"").expect("write");
        fs::write(sub.join("alpha.lnk"), b"").expect("write dup");
        fs::write(sub.join("Uninstall Alpha.lnk"), b"").expect("write junk");
        fs::write(sub.join("Docs.url"), b"").expect("write url");
        fs::write(sub.join("ignore.txt"), b"").expect("write txt");

        let mut seen = HashSet::new();
        let mut out = Vec::new();
        scan_dir_recursive(&temp, 0, 3, &mut seen, &mut out);
        out.sort_by(|a, b| normalize_for_search(&a.name).cmp(&normalize_for_search(&b.name)));
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "Docs", "Zebra"]);

        let _ = fs::remove_dir_all(temp);
    }
}
