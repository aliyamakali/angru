use serde::{Deserialize, Serialize};

use crate::ui::layout::{DEFAULT_WINDOW_SIZE, TALL_WINDOW_HEIGHT};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Auto,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortMode {
    Manual,
    #[default]
    MostRecent,
    Grouped,
    Alphabetical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    #[default]
    Grid,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TileSize {
    Compact,
    #[default]
    Normal,
    Large,
}

impl TileSize {
    pub fn next(self) -> Self {
        match self {
            TileSize::Compact => TileSize::Normal,
            TileSize::Normal => TileSize::Large,
            TileSize::Large => TileSize::Compact,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            TileSize::Compact => "S",
            TileSize::Normal => "M",
            TileSize::Large => "L",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemShortcutKind {
    ThisPc,
    Documents,
    Network,
    RecycleBin,
    Downloads,
    ControlPanel,
}

impl SystemShortcutKind {
    pub const ALL: [SystemShortcutKind; 6] = [
        SystemShortcutKind::ThisPc,
        SystemShortcutKind::Documents,
        SystemShortcutKind::Network,
        SystemShortcutKind::RecycleBin,
        SystemShortcutKind::Downloads,
        SystemShortcutKind::ControlPanel,
    ];

    pub fn emoji(self) -> &'static str {
        match self {
            SystemShortcutKind::ThisPc => "💻",
            SystemShortcutKind::Documents => "📄",
            SystemShortcutKind::Network => "🌐",
            SystemShortcutKind::RecycleBin => "🗑️",
            SystemShortcutKind::Downloads => "📥",
            SystemShortcutKind::ControlPanel => "🛠️",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemShortcutsConfig {
    pub this_pc: bool,
    pub documents: bool,
    pub network: bool,
    pub recycle_bin: bool,
    pub downloads: bool,
    pub control_panel: bool,
}

impl Default for SystemShortcutsConfig {
    fn default() -> Self {
        Self {
            this_pc: true,
            documents: true,
            network: true,
            recycle_bin: true,
            downloads: false,
            control_panel: false,
        }
    }
}

impl SystemShortcutsConfig {
    pub fn is_enabled(&self, kind: SystemShortcutKind) -> bool {
        match kind {
            SystemShortcutKind::ThisPc => self.this_pc,
            SystemShortcutKind::Documents => self.documents,
            SystemShortcutKind::Network => self.network,
            SystemShortcutKind::RecycleBin => self.recycle_bin,
            SystemShortcutKind::Downloads => self.downloads,
            SystemShortcutKind::ControlPanel => self.control_panel,
        }
    }

    pub fn set_enabled(&mut self, kind: SystemShortcutKind, val: bool) {
        match kind {
            SystemShortcutKind::ThisPc => self.this_pc = val,
            SystemShortcutKind::Documents => self.documents = val,
            SystemShortcutKind::Network => self.network = val,
            SystemShortcutKind::RecycleBin => self.recycle_bin = val,
            SystemShortcutKind::Downloads => self.downloads = val,
            SystemShortcutKind::ControlPanel => self.control_panel = val,
        }
    }

    pub fn enabled_list(&self) -> Vec<SystemShortcutKind> {
        SystemShortcutKind::ALL
            .into_iter()
            .filter(|&k| self.is_enabled(k))
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub language: String,
    pub theme: ThemeMode,
    pub close_on_launch: bool,
    /// Ask GitHub for a newer release at most once a day, only while the flyout is open.
    pub check_updates: bool,
    pub default_sort: SortMode,
    pub view_mode: ViewMode,
    pub show_desktop_tab: bool,
    pub desktop_show_all_files: bool,
    pub show_start_menu_tab: bool,
    pub dynamic_group_icon: bool,
    pub desktop_view_mode: Option<ViewMode>,
    pub desktop_tile_size: Option<TileSize>,
    pub desktop_sort_mode: Option<SortMode>,
    pub desktop_show_search: Option<bool>,
    pub start_menu_view_mode: Option<ViewMode>,
    pub start_menu_tile_size: Option<TileSize>,
    pub start_menu_sort_mode: Option<SortMode>,
    pub start_menu_show_search: Option<bool>,
    pub tile_size: TileSize,
    pub window_width: i32,
    pub window_height: i32,
    /// Size the user chose for the Desktop and Start Menu tabs; `None` until they resize there.
    pub tall_window_size: Option<(i32, i32)>,
    pub system_shortcuts: SystemShortcutsConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: "auto".to_string(),
            theme: ThemeMode::Auto,
            close_on_launch: true,
            check_updates: true,
            default_sort: SortMode::MostRecent,
            view_mode: ViewMode::Grid,
            show_desktop_tab: true,
            desktop_show_all_files: false,
            show_start_menu_tab: true,
            dynamic_group_icon: true,
            desktop_view_mode: None,
            desktop_tile_size: None,
            desktop_sort_mode: None,
            desktop_show_search: None,
            start_menu_view_mode: None,
            start_menu_tile_size: None,
            start_menu_sort_mode: None,
            start_menu_show_search: None,
            tile_size: TileSize::Normal,
            window_width: DEFAULT_WINDOW_SIZE.0,
            window_height: DEFAULT_WINDOW_SIZE.1,
            tall_window_size: None,
            system_shortcuts: SystemShortcutsConfig::default(),
        }
    }
}

impl AppConfig {
    /// Logical window size. `tall` is for the Desktop and Start Menu tabs, which list more items.
    pub fn window_size(&self, tall: bool) -> (i32, i32) {
        if !tall {
            return (self.window_width, self.window_height);
        }
        self.tall_window_size.unwrap_or((
            self.window_width,
            self.window_height.max(TALL_WINDOW_HEIGHT),
        ))
    }

    /// Remembers a size the user set, separately for the two kinds of tab.
    pub fn set_window_size(&mut self, tall: bool, size: (i32, i32)) {
        if tall {
            self.tall_window_size = Some(size);
        } else {
            (self.window_width, self.window_height) = size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_sizes_are_remembered_separately() {
        let mut config = AppConfig::default();
        assert_eq!(config.window_size(false), DEFAULT_WINDOW_SIZE);
        assert_eq!(config.window_size(true), (DEFAULT_WINDOW_SIZE.0, TALL_WINDOW_HEIGHT));

        config.set_window_size(false, (300, 250));
        assert_eq!(config.window_size(true), (300, TALL_WINDOW_HEIGHT));
        config.set_window_size(true, (280, 600));
        assert_eq!(config.window_size(false), (300, 250));

        let json = serde_json::to_string(&config).expect("json");
        let loaded: AppConfig = serde_json::from_str(&json).expect("config");
        assert_eq!(loaded.window_size(true), (280, 600));
        assert_eq!(loaded.window_size(false), (300, 250));
    }

    #[test]
    fn config_files_of_older_versions_keep_their_values() {
        let old = r#"{"language":"tr","theme":"light","window_width":390,"window_height":360}"#;
        let config: AppConfig = serde_json::from_str(old).expect("config");
        assert_eq!((config.language.as_str(), config.theme), ("tr", ThemeMode::Light));
        assert_eq!(config.window_size(false), (390, 360));
        assert_eq!(config.window_size(true), (390, TALL_WINDOW_HEIGHT));
        assert!(config.check_updates);
    }
}
