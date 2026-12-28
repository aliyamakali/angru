use serde::{Deserialize, Serialize};

use crate::ui::layout::{DEFAULT_WINDOW_SIZE, START_MENU_WINDOW_HEIGHT, TALL_WINDOW_HEIGHT};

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
    /// Before version 0.2.2 these two applied to every group. They still do for groups without
    /// their own `Sections`.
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
    /// Size the user chose in version 0.2.0 for the Desktop and Start Menu tabs together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tall_window_size: Option<(i32, i32)>,
    /// Sizes the user chose on the Desktop and the Start Menu tab; `None` until they resize there.
    pub desktop_window_size: Option<(i32, i32)>,
    pub start_menu_window_size: Option<(i32, i32)>,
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
            desktop_window_size: None,
            start_menu_window_size: None,
            system_shortcuts: SystemShortcutsConfig::default(),
        }
    }
}

/// The kinds of tab that have their own window size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabKind {
    User,
    Desktop,
    StartMenu,
}

impl AppConfig {
    /// Logical window size for a kind of tab.
    pub fn window_size(&self, tab: TabKind) -> (i32, i32) {
        let taller = |height: i32| (self.window_width, self.window_height.max(height));
        match tab {
            TabKind::User => (self.window_width, self.window_height),
            TabKind::Desktop => self
                .desktop_window_size
                .or(self.tall_window_size)
                .unwrap_or(taller(TALL_WINDOW_HEIGHT)),
            TabKind::StartMenu => self
                .start_menu_window_size
                .or(self.tall_window_size)
                .unwrap_or(taller(START_MENU_WINDOW_HEIGHT)),
        }
    }

    /// Remembers a size the user set, separately for each kind of tab.
    pub fn set_window_size(&mut self, tab: TabKind, size: (i32, i32)) {
        match tab {
            TabKind::User => (self.window_width, self.window_height) = size,
            TabKind::Desktop => self.desktop_window_size = Some(size),
            TabKind::StartMenu => self.start_menu_window_size = Some(size),
        }
    }

    /// The Start Menu tab is a list unless the user chose another view on that tab.
    pub fn start_menu_view(&self) -> ViewMode {
        self.start_menu_view_mode.unwrap_or(ViewMode::List)
    }

    /// The Start Menu tab is sorted A–Z unless the user chose another order on that tab.
    pub fn start_menu_sort(&self) -> SortMode {
        self.start_menu_sort_mode.unwrap_or(SortMode::Alphabetical)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_sizes_are_remembered_separately() {
        use TabKind::*;
        let mut config = AppConfig::default();
        assert_eq!(config.window_size(User), DEFAULT_WINDOW_SIZE);
        assert_eq!(config.window_size(Desktop), (DEFAULT_WINDOW_SIZE.0, TALL_WINDOW_HEIGHT));
        assert_eq!(
            config.window_size(StartMenu),
            (DEFAULT_WINDOW_SIZE.0, START_MENU_WINDOW_HEIGHT)
        );

        config.set_window_size(User, (300, 250));
        assert_eq!(config.window_size(Desktop), (300, TALL_WINDOW_HEIGHT));
        config.set_window_size(Desktop, (280, 600));
        assert_eq!(config.window_size(StartMenu), (300, START_MENU_WINDOW_HEIGHT));
        config.set_window_size(StartMenu, (260, 700));

        let json = serde_json::to_string(&config).expect("json");
        let loaded: AppConfig = serde_json::from_str(&json).expect("config");
        assert_eq!(loaded.window_size(User), (300, 250));
        assert_eq!(loaded.window_size(Desktop), (280, 600));
        assert_eq!(loaded.window_size(StartMenu), (260, 700));
    }

    #[test]
    fn size_chosen_in_version_0_2_0_applies_to_both_tall_tabs() {
        use TabKind::*;
        let old = r#"{"window_width":212,"window_height":205,"tall_window_size":[250,640]}"#;
        let mut config: AppConfig = serde_json::from_str(old).expect("config");
        assert_eq!(config.window_size(Desktop), (250, 640));
        assert_eq!(config.window_size(StartMenu), (250, 640));
        config.set_window_size(Desktop, (300, 500));
        assert_eq!(config.window_size(StartMenu), (250, 640));
    }

    #[test]
    fn start_menu_tab_is_an_alphabetical_list_unless_the_user_chose_otherwise() {
        let default = AppConfig::default();
        assert_eq!(default.start_menu_view(), ViewMode::List);
        assert_eq!(default.start_menu_sort(), SortMode::Alphabetical);
        assert_eq!(default.view_mode, ViewMode::Grid);

        // Never changed on that tab: the general defaults do not count as a choice.
        let old = r#"{"view_mode":"grid","default_sort":"most_recent","start_menu_view_mode":null}"#;
        let config: AppConfig = serde_json::from_str(old).expect("config");
        assert_eq!(config.start_menu_view(), ViewMode::List);
        assert_eq!(config.start_menu_sort(), SortMode::Alphabetical);

        let chosen = r#"{"start_menu_view_mode":"grid","start_menu_sort_mode":"most_recent"}"#;
        let config: AppConfig = serde_json::from_str(chosen).expect("config");
        assert_eq!(config.start_menu_view(), ViewMode::Grid);
        assert_eq!(config.start_menu_sort(), SortMode::MostRecent);
    }

    #[test]
    fn config_files_of_older_versions_keep_their_values() {
        let old = r#"{"language":"tr","theme":"light","window_width":390,"window_height":360}"#;
        let config: AppConfig = serde_json::from_str(old).expect("config");
        assert_eq!((config.language.as_str(), config.theme), ("tr", ThemeMode::Light));
        assert_eq!(config.window_size(TabKind::User), (390, 360));
        assert_eq!(config.window_size(TabKind::Desktop), (390, TALL_WINDOW_HEIGHT));
        assert!(config.check_updates);
    }
}
