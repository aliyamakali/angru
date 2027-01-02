use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::Serialize;
use windows::Win32::Globalization::{
    NormalizationD, NormalizationKC, NormalizeString, NORM_FORM,
};

use super::config::{AppConfig, SortMode};
use super::group::{GroupData, ItemKind, ShortcutItem};

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// A storage problem the user has to be told about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageIssue {
    /// `path` could not be written; the previous file on disk is untouched.
    SaveFailed { path: PathBuf, error: String },
    /// A data file could not be read or parsed; the original is kept at `kept_at`.
    LoadFailed { kept_at: PathBuf },
}

#[derive(Debug, Default)]
struct IssueLog {
    pending: Vec<StorageIssue>,
    /// Issues already reported in this run, so a failing disk does not prompt on every click.
    reported: Vec<StorageIssue>,
    /// Existing files we could not read: never overwrite them in this run.
    protected: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct DataPaths {
    pub root: PathBuf,
    pub config_file: PathBuf,
    pub groups_dir: PathBuf,
    pub icons_cache_dir: PathBuf,
    pub group_icons_dir: PathBuf,
    pub desktop_cache_file: PathBuf,
    pub startmenu_cache_file: PathBuf,
    pub update_state_file: PathBuf,
    pub links_dir: PathBuf,
    pub shortcuts_dir: PathBuf,
    issues: Arc<Mutex<IssueLog>>,
}

impl DataPaths {
    pub fn resolve(override_dir: Option<PathBuf>) -> Self {
        let root = override_dir.unwrap_or_else(|| {
            let exe_dir = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(|| PathBuf::from("."));
            exe_dir.join("data")
        });
        Self::from_root(root)
    }

    pub fn from_root(root: PathBuf) -> Self {
        let cache_dir = root.join("cache");
        Self {
            config_file: root.join("config.json"),
            groups_dir: root.join("groups"),
            icons_cache_dir: cache_dir.join("icons"),
            group_icons_dir: cache_dir.join("group_icons"),
            desktop_cache_file: cache_dir.join("desktop_index.json"),
            startmenu_cache_file: cache_dir.join("startmenu_index.json"),
            update_state_file: cache_dir.join("update.json"),
            links_dir: root.join("links"),
            shortcuts_dir: root.join("shortcuts"),
            root,
            issues: Arc::default(),
        }
    }

    pub fn group_file(&self, group_id: &str) -> PathBuf {
        let safe = sanitize_slug(group_id);
        self.groups_dir.join(format!("{safe}.json"))
    }

    pub fn group_icon_file(&self, group_id: &str) -> PathBuf {
        let safe = sanitize_slug(group_id);
        self.group_icons_dir.join(format!("{safe}.ico"))
    }

    pub fn ensure_dirs(&self) -> io::Result<()> {
        let dirs = [&self.groups_dir, &self.icons_cache_dir, &self.group_icons_dir, &self.links_dir, &self.shortcuts_dir];
        for dir in dirs {
            // Asking first is cheaper than creating a folder that is there.
            if !dir.is_dir() {
                fs::create_dir_all(dir)?;
            }
        }
        Ok(())
    }

    pub fn load_config(&self) -> AppConfig {
        self.load_user_file(&self.config_file).unwrap_or_default()
    }

    pub fn save_config(&self, config: &AppConfig) -> io::Result<()> {
        self.save_user_file(&self.config_file, config)
    }

    pub fn load_group(&self, group_id: &str, default_tab_name: &str) -> GroupData {
        let safe_id = sanitize_slug(group_id);
        let path = self.group_file(&safe_id);
        let mut group: GroupData = self.load_user_file(&path).unwrap_or_else(|| {
            let display = if safe_id == "main" {
                "ANGRU".to_string()
            } else {
                safe_id.clone()
            };
            GroupData::new_with_default_tab(safe_id.clone(), display, default_tab_name.to_string())
        });
        group.id = safe_id;
        if group.id == "main" && group.name == "angru" {
            group.name = "ANGRU".to_string();
        }
        group.ensure_valid_tab(default_tab_name);
        group
    }

    pub fn save_group(&self, group: &GroupData) -> io::Result<()> {
        let path = self.group_file(&group.id);
        self.save_user_file(&path, group)
    }

    /// Returns an id for a new group that no existing group uses. Never returns `main`,
    /// the id `sanitize_slug` falls back to for names without any Latin letter or digit.
    pub fn unique_group_id(&self, name: &str, active_group_id: &str) -> String {
        let slug = sanitize_slug(name);
        let base = if slug == "main" && !name.trim().eq_ignore_ascii_case("main") {
            "group".to_string()
        } else {
            slug
        };
        let mut id = base.clone();
        let mut n = 2usize;
        while id == "main" || id == active_group_id || self.group_file(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    fn issue_log(&self) -> MutexGuard<'_, IssueLog> {
        self.issues.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn report(&self, issue: StorageIssue) {
        let mut log = self.issue_log();
        if !log.reported.contains(&issue) {
            log.reported.push(issue.clone());
            log.pending.push(issue);
        }
    }

    pub fn has_issues(&self) -> bool {
        !self.issue_log().pending.is_empty()
    }

    /// Takes the problems that have not been shown to the user yet.
    pub fn take_issues(&self) -> Vec<StorageIssue> {
        std::mem::take(&mut self.issue_log().pending)
    }

    /// Loads a config/group file. An invalid file is moved to a unique `.bak` next to it. A file
    /// that cannot be read or moved stays where it is and is protected from being overwritten.
    fn load_user_file<T: DeserializeOwned>(&self, path: &Path) -> Option<T> {
        let kept_at = match read_with_retry(path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(value) => return Some(value),
                Err(_) => {
                    let backup = unique_backup_path(path);
                    fs::rename(path, &backup).ok().map(|_| backup)
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(_) => None,
        };
        let kept_at = kept_at.unwrap_or_else(|| {
            self.issue_log().protected.push(path.to_path_buf());
            path.to_path_buf()
        });
        self.report(StorageIssue::LoadFailed { kept_at });
        None
    }

    fn save_user_file<T: Serialize>(&self, path: &Path, value: &T) -> io::Result<()> {
        let is_protected = self.issue_log().protected.iter().any(|p| p == path);
        let result = if is_protected {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the existing file could not be read, so it was not overwritten",
            ))
        } else {
            write_json_atomic(path, value)
        };
        if let Err(e) = &result {
            self.report(StorageIssue::SaveFailed {
                path: path.to_path_buf(),
                error: e.to_string(),
            });
        }
        result
    }

    pub fn list_groups(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.groups_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        let id = sanitize_slug(stem);
                        let raw_name = read_json::<GroupData>(&path)
                            .map(|g| g.name)
                            .unwrap_or_else(|| id.clone());
                        let name = if id == "main" && raw_name == "angru" {
                            "ANGRU".to_string()
                        } else {
                            raw_name
                        };
                        out.push((id, name));
                    }
                }
            }
        }
        if out.is_empty() {
            out.push(("main".to_string(), "ANGRU".to_string()));
        } else {
            out.sort_by(|a, b| a.0.cmp(&b.0));
        }
        out
    }
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec_pretty(value)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    // Unique per process and save, so two angru windows never write the same temp file.
    let tmp = path.with_extension(format!("{}-{}.tmp", std::process::id(), generate_id()));
    let result = write_synced(&tmp, &json).and_then(|_| rename_with_retry(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

const RETRY_COUNT: u32 = 10;
const RETRY_DELAY: Duration = Duration::from_millis(15);

/// Replaces `to` with `from`. Retries while another process (second window, antivirus) briefly
/// holds the target open. The target is never deleted first.
fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..RETRY_COUNT {
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        std::thread::sleep(RETRY_DELAY);
    }
    fs::rename(from, to)
}

fn read_with_retry(path: &Path) -> io::Result<Vec<u8>> {
    for _ in 0..RETRY_COUNT {
        match fs::read(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => std::thread::sleep(RETRY_DELAY),
            done => return done,
        }
    }
    fs::read(path)
}

/// `main.json` -> `main.json.<id>.bak`, never an existing file.
fn unique_backup_path(path: &Path) -> PathBuf {
    loop {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.bak", generate_id()));
        let candidate = path.with_file_name(name);
        if !candidate.exists() {
            return candidate;
        }
    }
}

pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn generate_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}", nanos & 0xFFFF_FFFF_FFFF, seq)
}

pub fn sanitize_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let mapped = match ch {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' | 'I' | 'i' => 'i',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' => 'u',
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            '-' | '_' | ' ' => '-',
            _ => continue,
        };
        if mapped == '-' && (out.is_empty() || out.ends_with('-')) {
            continue;
        }
        out.push(mapped);
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "main".to_string()
    } else {
        out
    }
}

/// Fast search normalizer with Turkish casing & diacritic folding.
pub fn normalize_for_search(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'İ' | 'I' | 'ı' | 'i' => out.push('i'),
            'Ş' | 'ş' => out.push('s'),
            'Ğ' | 'ğ' => out.push('g'),
            'Ü' | 'ü' => out.push('u'),
            'Ö' | 'ö' => out.push('o'),
            'Ç' | 'ç' => out.push('c'),
            c => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

pub struct GroupedSection {
    pub label: String,
    pub item_indices: Vec<usize>,
}

/// Filters `items` by `query` (prefix, middle-word, substring, and multi-token matching) and sorts by `sort`.
/// Folds a name or query for searching, so accents and similar marks can be typed or left out.
/// Marks that make a different word (Japanese dakuten, Hindi vowel signs) are kept. Only used
/// while searching; `normalize_for_search` stays in charge of sorting and duplicate checks.
pub fn fold_for_search(input: &str) -> String {
    if input.is_ascii() {
        return input.to_ascii_lowercase();
    }
    // Compatibility composition also unifies full-width and half-width forms.
    let composed = normalize_string(NormalizationKC, input);
    let mut out = String::with_capacity(composed.len());
    let mut plain = [0u8; 4];
    for ch in composed.chars() {
        let decomposed = match ch {
            // Latin, Greek and Cyrillic letters: split off their marks.
            '\u{00C0}'..='\u{024F}' | '\u{0370}'..='\u{04FF}' | '\u{1E00}'..='\u{1FFF}' => {
                normalize_string(NormalizationD, ch.encode_utf8(&mut plain))
            }
            _ => ch.to_string(),
        };
        for c in decomposed.chars().flat_map(char::to_lowercase) {
            match c {
                // Combining marks, Arabic vowel signs and tatweel, Hindi nukta.
                '\u{0300}'..='\u{036F}'
                | '\u{0640}'
                | '\u{064B}'..='\u{065F}'
                | '\u{0670}'
                | '\u{093C}' => {}
                // Letters whose mark is part of the shape.
                'ı' => out.push('i'),
                'ł' => out.push('l'),
                'ø' => out.push('o'),
                'đ' | 'ð' => out.push('d'),
                'ħ' => out.push('h'),
                'þ' => out.push_str("th"),
                'ß' => out.push_str("ss"),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                'ς' => out.push('σ'),
                'ґ' => out.push('г'),
                // Alef with madda, hamza or wasla.
                '\u{0622}' | '\u{0623}' | '\u{0625}' | '\u{0671}' => out.push('\u{0627}'),
                // Hindi letters that contain a nukta.
                '\u{0929}' => out.push('\u{0928}'),
                '\u{0931}' => out.push('\u{0930}'),
                '\u{0934}' => out.push('\u{0933}'),
                // Katakana to hiragana.
                '\u{30A1}'..='\u{30F6}' => {
                    out.push(char::from_u32(c as u32 - 0x60).unwrap_or(c));
                }
                c => out.push(c),
            }
        }
    }
    out
}

/// Unicode normalization by Windows. Returns the input unchanged if Windows rejects it.
fn normalize_string(form: NORM_FORM, input: &str) -> String {
    let wide: Vec<u16> = input.encode_utf16().collect();
    if wide.is_empty() {
        return String::new();
    }
    // Large enough for every form, which grows a UTF-16 text at most 18 times.
    let mut buf = vec![0u16; wide.len() * 18];
    let len = unsafe { NormalizeString(form, &wide, Some(&mut buf)) };
    if len <= 0 {
        return input.to_string();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

pub fn filter_and_sort_indices(
    items: &[ShortcutItem],
    query: &str,
    sort: SortMode,
) -> Vec<usize> {
    let norm_q = fold_for_search(query.trim());
    let tokens: Vec<&str> = norm_q.split_whitespace().collect();
    let mut matched: Vec<(usize, i32)> = Vec::with_capacity(items.len());

    for (idx, item) in items.iter().enumerate() {
        if norm_q.is_empty() {
            matched.push((idx, 0));
            continue;
        }
        let norm_name = fold_for_search(&item.name);
        if norm_name.starts_with(&norm_q) {
            matched.push((idx, 0));
        } else if norm_name
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| !word.is_empty() && word.starts_with(&norm_q))
        {
            matched.push((idx, 1));
        } else if norm_name.contains(&norm_q) {
            matched.push((idx, 2));
        } else if tokens.len() > 1 && tokens.iter().all(|t| norm_name.contains(t)) {
            matched.push((idx, 3));
        } else {
            let norm_group = fold_for_search(&item.subgroup);
            let norm_target = fold_for_search(&item.target);
            if tokens
                .iter()
                .all(|t| norm_name.contains(t) || norm_group.contains(t) || norm_target.contains(t))
            {
                matched.push((idx, 4));
            }
        }
    }

    match sort {
        SortMode::Manual => {
            matched.sort_by(|&(ai, asc), &(bi, bsc)| {
                asc.cmp(&bsc)
                    .then_with(|| items[bi].pinned.cmp(&items[ai].pinned))
                    .then_with(|| ai.cmp(&bi))
            });
        }
        SortMode::MostRecent => {
            matched.sort_by(|&(ai, asc), &(bi, bsc)| {
                asc.cmp(&bsc)
                    .then_with(|| items[bi].pinned.cmp(&items[ai].pinned))
                    .then_with(|| items[bi].last_used.cmp(&items[ai].last_used))
                    .then_with(|| items[bi].use_count.cmp(&items[ai].use_count))
                    .then_with(|| {
                        normalize_for_search(&items[ai].name)
                            .cmp(&normalize_for_search(&items[bi].name))
                    })
            });
        }
        SortMode::Alphabetical | SortMode::Grouped => {
            matched.sort_by(|&(ai, asc), &(bi, bsc)| {
                asc.cmp(&bsc)
                    .then_with(|| items[bi].pinned.cmp(&items[ai].pinned))
                    .then_with(|| {
                        normalize_for_search(&items[ai].name)
                            .cmp(&normalize_for_search(&items[bi].name))
                    })
            });
        }
    }

    matched.into_iter().map(|(idx, _)| idx).collect()
}

/// Moves an item from `from_idx` to `to_idx`, adopting the destination slot's `pinned` state.
pub fn reorder_item(items: &mut Vec<ShortcutItem>, from_idx: usize, to_idx: usize) -> bool {
    if from_idx == to_idx || from_idx >= items.len() || to_idx >= items.len() {
        return false;
    }
    let dst_pinned = items[to_idx].pinned;
    let mut moved = items.remove(from_idx);
    moved.pinned = dst_pinned;
    items.insert(to_idx, moved);
    true
}

/// Groups filtered indices by pinned tier and explicit `subgroup`, falling back to localized labels.
pub fn build_grouped_sections(
    items: &[ShortcutItem],
    indices: &[usize],
    pinned_label: &str,
    apps_label: &str,
    folders_label: &str,
    other_label: &str,
) -> Vec<GroupedSection> {
    let mut map: BTreeMap<(u8, String), Vec<usize>> = BTreeMap::new();
    for &idx in indices {
        let item = &items[idx];
        let trimmed = item.subgroup.trim();
        let key = if item.pinned {
            (0u8, pinned_label.to_string())
        } else if !trimmed.is_empty() {
            (1u8, trimmed.to_string())
        } else {
            match item.kind {
                ItemKind::App => (2u8, apps_label.to_string()),
                ItemKind::Folder => (3u8, folders_label.to_string()),
                ItemKind::Url => (4u8, other_label.to_string()),
            }
        };
        map.entry(key).or_default().push(idx);
    }

    map.into_iter()
        .map(|((_, label), item_indices)| GroupedSection {
            label,
            item_indices,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_slug_handles_turkish_and_symbols() {
        assert_eq!(sanitize_slug("Çalışma Grubu! #1"), "calisma-grubu-1");
        assert_eq!(sanitize_slug("   ---   "), "main");
        assert_eq!(sanitize_slug("İstanbul Oyunlar"), "istanbul-oyunlar");
    }

    fn temp_paths() -> DataPaths {
        let root = std::env::temp_dir().join(format!("angru_test_{}", generate_id()));
        let paths = DataPaths::from_root(root);
        paths.ensure_dirs().expect("mkdir");
        paths
    }

    fn group_with_item(id: &str) -> GroupData {
        let mut group = GroupData::new_with_default_tab(id.into(), id.into(), "Apps".into());
        group.tabs[0].items.push(ShortcutItem::default());
        group
    }

    #[test]
    fn new_group_id_never_reuses_an_existing_group() {
        let paths = temp_paths();
        paths.save_group(&group_with_item("main")).expect("save");
        paths.save_group(&group_with_item("work")).expect("save");

        assert_eq!(paths.unique_group_id("Oyunlar", "main"), "oyunlar");
        assert_eq!(paths.unique_group_id("Work", "main"), "work-2");
        assert_eq!(paths.unique_group_id("Main", "work"), "main-2");
        // An open group that was never saved is taken as well.
        assert_eq!(paths.unique_group_id("Open", "open"), "open-2");

        for (name, expected) in [("Игры", "group"), ("ゲーム", "group-2"), ("ألعاب", "group-3")] {
            let id = paths.unique_group_id(name, "main");
            assert_eq!(id, expected);
            paths.save_group(&group_with_item(&id)).expect("save");
        }
        assert_eq!(paths.load_group("main", "T").tabs[0].items.len(), 1);
        assert_eq!(paths.load_group("work", "T").tabs[0].items.len(), 1);

        // `main` stays reserved even before its file exists.
        let empty = temp_paths();
        assert_eq!(empty.unique_group_id("main", "work"), "main-2");
        let _ = fs::remove_dir_all(&paths.root);
        let _ = fs::remove_dir_all(&empty.root);
    }

    #[test]
    fn invalid_files_are_backed_up_and_reported() {
        let paths = temp_paths();
        let file = paths.group_file("main");
        for content in ["{ first broken", "{ second broken"] {
            fs::write(&file, content).expect("write");
            let group = paths.load_group("main", "T");
            paths.save_group(&group).expect("save defaults");
            let issues = paths.take_issues();
            let [StorageIssue::LoadFailed { kept_at }] = issues.as_slice() else {
                panic!("expected one load issue, got {issues:?}");
            };
            assert_eq!(fs::read_to_string(kept_at).expect("backup"), content);
        }
        let backups = fs::read_dir(&paths.groups_dir)
            .expect("read dir")
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
            .count();
        assert_eq!(backups, 2);
        assert_eq!(paths.list_groups().len(), 1);

        fs::write(&paths.config_file, "").expect("write");
        let _ = paths.load_config();
        assert_eq!(paths.take_issues().len(), 1);
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn unreadable_file_is_never_overwritten() {
        use std::os::windows::fs::OpenOptionsExt;
        let paths = temp_paths();
        paths.save_group(&group_with_item("main")).expect("save");
        let file = paths.group_file("main");
        let original = fs::read(&file).expect("read");

        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&file).expect("lock");
        let group = paths.load_group("main", "T");
        assert_eq!(paths.take_issues(), vec![StorageIssue::LoadFailed { kept_at: file.clone() }]);
        drop(lock);

        assert!(paths.save_group(&group).is_err());
        assert!(paths.save_group(&group).is_err());
        assert_eq!(paths.take_issues().len(), 1, "same save error is reported once");
        assert_eq!(fs::read(&file).expect("read"), original);
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn concurrent_saves_never_leave_a_broken_file() {
        let paths = temp_paths();
        let file = paths.config_file.clone();
        let writers: Vec<_> = (0..2)
            .map(|t| {
                let file = file.clone();
                std::thread::spawn(move || {
                    let value = vec!["abc".repeat(20); 50 + t * 400];
                    for _ in 0..100 {
                        // Losing a race may fail the save, but must never damage the file.
                        let _ = write_json_atomic(&file, &value);
                    }
                })
            })
            .collect();
        while writers.iter().any(|w| !w.is_finished()) {
            if let Ok(bytes) = fs::read(&file) {
                serde_json::from_slice::<Vec<String>>(&bytes).expect("complete JSON");
            }
        }
        for w in writers {
            w.join().expect("writer");
        }
        assert!(read_json::<Vec<String>>(&file).is_some());
        let leftovers = fs::read_dir(&paths.root)
            .expect("read dir")
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "tmp"))
            .count();
        assert_eq!(leftovers, 0);
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn search_normalization_turkish() {
        assert_eq!(normalize_for_search("İSTANBUL"), "istanbul");
        assert_eq!(normalize_for_search("Işık"), "isik");
        assert_eq!(normalize_for_search("ÇÖP KUTUSU"), "cop kutusu");
    }

    #[test]
    fn mru_and_search_sorting() {
        let items = vec![
            ShortcutItem {
                id: "1".into(),
                name: "Alpha".into(),
                target: "a.exe".into(),
                last_used: 10,
                use_count: 1,
                ..Default::default()
            },
            ShortcutItem {
                id: "2".into(),
                name: "Beta App".into(),
                target: "b.exe".into(),
                last_used: 500,
                use_count: 3,
                ..Default::default()
            },
            ShortcutItem {
                id: "3".into(),
                name: "İşlem".into(),
                target: "c.exe".into(),
                last_used: 100,
                use_count: 2,
                ..Default::default()
            },
        ];

        let mru = filter_and_sort_indices(&items, "", SortMode::MostRecent);
        assert_eq!(mru, vec![1, 2, 0]);

        let alpha = filter_and_sort_indices(&items, "", SortMode::Alphabetical);
        assert_eq!(alpha, vec![0, 1, 2]);

        let search_tr = filter_and_sort_indices(&items, "islem", SortMode::Manual);
        assert_eq!(search_tr, vec![2]);
    }

    #[test]
    fn group_json_roundtrip_and_grouped_sections() {
        let temp = std::env::temp_dir().join(format!("angru_test_{}", generate_id()));
        let paths = DataPaths::from_root(temp.clone());
        let mut group = GroupData::new_with_default_tab("work".into(), "Work".into(), "Apps".into());
        group.tabs[0].items.push(ShortcutItem {
            id: "x1".into(),
            name: "Code".into(),
            target: "code.exe".into(),
            subgroup: "Dev".into(),
            kind: ItemKind::App,
            ..Default::default()
        });
        group.tabs[0].items.push(ShortcutItem {
            id: "x2".into(),
            name: "Docs".into(),
            target: "C:\\Docs".into(),
            kind: ItemKind::Folder,
            ..Default::default()
        });

        paths.save_group(&group).expect("save group");
        let loaded = paths.load_group("work", "General");
        assert_eq!(loaded.name, "Work");
        assert_eq!(loaded.tabs[0].items.len(), 2);

        let sections = build_grouped_sections(
            &loaded.tabs[0].items,
            &[0, 1],
            "Pinned",
            "Apps",
            "Folders",
            "Other",
        );
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].label, "Dev");
        assert_eq!(sections[1].label, "Folders");

        let _ = fs::remove_dir_all(temp);
    }

    #[test]
    fn pinned_items_always_sort_first() {
        let items = vec![
            ShortcutItem {
                id: "1".into(),
                name: "Zebra".into(),
                target: "z.exe".into(),
                pinned: true,
                last_used: 1,
                ..Default::default()
            },
            ShortcutItem {
                id: "2".into(),
                name: "Alpha".into(),
                target: "a.exe".into(),
                pinned: false,
                last_used: 999,
                ..Default::default()
            },
        ];
        assert_eq!(filter_and_sort_indices(&items, "", SortMode::Manual), vec![0, 1]);
        assert_eq!(filter_and_sort_indices(&items, "", SortMode::MostRecent), vec![0, 1]);
        assert_eq!(filter_and_sort_indices(&items, "", SortMode::Alphabetical), vec![0, 1]);
        let sections = build_grouped_sections(&items, &[0, 1], "Pinned", "Apps", "Folders", "Other");
        assert_eq!(sections[0].label, "Pinned");
        assert_eq!(sections[0].item_indices, vec![0]);
    }

    #[test]
    fn search_works_with_and_without_marks_in_every_language() {
        let finds = |name: &str, query: &str| {
            let item = ShortcutItem { name: name.into(), ..Default::default() };
            !filter_and_sort_indices(&[item], query, SortMode::Manual).is_empty()
        };
        for (name, queries) in [
            ("Çöp Kutusu", &["cop", "çöp", "ÇÖP", "KUTU"][..]),
            ("Işık İzmir", &["isik", "ışık", "İZMİR", "izmir"]),
            ("Cafe", &["café", "cafe\u{301}"]),
            ("Café", &["cafe", "CAFÉ", "cafe\u{301}"]),
            ("Cafe\u{301}", &["cafe", "café"]),
            ("Œuvres françaises", &["oeuvres", "œuvre", "francaises"]),
            ("Straße Übersicht", &["strasse", "straße", "STRAẞE", "ubersicht"]),
            ("Año Configuración", &["ano", "año", "configuracion"]),
            ("Coração", &["coracao", "coração"]),
            ("Città Perché", &["citta", "perche"]),
            ("Coördinatie", &["coordinatie"]),
            ("Łódź Książka", &["lodz", "łódź", "ksiazka"]),
            ("Søk Æble Đà Nẵng", &["sok", "aeble", "da nang"]),
            ("Ёлка Мой", &["елка", "ёлка", "мой", "мои"]),
            ("Їжа Ґанок", &["іжа", "їжа", "ганок"]),
            ("\u{0623}\u{064E}\u{0644}\u{0639}\u{0640}\u{0627}\u{0628}", &["\u{0627}\u{0644}\u{0639}\u{0627}\u{0628}", "\u{0623}\u{0644}\u{0639}\u{0627}\u{0628}"]),
            ("\u{0622}\u{0648}\u{0627}\u{0632}", &["\u{0627}\u{0648}\u{0627}\u{0632}"]),
            ("ゲーム ＡＢＣ", &["げーむ", "ｹﾞｰﾑ", "abc"]),
            ("ひらがな", &["ヒラガナ"]),
            ("한글", &["한글", "한", "\u{1112}\u{1161}\u{11AB}"]),
            ("微信２", &["微信2", "信"]),
            ("\u{095E}\u{093C}\u{093E}\u{0907}\u{0932}", &["\u{092B}\u{093E}\u{0907}\u{0932}"]),
            ("\u{092B}\u{093C}\u{094B}\u{0928}", &["\u{092B}\u{094B}\u{0928}", "\u{095E}\u{094B}\u{0928}"]),
            ("Tetapan Fail", &["tetapan", "FAIL"]),
        ] {
            for query in queries {
                assert!(finds(name, query), "{query} should find {name}");
            }
        }
        for (name, query) in [
            ("ゲーム", "ケーム"),
            ("はし", "ばし"),
            ("한글", "하"),
            ("\u{0915}\u{093F}\u{0924}\u{093E}\u{092C}", "\u{0915}\u{0924}\u{093E}\u{092C}"),
            ("Сыр", "сир"),
            ("Café", "cafi"),
            ("微信", "信微"),
        ] {
            assert!(!finds(name, query), "{query} should not find {name}");
        }
    }

    #[test]
    fn names_that_start_with_the_query_still_come_first() {
        let named = |name: &str| ShortcutItem { name: name.into(), ..Default::default() };
        let items = [named("Le Café"), named("Decafé"), named("Café Player")];
        assert_eq!(filter_and_sort_indices(&items, "cafe", SortMode::Manual), vec![2, 0, 1]);
    }

    #[test]
    fn search_middle_word_and_multi_token() {
        let items = vec![
            ShortcutItem {
                id: "1".into(),
                name: "AI Research Center".into(),
                target: "ai.exe".into(),
                ..Default::default()
            },
            ShortcutItem {
                id: "2".into(),
                name: "Hız Testi".into(),
                target: "speed.bat".into(),
                ..Default::default()
            },
            ShortcutItem {
                id: "3".into(),
                name: "Kota Göstergesi".into(),
                target: "quota.exe".into(),
                ..Default::default()
            },
        ];

        assert_eq!(filter_and_sort_indices(&items, "research", SortMode::Manual), vec![0]);
        assert_eq!(filter_and_sort_indices(&items, "testi", SortMode::Manual), vec![1]);
        assert_eq!(filter_and_sort_indices(&items, "goster", SortMode::Manual), vec![2]);
        assert_eq!(filter_and_sort_indices(&items, "göster", SortMode::Manual), vec![2]);
        assert_eq!(filter_and_sort_indices(&items, "ai center", SortMode::Manual), vec![0]);
        assert_eq!(filter_and_sort_indices(&items, "center ai", SortMode::Manual), vec![0]);
    }

    #[test]
    fn reorder_item_moves_forward_and_backward() {
        let mk = |id: &str, pinned: bool| ShortcutItem {
            id: id.into(),
            name: id.into(),
            pinned,
            ..Default::default()
        };
        let mut items = vec![mk("a", true), mk("b", false), mk("c", false)];
        assert!(reorder_item(&mut items, 2, 0));
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["c", "a", "b"]);
        assert!(items[0].pinned);

        assert!(reorder_item(&mut items, 0, 2));
        let ids2: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids2, vec!["a", "b", "c"]);
        assert!(!items[2].pinned);
        assert!(!reorder_item(&mut items, 1, 1));
    }
}
