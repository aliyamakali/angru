use std::fs;
use std::path::{Path, PathBuf};

use windows::core::{Interface, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, MAX_PATH};
use windows::Win32::System::Com::StructuredStorage::{PropVariantChangeType, PROPVAR_CHANGE_FLAGS};
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ, STGM_READWRITE,
};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::PropertiesSystem::{
    IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, IShellLinkW, SHChangeNotify, ShellExecuteW, ShellLink,
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SHCNE_UPDATEITEM, SHCNF_PATHW, SIGDN_FILESYSPATH,
    SLGP_RAWPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    LoadImageW, HICON, IMAGE_ICON, LR_LOADFROMFILE, SW_SHOWNORMAL,
};

use super::remote_path::is_remote_path;
use super::to_wide_null;
use crate::model::{
    generate_id, sanitize_slug, IconSpec, ItemKind, ShortcutItem, SystemShortcutKind,
};

const AUMID_FMTID: GUID = GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3);
// System.AppUserModel.* property keys from propkey.h
const PKEY_APP_USER_MODEL_RELAUNCH_COMMAND: PROPERTYKEY = PROPERTYKEY {
    fmtid: AUMID_FMTID,
    pid: 2,
};
const PKEY_APP_USER_MODEL_RELAUNCH_ICON_RESOURCE: PROPERTYKEY = PROPERTYKEY {
    fmtid: AUMID_FMTID,
    pid: 3,
};
const PKEY_APP_USER_MODEL_RELAUNCH_DISPLAY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: AUMID_FMTID,
    pid: 4,
};
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: AUMID_FMTID,
    pid: 5,
};

pub fn is_system_dark_mode() -> bool {
    let subkey = to_wide_null(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = to_wide_null("AppsUseLightTheme");
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut _ as *mut _),
            Some(&mut size),
        )
    };
    if status.is_ok() {
        data == 0
    } else {
        true // default dark on Win11
    }
}

pub fn launch_item(item: &ShortcutItem) {
    let target = item.target.trim();
    if target.is_empty() {
        return;
    }
    let open_w = to_wide_null("open");
    let target_w = to_wide_null(target);
    let args_w = if item.arguments.trim().is_empty() {
        None
    } else {
        Some(to_wide_null(item.arguments.trim()))
    };
    let dir_w = if item.working_dir.trim().is_empty() {
        Path::new(target)
            .parent()
            .filter(|p| p.is_dir())
            .map(|p| to_wide_null(&p.to_string_lossy()))
    } else {
        Some(to_wide_null(item.working_dir.trim()))
    };

    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(open_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            args_w
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null()),
            dir_w
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null()),
            SW_SHOWNORMAL,
        );
    }
}

/// Full path, so an `explorer.exe` planted in the current folder is never started instead.
pub(super) fn explorer_path() -> String {
    let mut buf = [0u16; MAX_PATH as usize];
    let len = unsafe { GetWindowsDirectoryW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return r"C:\Windows\explorer.exe".to_string();
    }
    format!(r"{}\explorer.exe", String::from_utf16_lossy(&buf[..len]))
}

pub fn launch_system_shortcut(kind: SystemShortcutKind) {
    let uri = match kind {
        SystemShortcutKind::ThisPc => "shell:MyComputerFolder",
        SystemShortcutKind::Documents => "shell:Personal",
        SystemShortcutKind::Network => "shell:NetworkPlacesFolder",
        SystemShortcutKind::RecycleBin => "shell:RecycleBinFolder",
        SystemShortcutKind::Downloads => "shell:Downloads",
        SystemShortcutKind::ControlPanel => "shell:ControlPanelFolder",
    };
    let explorer = to_wide_null(&explorer_path());
    let param = to_wide_null(uri);
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR::null(),
            PCWSTR(explorer.as_ptr()),
            PCWSTR(param.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn open_folder(path: &Path) {
    open_target(&path.to_string_lossy());
}

/// Opens a folder or web page with its default program.
pub fn open_target(target: &str) {
    let open_w = to_wide_null("open");
    let target_w = to_wide_null(target);
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(open_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn open_file_location(path: &str) {
    let p = Path::new(path);
    let explorer = to_wide_null(&explorer_path());
    let param = if p.exists() && p.is_file() {
        to_wide_null(&format!("/select,\"{path}\""))
    } else if p.exists() && p.is_dir() {
        to_wide_null(&format!("\"{path}\""))
    } else if let Some(parent) = p.parent().filter(|d| d.exists()) {
        to_wide_null(&format!("\"{}\"", parent.to_string_lossy()))
    } else {
        return;
    };
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR::null(),
            PCWSTR(explorer.as_ptr()),
            PCWSTR(param.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn expand_env_vars(input: &str) -> String {
    if !input.contains('%') {
        return input.to_string();
    }
    let wide = to_wide_null(input);
    unsafe {
        let needed = ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), None);
        if needed == 0 {
            return input.to_string();
        }
        let mut buf = vec![0u16; needed as usize];
        let written = ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), Some(&mut buf));
        if written == 0 {
            return input.to_string();
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }
}

/// Parses a Windows `.url` INI shortcut returning `(url, icon_file, icon_index)`.
pub fn parse_url_file_contents(text: &str) -> (Option<String>, Option<String>, Option<i32>) {
    let mut url: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut icon_index: Option<i32> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if val.is_empty() {
                continue;
            }
            if key == "url" && url.is_none() {
                url = Some(val.to_string());
            } else if key == "iconfile" && icon.is_none() {
                icon = Some(val.to_string());
            } else if key == "iconindex" && icon_index.is_none() {
                icon_index = val.parse::<i32>().ok();
            }
        }
    }
    (url, icon, icon_index)
}

/// Resolves a dropped or browsed file/folder into a self-contained `ShortcutItem`.
/// If `links_dir` is provided and a `.lnk` has an unresolvable/UWP target, backs up the `.lnk`
/// inside `links_dir` so deleting the original Desktop shortcut never breaks it.
pub fn resolve_dropped_path(path: &Path, links_dir: Option<&Path>) -> ShortcutItem {
    let path_str = path.to_string_lossy().to_string();
    let display_name = path
        .file_stem()
        .or_else(|| path.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path_str.clone());

    if path.is_dir() {
        return ShortcutItem {
            id: generate_id(),
            name: display_name,
            target: path_str,
            kind: ItemKind::Folder,
            icon: IconSpec::Auto,
            ..Default::default()
        };
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "url" {
        let text = fs::read_to_string(path).unwrap_or_default();
        let (parsed_url, parsed_icon, parsed_idx) = parse_url_file_contents(&text);
        let id = generate_id();
        let is_web = parsed_url.as_deref().is_some_and(|u| {
            let u = u.to_ascii_lowercase();
            u.starts_with("https://") || u.starts_with("http://")
        });
        let effective_target = match parsed_url {
            Some(url) if is_web || !is_marked_as_downloaded(path) => url,
            _ => keep_shortcut_file(path, &id, "url", links_dir),
        };
        let icon = parsed_icon
            .map(|ic| expand_env_vars(&ic))
            .filter(|ic| !is_remote_path(ic) && Path::new(ic).exists())
            .map(|ic| {
                let idx = parsed_idx.unwrap_or(0);
                if idx != 0 || ic.to_ascii_lowercase().ends_with(".dll") {
                    IconSpec::CustomFile(format!("{ic},{idx}"))
                } else {
                    IconSpec::CustomFile(ic)
                }
            })
            .unwrap_or(IconSpec::Auto);
        return ShortcutItem {
            id,
            name: display_name,
            target: effective_target,
            kind: ItemKind::Url,
            icon,
            ..Default::default()
        };
    }

    if ext == "lnk" {
        if let Some((raw_target, args, raw_work_dir, raw_icon_loc, icon_idx)) = read_lnk_metadata(path) {
            let target = expand_env_vars(raw_target.trim());
            let work_dir = expand_env_vars(raw_work_dir.trim());
            let icon_loc = expand_env_vars(raw_icon_loc.trim());
            let id = generate_id();
            // Checking a network target would sign in to whatever server the shortcut names.
            // Such shortcuts are kept as `.lnk` and only resolved when the user launches them.
            // Downloaded shortcuts stay `.lnk` files too, so Windows still warns before running them.
            let use_target = !target.is_empty()
                && !is_remote_path(&target)
                && Path::new(&target).exists()
                && !is_marked_as_downloaded(path);

            let effective_target = if use_target {
                target.clone()
            } else {
                keep_shortcut_file(path, &id, "lnk", links_dir)
            };

            let kind = if Path::new(&effective_target).is_dir() {
                ItemKind::Folder
            } else {
                ItemKind::App
            };
            let icon = if !icon_loc.is_empty()
                && !is_remote_path(&icon_loc)
                && Path::new(&icon_loc).exists()
            {
                if icon_idx != 0 || icon_loc.to_ascii_lowercase().ends_with(".dll") {
                    IconSpec::CustomFile(format!("{icon_loc},{icon_idx}"))
                } else {
                    IconSpec::CustomFile(icon_loc)
                }
            } else {
                IconSpec::Auto
            };
            return ShortcutItem {
                id,
                name: display_name,
                target: effective_target,
                arguments: if use_target { args } else { String::new() },
                working_dir: if use_target { work_dir } else { String::new() },
                kind,
                icon,
                ..Default::default()
            };
        }
    }

    ShortcutItem {
        id: generate_id(),
        name: display_name,
        target: path_str,
        kind: ItemKind::App,
        icon: IconSpec::Auto,
        ..Default::default()
    }
}

/// Whether Windows recorded that this file came from the internet or a restricted zone.
fn is_marked_as_downloaded(path: &Path) -> bool {
    let mut stream = path.as_os_str().to_os_string();
    stream.push(":Zone.Identifier");
    let Ok(bytes) = fs::read(stream) else {
        return false;
    };
    String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(|l| l.trim().strip_prefix("ZoneId="))
        .any(|zone| zone.trim().parse::<u32>().is_ok_and(|z| z >= 3))
}

/// Copies a shortcut file into `links_dir` and returns the path to launch. The copy keeps the
/// downloaded mark; where the drive cannot store it, the original file is used.
fn keep_shortcut_file(path: &Path, id: &str, ext: &str, links_dir: Option<&Path>) -> String {
    if let Some(dir) = links_dir {
        let _ = fs::create_dir_all(dir);
        let copy = dir.join(format!("{id}.{ext}"));
        if fs::copy(path, &copy).is_ok() {
            if is_marked_as_downloaded(path) == is_marked_as_downloaded(&copy) {
                return copy.to_string_lossy().to_string();
            }
            let _ = fs::remove_file(&copy);
        }
    }
    path.to_string_lossy().to_string()
}

/// A name without the characters that Windows does not allow or that would lead to another
/// folder or stream, and whether Windows keeps the name for a device.
pub(super) fn clean_file_name(name: &str) -> (String, bool) {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .take(80)
        .collect();
    let clean = clean.trim_start().trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    let base = clean.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered = |prefix: &str| {
        base.strip_prefix(prefix)
            .is_some_and(|n| n.chars().count() == 1 && n != "0")
    };
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || numbered("COM")
        || numbered("LPT");
    (clean.to_string(), reserved)
}

/// File name for a group's shortcut. The unique group id keeps names apart that had to be changed.
pub fn lnk_file_name(group_name: &str, group_id: &str) -> String {
    let (clean, reserved) = clean_file_name(group_name);
    if clean == group_name && !clean.is_empty() && !reserved {
        format!("{clean}.lnk")
    } else if reserved {
        format!("_{clean} ({group_id}).lnk")
    } else {
        format!("{clean} ({group_id}).lnk").trim_start().to_string()
    }
}

fn read_lnk_metadata(path: &Path) -> Option<(String, String, String, String, i32)> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        let wide = to_wide_null(&path.to_string_lossy());
        persist.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;

        let mut target_buf = [0u16; MAX_PATH as usize];
        let _ = link.GetPath(&mut target_buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32);
        let target = wide_buf_to_string(&target_buf);

        let mut args_buf = [0u16; 1024];
        let _ = link.GetArguments(&mut args_buf);
        let args = wide_buf_to_string(&args_buf);

        let mut dir_buf = [0u16; MAX_PATH as usize];
        let _ = link.GetWorkingDirectory(&mut dir_buf);
        let work_dir = wide_buf_to_string(&dir_buf);

        let mut icon_buf = [0u16; MAX_PATH as usize];
        let mut icon_idx = 0i32;
        let _ = link.GetIconLocation(&mut icon_buf, &mut icon_idx);
        let icon_loc = wide_buf_to_string(&icon_buf);

        Some((target, args, work_dir, icon_loc, icon_idx))
    }
}

fn wide_buf_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Creates a `VT_LPWSTR` PROPVARIANT required by Windows Shell `PKEY_AppUserModel_*` properties.
fn propvariant_lpwstr(s: &str) -> windows::core::PROPVARIANT {
    let bstr_pv = windows::core::PROPVARIANT::from(s);
    let mut out = windows::core::PROPVARIANT::default();
    unsafe {
        if PropVariantChangeType(&mut out, &bstr_pv, PROPVAR_CHANGE_FLAGS(0), VT_LPWSTR).is_ok() {
            return out;
        }
    }
    bstr_pv
}

/// Parses `--group <id>` / `--group=<id>` from shortcut arguments, defaulting to `"main"`.
pub fn parse_group_id_from_args(args: &str) -> String {
    let mut tokens: Vec<&str> = Vec::new();
    let mut rest = args.trim();
    while !rest.is_empty() {
        let tok = if let Some(after_q) = rest.strip_prefix('"') {
            if let Some(end) = after_q.find('"') {
                rest = after_q[end + 1..].trim_start();
                &after_q[..end]
            } else {
                rest = "";
                after_q
            }
        } else if let Some(ws) = rest.find(char::is_whitespace) {
            let t = &rest[..ws];
            rest = rest[ws..].trim_start();
            t
        } else {
            let t = rest;
            rest = "";
            t
        };
        if !tok.is_empty() {
            tokens.push(tok);
        }
    }

    for i in 0..tokens.len() {
        if tokens[i].eq_ignore_ascii_case("--group") {
            if let Some(val) = tokens.get(i + 1) {
                return sanitize_slug(val);
            }
        } else if let Some(val) = tokens[i].strip_prefix("--group=") {
            return sanitize_slug(val.trim_matches('"'));
        }
    }
    "main".to_string()
}

/// Updates pinned taskbar `.lnk` files (and optional `data/shortcuts/` links) targeting `exe_path`
/// for `group_id` so Windows 11 refreshes the pinned taskbar icon without unpinning/repinning.
pub fn sync_pinned_taskbar_shortcuts(
    exe_path: &Path,
    group_id: &str,
    new_ico_path: &Path,
    extra_dir: Option<&Path>,
) -> usize {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let tb = PathBuf::from(&appdata)
            .join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
        if tb.is_dir() {
            dirs.push(tb);
        }
        let sm = PathBuf::from(&appdata).join(r"Microsoft\Windows\Start Menu\Programs");
        if sm.is_dir() && !dirs.iter().any(|d| d == &sm) {
            dirs.push(sm);
        }
    }
    if let Some(ed) = extra_dir {
        if ed.is_dir() && !dirs.iter().any(|d| d == ed) {
            dirs.push(ed.to_path_buf());
        }
    }

    let exe_norm = exe_path.to_string_lossy().to_ascii_lowercase();
    let new_ico_str = new_ico_path.to_string_lossy().to_string();
    let ico_w = to_wide_null(&new_ico_str);
    let mut updated = 0usize;

    for dir in dirs {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let lnk_path = entry.path();
            if lnk_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .as_deref()
                != Some("lnk")
            {
                continue;
            }
            let Some((raw_target, args, _work_dir, raw_icon_loc, icon_idx)) =
                read_lnk_metadata(&lnk_path)
            else {
                continue;
            };
            let target_norm = expand_env_vars(raw_target.trim()).to_ascii_lowercase();
            if target_norm != exe_norm {
                continue;
            }
            if parse_group_id_from_args(&args) != group_id {
                continue;
            }
            let cur_icon = expand_env_vars(raw_icon_loc.trim());
            if cur_icon.eq_ignore_ascii_case(&new_ico_str) && icon_idx == 0 {
                continue;
            }

            let lnk_w = to_wide_null(&lnk_path.to_string_lossy());
            unsafe {
                let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else {
                    continue;
                };
                let Ok(persist) = link.cast::<IPersistFile>() else {
                    continue;
                };
                if persist.Load(PCWSTR(lnk_w.as_ptr()), STGM_READWRITE).is_err() {
                    continue;
                }
                if link.SetIconLocation(PCWSTR(ico_w.as_ptr()), 0).is_err() {
                    continue;
                }
                if persist.Save(PCWSTR(lnk_w.as_ptr()), true).is_ok() {
                    SHChangeNotify(
                        SHCNE_UPDATEITEM,
                        SHCNF_PATHW,
                        Some(lnk_w.as_ptr() as *const _),
                        None,
                    );
                    updated += 1;
                }
            }
        }
    }
    updated
}

/// Creates a taskbar-pinnable `.lnk` shortcut for a group with a distinct `AppUserModelID`.
pub fn create_group_taskbar_lnk(
    exe_path: &Path,
    group_id: &str,
    group_name: &str,
    out_lnk_path: &Path,
    icon_path: Option<&Path>,
) -> windows::core::Result<()> {
    if let Some(parent) = out_lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let exe_w = to_wide_null(&exe_path.to_string_lossy());
        link.SetPath(PCWSTR(exe_w.as_ptr()))?;

        let args_w = to_wide_null(&format!("--group {group_id}"));
        link.SetArguments(PCWSTR(args_w.as_ptr()))?;

        let desc_w = to_wide_null(group_name);
        link.SetDescription(PCWSTR(desc_w.as_ptr()))?;

        if let Some(parent) = exe_path.parent() {
            let dir_w = to_wide_null(&parent.to_string_lossy());
            link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()))?;
        }

        let icon_src = icon_path.unwrap_or(exe_path);
        let icon_w = to_wide_null(&icon_src.to_string_lossy());
        link.SetIconLocation(PCWSTR(icon_w.as_ptr()), 0)?;

        // Set PKEY_AppUserModel_ID (VT_LPWSTR) so Windows 11 pins each group independently.
        let prop_store: IPropertyStore = link.cast()?;
        let aumid = format!("angru.group.{group_id}");
        let pv = propvariant_lpwstr(&aumid);
        prop_store.SetValue(&PKEY_APP_USER_MODEL_ID, &pv)?;
        prop_store.Commit()?;

        let persist: IPersistFile = link.cast()?;
        let out_w = to_wide_null(&out_lnk_path.to_string_lossy());
        persist.Save(PCWSTR(out_w.as_ptr()), true)?;
    }
    Ok(())
}

/// Sets `AppUserModelID`, `RelaunchCommand`, `RelaunchDisplayNameResource`, and `RelaunchIconResource`
/// (using `VT_LPWSTR` as required by Windows Shell) on the live window so right-clicking its taskbar
/// button -> "Pin to taskbar" pins this exact group & composite icon.
pub fn set_window_taskbar_identity(
    hwnd: HWND,
    exe_path: &Path,
    group_id: &str,
    group_name: &str,
    ico_path: Option<&Path>,
) {
    unsafe {
        let Ok(prop_store) = SHGetPropertyStoreForWindow::<_, IPropertyStore>(hwnd) else {
            return;
        };
        let aumid = format!("angru.group.{group_id}");
        let relaunch_cmd = format!("\"{}\" --group {}", exe_path.display(), group_id);
        let icon_res = format!("{},0", ico_path.unwrap_or(exe_path).display());

        let _ = prop_store.SetValue(&PKEY_APP_USER_MODEL_ID, &propvariant_lpwstr(&aumid));
        let _ = prop_store.SetValue(
            &PKEY_APP_USER_MODEL_RELAUNCH_COMMAND,
            &propvariant_lpwstr(&relaunch_cmd),
        );
        let _ = prop_store.SetValue(
            &PKEY_APP_USER_MODEL_RELAUNCH_DISPLAY_NAME,
            &propvariant_lpwstr(group_name),
        );
        let _ = prop_store.SetValue(
            &PKEY_APP_USER_MODEL_RELAUNCH_ICON_RESOURCE,
            &propvariant_lpwstr(&icon_res),
        );
        let _ = prop_store.Commit();
    }
}

/// Loads an `HICON` of the requested pixel size directly from a `.ico` file.
pub fn load_hicon_from_ico(ico_path: &Path, size: i32) -> Option<HICON> {
    let wide = to_wide_null(&ico_path.to_string_lossy());
    unsafe {
        let handle = LoadImageW(None, PCWSTR(wide.as_ptr()), IMAGE_ICON, size, size, LR_LOADFROMFILE)
            .ok()?;
        if handle.is_invalid() {
            None
        } else {
            Some(HICON(handle.0))
        }
    }
}

/// Opens a native Win32 file picker dialog. `filter` pairs must be double-null terminated.
pub fn pick_file_dialog(owner: HWND, filter: &[u16]) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 4096];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn) }.as_bool();
    if ok {
        let s = wide_buf_to_string(&file_buf);
        if !s.is_empty() {
            return Some(PathBuf::from(s));
        }
    }
    None
}

/// Opens a native Vista/Win11 folder picker dialog (`IFileOpenDialog`).
pub fn pick_folder_dialog(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .ok()?;
        dialog.Show(owner).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw_path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = raw_path.to_string().ok();
        CoTaskMemFree(Some(raw_path.0 as *const _));
        s.filter(|v| !v.is_empty()).map(PathBuf::from)
    }
}

pub fn app_file_filter() -> Vec<u16> {
    "Applications & Shortcuts\0*.exe;*.lnk;*.url;*.bat;*.cmd;*.msc\0All Files\0*.*\0\0"
        .encode_utf16()
        .collect()
}

pub fn icon_file_filter() -> Vec<u16> {
    "Icons & Images\0*.ico;*.png;*.jpg;*.jpeg;*.bmp;*.webp;*.exe;*.dll\0All Files\0*.*\0\0"
        .encode_utf16()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_url_file_extracts_url_and_icon() {
        let content =
            "[InternetShortcut]\r\nURL=steam://rungameid/730\r\nIconFile=C:\\Games\\cs.dll\r\nIconIndex=4\r\n";
        let (url, icon, icon_idx) = parse_url_file_contents(content);
        assert_eq!(url.as_deref(), Some("steam://rungameid/730"));
        assert_eq!(icon.as_deref(), Some("C:\\Games\\cs.dll"));
        assert_eq!(icon_idx, Some(4));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("angru_{name}_{}", generate_id()));
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    unsafe fn write_lnk(path: &Path, target: &str, icon: &str) {
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).expect("shell link");
        let target_w = to_wide_null(target);
        link.SetPath(PCWSTR(target_w.as_ptr())).expect("target");
        let icon_w = to_wide_null(icon);
        link.SetIconLocation(PCWSTR(icon_w.as_ptr()), 0).expect("icon");
        let path_w = to_wide_null(&path.to_string_lossy());
        let persist: IPersistFile = link.cast().expect("persist");
        persist.Save(PCWSTR(path_w.as_ptr()), true).expect("save");
    }

    // Loopback with a share that does not exist: even a regression stays on this PC.
    const REMOTE_ICON: &str = r"\\127.0.0.1\angru-none\x.ico";

    #[test]
    fn lnk_with_network_icon_or_target_is_not_followed() {
        let _com = crate::platform::ComGuard::init();
        let dir = temp_dir("lnk_remote");
        let exe = r"C:\Windows\System32\notepad.exe";

        let icon_lnk = dir.join("icon.lnk");
        unsafe { write_lnk(&icon_lnk, exe, REMOTE_ICON) };
        let item = resolve_dropped_path(&icon_lnk, None);
        assert_eq!(item.icon, IconSpec::Auto);
        assert!(item.target.eq_ignore_ascii_case(exe));
        assert!(crate::icons::extract_shell_icon_bgra(&icon_lnk.to_string_lossy(), 32).is_none());

        let local_lnk = dir.join("local.lnk");
        unsafe { write_lnk(&local_lnk, exe, exe) };
        let local = resolve_dropped_path(&local_lnk, None);
        assert_eq!(local.icon, IconSpec::CustomFile(exe.to_string()));
        assert!(crate::icons::extract_shell_icon_bgra(&local_lnk.to_string_lossy(), 32).is_some());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn downloaded_shortcuts_keep_the_windows_warning() {
        let _com = crate::platform::ComGuard::init();
        let dir = temp_dir("motw");
        let links = dir.join("links");
        let mark = |p: &Path, zone: u32| {
            fs::write(format!("{}:Zone.Identifier", p.display()), format!("[ZoneTransfer]\r\nZoneId={zone}\r\n"))
                .expect("mark");
        };
        let exe = r"C:\Windows\System32\notepad.exe";
        let lnk = dir.join("a.lnk");
        unsafe { write_lnk(&lnk, exe, exe) };
        mark(&lnk, 1);
        assert!(resolve_dropped_path(&lnk, Some(&links)).target.eq_ignore_ascii_case(exe));

        mark(&lnk, 3);
        let item = resolve_dropped_path(&lnk, Some(&links));
        assert!(Path::new(&item.target).starts_with(&links) && item.target.ends_with(".lnk"));
        assert!(is_marked_as_downloaded(Path::new(&item.target)));
        assert_eq!(item.arguments, "");
        assert_eq!(resolve_dropped_path(&lnk, None).target, lnk.to_string_lossy());

        let url = dir.join("b.url");
        for (address, kept) in [("file:///C:/x/evil.exe", true), ("HTTPS://example.com/", false)] {
            fs::write(&url, format!("[InternetShortcut]\r\nURL={address}\r\n")).expect("write");
            assert_eq!(resolve_dropped_path(&url, Some(&links)).target, address);
            mark(&url, 3);
            let item = resolve_dropped_path(&url, Some(&links));
            assert_eq!(item.target != address, kept, "{address}");
            assert_eq!(is_marked_as_downloaded(Path::new(&item.target)), kept);
            let _ = fs::remove_file(&url);
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn group_names_become_safe_file_names() {
        for (name, expected) in [
            ("İş", "İş.lnk"),
            ("v1.2", "v1.2.lnk"),
            (r"..\..\x", ".._.._x (g1).lnk"),
            ("C:/x?", "C__x_ (g1).lnk"),
            ("a:b", "a_b (g1).lnk"),
            ("dots. .", "dots (g1).lnk"),
            ("", "(g1).lnk"),
            ("con", "_con (g1).lnk"),
            ("COM1.txt", "_COM1.txt (g1).lnk"),
        ] {
            assert_eq!(lnk_file_name(name, "g1"), expected, "{name}");
        }
        assert!(lnk_file_name(&"x".repeat(400), "g1").len() < 120);
    }

    #[test]
    fn explorer_is_started_by_full_path() {
        let path = explorer_path();
        assert!(Path::new(&path).is_absolute() && Path::new(&path).is_file(), "{path}");
    }

    #[test]
    fn url_with_network_icon_is_not_followed() {
        let dir = temp_dir("url_remote");
        for icon in [REMOTE_ICON, "//127.0.0.1/angru-none/x.ico"] {
            let path = dir.join("a.url");
            fs::write(&path, format!("[InternetShortcut]\r\nURL=https://example.com\r\nIconFile={icon}\r\n"))
                .expect("write");
            let item = resolve_dropped_path(&path, None);
            assert_eq!(item.target, "https://example.com");
            assert_eq!(item.icon, IconSpec::Auto);
            assert!(crate::icons::extract_shell_icon_bgra(&path.to_string_lossy(), 32).is_none());
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn parse_group_id_from_args_handles_default_and_named() {
        assert_eq!(parse_group_id_from_args(""), "main");
        assert_eq!(parse_group_id_from_args("--group main"), "main");
        assert_eq!(parse_group_id_from_args("--group work"), "work");
        assert_eq!(parse_group_id_from_args("--group=my_group"), "my-group");
    }

    #[test]
    fn propvariant_lpwstr_creates_vt_lpwstr() {
        let pv = propvariant_lpwstr("ANGRU");
        let raw_vt = unsafe { pv.as_raw().Anonymous.Anonymous.vt };
        assert_eq!(raw_vt, VT_LPWSTR.0);
    }
}
