//! Recognizes network locations before the file system or the shell touches them.
//!
//! Merely checking whether `\\server\share\x.ico` exists makes Windows sign in to that server,
//! which leaks a hash of the user's password to it. A downloaded `.url` or `.lnk` can name any
//! server, so shortcuts found by a scan must be judged by their text alone.

use std::fs;
use std::path::Path;

use super::shell::expand_env_vars;

/// Shell files larger than this are not real shortcuts; their icon is not extracted.
const MAX_SHELL_FILE_BYTES: u64 = 1024 * 1024;

/// File types whose icon the shell looks up through a path stored inside the file.
const INDIRECT_ICON_EXTENSIONS: &[&str] = &[
    "lnk", "url", "website", "pif", "scf", "library-ms", "searchconnector-ms", "search-ms", "theme",
];

/// True for `\\server\share`, `//server/share`, `\\?\UNC\...`, `\\.\...`, `\??\...` and `file:`
/// URLs that are not on a drive letter, before and after environment-variable expansion.
/// Only `X:\...`-style locations are considered local among the prefixed forms.
pub fn is_remote_path(input: &str) -> bool {
    if text_is_remote(input) {
        return true;
    }
    let expanded = expand_env_vars(input);
    text_is_remote(&expanded) || text_is_remote(&expand_env_vars(&expanded))
}

fn text_is_remote(input: &str) -> bool {
    let path = normalize(input);
    let path = path.trim_matches(|c: char| c.is_whitespace() || c.is_control() || c == '"');
    if let Some(rest) = path.strip_prefix("file:") {
        return !starts_with_drive(rest.trim_start_matches('\\'));
    }
    if let Some(rest) = path.strip_prefix(r"\\?\").or_else(|| path.strip_prefix(r"\??\")) {
        return !starts_with_drive(rest);
    }
    path.starts_with(r"\\")
}

fn normalize(input: &str) -> String {
    input.replace('/', r"\").to_ascii_lowercase()
}

fn starts_with_drive(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// True if the shell could be sent to a server while it looks up the icon of `path`: the file is
/// a shortcut-like file (or a folder with a `desktop.ini`) that contains a network location.
/// Files that cannot be checked count as remote.
pub fn shell_file_mentions_remote_path(path: &Path) -> bool {
    let is_indirect = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| INDIRECT_ICON_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
    let file = if path.is_dir() {
        path.join("desktop.ini")
    } else if is_indirect {
        path.to_path_buf()
    } else {
        return false;
    };
    match fs::metadata(&file) {
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        Ok(meta) if meta.len() > MAX_SHELL_FILE_BYTES => true,
        Ok(_) => fs::read(&file).map_or(true, |bytes| bytes_mention_remote_path(&bytes)),
    }
}

/// Looks for a network location anywhere in `bytes`, stored as ANSI/UTF-8 or as UTF-16 at either
/// alignment. `.lnk` files keep the same path in several blocks, so all of them are covered.
fn bytes_mention_remote_path(bytes: &[u8]) -> bool {
    let utf16 = |skip: usize| -> String {
        let tail = bytes.get(skip..).unwrap_or(&[]);
        let units: Vec<u16> = tail
            .chunks(2)
            .filter(|c| c.len() == 2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    };
    let ansi: String = bytes.iter().map(|&b| b as char).collect();
    let remote_vars: Vec<String> = std::env::vars_os()
        .filter(|(_, value)| text_is_remote(&value.to_string_lossy()))
        .map(|(name, _)| format!("%{}%", name.to_string_lossy().to_ascii_lowercase()))
        .collect();
    [ansi, utf16(0), utf16(1)]
        .iter()
        .any(|text| text_mentions_remote(&normalize(text), &remote_vars))
}

fn text_mentions_remote(text: &str, remote_vars: &[String]) -> bool {
    if remote_vars.iter().any(|var| text.contains(var.as_str())) || text.contains(r"\??\unc\") {
        return true;
    }
    // `https://host` is a web address, not a file location; `file://host` is checked separately.
    let has_unc = text.match_indices(r"\\").any(|(i, _)| {
        !text[..i].ends_with([':', '\\']) && text_is_remote(&text[i..])
    });
    let has_file_url = text
        .match_indices("file:")
        .any(|(i, _)| text[i + 5..].starts_with('\\') && text_is_remote(&text[i..]));
    has_unc || has_file_url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_forms_are_remote() {
        for path in [
            r"\\server\share\x.ico",
            "//server/share/x.ico",
            r"\/server/share",
            r"\\?\UNC\server\share\x.ico",
            "//?/unc/server/share",
            r"\??\UNC\server\share",
            r"\\.\UNC\server\share",
            r"\\.\pipe\x",
            r"\\?\GLOBALROOT\Device\Mup\server\share",
            r"\\server@80\share\x.ico,3",
            "  \"\\\\server\\share\\x.ico\"",
            "file://server/share/x.ico",
            "file:////server/share/x.ico",
            "FILE:///%5C%5Cserver/share",
        ] {
            assert!(is_remote_path(path), "{path}");
        }
        for path in [
            r"C:\Windows\System32\imageres.dll,76",
            "C:/Icons/a.ico",
            r"\\?\C:\Icons\a.ico",
            "file:///C:/Icons/a.ico",
            r"%SystemRoot%\System32\shell32.dll",
            "https://example.com/a",
            "ms-settings:",
            "calc",
            "",
        ] {
            assert!(!is_remote_path(path), "{path}");
        }
    }

    #[test]
    fn environment_variables_are_expanded_first() {
        std::env::set_var("ANGRU_TEST_REMOTE", r"\\server\share");
        assert!(is_remote_path(r"%ANGRU_TEST_REMOTE%\x.ico"));
        assert!(bytes_mention_remote_path(br"IconFile=%angru_test_remote%\x.ico"));
    }

    #[test]
    fn file_contents_are_checked_in_every_encoding() {
        let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        for text in [
            r"IconFile=\\server\share\x.ico",
            "IconFile=//server/share/x.ico",
            r"IconFile=\\?\UNC\server\share\x.ico",
            r"IconFile=\\.\UNC\server\share\x.ico",
            "URL=file://server/share/x",
        ] {
            assert!(bytes_mention_remote_path(text.as_bytes()), "{text}");
            assert!(bytes_mention_remote_path(&utf16(text)), "utf16 {text}");
            let mut shifted = vec![b'x'];
            shifted.extend(utf16(text));
            assert!(bytes_mention_remote_path(&shifted), "shifted {text}");
        }
        for text in [
            "[InternetShortcut]\r\nURL=https://example.com/a/b\r\nIconFile=C:\\a\\x.ico\r\n",
            r"IconFile=\\?\C:\a\x.ico",
            "URL=file:///C:/a/x.html",
        ] {
            assert!(!bytes_mention_remote_path(text.as_bytes()), "{text}");
        }
    }

    #[test]
    fn folder_icon_from_desktop_ini_is_checked() {
        let dir = std::env::temp_dir().join(format!("angru_ini_{}", crate::model::generate_id()));
        fs::create_dir_all(&dir).expect("mkdir");
        assert!(!shell_file_mentions_remote_path(&dir));
        fs::write(dir.join("desktop.ini"), r"IconResource=\\server\share\x.ico,0").expect("write");
        assert!(shell_file_mentions_remote_path(&dir));
        let _ = fs::remove_dir_all(dir);
    }
}
