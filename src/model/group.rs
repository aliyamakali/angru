use serde::{Deserialize, Serialize};

use super::config::{SortMode, TileSize, ViewMode};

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
    pub items: Vec<ShortcutItem>,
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
            items: Vec::new(),
        }
    }
}

pub const TAB_ID_DESKTOP: &str = "__desktop__";
pub const TAB_ID_START_MENU: &str = "__start_menu__";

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
                items: Vec::new(),
            }],
        }
    }

    /// Returns visible tab IDs in the user's saved order (with Desktop/Start Menu included when enabled).
    pub fn ordered_tab_ids(&self, show_desktop: bool, show_start_menu: bool) -> Vec<String> {
        let mut out: Vec<String> = Vec::with_capacity(self.tabs.len() + 2);
        let is_valid = |id: &str| -> bool {
            (id == TAB_ID_DESKTOP && show_desktop)
                || (id == TAB_ID_START_MENU && show_start_menu)
                || self.tabs.iter().any(|t| t.id == id)
        };
        for id in &self.tab_order {
            if is_valid(id) && !out.iter().any(|x| x == id) {
                out.push(id.clone());
            }
        }
        for t in &self.tabs {
            if !out.iter().any(|x| x == &t.id) {
                out.push(t.id.clone());
            }
        }
        if show_desktop && !out.iter().any(|x| x == TAB_ID_DESKTOP) {
            out.push(TAB_ID_DESKTOP.to_string());
        }
        if show_start_menu && !out.iter().any(|x| x == TAB_ID_START_MENU) {
            out.push(TAB_ID_START_MENU.to_string());
        }
        out
    }

    /// Moves tab `from_id` to the position of `to_id` in the persisted tab order.
    pub fn reorder_tab_by_id(
        &mut self,
        from_id: &str,
        to_id: &str,
        show_desktop: bool,
        show_start_menu: bool,
    ) -> bool {
        let mut order = self.ordered_tab_ids(show_desktop, show_start_menu);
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
            g.ordered_tab_ids(true, true),
            vec!["general", "work", TAB_ID_DESKTOP, TAB_ID_START_MENU]
        );
        assert!(g.reorder_tab_by_id(TAB_ID_START_MENU, "general", true, true));
        assert_eq!(
            g.ordered_tab_ids(true, true),
            vec![TAB_ID_START_MENU, "general", "work", TAB_ID_DESKTOP]
        );
        g.active_tab_id = Some(TAB_ID_START_MENU.to_string());
        let json = serde_json::to_string(&g).expect("serialize");
        let parsed: GroupData = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.active_tab_id.as_deref(), Some(TAB_ID_START_MENU));
        assert_eq!(
            parsed.ordered_tab_ids(true, true),
            vec![TAB_ID_START_MENU, "general", "work", TAB_ID_DESKTOP]
        );
    }
}
