use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{InvalidateRect, ScreenToClient, UpdateWindow, ValidateRect};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F2, VK_LEFT, VK_RBUTTON, VK_RETURN,
    VK_RIGHT, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CS_DBLCLKS, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetWindowLongPtrW,
    GetWindowRect, IsWindow, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
    SetCursor, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    TrackPopupMenuEx, TranslateMessage, GWLP_USERDATA, HICON, HMENU, HTBOTTOM, HTBOTTOMLEFT,
    HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, ICON_BIG,
    ICON_SMALL, IDC_ARROW, IDC_HAND, IDC_IBEAM, MF_GRAYED, MF_SEPARATOR, MF_STRING, MINMAXINFO, MSG,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    WA_INACTIVE, WM_ACTIVATE, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DROPFILES,
    WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETICON, WM_SIZE,
    WNDCLASSW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::desktop::{DesktopCache, StartMenuCache};
use crate::i18n::{get_strings, Strings};
use crate::icons::composite::rebuild_group_ico;
use crate::icons::IconCache;
use crate::model::config::TabKind;
use crate::model::storage::{
    build_grouped_sections, filter_and_sort_indices, normalize_for_search, reorder_item,
    GroupedSection,
};
use crate::model::{
    generate_id, sanitize_slug, unix_now_secs, AppConfig, DataPaths, GroupData, IconSpec,
    ShortcutItem, SortMode, TabData, ThemeMode, TileSize, ViewMode, TAB_ID_DESKTOP,
    TAB_ID_START_MENU,
};
use crate::platform::apps::scan_installed_shortcuts;
use crate::platform::dwm::{apply_window_style, compute_flyout_rect, compute_resized_rect};
use crate::platform::export::{desktop_folder, export_shortcut};
use crate::platform::shell::{
    app_file_filter, icon_file_filter, is_system_dark_mode,
    launch_item, launch_system_shortcut, load_hicon_from_ico, open_file_location,
    pick_file_dialog, pick_folder_dialog, resolve_dropped_path, set_window_taskbar_identity,
    sync_pinned_taskbar_shortcuts,
};
use crate::platform::{dpi_scale, to_wide_null, window_title_for_group, WINDOW_CLASS_NAME};
use crate::ui::dialogs::{
    ask_close_tab, ask_show_own_tabs, confirm_and_install_update, confirm_tab_delete, explain_last_tab,
    CloseChoice, DeleteButton, show_edit_item_dialog, show_input_dialog, tell_shortcut_failed,
    show_installed_apps_dialog, show_settings_dialog, show_storage_issues, show_update_event,
};
use crate::ui::layout::{
    compute_layout, height_for_tabs, height_with_tab_row, middle_clicked_tab, MIN_WINDOW_HEIGHT, HitTarget, Layout, LayoutInput, TabSlot,
};
use crate::ui::renderer::{DrawContext, Fonts, Renderer};
use crate::update::{Updater, WM_APP_UPDATE};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_ENTERSIZEMOVE: u32 = 0x0231;
const WM_EXITSIZEMOVE: u32 = 0x0232;
const CF_UNICODETEXT: u32 = 13;
const WM_APP_OPEN_SETTINGS: u32 = 0x8001;
const WM_APP_OPEN_ADD_MENU: u32 = 0x8002;
const WM_APP_NEW_TAB: u32 = 0x8004;
const WM_APP_INSTALL_UPDATE: u32 = 0x8006;
const WM_APP_RENAME_TAB: u32 = 0x8007;

// Menu entries for one of the user's own tabs.
const MENU_RENAME: usize = 50;
const MENU_HIDE: usize = 51;
const MENU_DELETE: usize = 52;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    User(usize),
    Desktop,
    StartMenu,
}

impl ActiveTab {
    fn to_slot(self) -> TabSlot {
        match self {
            ActiveTab::User(i) => TabSlot::User(i),
            ActiveTab::Desktop => TabSlot::Desktop,
            ActiveTab::StartMenu => TabSlot::StartMenu,
        }
    }

    fn kind(self) -> TabKind {
        match self {
            ActiveTab::User(_) => TabKind::User,
            ActiveTab::Desktop => TabKind::Desktop,
            ActiveTab::StartMenu => TabKind::StartMenu,
        }
    }

    fn is_virtual(self) -> bool {
        !matches!(self, ActiveTab::User(_))
    }
}

struct DragState {
    item_idx: usize,
    start_x: f32,
    start_y: f32,
    active: bool,
    drop_target_idx: Option<usize>,
}

struct TabDragState {
    slot: TabSlot,
    start_x: f32,
    active: bool,
    drop_target: Option<TabSlot>,
}

fn tab_by_id(group: &GroupData, id: &str) -> Option<ActiveTab> {
    match id {
        TAB_ID_DESKTOP => Some(ActiveTab::Desktop),
        TAB_ID_START_MENU => Some(ActiveTab::StartMenu),
        _ => group.tabs.iter().position(|t| t.id == id).map(ActiveTab::User),
    }
}

/// Never a hidden tab, so hidden sections are not scanned.
fn resolve_saved_active_tab(group: &GroupData, config: &AppConfig) -> ActiveTab {
    tab_by_id(group, &group.start_tab_id(group.visible_sections(config))).unwrap_or(ActiveTab::User(0))
}

pub struct LaunchOptions {
    pub group_id: String,
    pub data_paths: DataPaths,
    pub bench_mode: bool,
    pub start_instant: Instant,
}

struct AppState {
    hwnd: HWND,
    paths: DataPaths,
    config: AppConfig,
    group: GroupData,
    desktop: DesktopCache,
    start_menu: StartMenuCache,
    icon_cache: IconCache,
    renderer: Renderer,
    strings: &'static Strings,
    dark_mode: bool,
    has_backdrop: bool,
    dpi_scale: f32,
    width_px: u32,
    height_px: u32,
    logical_w: f32,
    logical_h: f32,
    /// Logical size when the user started moving or resizing the window.
    size_before_drag: Option<(i32, i32)>,
    search_query: String,
    tab_search_queries: HashMap<String, String>,
    search_focused: bool,
    active_tab: ActiveTab,
    pinned: bool,
    modal_open: bool,
    scroll_y: f32,
    hovered: HitTarget,
    selected_pos: Option<usize>,
    tracking_leave: bool,
    drag: Option<DragState>,
    tab_drag: Option<TabDragState>,
    /// The tab the mouse wheel was pressed on.
    middle_press: Option<TabSlot>,
    /// The tab the left button was last pressed on, to recognize a double click.
    last_tab_press: Option<TabSlot>,
    layout: Layout,
    filtered_indices: Vec<usize>,
    grouped_sections: Vec<GroupedSection>,
    icon_big: HICON,
    icon_small: HICON,
    updater: Arc<Updater>,
    bench_mode: bool,
    start_instant: Instant,
    t_cfg_ms: f64,
    t_fac_ms: f64,
    t_wnd_ms: f64,
    first_frame_ms: Option<f64>,
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            if !self.icon_big.is_invalid() {
                let _ = DestroyIcon(self.icon_big);
            }
            if !self.icon_small.is_invalid() {
                let _ = DestroyIcon(self.icon_small);
            }
        }
    }
}

impl AppState {
    fn active_items(&self) -> &[ShortcutItem] {
        match self.active_tab {
            ActiveTab::Desktop => self.desktop.items(),
            ActiveTab::StartMenu => self.start_menu.items(),
            ActiveTab::User(idx) => self
                .group
                .tabs
                .get(idx)
                .map(|t| t.items.as_slice())
                .unwrap_or(&[]),
        }
    }

    fn active_items_mut(&mut self) -> Option<&mut Vec<ShortcutItem>> {
        match self.active_tab {
            ActiveTab::User(idx) => self.group.tabs.get_mut(idx).map(|t| &mut t.items),
            _ => None,
        }
    }

    fn ordered_tab_slots(&self) -> Vec<TabSlot> {
        self.group
            .ordered_tab_ids(self.group.visible_sections(&self.config))
            .into_iter()
            .filter_map(|id| {
                if id == TAB_ID_DESKTOP {
                    Some(TabSlot::Desktop)
                } else if id == TAB_ID_START_MENU {
                    Some(TabSlot::StartMenu)
                } else {
                    self.group
                        .tabs
                        .iter()
                        .position(|t| t.id == id)
                        .map(TabSlot::User)
                }
            })
            .collect()
    }

    fn tab_slot_id(&self, slot: TabSlot) -> Option<String> {
        match slot {
            TabSlot::Desktop => Some(TAB_ID_DESKTOP.to_string()),
            TabSlot::StartMenu => Some(TAB_ID_START_MENU.to_string()),
            TabSlot::User(i) => self.group.tabs.get(i).map(|t| t.id.clone()),
            TabSlot::NewTab => None,
        }
    }

    fn active_tab_id_str(&self, tab: ActiveTab) -> Option<String> {
        match tab {
            ActiveTab::Desktop => Some(TAB_ID_DESKTOP.to_string()),
            ActiveTab::StartMenu => Some(TAB_ID_START_MENU.to_string()),
            ActiveTab::User(i) => self.group.tabs.get(i).map(|t| t.id.clone()),
        }
    }

    fn set_active_tab_and_save(&mut self, tab: ActiveTab) {
        self.show_tab(tab);
        if let ActiveTab::User(idx) = tab {
            self.group.active_tab_index = idx;
        }
        self.group.active_tab_id = self.active_tab_id_str(tab);
        let _ = self.paths.save_group(&self.group);
        if matches!(tab, ActiveTab::User(_)) {
            self.sync_group_icon_and_taskbar(false);
        }
    }

    /// Opens a tab without remembering it as the last used one.
    fn show_tab(&mut self, tab: ActiveTab) {
        if self.active_tab != tab {
            if let Some(old_id) = self.active_tab_id_str(self.active_tab) {
                if self.search_query.is_empty() {
                    self.tab_search_queries.remove(&old_id);
                } else {
                    self.tab_search_queries
                        .insert(old_id, self.search_query.clone());
                }
            }
            self.search_query = self
                .active_tab_id_str(tab)
                .and_then(|id| self.tab_search_queries.get(&id).cloned())
                .unwrap_or_default();
        }
        self.active_tab = tab;
        self.fit_window_to_tab();
        self.scroll_y = 0.0;
        self.selected_pos = None;
    }

    /// Hides a tab after asking. Its shortcuts are kept. `offer_delete` adds a Delete button for
    /// the user's own tabs, which asks again.
    fn close_tab(&mut self, tab: ActiveTab, offer_delete: bool) {
        let Some(id) = self.active_tab_id_str(tab) else {
            return;
        };
        let name = match tab {
            ActiveTab::User(i) => self.group.tabs[i].name.clone(),
            ActiveTab::Desktop => self.strings.tab_desktop.to_string(),
            ActiveTab::StartMenu => self.strings.tab_start_menu.to_string(),
        };
        let before = self.group.ordered_tab_ids(self.group.visible_sections(&self.config));
        let mut group = self.group.clone();
        let delete = match tab {
            ActiveTab::User(_) if offer_delete && self.group.tabs.len() > 1 => DeleteButton::Enabled,
            ActiveTab::User(_) if offer_delete => DeleteButton::Disabled,
            _ => DeleteButton::None,
        };
        self.modal_open = true;
        let choice = if group.hide_tab(&id, &self.config) {
            ask_close_tab(self.hwnd, self.strings, &name, delete)
        } else {
            explain_last_tab(self.hwnd, self.strings);
            CloseChoice::Cancel
        };
        if let (CloseChoice::Delete, ActiveTab::User(i)) = (choice, tab) {
            self.delete_tab(i);
        } else if choice == CloseChoice::Hide {
            self.group = group;
            let next = GroupData::neighbor_tab_id(&before, &id).and_then(|n| tab_by_id(&self.group, &n));
            match next.filter(|_| tab == self.active_tab) {
                Some(next) => self.set_active_tab_and_save(next),
                None => {
                    let _ = self.paths.save_group(&self.group);
                    self.fit_window_to_tab();
                }
            }
            self.sync_group_icon_and_taskbar(false);
            // A click may arrive before the next frame.
            self.recompute_layout();
        }
        self.modal_open = false;
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.request_repaint();
    }

    fn rename_tab(&mut self, tab_idx: usize) {
        let Some(tab) = self.group.tabs.get(tab_idx) else {
            return;
        };
        let title = self.strings.tab_rename;
        let input = show_input_dialog(self.hwnd, title, &tab.name, tab.emoji.as_deref(), false, self.strings);
        if let (Some((name, emoji)), Some(t)) = (input, self.group.tabs.get_mut(tab_idx)) {
            t.name = name;
            t.emoji = emoji;
            let _ = self.paths.save_group(&self.group);
        }
    }

    fn delete_tab(&mut self, tab_idx: usize) {
        let Some(tab) = self.group.tabs.get(tab_idx) else {
            return;
        };
        let id = tab.id.clone();
        if !confirm_tab_delete(self.hwnd, self.strings, &tab.name, tab.items.len(), false) {
            return;
        }
        let before = self.group.ordered_tab_ids(self.group.visible_sections(&self.config));
        let active_id = self.active_tab_id_str(self.active_tab).unwrap_or_default();
        if !self.group.delete_tab(&id, &self.config) {
            return;
        }
        if active_id == id {
            self.search_query.clear();
        }
        let wanted = if active_id == id { GroupData::neighbor_tab_id(&before, &id) } else { Some(active_id) };
        let next = wanted
            .and_then(|w| tab_by_id(&self.group, &w))
            .unwrap_or_else(|| resolve_saved_active_tab(&self.group, &self.config));
        // The tabs after the deleted one moved up, so the old number may mean another tab.
        self.active_tab = next;
        self.tab_search_queries.remove(&id);
        self.set_active_tab_and_save(next);
        self.sync_group_icon_and_taskbar(false);
        self.recompute_layout();
    }

    /// Rename, Hide and Delete for one of the user's own tabs, in the same order in every menu.
    unsafe fn append_tab_actions(&self, menu: HMENU) {
        append_menu_str(menu, MENU_RENAME, self.strings.tab_rename);
        append_menu_str(menu, MENU_HIDE, self.strings.ctx_hide_tab);
        if self.group.tabs.len() > 1 {
            append_menu_str(menu, MENU_DELETE, self.strings.tab_delete);
        } else {
            let text = format!("{} ({})", self.strings.tab_delete, self.strings.delete_last_tab.trim_end_matches(['.', '。', '।', '۔']));
            let w = to_wide_null(&text);
            let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, MENU_DELETE, PCWSTR(w.as_ptr()));
        }
    }

    fn run_tab_action(&mut self, action: usize, tab_idx: usize) {
        match action {
            MENU_RENAME => self.rename_tab(tab_idx),
            MENU_HIDE => self.close_tab(ActiveTab::User(tab_idx), false),
            MENU_DELETE => self.delete_tab(tab_idx),
            _ => {}
        }
    }

    fn tab_labels(&self) -> Vec<String> {
        self.group
            .tabs
            .iter()
            .map(TabData::label)
            .collect()
    }

    fn tab_show_search(&self, tab: ActiveTab) -> bool {
        match tab {
            ActiveTab::User(idx) => self
                .group
                .tabs
                .get(idx)
                .and_then(|t| t.show_search)
                .unwrap_or(false),
            ActiveTab::Desktop => self.config.desktop_show_search.unwrap_or(true),
            ActiveTab::StartMenu => self.config.start_menu_show_search.unwrap_or(true),
        }
    }

    fn active_show_search(&self) -> bool {
        self.tab_show_search(self.active_tab)
    }

    fn set_tab_show_search(&mut self, tab: ActiveTab, val: bool) {
        match tab {
            ActiveTab::User(idx) => {
                if let Some(t) = self.group.tabs.get_mut(idx) {
                    t.show_search = Some(val);
                    let _ = self.paths.save_group(&self.group);
                }
            }
            ActiveTab::Desktop => {
                self.config.desktop_show_search = Some(val);
                let _ = self.paths.save_config(&self.config);
            }
            ActiveTab::StartMenu => {
                self.config.start_menu_show_search = Some(val);
                let _ = self.paths.save_config(&self.config);
            }
        }
        if tab == self.active_tab {
            self.search_focused = val;
        }
    }

    fn active_view_mode(&self) -> ViewMode {
        match self.active_tab {
            ActiveTab::User(idx) => self
                .group
                .tabs
                .get(idx)
                .and_then(|t| t.view_mode)
                .unwrap_or(self.config.view_mode),
            ActiveTab::Desktop => self.config.desktop_view_mode.unwrap_or(self.config.view_mode),
            ActiveTab::StartMenu => self.config.start_menu_view(),
        }
    }

    fn active_tile_size(&self) -> TileSize {
        match self.active_tab {
            ActiveTab::User(idx) => self
                .group
                .tabs
                .get(idx)
                .and_then(|t| t.tile_size)
                .unwrap_or(self.config.tile_size),
            ActiveTab::Desktop => self.config.desktop_tile_size.unwrap_or(self.config.tile_size),
            ActiveTab::StartMenu => self
                .config
                .start_menu_tile_size
                .unwrap_or(self.config.tile_size),
        }
    }

    fn active_sort_mode(&self) -> SortMode {
        match self.active_tab {
            ActiveTab::User(idx) => self
                .group
                .tabs
                .get(idx)
                .and_then(|t| t.sort_mode)
                .unwrap_or(self.config.default_sort),
            ActiveTab::Desktop => self
                .config
                .desktop_sort_mode
                .unwrap_or(self.config.default_sort),
            ActiveTab::StartMenu => self.config.start_menu_sort(),
        }
    }

    fn set_active_view_mode(&mut self, mode: ViewMode) {
        match self.active_tab {
            ActiveTab::User(idx) => {
                if let Some(tab) = self.group.tabs.get_mut(idx) {
                    tab.view_mode = Some(mode);
                    let _ = self.paths.save_group(&self.group);
                }
            }
            ActiveTab::Desktop => {
                self.config.desktop_view_mode = Some(mode);
                let _ = self.paths.save_config(&self.config);
            }
            ActiveTab::StartMenu => {
                self.config.start_menu_view_mode = Some(mode);
                let _ = self.paths.save_config(&self.config);
            }
        }
    }

    fn set_active_tile_size(&mut self, sz: TileSize) {
        match self.active_tab {
            ActiveTab::User(idx) => {
                if let Some(tab) = self.group.tabs.get_mut(idx) {
                    tab.tile_size = Some(sz);
                    let _ = self.paths.save_group(&self.group);
                }
            }
            ActiveTab::Desktop => {
                self.config.desktop_tile_size = Some(sz);
                let _ = self.paths.save_config(&self.config);
            }
            ActiveTab::StartMenu => {
                self.config.start_menu_tile_size = Some(sz);
                let _ = self.paths.save_config(&self.config);
            }
        }
    }

    fn set_active_sort_mode(&mut self, mode: SortMode) {
        match self.active_tab {
            ActiveTab::User(idx) => {
                if let Some(tab) = self.group.tabs.get_mut(idx) {
                    tab.sort_mode = Some(mode);
                    let _ = self.paths.save_group(&self.group);
                }
            }
            ActiveTab::Desktop => {
                self.config.desktop_sort_mode = Some(mode);
                let _ = self.paths.save_config(&self.config);
            }
            ActiveTab::StartMenu => {
                self.config.start_menu_sort_mode = Some(mode);
                let _ = self.paths.save_config(&self.config);
            }
        }
    }

    fn recompute_layout(&mut self) {
        if self.active_tab == ActiveTab::Desktop {
            self.desktop.load_if_needed(
                &self.paths.desktop_cache_file,
                self.config.desktop_show_all_files,
                false,
            );
        }
        if self.active_tab == ActiveTab::StartMenu && !self.start_menu.is_loaded() {
            self.start_menu
                .load_if_needed(&self.paths.startmenu_cache_file, false);
        }

        let sort_mode = self.active_sort_mode();
        let view_mode = self.active_view_mode();
        let tile_size = self.active_tile_size();
        let show_search = self.active_show_search();
        let effective_query = if show_search {
            self.search_query.as_str()
        } else {
            ""
        };

        let (new_filtered, new_sections) = {
            let items = match self.active_tab {
                ActiveTab::Desktop => self.desktop.items(),
                ActiveTab::StartMenu => self.start_menu.items(),
                ActiveTab::User(idx) => self
                    .group
                    .tabs
                    .get(idx)
                    .map(|t| t.items.as_slice())
                    .unwrap_or(&[]),
            };
            let filtered = filter_and_sort_indices(items, effective_query, sort_mode);
            let sections = if sort_mode == SortMode::Grouped {
                build_grouped_sections(
                    items,
                    &filtered,
                    self.strings.group_pinned,
                    self.strings.group_apps,
                    self.strings.group_folders,
                    self.strings.group_other,
                )
            } else {
                Vec::new()
            };
            (filtered, sections)
        };
        self.filtered_indices = new_filtered;
        self.grouped_sections = new_sections;
        let grouped_opt = if sort_mode == SortMode::Grouped {
            Some(self.grouped_sections.as_slice())
        } else {
            None
        };

        let labels = self.tab_labels();
        let ordered_tabs = self.ordered_tab_slots();
        let sys_enabled = self.config.system_shortcuts.enabled_list();

        self.layout = compute_layout(&LayoutInput {
            width: self.logical_w,
            height: self.logical_h,
            show_search_bar: show_search,
            has_search_text: show_search && !self.search_query.is_empty(),
            tile_size,
            view_mode,
            tab_labels: &labels,
            ordered_tabs: &ordered_tabs,
            active_tab_slot: self.active_tab.to_slot(),
            desktop_tab_label: self.strings.tab_desktop,
            start_menu_tab_label: self.strings.tab_start_menu,
            enabled_system_shortcuts: &sys_enabled,
            flat_indices: &self.filtered_indices,
            grouped_sections: grouped_opt,
            show_add_tile: !self.active_tab.is_virtual() && effective_query.is_empty(),
            can_add: !self.group.visible_own_tabs().is_empty(),
            can_add_tab: self.group.visible_sections(&self.config).groups,
            update_available: self.updater.available().is_some(),
            scroll_y: self.scroll_y,
        });
        self.scroll_y = self.layout.scroll_y;
    }

    fn status_hint(&self) -> Option<String> {
        match &self.hovered {
            HitTarget::NewTabButton => Some(self.strings.tab_new.to_string()),
            HitTarget::Tab(i) => self.group.tabs.get(*i).map(|t| t.name.clone()),
            HitTarget::DesktopTab => Some(self.strings.tab_desktop.to_string()),
            HitTarget::StartMenuTab => Some(self.strings.tab_start_menu.to_string()),
            HitTarget::AddButton | HitTarget::AddTile => Some(self.strings.tooltip_add.to_string()),
            HitTarget::SearchToggle => Some(self.strings.ctx_toggle_search.to_string()),
            HitTarget::PinButton => Some(self.strings.tooltip_pin.to_string()),
            HitTarget::SettingsButton => Some(self.strings.tooltip_settings.to_string()),
            HitTarget::SortModeBtn(m) => Some(
                match m {
                    SortMode::Manual => self.strings.sort_manual,
                    SortMode::MostRecent => self.strings.sort_mru,
                    SortMode::Grouped => self.strings.sort_grouped,
                    SortMode::Alphabetical => self.strings.sort_alpha,
                }
                .to_string(),
            ),
            HitTarget::TileSizeToggle => Some(
                match self.active_tile_size() {
                    TileSize::Compact => self.strings.tile_compact,
                    TileSize::Normal => self.strings.tile_normal,
                    TileSize::Large => self.strings.tile_large,
                }
                .to_string(),
            ),
            HitTarget::ViewModeToggle => Some(
                match self.active_view_mode() {
                    ViewMode::Grid => self.strings.view_list,
                    ViewMode::List => self.strings.view_grid,
                }
                .to_string(),
            ),
            HitTarget::SystemShortcut(k) => {
                Some(self.strings.system_shortcut_label(*k).to_string())
            }
            HitTarget::Tile(idx) => self.active_items().get(*idx).map(|it| it.name.clone()),
            HitTarget::UpdateNotice => self
                .updater
                .available()
                .map(|v| format!("{} {v}", self.strings.update_available)),
            _ => None,
        }
    }

    fn paint(&mut self) {
        self.recompute_layout();
        let tab_labels = self.tab_labels();
        let hint = if self.updater.is_user_job_running() {
            Some(self.strings.update_installing.to_string())
        } else {
            self.status_hint()
        };
        let update_label = self.updater.available().map(|v| format!("↑ {v}"));
        let selected_item_index = self
            .selected_pos
            .and_then(|pos| self.layout.tiles.get(pos).map(|t| t.item_index));

        let items_slice: &[ShortcutItem] = match self.active_tab {
            ActiveTab::Desktop => self.desktop.items(),
            ActiveTab::StartMenu => self.start_menu.items(),
            ActiveTab::User(idx) => self
                .group
                .tabs
                .get(idx)
                .map(|t| t.items.as_slice())
                .unwrap_or(&[]),
        };
        let ctx = DrawContext {
            dark_mode: self.dark_mode,
            has_backdrop: self.has_backdrop,
            layout: &self.layout,
            items: items_slice,
            search_query: &self.search_query,
            show_search_bar: self.active_show_search(),
            search_focused: self.search_focused,
            sort_mode: self.active_sort_mode(),
            view_mode: self.active_view_mode(),
            tile_size: self.active_tile_size(),
            pinned: self.pinned,
            active_tab_slot: self.active_tab.to_slot(),
            tab_labels: &tab_labels,
            hovered: &self.hovered,
            selected_item_index,
            dragging_item_index: self.drag.as_ref().filter(|d| d.active).map(|d| d.item_idx),
            drop_target_item_index: self.drag.as_ref().filter(|d| d.active).and_then(|d| d.drop_target_idx),
            dragging_tab: self.tab_drag.as_ref().filter(|d| d.active).map(|d| d.slot),
            drop_target_tab: self.tab_drag.as_ref().filter(|d| d.active).and_then(|d| d.drop_target),
            status_hint: hint.as_deref(),
            update_label: update_label.as_deref(),
            strings: self.strings,
        };

        let rt_ms = self.renderer.draw(
            self.hwnd,
            self.width_px,
            self.height_px,
            self.dpi_scale,
            &mut self.icon_cache,
            &ctx,
        );

        if self.first_frame_ms.is_none() {
            let ms = self.start_instant.elapsed().as_secs_f64() * 1000.0;
            self.first_frame_ms = Some(ms);
            if self.bench_mode {
                let msg = format!(
                    "angru_bench first_frame_ms={:.2} t_cfg={:.2} t_fac={:.2} t_wnd={:.2} rt_init={:.2} group={} items={} dark={}\n",
                    ms,
                    self.t_cfg_ms,
                    self.t_fac_ms,
                    self.t_wnd_ms,
                    rt_ms.unwrap_or(0.0),
                    self.group.id,
                    self.active_items().len(),
                    self.dark_mode
                );
                print!("{msg}");
                let _ = std::fs::write(self.paths.root.join("bench.log"), msg);
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
        }
    }

    fn request_repaint(&self) {
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    fn apply_taskbar_identity(&mut self) {
        let stable_ico = self.paths.group_icon_file(&self.group.id);
        let built_pair = rebuild_group_ico(
            &self.paths,
            &self.group,
            self.config.default_sort,
            self.config.dynamic_group_icon,
            &mut self.icon_cache,
            false,
            false,
        );
        let ico_path = built_pair
            .as_ref()
            .map(|(p, _)| p.clone())
            .unwrap_or_else(|| stable_ico.clone());
        let rebuilt = built_pair.as_ref().map(|(_, r)| *r).unwrap_or(false);
        let ico_opt = if ico_path.exists() {
            Some(ico_path.as_path())
        } else {
            None
        };
        if let Ok(exe_path) = std::env::current_exe() {
            set_window_taskbar_identity(
                self.hwnd,
                &exe_path,
                &self.group.id,
                &self.group.name,
                ico_opt,
            );
            if rebuilt && !self.bench_mode {
                if let Some(ico) = ico_opt {
                    let _ = sync_pinned_taskbar_shortcuts(
                        &exe_path,
                        &self.group.id,
                        ico,
                        Some(&self.paths.shortcuts_dir),
                    );
                }
            }
        }
        if let Some(ico) = ico_opt {
            // Invalidate in-UI cached bitmap of this group's icon so Row 2 updates immediately.
            for p in [stable_ico.as_path(), ico] {
                let grp_key = format!("grpico:{}", p.to_string_lossy().to_lowercase());
                self.icon_cache.invalidate(&grp_key);
                self.renderer.invalidate_bitmap(&grp_key);
            }

            let big_sz = (48.0 * self.dpi_scale).round().clamp(32.0, 96.0) as i32;
            unsafe {
                if let Some(big) = load_hicon_from_ico(ico, big_sz) {
                    SendMessageW(
                        self.hwnd,
                        WM_SETICON,
                        WPARAM(ICON_BIG as usize),
                        LPARAM(big.0 as isize),
                    );
                    if !self.icon_big.is_invalid() {
                        let _ = DestroyIcon(self.icon_big);
                    }
                    self.icon_big = big;
                }
                if let Some(small) = load_hicon_from_ico(ico, 16) {
                    SendMessageW(
                        self.hwnd,
                        WM_SETICON,
                        WPARAM(ICON_SMALL as usize),
                        LPARAM(small.0 as isize),
                    );
                    if !self.icon_small.is_invalid() {
                        let _ = DestroyIcon(self.icon_small);
                    }
                    self.icon_small = small;
                }
            }
        }
    }

    fn sync_group_icon_and_taskbar(&mut self, force: bool) {
        if let Some((ver_ico, changed)) = rebuild_group_ico(
            &self.paths,
            &self.group,
            self.config.default_sort,
            self.config.dynamic_group_icon,
            &mut self.icon_cache,
            true,
            force,
        ) {
            if changed || force {
                if !self.bench_mode {
                    if let Ok(exe_path) = std::env::current_exe() {
                        let _ = sync_pinned_taskbar_shortcuts(
                            &exe_path,
                            &self.group.id,
                            &ver_ico,
                            Some(&self.paths.shortcuts_dir),
                        );
                    }
                }
                self.apply_taskbar_identity();
            }
        }
    }

    fn switch_group(&mut self, new_group_id: &str) {
        let safe_id = sanitize_slug(new_group_id);
        self.group = self.paths.load_group(&safe_id, self.strings.tab_general);
        self.group.keep_one_visible(&self.config);
        self.active_tab = resolve_saved_active_tab(&self.group, &self.config);
        self.fit_window_to_tab();
        self.search_query.clear();
        self.tab_search_queries.clear();
        self.scroll_y = 0.0;
        self.selected_pos = None;
        let title_w = to_wide_null(&window_title_for_group(&self.group.id));
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(title_w.as_ptr()));
        }
        self.apply_taskbar_identity();
        self.request_repaint();
    }

    /// Goes to one of the user's own tabs before something is added. If all of them are hidden,
    /// asks whether to show them, so nothing ends up where the user cannot see it.
    fn ensure_user_tab_active(&mut self) -> bool {
        if !self.active_tab.is_virtual() {
            return true;
        }
        if self.group.visible_own_tabs().is_empty() {
            let was_open = std::mem::replace(&mut self.modal_open, true);
            let show = ask_show_own_tabs(self.hwnd, self.strings);
            self.modal_open = was_open;
            if !was_open {
                unsafe {
                    let _ = SetForegroundWindow(self.hwnd);
                }
            }
            if !show {
                return false;
            }
            self.group.show_own_tabs(&self.config);
        }
        let visible = self.group.visible_own_tabs();
        let last = self.group.tabs.get(self.group.active_tab_index).map(|t| t.id.clone());
        let id = last.filter(|id| visible.contains(id)).or_else(|| visible.first().cloned());
        let Some(tab) = id.and_then(|id| tab_by_id(&self.group, &id)) else {
            return false;
        };
        self.set_active_tab_and_save(tab);
        true
    }

    fn add_multiple_paths(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        if !self.ensure_user_tab_active() {
            return;
        }
        let mut added = false;
        for path in paths {
            let orig_str = path.to_string_lossy().to_string();
            let orig_ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();

            let item = resolve_dropped_path(path, Some(&self.paths.links_dir));
            if let Some(key) = item.icon_cache_key() {
                match &item.icon {
                    IconSpec::CustomFile(p) if !p.is_empty() => {
                        self.icon_cache.precache(&key, p, true);
                    }
                    IconSpec::Auto if orig_ext == "lnk" || orig_ext == "url" => {
                        // Extract icon straight from the original .lnk/.url to preserve custom icons (e.g. .bat shortcuts).
                        if !self.icon_cache.precache_from_source(&key, &orig_str, false) {
                            self.icon_cache.precache(&key, &item.target, false);
                        }
                    }
                    _ => {
                        self.icon_cache.precache(&key, &item.target, false);
                    }
                }
            }
            if let Some(items) = self.active_items_mut() {
                items.push(item);
                added = true;
            }
        }
        if added {
            let _ = self.paths.save_group(&self.group);
            self.sync_group_icon_and_taskbar(true);
        }
        self.request_repaint();
    }

    fn add_path_item(&mut self, path: &std::path::Path) {
        self.add_multiple_paths(&[path.to_path_buf()]);
    }

    fn import_start_menu_apps(&mut self) {
        let apps = scan_installed_shortcuts();
        if apps.is_empty() {
            return;
        }
        if !self.ensure_user_tab_active() {
            return;
        }
        let existing_names: HashSet<String> = self
            .active_items()
            .iter()
            .map(|it| normalize_for_search(&it.name))
            .collect();
        let to_add: Vec<PathBuf> = apps
            .into_iter()
            .filter(|a| !existing_names.contains(&normalize_for_search(&a.name)))
            .map(|a| a.path)
            .collect();
        self.add_multiple_paths(&to_add);
    }

    fn launch_tile_index(&mut self, item_idx: usize) {
        let item_clone = if self.active_tab.is_virtual() {
            self.active_items().get(item_idx).cloned()
        } else {
            if let Some(items) = self.active_items_mut() {
                if let Some(it) = items.get_mut(item_idx) {
                    it.use_count = it.use_count.saturating_add(1);
                    it.last_used = unix_now_secs();
                    let cloned = it.clone();
                    let _ = self.paths.save_group(&self.group);
                    Some(cloned)
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(it) = item_clone {
            launch_item(&it);
            if !self.active_tab.is_virtual() {
                self.sync_group_icon_and_taskbar(false);
            }
            if self.config.close_on_launch && !self.pinned {
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
        }
    }

    fn show_tile_context_menu(&mut self, item_idx: usize, screen_pt: POINT) {
        let Some(item) = self.active_items().get(item_idx).cloned() else {
            return;
        };
        let is_virtual = self.active_tab.is_virtual();
        self.modal_open = true;
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                self.modal_open = false;
                return;
            };
            append_menu_str(menu, 1, self.strings.ctx_open);
            append_menu_str(menu, 2, self.strings.ctx_open_location);
            append_menu_str(menu, 9, self.strings.ctx_save_to_desktop);
            append_menu_str(menu, 10, self.strings.ctx_save_to_folder);
            if !is_virtual {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                append_menu_str(
                    menu,
                    8,
                    if item.pinned {
                        self.strings.ctx_unpin_item
                    } else {
                        self.strings.ctx_pin_item
                    },
                );
                append_menu_str(menu, 3, self.strings.ctx_edit);
                append_menu_str(menu, 7, self.strings.ctx_set_emoji);
                append_menu_str(menu, 4, self.strings.ctx_pick_icon);
                append_menu_str(menu, 5, self.strings.ctx_reset_icon);
                if self.group.visible_own_tabs().len() > 1 {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    for (ti, tab) in self.group.tabs.iter().enumerate() {
                        if ActiveTab::User(ti) != self.active_tab && !tab.hidden {
                            let lbl = format!("{} → {}", self.strings.ctx_move_to_tab, tab.name);
                            append_menu_str(menu, 100 + ti, &lbl);
                        }
                    }
                }
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                append_menu_str(menu, 6, self.strings.ctx_delete);
            }

            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
                screen_pt.x,
                screen_pt.y,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);

            let cid = cmd.0 as usize;
            match cid {
                1 => self.launch_tile_index(item_idx),
                2 => open_file_location(&item.target),
                9 | 10 => {
                    let dir = if cid == 9 { desktop_folder() } else { pick_folder_dialog(self.hwnd) };
                    let result = match dir {
                        Some(dir) => export_shortcut(&item, &dir, &self.paths.root),
                        None if cid == 9 => Err("Desktop".to_string()),
                        None => Ok(()),
                    };
                    if let Err(detail) = result {
                        tell_shortcut_failed(self.hwnd, self.strings, &detail);
                    }
                }
                8 => {
                    if let Some(items) = self.active_items_mut() {
                        if let Some(slot) = items.get_mut(item_idx) {
                            slot.pinned = !slot.pinned;
                            let _ = self.paths.save_group(&self.group);
                        }
                    }
                }
                3 => {
                    if let Some(updated) = show_edit_item_dialog(self.hwnd, &item, false, self.strings) {
                        if let Some(old_k) = item.icon_cache_key() {
                            self.icon_cache.invalidate(&old_k);
                            self.renderer.invalidate_bitmap(&old_k);
                        }
                        if let Some(new_k) = updated.icon_cache_key() {
                            self.icon_cache.invalidate(&new_k);
                            self.renderer.invalidate_bitmap(&new_k);
                        }
                        if let Some(items) = self.active_items_mut() {
                            if let Some(slot) = items.get_mut(item_idx) {
                                *slot = updated;
                                let _ = self.paths.save_group(&self.group);
                                self.sync_group_icon_and_taskbar(true);
                            }
                        }
                    }
                }
                4 => {
                    if let Some(icon_path) = pick_file_dialog(self.hwnd, &icon_file_filter()) {
                        let pstr = icon_path.to_string_lossy().to_string();
                        if let Some(old_k) = item.icon_cache_key() {
                            self.renderer.invalidate_bitmap(&old_k);
                        }
                        if let Some(items) = self.active_items_mut() {
                            if let Some(slot) = items.get_mut(item_idx) {
                                slot.icon = IconSpec::CustomFile(pstr);
                                if let Some(new_k) = slot.icon_cache_key() {
                                    self.icon_cache.invalidate(&new_k);
                                    self.renderer.invalidate_bitmap(&new_k);
                                }
                                let _ = self.paths.save_group(&self.group);
                                self.sync_group_icon_and_taskbar(true);
                            }
                        }
                    }
                }
                5 => {
                    if let Some(old_k) = item.icon_cache_key() {
                        self.icon_cache.invalidate(&old_k);
                        self.renderer.invalidate_bitmap(&old_k);
                    }
                    if let Some(items) = self.active_items_mut() {
                        if let Some(slot) = items.get_mut(item_idx) {
                            slot.icon = IconSpec::Auto;
                            let _ = self.paths.save_group(&self.group);
                            self.sync_group_icon_and_taskbar(true);
                        }
                    }
                }
                7 => {
                    let current_em = match &item.icon {
                        IconSpec::Emoji(e) => Some(e.as_str()),
                        _ => None,
                    };
                    if let Some((_name, em_opt)) = show_input_dialog(
                        self.hwnd,
                        self.strings.ctx_set_emoji,
                        &item.name,
                        current_em,
                        true,
                        self.strings,
                    ) {
                        if let Some(old_k) = item.icon_cache_key() {
                            self.renderer.invalidate_bitmap(&old_k);
                        }
                        if let Some(items) = self.active_items_mut() {
                            if let Some(slot) = items.get_mut(item_idx) {
                                slot.icon = match em_opt {
                                    Some(em) if !em.trim().is_empty() => IconSpec::Emoji(em),
                                    _ => IconSpec::Auto,
                                };
                                let _ = self.paths.save_group(&self.group);
                                self.sync_group_icon_and_taskbar(true);
                            }
                        }
                    }
                }
                6 => {
                    if let Some(items) = self.active_items_mut() {
                        if item_idx < items.len() {
                            items.remove(item_idx);
                            let _ = self.paths.save_group(&self.group);
                            self.sync_group_icon_and_taskbar(true);
                        }
                    }
                }
                c if c >= 100 && c < 100 + self.group.tabs.len() => {
                    let dst_tab = c - 100;
                    if ActiveTab::User(dst_tab) != self.active_tab {
                        let moved = if let ActiveTab::User(src_tab) = self.active_tab {
                            self.group.tabs.get_mut(src_tab).and_then(|t| {
                                if item_idx < t.items.len() {
                                    Some(t.items.remove(item_idx))
                                } else {
                                    None
                                }
                            })
                        } else {
                            None
                        };
                        if let Some(it) = moved {
                            if let Some(dest) = self.group.tabs.get_mut(dst_tab) {
                                dest.items.push(it);
                                let _ = self.paths.save_group(&self.group);
                                self.sync_group_icon_and_taskbar(true);
                            }
                        }
                    }
                }
                _ => {}
            }
            self.modal_open = false;
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.request_repaint();
    }

    fn add_manual_item(&mut self) {
        if !self.ensure_user_tab_active() {
            return;
        }
        let blank = ShortcutItem {
            id: generate_id(),
            ..Default::default()
        };
        if let Some(mut item) = show_edit_item_dialog(self.hwnd, &blank, true, self.strings) {
            if item.target.trim().is_empty() {
                return;
            }
            if item.name.trim().is_empty() {
                let p = std::path::Path::new(item.target.trim());
                item.name = p
                    .file_stem()
                    .or_else(|| p.file_name())
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| item.target.clone());
            }
            if let Some(key) = item.icon_cache_key() {
                let (src, is_custom) = match &item.icon {
                    IconSpec::CustomFile(p) if !p.is_empty() => (p.as_str(), true),
                    _ => (item.target.as_str(), false),
                };
                self.icon_cache.precache(&key, src, is_custom);
            }
            if let Some(items) = self.active_items_mut() {
                items.push(item);
                let _ = self.paths.save_group(&self.group);
                self.sync_group_icon_and_taskbar(true);
            }
        }
    }

    fn show_add_menu(&mut self, screen_pt: POINT) {
        self.modal_open = true;
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                self.modal_open = false;
                return;
            };
            append_menu_str(menu, 1, self.strings.ctx_add_installed);
            append_menu_str(menu, 5, self.strings.ctx_import_start_menu);
            append_menu_str(menu, 2, self.strings.ctx_add_manual);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_menu_str(menu, 3, self.strings.ctx_add_folder);
            append_menu_str(menu, 4, self.strings.ctx_add_file);
            // A single tab has no tab row with a + button.
            if self.ordered_tab_slots().len() == 1 {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                append_menu_str(menu, 6, self.strings.tab_new);
            }

            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
                screen_pt.x,
                screen_pt.y,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);

            match cmd.0 {
                1 => {
                    let picked = show_installed_apps_dialog(self.hwnd, self.strings);
                    self.add_multiple_paths(&picked);
                }
                5 => self.import_start_menu_apps(),
                2 => self.add_manual_item(),
                3 => {
                    if let Some(p) = pick_folder_dialog(self.hwnd) {
                        self.add_path_item(&p);
                    }
                }
                4 => {
                    if let Some(p) = pick_file_dialog(self.hwnd, &app_file_filter()) {
                        self.add_path_item(&p);
                    }
                }
                6 => self.create_new_tab(),
                _ => {}
            }
            self.modal_open = false;
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.request_repaint();
    }

    fn show_grid_context_menu(&mut self, screen_pt: POINT) {
        self.modal_open = true;
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                self.modal_open = false;
                return;
            };
            match self.active_tab {
                ActiveTab::Desktop | ActiveTab::StartMenu => {
                    append_menu_str(menu, 10, self.strings.ctx_refresh);
                }
                ActiveTab::User(_) => {
                    append_menu_str(menu, 1, self.strings.ctx_add_installed);
                    append_menu_str(menu, 6, self.strings.ctx_import_start_menu);
                    append_menu_str(menu, 4, self.strings.ctx_add_manual);
                    append_menu_str(menu, 2, self.strings.ctx_add_folder);
                    append_menu_str(menu, 5, self.strings.ctx_add_file);
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    append_menu_str(menu, 3, self.strings.tab_new);
                    // Without a tab row there is no tab to right-click.
                    if self.ordered_tab_slots().len() == 1 {
                        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                        self.append_tab_actions(menu);
                    }
                }
            }

            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
                screen_pt.x,
                screen_pt.y,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);

            match cmd.0 {
                1 => {
                    let picked = show_installed_apps_dialog(self.hwnd, self.strings);
                    self.add_multiple_paths(&picked);
                }
                6 => self.import_start_menu_apps(),
                2 => {
                    if let Some(p) = pick_folder_dialog(self.hwnd) {
                        self.add_path_item(&p);
                    }
                }
                5 => {
                    if let Some(p) = pick_file_dialog(self.hwnd, &app_file_filter()) {
                        self.add_path_item(&p);
                    }
                }
                4 => self.add_manual_item(),
                3 => self.create_new_tab(),
                10 => {
                    if self.active_tab == ActiveTab::Desktop {
                        self.desktop.load_if_needed(
                            &self.paths.desktop_cache_file,
                            self.config.desktop_show_all_files,
                            true,
                        );
                    } else if self.active_tab == ActiveTab::StartMenu {
                        self.start_menu
                            .load_if_needed(&self.paths.startmenu_cache_file, true);
                    }
                    self.renderer.clear_bitmaps();
                }
                action => {
                    if let ActiveTab::User(idx) = self.active_tab {
                        self.run_tab_action(action as usize, idx);
                    }
                }
            }
            self.modal_open = false;
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.request_repaint();
    }

    fn show_tab_context_menu(&mut self, tab_idx: usize, screen_pt: POINT) {
        self.modal_open = true;
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                self.modal_open = false;
                return;
            };
            self.append_tab_actions(menu);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let srch_on = self.tab_show_search(ActiveTab::User(tab_idx));
            let srch_prefix = if srch_on { "✓ " } else { "   " };
            append_menu_str(menu, 3, &format!("{srch_prefix}{}", self.strings.ctx_toggle_search));
            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
                screen_pt.x,
                screen_pt.y,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            match cmd.0 {
                3 => {
                    let cur = self.tab_show_search(ActiveTab::User(tab_idx));
                    self.set_tab_show_search(ActiveTab::User(tab_idx), !cur);
                }
                action => self.run_tab_action(action as usize, tab_idx),
            }
            self.modal_open = false;
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.request_repaint();
    }

    fn show_virtual_tab_context_menu(&mut self, tab: ActiveTab, screen_pt: POINT) {
        self.modal_open = true;
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                self.modal_open = false;
                return;
            };
            let srch_on = self.tab_show_search(tab);
            let srch_prefix = if srch_on { "✓ " } else { "   " };
            append_menu_str(menu, 2, self.strings.ctx_hide_tab);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_menu_str(menu, 1, &format!("{srch_prefix}{}", self.strings.ctx_toggle_search));
            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
                screen_pt.x,
                screen_pt.y,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            match cmd.0 {
                1 => self.set_tab_show_search(tab, !srch_on),
                2 => self.close_tab(tab, false),
                _ => {}
            }
            self.modal_open = false;
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.request_repaint();
    }

    fn create_new_tab(&mut self) {
        self.modal_open = true;
        if let Some((name, emoji)) =
            show_input_dialog(self.hwnd, self.strings.tab_new, "", None, false, self.strings)
        {
            let base_id = sanitize_slug(&name);
            let mut unique_id = base_id.clone();
            let mut n = 2usize;
            while self.group.tabs.iter().any(|t| t.id == unique_id) {
                unique_id = format!("{base_id}-{n}");
                n += 1;
            }
            self.group.tabs.push(TabData {
                id: unique_id,
                name,
                emoji,
                ..TabData::default()
            });
            let new_idx = self.group.tabs.len() - 1;
            self.set_active_tab_and_save(ActiveTab::User(new_idx));
        }
        self.modal_open = false;
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.request_repaint();
    }

    fn open_settings(&mut self) {
        self.modal_open = true;
        if let Some(res) = show_settings_dialog(
            self.hwnd,
            &self.config,
            &self.paths,
            &self.group.id,
            self.strings,
            &self.updater,
        ) {
            self.config = res.config;
            let _ = self.paths.save_config(&self.config);
            self.strings = get_strings(&self.config.language);
            self.dark_mode = resolve_dark_mode(self.config.theme);
            self.has_backdrop = apply_window_style(self.hwnd, self.dark_mode);
            let active_id = self.active_tab_id_str(self.active_tab).unwrap_or_default();
            for (old, new) in &res.changed_groups {
                if new.id == self.group.id {
                    self.group.apply_tab_edits(old, new, &self.config);
                    let _ = self.paths.save_group(&self.group);
                } else {
                    let mut group = self.paths.load_group(&new.id, self.strings.tab_general);
                    group.apply_tab_edits(old, new, &self.config);
                    let _ = self.paths.save_group(&group);
                }
            }
            // Deleting a tab changes the numbers of those after it.
            match tab_by_id(&self.group, &active_id) {
                Some(tab) => self.active_tab = tab,
                None => {
                    self.search_query.clear();
                    self.active_tab = resolve_saved_active_tab(&self.group, &self.config);
                }
            }
            if let Some(gid) = res.switch_to_group {
                self.switch_group(&gid);
            } else {
                if self.ordered_tab_slots().contains(&self.active_tab.to_slot()) {
                    self.fit_window_to_tab();
                } else {
                    // Not remembered, so turning the section on again brings back the last used tab.
                    self.show_tab(resolve_saved_active_tab(&self.group, &self.config));
                }
                self.sync_group_icon_and_taskbar(false);
            }
        }
        self.modal_open = false;
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.request_repaint();
    }

    fn paste_clipboard_to_search(&mut self) {
        unsafe {
            if OpenClipboard(self.hwnd).is_ok() {
                if let Ok(handle) = GetClipboardData(CF_UNICODETEXT) {
                    let hmem = windows::Win32::Foundation::HGLOBAL(handle.0);
                    let units = GlobalSize(hmem) / 2;
                    let ptr = GlobalLock(hmem) as *const u16;
                    if !ptr.is_null() {
                        let clean = clipboard_text(std::slice::from_raw_parts(ptr, units.min(256)));
                        self.search_query.push_str(&clean);
                        self.selected_pos = if self.search_query.is_empty() {
                            None
                        } else {
                            Some(0)
                        };
                        self.scroll_y = 0.0;
                        let _ = GlobalUnlock(hmem);
                    }
                }
                let _ = CloseClipboard();
            }
        }
    }

    fn logical_window_size(&self) -> Option<(i32, i32)> {
        let mut rc = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut rc) }.ok()?;
        let logical = |px: i32| (px as f32 / self.dpi_scale).round() as i32;
        Some((
            logical(rc.right - rc.left).clamp(185, 1100),
            logical(rc.bottom - rc.top).clamp(self.min_height(), self.max_height()),
        ))
    }

    fn min_height(&self) -> i32 {
        height_for_tabs(MIN_WINDOW_HEIGHT, self.ordered_tab_slots().len())
    }

    fn max_height(&self) -> i32 {
        height_for_tabs(900, self.ordered_tab_slots().len())
    }

    /// Called after the user moved or resized the window. Sizes that angru chose are not saved.
    fn save_window_size_set_by_user(&mut self) {
        let before = self.size_before_drag.take();
        let Some(size) = self.logical_window_size() else {
            return;
        };
        if before.is_some_and(|b| b != size) {
            let size = (size.0, height_with_tab_row(size.1, self.ordered_tab_slots().len()));
            self.config.set_window_size(self.active_tab.kind(), size);
            let _ = self.paths.save_config(&self.config);
        }
    }

    /// The Desktop and Start Menu tabs use a taller window than the user's own tabs.
    fn fit_window_to_tab(&mut self) {
        let (width, height) = self.config.window_size(self.active_tab.kind());
        let size = (width, height_for_tabs(height, self.ordered_tab_slots().len()));
        let mut cur = RECT::default();
        if unsafe { GetWindowRect(self.hwnd, &mut cur) }.is_err() {
            return;
        }
        let Some(new) = compute_resized_rect(cur, size).filter(|new| *new != cur) else {
            return;
        };
        let (w, h) = (new.right - new.left, new.bottom - new.top);
        if (w, h) == (cur.right - cur.left, cur.bottom - cur.top) {
            return;
        }
        unsafe {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            if SetWindowPos(self.hwnd, None, new.left, new.top, w, h, flags).is_err() {
                return;
            }
        }
        self.width_px = w as u32;
        self.height_px = h as u32;
        self.logical_w = w as f32 / self.dpi_scale;
        self.logical_h = h as f32 / self.dpi_scale;
        self.request_repaint();
    }

    /// Selects a clicked tab and gets ready to drag it.
    fn press_tab(&mut self, tab: ActiveTab) {
        self.set_active_tab_and_save(tab);
        // The window may have moved under the cursor, so ask where the cursor is now.
        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
            let _ = ScreenToClient(self.hwnd, &mut pt);
            let _ = SetCapture(self.hwnd);
        }
        self.tab_drag = Some(TabDragState {
            slot: tab.to_slot(),
            start_x: pt.x as f32 / self.dpi_scale,
            active: false,
            drop_target: None,
        });
        self.request_repaint();
    }
}

fn resolve_dark_mode(theme: ThemeMode) -> bool {
    match theme {
        ThemeMode::Auto => is_system_dark_mode(),
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
    }
}

/// Text up to the terminator. Another program may have put it there without one.
fn clipboard_text(units: &[u16]) -> String {
    let len = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..len])
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

unsafe fn append_menu_str(
    menu: windows::Win32::UI::WindowsAndMessaging::HMENU,
    id: usize,
    text: &str,
) {
    let w = to_wide_null(text);
    let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(w.as_ptr()));
}

pub fn run_flyout(opts: LaunchOptions) -> i32 {
    unsafe {
        // The slowest part that does not need the window, so it runs beside the rest.
        let fonts = Fonts::start_loading();
        let _ = opts.paths_check();
        let config = opts.data_paths.load_config();
        let strings = get_strings(&config.language);
        let mut group = opts
            .data_paths
            .load_group(&opts.group_id, strings.tab_general);
        group.keep_one_visible(&config);
        let dark_mode = resolve_dark_mode(config.theme);
        let t_cfg_ms = opts.start_instant.elapsed().as_secs_f64() * 1000.0;
        let renderer = match Renderer::new(fonts) {
            Ok(r) => r,
            Err(_) => return 1,
        };
        let t_fac_ms = opts.start_instant.elapsed().as_secs_f64() * 1000.0;

        let hinst = match GetModuleHandleW(None) {
            Ok(h) => h,
            Err(_) => return 1,
        };
        let class_w = to_wide_null(WINDOW_CLASS_NAME);
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class_w.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let initial_tab = resolve_saved_active_tab(&group, &config);
        let (width, height) = config.window_size(initial_tab.kind());
        let tab_count = group.ordered_tab_ids(group.visible_sections(&config)).len();
        let min_height = height_for_tabs(MIN_WINDOW_HEIGHT, tab_count);
        let rect = compute_flyout_rect((width, height_for_tabs(height, tab_count)));
        let w_px = (rect.right - rect.left).max(185);
        let h_px = (rect.bottom - rect.top).max(min_height);
        let title_w = to_wide_null(&window_title_for_group(&group.id));

        let hwnd = match CreateWindowExW(
            WS_EX_TOPMOST,
            PCWSTR(class_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP,
            rect.left,
            rect.top,
            w_px,
            h_px,
            None,
            None,
            hinst,
            None,
        ) {
            Ok(h) => h,
            Err(_) => return 1,
        };

        let has_backdrop = apply_window_style(hwnd, dark_mode);
        DragAcceptFiles(hwnd, true);

        let mut crect = RECT::default();
        let _ = GetClientRect(hwnd, &mut crect);
        let cw = (crect.right - crect.left).max(1) as u32;
        let ch = (crect.bottom - crect.top).max(1) as u32;
        let actual_scale = dpi_scale(hwnd);

        let initial_search_focused = match initial_tab {
            ActiveTab::User(idx) => group
                .tabs
                .get(idx)
                .and_then(|t| t.show_search)
                .unwrap_or(false),
            ActiveTab::Desktop => config.desktop_show_search.unwrap_or(true),
            ActiveTab::StartMenu => config.start_menu_show_search.unwrap_or(true),
        };
        let mut state = Box::new(AppState {
            hwnd,
            paths: opts.data_paths.clone(),
            config,
            group,
            desktop: DesktopCache::new(),
            start_menu: StartMenuCache::new(),
            icon_cache: IconCache::new(opts.data_paths.icons_cache_dir.clone()),
            renderer,
            strings,
            dark_mode,
            has_backdrop,
            dpi_scale: actual_scale,
            width_px: cw,
            height_px: ch,
            logical_w: cw as f32 / actual_scale,
            logical_h: ch as f32 / actual_scale,
            size_before_drag: None,
            search_query: String::new(),
            tab_search_queries: HashMap::new(),
            search_focused: initial_search_focused,
            active_tab: initial_tab,
            pinned: false,
            modal_open: false,
            scroll_y: 0.0,
            hovered: HitTarget::None,
            selected_pos: None,
            tracking_leave: false,
            drag: None,
            tab_drag: None,
            middle_press: None,
            last_tab_press: None,
            layout: Layout::default(),
            filtered_indices: Vec::new(),
            grouped_sections: Vec::new(),
            icon_big: HICON::default(),
            icon_small: HICON::default(),
            updater: Updater::new(opts.data_paths.update_state_file.clone(), hwnd),
            bench_mode: opts.bench_mode,
            start_instant: opts.start_instant,
            t_cfg_ms,
            t_fac_ms,
            t_wnd_ms: 0.0,
            first_frame_ms: None,
        });

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut *state as *mut AppState as isize);
        state.apply_taskbar_identity();
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        state.t_wnd_ms = opts.start_instant.elapsed().as_secs_f64() * 1000.0;
        let _ = UpdateWindow(hwnd);

        if !opts.bench_mode {
            // After the first frame, so the check never delays opening.
            state.updater.start_daily_check(state.config.check_updates);
        }

        let state_ptr: *mut AppState = &mut *state;
        let mut msg = MSG::default();
        loop {
            // Reported between messages, never from inside `wnd_proc`. After the window is gone
            // (e.g. closed by a launch) the remaining issues are shown below without an owner.
            if !opts.bench_mode && opts.data_paths.has_issues() && IsWindow(hwnd).as_bool() {
                (*state_ptr).modal_open = true;
                show_storage_issues(hwnd, &opts.data_paths, (*state_ptr).strings);
                (*state_ptr).modal_open = false;
                let _ = SetForegroundWindow(hwnd);
            }
            if let Some(event) = (*state_ptr).updater.take_event() {
                (*state_ptr).modal_open = true;
                let updater = Arc::clone(&(*state_ptr).updater);
                show_update_event(hwnd, &updater, (*state_ptr).strings, event);
                (*state_ptr).modal_open = false;
                (*state_ptr).request_repaint();
                let _ = SetForegroundWindow(hwnd);
            }
            if GetMessageW(&mut msg, None, 0, 0).0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let strings = state.strings;
        drop(state);
        if !opts.bench_mode {
            show_storage_issues(HWND::default(), &opts.data_paths, strings);
        }
        0
    }
}

impl LaunchOptions {
    fn paths_check(&self) -> std::io::Result<()> {
        self.data_paths.ensure_dirs()
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;

    match msg {
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = ScreenToClient(hwnd, &mut pt);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let b = (6.0 * st.dpi_scale).round() as i32;
            let left = pt.x < b;
            let right = pt.x >= rc.right - b;
            let top = pt.y < b;
            let bottom = pt.y >= rc.bottom - b;

            let ht = match (left, right, top, bottom) {
                (true, _, true, _) => HTTOPLEFT,
                (_, true, true, _) => HTTOPRIGHT,
                (true, _, _, true) => HTBOTTOMLEFT,
                (_, true, _, true) => HTBOTTOMRIGHT,
                (true, _, _, _) => HTLEFT,
                (_, true, _, _) => HTRIGHT,
                (_, _, true, _) => HTTOP,
                (_, _, _, true) => HTBOTTOM,
                _ => HTCLIENT,
            };
            return LRESULT(ht as isize);
        }
        WM_GETMINMAXINFO => {
            let mmi = lparam.0 as *mut MINMAXINFO;
            if !mmi.is_null() {
                (*mmi).ptMinTrackSize.x = (185.0 * st.dpi_scale).round() as i32;
                (*mmi).ptMinTrackSize.y = (st.min_height() as f32 * st.dpi_scale).round() as i32;
                (*mmi).ptMaxTrackSize.x = (1100.0 * st.dpi_scale).round() as i32;
                (*mmi).ptMaxTrackSize.y = (st.max_height() as f32 * st.dpi_scale).round() as i32;
            }
            return LRESULT(0);
        }
        WM_EXITSIZEMOVE => {
            st.save_window_size_set_by_user();
            return LRESULT(0);
        }
        WM_ENTERSIZEMOVE => {
            st.size_before_drag = st.logical_window_size();
            return LRESULT(0);
        }
        WM_PAINT => {
            st.paint();
            let _ = ValidateRect(hwnd, None);
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as f32;
            if new_dpi > 0.0 {
                st.dpi_scale = new_dpi / 96.0;
            }
            let suggested = lparam.0 as *const RECT;
            if !suggested.is_null() {
                let r = *suggested;
                let w = (r.right - r.left).max(1);
                let h = (r.bottom - r.top).max(1);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                st.width_px = w as u32;
                st.height_px = h as u32;
                st.logical_w = w as f32 / st.dpi_scale;
                st.logical_h = h as f32 / st.dpi_scale;
                st.request_repaint();
            }
            return LRESULT(0);
        }
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as u32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
            if w > 0 && h > 0 {
                st.width_px = w;
                st.height_px = h;
                st.dpi_scale = dpi_scale(hwnd);
                st.logical_w = w as f32 / st.dpi_scale;
                st.logical_h = h as f32 / st.dpi_scale;
                st.request_repaint();
            }
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            if !st.tracking_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                st.tracking_leave = true;
            }
            let x = (lparam.0 as i16) as f32 / st.dpi_scale;
            let y = ((lparam.0 >> 16) as i16) as f32 / st.dpi_scale;
            if let Some(ref mut td) = st.tab_drag {
                if !td.active && (x - td.start_x).abs() > 5.0 {
                    td.active = true;
                }
                if td.active {
                    let draggable: Vec<(TabSlot, f32, f32)> = st
                        .layout
                        .tabs
                        .iter()
                        .filter(|t| t.target != TabSlot::NewTab)
                        .map(|t| (t.target, t.rect.x, t.rect.right()))
                        .collect();
                    let new_drop = draggable
                        .iter()
                        .find(|(_, lx, rx)| x >= *lx && x <= *rx)
                        .map(|(s, _, _)| *s)
                        .or_else(|| {
                            draggable.first().and_then(|(s, lx, _)| {
                                if x < *lx {
                                    Some(*s)
                                } else {
                                    draggable.last().map(|(ls, _, _)| *ls)
                                }
                            })
                        });
                    if new_drop != td.drop_target {
                        td.drop_target = new_drop;
                        st.request_repaint();
                    }
                }
                return LRESULT(0);
            }
            if let Some(ref mut d) = st.drag {
                if !st.active_tab.is_virtual() && st.search_query.is_empty() {
                    let dist = (x - d.start_x).hypot(y - d.start_y);
                    if !d.active && dist > 6.0 {
                        d.active = true;
                    }
                    if d.active {
                        let new_drop = match st.layout.hit_test(x, y) {
                            HitTarget::Tile(idx) => Some(idx),
                            _ => None,
                        };
                        if new_drop != d.drop_target_idx {
                            d.drop_target_idx = new_drop;
                            st.request_repaint();
                        }
                    }
                }
                return LRESULT(0);
            }
            let new_hover = st.layout.hit_test(x, y);
            if new_hover != st.hovered {
                st.hovered = new_hover;
                st.request_repaint();
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            if let Some(td) = st.tab_drag.take() {
                let _ = ReleaseCapture();
                if td.active {
                    if let Some(dst_slot) = td.drop_target {
                        if dst_slot != td.slot {
                            if let (Some(from_id), Some(to_id)) =
                                (st.tab_slot_id(td.slot), st.tab_slot_id(dst_slot))
                            {
                                if st.group.reorder_tab_by_id(&from_id, &to_id) {
                                    if let ActiveTab::User(_) = st.active_tab {
                                        st.group.active_tab_id = st.active_tab_id_str(st.active_tab);
                                    }
                                    let _ = st.paths.save_group(&st.group);
                                    st.sync_group_icon_and_taskbar(false);
                                }
                            }
                        }
                    }
                    st.request_repaint();
                }
                return LRESULT(0);
            }
            if let Some(d) = st.drag.take() {
                let _ = ReleaseCapture();
                if d.active {
                    if let Some(dst_idx) = d.drop_target_idx {
                        if dst_idx != d.item_idx && !st.active_tab.is_virtual() {
                            // Materialize current visible order so drag positions always match Vec order.
                            let order: Vec<usize> = st.layout.tiles.iter().map(|t| t.item_index).collect();
                            let src_pos = order.iter().position(|&i| i == d.item_idx);
                            let dst_pos = order.iter().position(|&i| i == dst_idx);
                            if let (Some(from_p), Some(to_p)) = (src_pos, dst_pos) {
                                let should_materialize = st.active_sort_mode() != SortMode::Manual;
                                let did_reorder = if let Some(items) = st.active_items_mut() {
                                    if should_materialize && order.len() == items.len() {
                                        let reordered: Vec<ShortcutItem> =
                                            order.iter().map(|&idx| items[idx].clone()).collect();
                                        *items = reordered;
                                    }
                                    let (from_i, to_i) = if should_materialize && order.len() == items.len() {
                                        (from_p, to_p)
                                    } else {
                                        (d.item_idx, dst_idx)
                                    };
                                    reorder_item(items, from_i, to_i)
                                } else {
                                    false
                                };
                                if did_reorder {
                                    st.set_active_sort_mode(SortMode::Manual);
                                    let _ = st.paths.save_group(&st.group);
                                    st.sync_group_icon_and_taskbar(true);
                                }
                            }
                        }
                    }
                    st.request_repaint();
                } else {
                    st.launch_tile_index(d.item_idx);
                }
                return LRESULT(0);
            }
            return LRESULT(0);
        }
        WM_CAPTURECHANGED => {
            if st.drag.is_some() || st.tab_drag.is_some() {
                st.drag = None;
                st.tab_drag = None;
                st.request_repaint();
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            st.tracking_leave = false;
            st.middle_press = None;
            if st.hovered != HitTarget::None {
                st.hovered = HitTarget::None;
                st.request_repaint();
            }
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32;
            let step = (delta / 120.0) * 48.0;
            let max_s = st.layout.max_scroll();
            let new_y = (st.scroll_y - step).clamp(0.0, max_s);
            if (new_y - st.scroll_y).abs() > 0.1 {
                st.scroll_y = new_y;
                st.request_repaint();
            }
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let cursor_id = match st.hovered {
                    HitTarget::SearchBox => IDC_IBEAM,
                    HitTarget::SearchClear
                    | HitTarget::SearchToggle
                    | HitTarget::AddButton
                    | HitTarget::AddTile
                    | HitTarget::SortModeBtn(_)
                    | HitTarget::TileSizeToggle
                    | HitTarget::ViewModeToggle
                    | HitTarget::PinButton
                    | HitTarget::SettingsButton
                    | HitTarget::Tab(_)
                    | HitTarget::DesktopTab
                    | HitTarget::StartMenuTab
                    | HitTarget::NewTabButton
                    | HitTarget::Tile(_)
                    | HitTarget::UpdateNotice
                    | HitTarget::SystemShortcut(_) => IDC_HAND,
                    HitTarget::GridArea | HitTarget::None => IDC_ARROW,
                };
                if let Ok(cur) = LoadCursorW(None, cursor_id) {
                    let _ = SetCursor(cur);
                    return LRESULT(1);
                }
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let x = (lparam.0 as i16) as f32 / st.dpi_scale;
            let y = ((lparam.0 >> 16) as i16) as f32 / st.dpi_scale;
            let hit = st.layout.hit_test(x, y);
            // The first click may have moved or resized the window, so both must hit the same tab.
            let last_press = std::mem::replace(&mut st.last_tab_press, st.layout.tab_at(x, y));
            if let (WM_LBUTTONDBLCLK, HitTarget::Tab(i)) = (msg, &hit) {
                if last_press == Some(TabSlot::User(*i)) && st.active_tab == ActiveTab::User(*i) {
                    let _ = PostMessageW(hwnd, WM_APP_RENAME_TAB, WPARAM(0), LPARAM(0));
                    return LRESULT(0);
                }
            }
            if let HitTarget::Tile(item_idx) = hit {
                st.drag = Some(DragState {
                    item_idx,
                    start_x: x,
                    start_y: y,
                    active: false,
                    drop_target_idx: None,
                });
                let _ = SetCapture(hwnd);
                return LRESULT(0);
            }
            let _ = SetCapture(hwnd);
            let _ = ReleaseCapture();
            match hit {
                HitTarget::SearchBox => {
                    st.search_focused = true;
                    st.request_repaint();
                }
                HitTarget::SearchClear => {
                    st.search_query.clear();
                    st.search_focused = true;
                    st.selected_pos = None;
                    st.scroll_y = 0.0;
                    st.request_repaint();
                }
                HitTarget::SearchToggle => {
                    let next = !st.active_show_search();
                    st.set_tab_show_search(st.active_tab, next);
                    st.request_repaint();
                }
                HitTarget::AddButton | HitTarget::AddTile => {
                    let _ = PostMessageW(hwnd, WM_APP_OPEN_ADD_MENU, WPARAM(0), LPARAM(0));
                }
                HitTarget::SortModeBtn(mode) => {
                    st.set_active_sort_mode(mode);
                    st.sync_group_icon_and_taskbar(false);
                    st.scroll_y = 0.0;
                    st.request_repaint();
                }
                HitTarget::TileSizeToggle => {
                    let next = st.active_tile_size().next();
                    st.set_active_tile_size(next);
                    st.scroll_y = 0.0;
                    st.request_repaint();
                }
                HitTarget::ViewModeToggle => {
                    let next = match st.active_view_mode() {
                        ViewMode::Grid => ViewMode::List,
                        ViewMode::List => ViewMode::Grid,
                    };
                    st.set_active_view_mode(next);
                    st.scroll_y = 0.0;
                    st.request_repaint();
                }
                HitTarget::PinButton => {
                    st.pinned = !st.pinned;
                    st.request_repaint();
                }
                HitTarget::SettingsButton => {
                    let _ = PostMessageW(hwnd, WM_APP_OPEN_SETTINGS, WPARAM(0), LPARAM(0));
                }
                HitTarget::Tab(idx) => st.press_tab(ActiveTab::User(idx)),
                HitTarget::DesktopTab => st.press_tab(ActiveTab::Desktop),
                HitTarget::StartMenuTab => st.press_tab(ActiveTab::StartMenu),
                HitTarget::NewTabButton => {
                    let _ = PostMessageW(hwnd, WM_APP_NEW_TAB, WPARAM(0), LPARAM(0));
                }
                HitTarget::Tile(item_idx) => {
                    st.launch_tile_index(item_idx);
                }
                HitTarget::SystemShortcut(kind) => {
                    launch_system_shortcut(kind);
                    if st.config.close_on_launch && !st.pinned {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                HitTarget::UpdateNotice => {
                    let _ = PostMessageW(hwnd, WM_APP_INSTALL_UPDATE, WPARAM(0), LPARAM(0));
                }
                HitTarget::None | HitTarget::GridArea => {
                    st.search_focused = false;
                    st.request_repaint();
                    let _ = ReleaseCapture();
                    SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        WPARAM(HTCAPTION as usize),
                        LPARAM(0),
                    );
                }
            }
            return LRESULT(0);
        }
        WM_MBUTTONDOWN => {
            let x = (lparam.0 as i16) as f32 / st.dpi_scale;
            let y = ((lparam.0 >> 16) as i16) as f32 / st.dpi_scale;
            st.middle_press = st.layout.tab_at(x, y);
            return LRESULT(0);
        }
        WM_MBUTTONUP => {
            let x = (lparam.0 as i16) as f32 / st.dpi_scale;
            let y = ((lparam.0 >> 16) as i16) as f32 / st.dpi_scale;
            let released = st.layout.tab_at(x, y);
            let dragging = st.drag.is_some() || st.tab_drag.is_some();
            match middle_clicked_tab(st.middle_press.take(), released).filter(|_| !dragging) {
                Some(TabSlot::User(i)) => st.close_tab(ActiveTab::User(i), true),
                Some(TabSlot::Desktop) => st.close_tab(ActiveTab::Desktop, true),
                Some(TabSlot::StartMenu) => st.close_tab(ActiveTab::StartMenu, true),
                Some(TabSlot::NewTab) | None => {}
            }
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            let x = (lparam.0 as i16) as f32 / st.dpi_scale;
            let y = ((lparam.0 >> 16) as i16) as f32 / st.dpi_scale;
            let mut screen_pt = POINT::default();
            let _ = GetCursorPos(&mut screen_pt);
            match st.layout.hit_test(x, y) {
                HitTarget::Tile(item_idx) => st.show_tile_context_menu(item_idx, screen_pt),
                HitTarget::Tab(tab_idx) => st.show_tab_context_menu(tab_idx, screen_pt),
                HitTarget::DesktopTab => st.show_virtual_tab_context_menu(ActiveTab::Desktop, screen_pt),
                HitTarget::StartMenuTab => st.show_virtual_tab_context_menu(ActiveTab::StartMenu, screen_pt),
                HitTarget::GridArea => st.show_grid_context_menu(screen_pt),
                _ => {}
            }
            return LRESULT(0);
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
            let mut dropped = Vec::with_capacity(count as usize);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len > 0 {
                    let mut buf = vec![0u16; (len + 1) as usize];
                    let got = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if got > 0 {
                        let s = String::from_utf16_lossy(&buf[..got as usize]);
                        let pb = PathBuf::from(s);
                        if pb.exists() {
                            dropped.push(pb);
                        }
                    }
                }
            }
            DragFinish(hdrop);
            st.add_multiple_paths(&dropped);
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let ctrl_down = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            if ctrl_down && (vk == b'F' as u16) {
                let show = st.active_show_search();
                if !show {
                    st.set_tab_show_search(st.active_tab, true);
                } else if st.search_query.is_empty() {
                    st.set_tab_show_search(st.active_tab, false);
                } else {
                    st.search_focused = true;
                }
                st.request_repaint();
                return LRESULT(0);
            }
            if ctrl_down && (vk == b'V' as u16) && st.active_show_search() {
                st.paste_clipboard_to_search();
                st.request_repaint();
                return LRESULT(0);
            }
            if vk == VK_F2.0 {
                let _ = PostMessageW(hwnd, WM_APP_RENAME_TAB, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0 {
                if st.drag.is_some() {
                    st.drag = None;
                    let _ = ReleaseCapture();
                    st.request_repaint();
                } else if st.active_show_search() && !st.search_query.is_empty() {
                    st.search_query.clear();
                    st.selected_pos = None;
                    st.scroll_y = 0.0;
                    st.request_repaint();
                } else {
                    let _ = DestroyWindow(hwnd);
                }
                return LRESULT(0);
            } else if vk == VK_BACK.0 {
                if st.active_show_search() && !st.search_query.is_empty() {
                    st.search_query.pop();
                    st.selected_pos = if st.search_query.is_empty() {
                        None
                    } else {
                        Some(0)
                    };
                    st.scroll_y = 0.0;
                    st.request_repaint();
                }
                return LRESULT(0);
            } else if vk == VK_RETURN.0 {
                let pos = st.selected_pos.unwrap_or(0);
                if let Some(tile) = st.layout.tiles.get(pos) {
                    let idx = tile.item_index;
                    st.launch_tile_index(idx);
                }
                return LRESULT(0);
            } else if vk == VK_TAB.0 {
                let cycle: Vec<ActiveTab> = st
                    .ordered_tab_slots()
                    .into_iter()
                    .filter_map(|s| match s {
                        TabSlot::User(i) => Some(ActiveTab::User(i)),
                        TabSlot::Desktop => Some(ActiveTab::Desktop),
                        TabSlot::StartMenu => Some(ActiveTab::StartMenu),
                        TabSlot::NewTab => None,
                    })
                    .collect();
                if cycle.len() > 1 {
                    let cur = cycle
                        .iter()
                        .position(|t| *t == st.active_tab)
                        .unwrap_or(0);
                    let next = cycle[(cur + 1) % cycle.len()];
                    st.set_active_tab_and_save(next);
                    st.request_repaint();
                }
                return LRESULT(0);
            } else if matches!(
                vk,
                x if x == VK_LEFT.0 || x == VK_RIGHT.0 || x == VK_UP.0 || x == VK_DOWN.0
            ) {
                let len = st.layout.tiles.len();
                if len > 0 {
                    let cur = st.selected_pos.unwrap_or(0).min(len - 1);
                    let next = if vk == VK_LEFT.0 {
                        cur.saturating_sub(1)
                    } else if vk == VK_RIGHT.0 {
                        (cur + 1).min(len - 1)
                    } else {
                        st.layout.tile_in_next_row(cur, vk == VK_DOWN.0)
                    };
                    st.selected_pos = Some(next);
                    st.scroll_y = st.layout.scroll_to_show(next);
                    st.request_repaint();
                }
                return LRESULT(0);
            }
            return LRESULT(0);
        }
        WM_CHAR => {
            if st.active_show_search() {
                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                    if !ch.is_control() {
                        st.search_focused = true;
                        st.search_query.push(ch);
                        st.selected_pos = Some(0);
                        st.scroll_y = 0.0;
                        st.request_repaint();
                    }
                }
            }
            return LRESULT(0);
        }
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) as u32;
            let keep_open =
                st.pinned || st.modal_open || st.bench_mode || st.updater.is_user_job_running();
            if active == WA_INACTIVE && !keep_open {
                let rbtn_down = (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0;
                if !rbtn_down {
                    let _ = DestroyWindow(hwnd);
                }
            }
            return LRESULT(0);
        }
        WM_APP_OPEN_SETTINGS => {
            st.open_settings();
            return LRESULT(0);
        }
        WM_APP_OPEN_ADD_MENU => {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            st.show_add_menu(pt);
            return LRESULT(0);
        }
        WM_APP_UPDATE => {
            // Results of user actions are shown by the message loop in `run_flyout`.
            st.request_repaint();
            return LRESULT(0);
        }
        WM_APP_INSTALL_UPDATE => {
            if let Some(version) = st.updater.available() {
                st.modal_open = true;
                confirm_and_install_update(hwnd, &st.updater, st.strings, version);
                st.modal_open = false;
                let _ = SetForegroundWindow(hwnd);
                st.request_repaint();
            }
            return LRESULT(0);
        }
        WM_APP_RENAME_TAB => {
            if let ActiveTab::User(i) = st.active_tab {
                st.modal_open = true;
                st.rename_tab(i);
                st.modal_open = false;
                let _ = SetForegroundWindow(hwnd);
                st.request_repaint();
            }
            return LRESULT(0);
        }
        WM_APP_NEW_TAB => {
            st.create_new_tab();
            return LRESULT(0);
        }
        WM_CLOSE => {
            // A second click on the taskbar icon posts WM_CLOSE. While a dialog or menu is open,
            // code further up this stack still uses the window, so keep both open.
            if st.modal_open {
                return LRESULT(0);
            }
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_text_stays_inside_the_buffer() {
        let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        assert_eq!(clipboard_text(&units("no terminator")), "no terminator");
        assert_eq!(clipboard_text(&units("ab\r\nc\0hidden")), "abc");
        assert_eq!(clipboard_text(&[]), "");
    }
}
