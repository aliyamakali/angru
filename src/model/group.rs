use serde::{Deserialize, Serialize};

use super::config::{AppConfig, SortMode, TileSize, ViewMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    #[default]
    App,
    Folder,
    Url,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum IconSpec {
    #[default]
    Auto,
    CustomFile(String),
    Emoji(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutItem {
    pub id: String,
    pub name: String,
    pub target: String,
    pub arguments: String,
    pub working_dir: String,
    pub kind: ItemKind,
    pub icon: IconSpec,
    pub subgroup: String,
    pub pinned: bool,
    pub use_count: u64,
    pub last_used: u64,
}

impl Default for ShortcutItem {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            target: String::new(),
            arguments: String::new(),
            working_dir: String::new(),
            kind: ItemKind::App,
            icon: IconSpec::Auto,
            subgroup: String::new(),
            pinned: false,
            use_count: 0,
            last_used: 0,
        }
    }
}

impl ShortcutItem {
    /// Returns a stable cache key for `.bgra` icon files.
    /// `v3:` prefix refreshes older caches after multi-frame ICO & indexed DLL icon fixes.
    pub fn icon_cache_key(&self) -> Option<String> {
        match &self.icon {
            IconSpec::Auto => {
                if self.target.is_empty() {
                    None
                } else {
                    Some(format!("v3:auto:{}", self.target.to_lowercase()))
                }
            }
            IconSpec::CustomFile(path) => {
                if path.is_empty() {
                    Some(format!("v3:auto:{}", self.target.to_lowercase()))
                } else {
                    Some(format!("v3:custom:{}", path.to_lowercase()))
                }
            }
            IconSpec::Emoji(_) => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TabData {
    pub id: String,
    pub name: String,
    pub emoji: Option<String>,
    pub view_mode: Option<ViewMode>,
    pub tile_size: Option<TileSize>,
    pub sort_mode: Option<SortMode>,
    pub show_search: Option<bool>,
    /// The user hid this tab. Everything in it is kept.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    pub items: Vec<ShortcutItem>,
}

impl TabData {
    /// The name with its emoji, as shown on the tab.
    pub fn label(&self) -> String {
        match &self.emoji {
            Some(em) if !em.trim().is_empty() => format!("{} {}", em.trim(), self.name),
            _ => self.name.clone(),
        }
    }
}

impl Default for TabData {
    fn default() -> Self {
        Self {
            id: "general".to_string(),
            name: "General".to_string(),
            emoji: None,
            view_mode: None,
            tile_size: None,
            sort_mode: None,
            show_search: None,
            hidden: false,
            items: Vec::new(),
        }
    }
}

pub const TAB_ID_DESKTOP: &str = "__desktop__";
pub const TAB_ID_START_MENU: &str = "__start_menu__";

/// The parts of a group's window the user can turn on and off. Hiding a part changes only this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sections {
    /// All of the user's own tabs.
    pub groups: bool,
    pub desktop: bool,
    pub start_menu: bool,
}

impl Default for Sections {
    fn default() -> Self {
        Self { groups: true, desktop: true, start_menu: true }
    }
}

impl Sections {
    pub fn any(self) -> bool {
        self.groups || self.desktop || self.start_menu
    }

    /// A window without any part would be empty, so a file with all three off shows the groups.
    fn or_groups(self) -> Self {
        Self { groups: self.groups || !self.any(), ..self }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupData {
    pub id: String,
    pub name: String,
    pub icon_emoji: Option<String>,
    pub active_tab_index: usize,
    pub active_tab_id: Option<String>,
    pub tab_order: Vec<String>,
    pub tabs: Vec<TabData>,
    /// `None` until the user changes the sections of this group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sections: Option<Sections>,
}

impl Default for GroupData {
    fn default() -> Self {
        Self {
            id: "main".to_string(),
            name: "ANGRU".to_string(),
            icon_emoji: None,
            active_tab_index: 0,
            active_tab_id: None,
            tab_order: Vec::new(),
            tabs: vec![TabData::default()],
            sections: None,
        }
    }
}

impl GroupData {
    pub fn new_with_default_tab(id: String, name: String, tab_name: String) -> Self {
        Self {
            id,
            name,
            icon_emoji: None,
            active_tab_index: 0,
            active_tab_id: None,
            tab_order: Vec::new(),
            tabs: vec![TabData {
                id: "general".to_string(),
                name: tab_name,
                emoji: None,
                view_mode: None,
                tile_size: None,
                sort_mode: None,
                show_search: None,
                hidden: false,
                items: Vec::new(),
            }],
            sections: None,
        }
    }

    /// The parts this group's window shows. At least one is on.
    pub fn visible_sections(&self, config: &AppConfig) -> Sections {
        self.sections
            .unwrap_or(Sections {
                groups: true,
                desktop: config.show_desktop_tab,
                start_menu: config.show_start_menu_tab,
            })
            .or_groups()
    }

    /// The user's own tabs that are not hidden, in order.
    pub fn visible_own_tabs(&self) -> Vec<String> {
        if !self.sections.map_or(true, |s| s.or_groups().groups) {
            return Vec::new();
        }
        let shown = |id: &String| self.tabs.iter().any(|t| &t.id == id && !t.hidden);
        self.full_tab_order().into_iter().filter(shown).collect()
    }

    /// False if the switches would leave the window empty.
    pub fn has_visible_tab(&self, show: Sections) -> bool {
        show.desktop || show.start_menu || (show.groups && self.tabs.iter().any(|t| !t.hidden))
    }

    /// The tab a window opens with: the last used one, or the first visible one if that is hidden.
    pub fn start_tab_id(&self, show: Sections) -> String {
        let visible = self.ordered_tab_ids(show);
        let is_visible = |id: &str| visible.iter().any(|v| v == id);
        let exists = |id: &str| self.full_tab_order().iter().any(|v| v == id);
        let last = match self.active_tab_id.as_deref() {
            Some(id) if exists(id) => Some(id),
            _ => self.tabs.get(self.active_tab_index).map(|t| t.id.as_str()),
        };
        match last.filter(|id| is_visible(id)) {
            Some(id) => id.to_string(),
            None => visible.into_iter().next().unwrap_or_default(),
        }
    }

    /// The tab to show after `gone` was hidden or deleted: the next one in `before`, the visible
    /// tabs until then, or the previous one if it was the last.
    pub fn neighbor_tab_id(before: &[String], gone: &str) -> Option<String> {
        let pos = before.iter().position(|id| id == gone)?;
        before.get(pos + 1).or_else(|| before.get(pos.checked_sub(1)?)).cloned()
    }

    /// Hides one tab, which may be Desktop or Start Menu. Returns false, and changes nothing, if
    /// it is not visible or the only visible one.
    pub fn hide_tab(&mut self, id: &str, config: &AppConfig) -> bool {
        let mut show = self.visible_sections(config);
        let visible = self.ordered_tab_ids(show);
        if visible.len() < 2 || !visible.iter().any(|v| v == id) {
            return false;
        }
        match id {
            TAB_ID_DESKTOP => show.desktop = false,
            TAB_ID_START_MENU => show.start_menu = false,
            _ => {
                self.tabs.iter_mut().filter(|t| t.id == id).for_each(|t| t.hidden = true);
                return true;
            }
        }
        self.sections = Some(show);
        true
    }

    /// Deletes one of the user's own tabs. The last one cannot be deleted.
    pub fn delete_tab(&mut self, id: &str, config: &AppConfig) -> bool {
        let pos = self.tabs.iter().position(|t| t.id == id);
        let Some(pos) = pos.filter(|_| self.tabs.len() > 1) else {
            return false;
        };
        self.tabs.remove(pos);
        self.tab_order.retain(|x| x != id);
        if pos < self.active_tab_index {
            self.active_tab_index -= 1;
        }
        self.active_tab_index = self.active_tab_index.min(self.tabs.len() - 1);
        self.keep_one_visible(config);
        true
    }

    /// Turns the user's own tabs on, and shows one of them if all are hidden.
    pub fn show_own_tabs(&mut self, config: &AppConfig) {
        self.sections = Some(Sections { groups: true, ..self.visible_sections(config) });
        if self.visible_own_tabs().is_empty() {
            let idx = self.active_tab_index.min(self.tabs.len().saturating_sub(1));
            if let Some(tab) = self.tabs.get_mut(idx) {
                tab.hidden = false;
            }
        }
    }

    /// Shows the first own tab if nothing else is visible, e.g. in a file edited by hand.
    pub fn keep_one_visible(&mut self, config: &AppConfig) {
        let show = self.visible_sections(config);
        if !self.has_visible_tab(show) {
            let first = self.ordered_tab_ids(show);
            self.tabs.iter_mut().filter(|t| first.contains(&t.id)).for_each(|t| t.hidden = false);
        }
    }

    /// Takes over what changed from `old` to `new` in Settings: hidden sections and tabs, tab
    /// names and deleted tabs. Everything else, such as shortcuts, stays as it is here.
    pub fn apply_tab_edits(&mut self, old: &GroupData, new: &GroupData, config: &AppConfig) {
        self.sections = new.sections;
        for tab in &mut self.tabs {
            if let Some(src) = new.tabs.iter().find(|t| t.id == tab.id) {
                tab.hidden = src.hidden;
                tab.name.clone_from(&src.name);
                tab.emoji.clone_from(&src.emoji);
            }
        }
        for gone in old.tabs.iter().filter(|o| new.tabs.iter().all(|n| n.id != o.id)) {
            self.delete_tab(&gone.id, config);
        }
        self.keep_one_visible(config);
    }

    /// Whether `apply_tab_edits` would change anything.
    pub fn has_tab_edits(&self, new: &GroupData, config: &AppConfig) -> bool {
        let look = |g: &GroupData| {
            let tabs: Vec<_> =
                g.tabs.iter().map(|t| (t.id.clone(), t.name.clone(), t.emoji.clone(), t.hidden)).collect();
            (g.visible_sections(config), tabs)
        };
        look(self) != look(new)
    }

    /// All tab IDs in the user's saved order, hidden ones included.
    fn full_tab_order(&self) -> Vec<String> {
        let known = |id: &str| {
            id == TAB_ID_DESKTOP || id == TAB_ID_START_MENU || self.tabs.iter().any(|t| t.id == id)
        };
        let own = self.tabs.iter().map(|t| t.id.as_str());
        let mut out: Vec<String> = Vec::with_capacity(self.tabs.len() + 2);
        for id in self.tab_order.iter().map(String::as_str).filter(|id| known(id)).chain(own).chain([TAB_ID_DESKTOP, TAB_ID_START_MENU]) {
            if !out.iter().any(|x| x == id) {
                out.push(id.to_string());
            }
        }
        out
    }

    /// Returns visible tab IDs in the user's saved order. Never empty for a group with a tab: if
    /// a file has everything hidden, the first own tab is shown.
    pub fn ordered_tab_ids(&self, show: Sections) -> Vec<String> {
        let mut out = self.full_tab_order();
        let own = |id: &String| self.tabs.iter().find(|t| &t.id == id);
        if !self.has_visible_tab(show) {
            out.retain(|id| own(id).is_some());
            out.truncate(1);
            return out;
        }
        out.retain(|id| match id.as_str() {
            TAB_ID_DESKTOP => show.desktop,
            TAB_ID_START_MENU => show.start_menu,
            _ => show.groups && own(id).is_some_and(|t| !t.hidden),
        });
        out
    }

    /// Moves tab `from_id` to the position of `to_id` in the persisted tab order. Hidden tabs keep
    /// their place in it.
    pub fn reorder_tab_by_id(&mut self, from_id: &str, to_id: &str) -> bool {
        let mut order = self.full_tab_order();
        let Some(from_idx) = order.iter().position(|id| id == from_id) else {
            return false;
        };
        let Some(to_idx) = order.iter().position(|id| id == to_id) else {
            return false;
        };
        if from_idx == to_idx {
            return false;
        }
        let moved = order.remove(from_idx);
        order.insert(to_idx, moved);
        self.tab_order = order;
        true
    }

    pub fn ensure_valid_tab(&mut self, fallback_tab_name: &str) {
        if self.tabs.is_empty() {
            self.tabs.push(TabData {
                id: "general".to_string(),
                name: fallback_tab_name.to_string(),
                emoji: None,
                view_mode: None,
                tile_size: None,
                sort_mode: None,
                show_search: None,
                hidden: false,
                items: Vec::new(),
            });
            self.active_tab_index = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_order_and_active_tab_id_roundtrip() {
        let mut g = GroupData::new_with_default_tab(
            "main".to_string(),
            "ANGRU".to_string(),
            "Genel".to_string(),
        );
        g.tabs.push(TabData {
            id: "work".to_string(),
            name: "Work".to_string(),
            ..Default::default()
        });
        assert_eq!(
            g.ordered_tab_ids(Sections::default()),
            vec!["general", "work", TAB_ID_DESKTOP, TAB_ID_START_MENU]
        );
        assert!(g.reorder_tab_by_id(TAB_ID_START_MENU, "general"));
        assert_eq!(
            g.ordered_tab_ids(Sections::default()),
            vec![TAB_ID_START_MENU, "general", "work", TAB_ID_DESKTOP]
        );
        g.active_tab_id = Some(TAB_ID_START_MENU.to_string());
        let json = serde_json::to_string(&g).expect("serialize");
        let parsed: GroupData = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.active_tab_id.as_deref(), Some(TAB_ID_START_MENU));
        assert_eq!(
            parsed.ordered_tab_ids(Sections::default()),
            vec![TAB_ID_START_MENU, "general", "work", TAB_ID_DESKTOP]
        );
    }

    fn two_tabs() -> GroupData {
        let mut g = GroupData::new_with_default_tab("main".into(), "ANGRU".into(), "Genel".into());
        g.tabs.push(TabData { id: "work".into(), name: "Work".into(), ..Default::default() });
        g.tab_order = [TAB_ID_DESKTOP, "work", TAB_ID_START_MENU, "general"].map(String::from).into();
        g
    }

    #[test]
    fn every_combination_of_sections() {
        let config = AppConfig::default();
        let mut g = two_tabs();
        for bits in 0..8u8 {
            let set = Sections { groups: bits & 1 != 0, desktop: bits & 2 != 0, start_menu: bits & 4 != 0 };
            g.sections = Some(set);
            let show = g.visible_sections(&config);
            let expected = if bits == 0 { Sections { groups: true, ..set } } else { set };
            assert_eq!(show, expected, "all off shows the groups");
            assert_eq!(!g.visible_own_tabs().is_empty(), show.groups);

            let ids = g.ordered_tab_ids(show);
            assert_eq!(ids.contains(&"work".to_string()), show.groups);
            assert_eq!(ids.contains(&"general".to_string()), show.groups);
            assert_eq!(ids.contains(&TAB_ID_DESKTOP.to_string()), show.desktop);
            assert_eq!(ids.contains(&TAB_ID_START_MENU.to_string()), show.start_menu);

            // The start tab is always visible, so a hidden section is never opened or scanned.
            for last in ["general", "work", TAB_ID_DESKTOP, TAB_ID_START_MENU, "deleted"] {
                g.active_tab_id = Some(last.to_string());
                let start = g.start_tab_id(show);
                assert!(ids.contains(&start), "{bits} {last} {start}");
                if ids.iter().any(|id| id == last) {
                    assert_eq!(start, last);
                } else if last != "deleted" {
                    assert_eq!(start, ids[0], "first visible tab");
                }
            }
            g.active_tab_id = None;
            assert_eq!(g.start_tab_id(show), if show.groups { "general" } else { ids[0].as_str() });
        }
    }

    #[test]
    fn hiding_and_showing_changes_only_the_switch() {
        let mut g = two_tabs();
        g.active_tab_id = Some(TAB_ID_DESKTOP.to_string());
        let before = serde_json::to_string(&g).expect("json");
        assert!(!before.contains("sections"), "not written until the user changes it");

        g.sections = Some(Sections { groups: false, desktop: false, start_menu: true });
        let hidden: GroupData =
            serde_json::from_str(&serde_json::to_string(&g).expect("json")).expect("group");
        assert_eq!(hidden.ordered_tab_ids(hidden.sections.unwrap()), [TAB_ID_START_MENU]);

        let mut shown = hidden;
        shown.sections = Some(Sections::default());
        assert_eq!(shown.start_tab_id(Sections::default()), TAB_ID_DESKTOP);
        shown.sections = None;
        assert_eq!(serde_json::to_string(&shown).expect("json"), before);
    }

    #[test]
    fn hidden_tabs_keep_their_place_when_others_are_moved() {
        let mut g = two_tabs();
        g.sections = Some(Sections { desktop: false, start_menu: false, ..Default::default() });
        assert!(g.reorder_tab_by_id("general", "work"));
        assert_eq!(g.ordered_tab_ids(g.sections.unwrap()), ["general", "work"]);
        assert_eq!(
            g.ordered_tab_ids(Sections::default()),
            [TAB_ID_DESKTOP, "general", "work", TAB_ID_START_MENU]
        );
    }

    #[test]
    fn older_files_use_the_switches_of_all_groups() {
        let old: GroupData =
            serde_json::from_str(r#"{"id":"main","name":"ANGRU","tabs":[{"id":"a","name":"A"}]}"#).expect("group");
        assert_eq!(old.visible_sections(&AppConfig::default()), Sections::default());
        let config: AppConfig = serde_json::from_str(r#"{"show_desktop_tab":false}"#).expect("config");
        let show = old.visible_sections(&config);
        assert_eq!(show, Sections { desktop: false, ..Default::default() });

        // A group with its own switches no longer follows them.
        let own = GroupData { sections: Some(Sections::default()), ..old };
        assert_eq!(own.visible_sections(&config), Sections::default());
    }

    #[test]
    fn single_tabs_can_be_hidden_and_shown_again() {
        let mut g = two_tabs();
        g.tabs[1].items.push(ShortcutItem { name: "Word".into(), ..Default::default() });
        g.tabs[1].view_mode = Some(ViewMode::List);
        let before = serde_json::to_string(&g).expect("json");
        assert!(!before.contains("hidden"), "older versions and files do not know the field");

        g.tabs[1].hidden = true;
        let mut g: GroupData = serde_json::from_str(&serde_json::to_string(&g).expect("json")).expect("group");
        let all = Sections::default();
        assert_eq!(g.ordered_tab_ids(all), [TAB_ID_DESKTOP, TAB_ID_START_MENU, "general"]);
        assert_eq!(g.visible_own_tabs(), ["general"]);
        g.active_tab_id = Some("work".into());
        assert_eq!(g.start_tab_id(all), TAB_ID_DESKTOP, "a hidden tab is not opened");

        g.active_tab_id = None;
        g.tabs[1].hidden = false;
        assert_eq!(serde_json::to_string(&g).expect("json"), before);
    }

    #[test]
    fn at_least_one_tab_stays_visible() {
        let mut g = two_tabs();
        let only_groups = Sections { groups: true, desktop: false, start_menu: false };
        g.tabs[0].hidden = true;
        assert!(g.has_visible_tab(only_groups));
        g.tabs[1].hidden = true;
        assert!(!g.has_visible_tab(only_groups), "the last tab cannot be hidden");
        assert!(g.has_visible_tab(Sections { desktop: true, ..only_groups }));
        assert!(!g.has_visible_tab(Sections { groups: false, ..only_groups }));

        // A file edited by hand can still say so. The window shows the first own tab.
        g.sections = Some(only_groups);
        assert_eq!(g.ordered_tab_ids(only_groups), ["work"]);
        assert_eq!(g.start_tab_id(only_groups), "work");

        // A new tab is visible, whatever else is hidden.
        g.tabs.push(TabData { id: "new".into(), ..Default::default() });
        assert_eq!(g.ordered_tab_ids(only_groups), ["new"]);
    }

    #[test]
    fn closing_tabs_one_by_one_stops_at_the_last() {
        let config = AppConfig::default();
        let mut g = two_tabs();
        assert!(!g.hide_tab("unknown", &config));
        assert_eq!(g.sections, None);
        for id in [TAB_ID_DESKTOP, "work", TAB_ID_START_MENU] {
            assert!(g.hide_tab(id, &config), "{id}");
            assert!(!g.hide_tab(id, &config), "already hidden");
        }
        assert_eq!(g.ordered_tab_ids(g.visible_sections(&config)), ["general"]);
        assert!(!g.hide_tab("general", &config));
        assert!(!g.tabs[0].hidden);

        // Also when the last one is not an own tab.
        let mut g = two_tabs();
        for id in ["general", "work", TAB_ID_START_MENU] {
            assert!(g.hide_tab(id, &config), "{id}");
        }
        assert!(!g.hide_tab(TAB_ID_DESKTOP, &config));
        assert!(g.visible_own_tabs().is_empty(), "nothing can be added to a hidden tab");

        // After asking the user, their tabs are shown again.
        g.active_tab_index = 1;
        g.show_own_tabs(&config);
        assert_eq!(g.visible_own_tabs(), ["work"]);
        g.sections = Some(Sections { groups: false, ..Default::default() });
        g.show_own_tabs(&config);
        assert_eq!(g.visible_own_tabs(), ["work"]);
    }

    #[test]
    fn deleting_the_only_visible_tab_shows_another_one() {
        let config = AppConfig { show_desktop_tab: false, show_start_menu_tab: false, ..Default::default() };
        let mut g = two_tabs();
        g.tabs[0].hidden = true;
        assert!(g.delete_tab("work", &config));
        assert_eq!(g.visible_own_tabs(), ["general"]);
        assert!(!g.delete_tab("general", &config));
    }

    #[test]
    fn the_nearest_tab_follows_a_hidden_one() {
        let ids = ["a", "b", "c"].map(String::from);
        let next = |gone: &str| GroupData::neighbor_tab_id(&ids, gone);
        assert_eq!(next("a").as_deref(), Some("b"));
        assert_eq!(next("b").as_deref(), Some("c"));
        assert_eq!(next("c").as_deref(), Some("b"));
        assert_eq!(next("x"), None);
        assert_eq!(GroupData::neighbor_tab_id(&ids[..1], "a"), None);
    }

    #[test]
    fn settings_change_only_names_and_what_is_hidden_or_deleted() {
        let config = AppConfig::default();
        let old = two_tabs();
        let mut new = old.clone();
        assert!(!old.has_tab_edits(&new, &config));
        new.tabs[0].hidden = true;
        new.tabs[0].name = "Büro".into();
        new.tabs[0].emoji = Some("👨‍👩‍👧".into());
        new.sections = Some(Sections { desktop: false, ..Default::default() });
        assert!(old.has_tab_edits(&new, &config));

        // Cancelled: only the copy was edited. Saved: applied to the group as it is by then.
        let mut group = old.clone();
        group.tabs[0].items.push(ShortcutItem { name: "Word".into(), ..Default::default() });
        group.active_tab_id = Some("work".into());
        group.active_tab_index = 1;
        group.apply_tab_edits(&old, &new, &config);
        assert_eq!((group.tabs[0].name.as_str(), group.tabs[0].hidden), ("Büro", true));
        assert_eq!(group.tabs[0].emoji.as_deref(), Some("👨‍👩‍👧"), "not cut");
        assert_eq!(group.tabs[0].items.len(), 1);
        assert_eq!(group.sections, new.sections);

        // Deleting the first tab: the last used one is still the same tab.
        let old = new.clone();
        assert!(new.delete_tab("general", &config));
        group.apply_tab_edits(&old, &new, &config);
        assert_eq!(group.tabs.len(), 1);
        assert_eq!((group.active_tab_index, group.start_tab_id(Sections::default())), (0, "work".into()));
        assert!(!group.tab_order.contains(&"general".to_string()));
        assert!(!new.delete_tab("work", &config), "the last own tab stays");
    }

    #[test]
    fn emoji_of_several_code_points_survive_saving() {
        let mut g = two_tabs();
        for emoji in ["❤️", "🛠️", "👨‍💻", "👨‍👩‍👧", "🏳️‍🌈", "🇹🇷", "👍🏽"] {
            g.tabs[0].emoji = Some(emoji.into());
            g.tabs[0].name = "Ev".into();
            let back: GroupData = serde_json::from_str(&serde_json::to_string(&g).expect("json")).expect("group");
            assert_eq!(back.tabs[0].emoji.as_deref(), Some(emoji));
            assert_eq!(back.tabs[0].label(), format!("{emoji} Ev"));
        }
    }
}
