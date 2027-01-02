//! Writes an item as an ordinary Windows shortcut file that works without angru.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::Storage::FileSystem::SearchPathW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER,
};
use windows::Win32::UI::Shell::{
    AssocQueryStringW, FOLDERID_Desktop, IShellLinkW, SHGetKnownFolderPath, ShellLink,
    ASSOCF_INIT_BYEXENAME, ASSOCSTR_EXECUTABLE, KF_FLAG_DEFAULT,
};

use super::remote_path::is_remote_path;
use super::shell::{clean_file_name, expand_env_vars, explorer_path};
use super::to_wide_null;
use crate::icons::parse_icon_location;
use crate::model::{IconSpec, ShortcutItem};

pub fn desktop_folder() -> Option<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path.filter(|p| p.is_dir())
    }
}

/// Saves `item` in `dir` under a name that is still free there. Nothing in the new file leads to
/// `data_root`, so it keeps working when angru is gone. The error names what went wrong.
pub fn export_shortcut(item: &ShortcutItem, dir: &Path, data_root: &Path) -> Result<(), String> {
    let target = expand_env_vars(item.target.trim().trim_matches('"'));
    if target.is_empty() {
        return Err(item.name.clone());
    }
    let icon = exportable_icon(&item.icon, data_root);

    // Store apps, downloaded files and the like: angru holds the shortcut file itself. A copy
    // keeps everything in it, also the mark that makes Windows warn about a download.
    let lower = target.to_lowercase();
    if let Some(ext) = [".lnk", ".url"].into_iter().find(|e| lower.ends_with(e)) {
        if !is_address(&target) {
            let out = free_path(dir, &item.name, &ext[1..]);
            return fs::copy(&target, &out).map(|_| ()).map_err(|e| format!("{target}\n\n{e}"));
        }
    }

    if is_address(&target) {
        let out = free_path(dir, &item.name, "url");
        return write_url(&out, &target, icon.as_ref())
            .map_err(|e| format!("{}\n\n{e}", out.display()));
    }

    let out = free_path(dir, &item.name, "lnk");
    write_lnk(&out, item, &target, icon.as_ref())
        .map_err(|e| format!("{}\n\n{}", out.display(), e.message()))
}

/// `https:`, `steam:`, `mailto:` and so on, but not `C:` and not `shell:`.
fn is_address(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && !scheme.eq_ignore_ascii_case("shell")
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

/// "Name.lnk", or "Name (2).lnk" and so on when that is taken.
fn free_path(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let (clean, reserved) = clean_file_name(name);
    let base = match clean.as_str() {
        "" => "Shortcut".to_string(),
        _ if reserved => format!("_{clean}"),
        _ => clean,
    };
    let mut path = dir.join(format!("{base}.{ext}"));
    let mut n = 2;
    while fs::symlink_metadata(&path).is_ok() {
        path = dir.join(format!("{base} ({n}).{ext}"));
        n += 1;
    }
    path
}

/// Windows shortcuts can only show icons from these files; an emoji or a picture has to stay behind.
fn exportable_icon(icon: &IconSpec, data_root: &Path) -> Option<(String, i32)> {
    let IconSpec::CustomFile(spec) = icon else {
        return None;
    };
    let (path, index) = parse_icon_location(spec);
    let usable = [".ico", ".exe", ".dll", ".icl"].iter().any(|e| path.to_lowercase().ends_with(e))
        && !is_remote_path(path)
        && !Path::new(path).starts_with(data_root)
        && Path::new(path).is_file();
    usable.then(|| (path.to_string(), index.unwrap_or(0)))
}

fn write_url(out: &Path, url: &str, icon: Option<&(String, i32)>) -> std::io::Result<()> {
    // Windows reads these files in the system's old code page, so only ASCII is safe.
    let mut text = String::from("[InternetShortcut]\r\nURL=");
    for b in url.bytes() {
        match b {
            b' ' | 0x80.. => text.push_str(&format!("%{b:02X}")),
            0..=0x1F | 0x7F => {}
            _ => text.push(b as char),
        }
    }
    text.push_str("\r\n");
    if let Some((path, index)) = icon.filter(|(p, _)| p.is_ascii()) {
        text.push_str(&format!("IconFile={path}\r\nIconIndex={index}\r\n"));
    }
    OpenOptions::new().write(true).create_new(true).open(out)?.write_all(text.as_bytes())
}

/// Full path of a program given by name only, such as `notepad` or `chrome.exe`.
fn full_path(name: &str) -> String {
    if name.contains(['\\', '/', ':']) {
        return name.to_string();
    }
    let exe = if name.contains('.') { name.to_string() } else { format!("{name}.exe") };
    let exe_w = to_wide_null(&exe);
    let mut buf = [0u16; 1024];
    unsafe {
        let len = SearchPathW(None, PCWSTR(exe_w.as_ptr()), None, Some(&mut buf), None) as usize;
        if len > 0 && len < buf.len() {
            return String::from_utf16_lossy(&buf[..len]);
        }
        let mut len = buf.len() as u32;
        let found = AssocQueryStringW(
            ASSOCF_INIT_BYEXENAME,
            ASSOCSTR_EXECUTABLE,
            PCWSTR(exe_w.as_ptr()),
            None,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        if found.is_ok() && len > 1 && (len as usize) <= buf.len() {
            return String::from_utf16_lossy(&buf[..len as usize - 1]);
        }
    }
    name.to_string()
}

fn write_lnk(
    out: &Path,
    item: &ShortcutItem,
    target: &str,
    icon: Option<&(String, i32)>,
) -> windows::core::Result<()> {
    // Shell places such as `shell:Downloads` have no path; Explorer opens them.
    let is_shell_place = target.starts_with("::") || target.to_ascii_lowercase().starts_with("shell:");
    let (path, arguments) = if is_shell_place {
        (explorer_path(), target.to_string())
    } else {
        (full_path(target), item.arguments.trim().to_string())
    };
    let mut work_dir = expand_env_vars(item.working_dir.trim());
    if work_dir.is_empty() && !is_shell_place && !is_remote_path(&path) && !Path::new(&path).is_dir() {
        if let Some(parent) = Path::new(&path).parent() {
            work_dir = parent.to_string_lossy().to_string();
        }
    }

    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let path_w = to_wide_null(&path);
        link.SetPath(PCWSTR(path_w.as_ptr()))?;
        let arguments_w = to_wide_null(&arguments);
        link.SetArguments(PCWSTR(arguments_w.as_ptr()))?;
        let work_dir_w = to_wide_null(&work_dir);
        link.SetWorkingDirectory(PCWSTR(work_dir_w.as_ptr()))?;
        if let Some((icon, index)) = icon {
            let icon_w = to_wide_null(icon);
            link.SetIconLocation(PCWSTR(icon_w.as_ptr()), *index)?;
        }
        let file: IPersistFile = link.cast()?;
        let out_w = to_wide_null(&out.to_string_lossy());
        file.Save(PCWSTR(out_w.as_ptr()), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::shell::{parse_url_file_contents, resolve_dropped_path};

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("angru_export_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn item(name: &str, target: &str) -> ShortcutItem {
        ShortcutItem { name: name.into(), target: target.into(), ..Default::default() }
    }

    #[test]
    fn addresses_are_told_from_paths() {
        for yes in ["https://a.b", "steam://run/1", "mailto:a@b.c", "ms-settings:display"] {
            assert!(is_address(yes), "{yes}");
        }
        for no in [r"C:\a.exe", "shell:Downloads", "::{20D04FE0}", "notepad.exe", r"\\srv\a:b"] {
            assert!(!is_address(no), "{no}");
        }
    }

    #[test]
    fn program_becomes_a_shortcut_and_never_replaces_a_file() {
        let _com = crate::platform::ComGuard::init();
        let dir = temp("lnk");
        let exe = explorer_path();
        let mut it = item("Örnek: 1", &exe);
        it.arguments = "/n,/e".into();
        fs::write(dir.join("Örnek_ 1.lnk"), "mine").unwrap();
        export_shortcut(&it, &dir, Path::new("Z:\\none")).unwrap();
        assert_eq!(fs::read(dir.join("Örnek_ 1.lnk")).unwrap(), b"mine");
        let back = resolve_dropped_path(&dir.join("Örnek_ 1 (2).lnk"), None);
        assert_eq!(back.target.to_lowercase(), exe.to_lowercase());
        assert_eq!(back.arguments, "/n,/e");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn web_page_becomes_a_url_file() {
        let dir = temp("url");
        export_shortcut(&item("Site", "https://a.b/ş\r\nIconFile=x"), &dir, Path::new("Z:\\none")).unwrap();
        let text = fs::read_to_string(dir.join("Site.url")).unwrap();
        let (url, icon, _) = parse_url_file_contents(&text);
        assert_eq!(url.as_deref(), Some("https://a.b/%C5%9FIconFile=x"));
        assert_eq!(icon, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kept_shortcut_is_copied_and_a_missing_one_is_reported() {
        let dir = temp("copy");
        let kept = dir.join("kept.lnk");
        fs::write(&kept, "store app").unwrap();
        let mut it = item("Uygulama", &kept.to_string_lossy());
        export_shortcut(&it, &dir, Path::new("Z:\\none")).unwrap();
        assert_eq!(fs::read(dir.join("Uygulama.lnk")).unwrap(), b"store app");
        it.target = dir.join("gone.lnk").to_string_lossy().to_string();
        assert!(export_shortcut(&it, &dir, Path::new("Z:\\none")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn icons_inside_the_data_folder_are_left_behind() {
        let dir = temp("icon");
        let ico = dir.join("a.ico");
        fs::write(&ico, "x").unwrap();
        let spec = IconSpec::CustomFile(ico.to_string_lossy().to_string());
        assert!(exportable_icon(&spec, &dir).is_none());
        assert!(exportable_icon(&spec, Path::new("Z:\\none")).is_some());
        assert!(exportable_icon(&IconSpec::Emoji("🎮".into()), &dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
