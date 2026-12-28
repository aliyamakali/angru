use crate::model::storage::GroupedSection;
use crate::model::{SortMode, SystemShortcutKind, TileSize, ViewMode};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitTarget {
    SearchBox,
    SearchClear,
    SearchToggle,
    AddButton,
    SortModeBtn(SortMode),
    TileSizeToggle,
    ViewModeToggle,
    PinButton,
    SettingsButton,
    Tab(usize),
    DesktopTab,
    StartMenuTab,
    NewTabButton,
    Tile(usize), // index into underlying tab items Vec
    AddTile,
    SystemShortcut(SystemShortcutKind),
    UpdateNotice,
    GridArea,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabDisplayMode {
    Full,
    IconOnly,
}

#[derive(Debug, Clone)]
pub struct TabRect {
    pub rect: RectF,
    pub target: TabSlot,
    pub display_mode: TabDisplayMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSlot {
    User(usize),
    Desktop,
    StartMenu,
    NewTab,
}

#[derive(Debug, Clone)]
pub struct TileRect {
    pub rect: RectF,
    pub item_index: usize,
}

#[derive(Debug, Clone)]
pub struct SectionHeaderRect {
    pub rect: RectF,
    pub label: String,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub struct SystemBtnRect {
    pub rect: RectF,
    pub kind: SystemShortcutKind,
}

#[derive(Debug, Clone)]
pub struct SortBtnRect {
    pub rect: RectF,
    pub mode: SortMode,
}

#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    // Row 1: folder-style tabs at the very top + pin & settings
    pub tab_bar_rect: RectF,
    pub tabs: Vec<TabRect>,
    pub pin_btn_rect: RectF,
    pub settings_btn_rect: RectF,
    // Row 2: full-width compact search
    pub top_bar_rect: RectF,
    pub search_rect: RectF,
    pub search_clear_rect: RectF,
    pub add_btn_rect: RectF,
    // Row 3: mini content sub-bar (item count + tiny search/add/sort/view-mode icons)
    pub sub_bar_rect: RectF,
    pub search_toggle_rect: RectF,
    pub sort_btns: Vec<SortBtnRect>,
    pub tile_size_btn_rect: RectF,
    pub view_toggle_rect: RectF,
    // Row 4: tightly packed grid or list viewport
    pub grid_viewport: RectF,
    pub tiles: Vec<TileRect>,
    pub add_tile_rect: Option<RectF>,
    pub section_headers: Vec<SectionHeaderRect>,
    pub content_height: f32,
    pub scroll_y: f32,
    // Row 5: slim footer with tooltips + system shortcuts
    pub footer_rect: RectF,
    pub system_btns: Vec<SystemBtnRect>,
    /// Footer button shown while a newer version is available; zero width otherwise.
    pub update_btn_rect: RectF,
}

/// Width of the update button when there is room for the version next to the arrow.
pub const UPDATE_BTN_WIDE: f32 = 68.0;

pub struct LayoutInput<'a> {
    pub width: f32,
    pub height: f32,
    pub show_search_bar: bool,
    pub has_search_text: bool,
    pub tile_size: TileSize,
    pub view_mode: ViewMode,
    pub tab_labels: &'a [String],
    pub ordered_tabs: &'a [TabSlot],
    pub active_tab_slot: TabSlot,
    pub desktop_tab_label: &'a str,
    pub start_menu_tab_label: &'a str,
    pub enabled_system_shortcuts: &'a [SystemShortcutKind],
    pub flat_indices: &'a [usize],
    pub grouped_sections: Option<&'a [GroupedSection]>,
    pub show_add_tile: bool,
    /// One of the user's own tabs is visible, so shortcuts can be added.
    pub can_add: bool,
    /// The user's own tabs are on, so new ones can be created.
    pub can_add_tab: bool,
    pub update_available: bool,
    pub scroll_y: f32,
}

/// Smallest window height with the tab row.
pub const MIN_WINDOW_HEIGHT: i32 = 180;

/// Window height without the tab row, which is left out when there is only one tab.
pub const fn height_for_tabs(height: i32, tab_count: usize) -> i32 {
    if tab_count > 1 { height } else { height - TAB_BAR_H as i32 }
}

/// The opposite of `height_for_tabs`: sizes are remembered as if the tab row was there.
pub const fn height_with_tab_row(height: i32, tab_count: usize) -> i32 {
    if tab_count > 1 { height } else { height + TAB_BAR_H as i32 }
}

const PAD: f32 = 6.0;
const TAB_BAR_H: f32 = 26.0;
const SEARCH_BAR_H: f32 = 32.0;
const SUB_BAR_H: f32 = 22.0;
const FOOTER_H: f32 = 26.0;
const GRID_TOP: f32 = 4.0;
const GRID_BOTTOM: f32 = 6.0;
const LIST_ROW_H: f32 = 30.0;
const LIST_ROW_GAP: f32 = 2.0;

/// Tile width, tile height, column gap and row gap.
const fn tile_metrics(size: TileSize) -> (f32, f32, f32, f32) {
    match size {
        TileSize::Compact => (56.0, 52.0, 2.0, 2.0),
        TileSize::Normal => (64.0, 58.0, 3.0, 3.0),
        TileSize::Large => (76.0, 68.0, 4.0, 4.0),
    }
}

/// Window size that shows `cols` x `rows` normal tiles without scrolling. The 2 extra units
/// absorb rounding to whole pixels at 125% and 175% scaling.
const fn window_size_for_tiles(cols: i32, rows: i32, search_bar: bool) -> (i32, i32) {
    let (tile_w, tile_h, col_gap, row_gap) = tile_metrics(TileSize::Normal);
    let bars = TAB_BAR_H + SUB_BAR_H + FOOTER_H + if search_bar { SEARCH_BAR_H } else { 0.0 };
    let w = PAD * 2.0 + cols as f32 * tile_w + (cols - 1) as f32 * col_gap;
    let h = bars + GRID_TOP + rows as f32 * tile_h + (rows - 1) as f32 * row_gap + GRID_BOTTOM;
    (w as i32 + 2, h as i32 + 2)
}

/// First-launch window size for the user's own tabs: 3 x 2 normal tiles.
pub const DEFAULT_WINDOW_SIZE: (i32, i32) = window_size_for_tiles(3, 2, false);
/// Default height on the Desktop and Start Menu tabs: 6 rows of normal tiles and the search bar.
pub const TALL_WINDOW_HEIGHT: i32 = window_size_for_tiles(3, 6, true).1;
/// Default height on the Start Menu tab: 14 list rows and the search bar.
pub const START_MENU_WINDOW_HEIGHT: i32 = {
    let bars = TAB_BAR_H + SEARCH_BAR_H + SUB_BAR_H + FOOTER_H;
    let rows = 14.0 * LIST_ROW_H + 13.0 * LIST_ROW_GAP;
    (bars + GRID_TOP + rows + GRID_BOTTOM) as i32 + 2
};

pub fn compute_layout(inp: &LayoutInput<'_>) -> Layout {
    let w = inp.width.max(185.0);
    let show_tab_row = inp.ordered_tabs.len() > 1;
    let h = inp.height.max(height_for_tabs(MIN_WINDOW_HEIGHT, inp.ordered_tabs.len()) as f32);
    let pad = PAD;

    // 1. Row 1: ultra-compact folder-style tab strip at the very top (26px). With a single tab the
    // row is left out, and pin & settings move to the toolbar in row 3.
    let tab_bar_h = if show_tab_row { TAB_BAR_H } else { 0.0 };
    let tab_bar_rect = RectF::new(0.0, 0.0, w, tab_bar_h);
    let tiny_w = 22.0;
    let tiny_h = 20.0;
    let tiny_y = 3.0;
    let mut settings_btn_rect = RectF::new(w - pad - tiny_w, tiny_y, tiny_w, tiny_h);
    let mut pin_btn_rect = RectF::new(settings_btn_rect.x - 3.0 - tiny_w, tiny_y, tiny_w, tiny_h);

    let plus_w = 20.0;
    let mut tabs = Vec::with_capacity(inp.ordered_tabs.len() + 1);
    let mut tx_start = pad;
    if show_tab_row && inp.can_add_tab {
        tabs.push(TabRect {
            rect: RectF::new(pad, 3.0, plus_w, tab_bar_h - 6.0),
            target: TabSlot::NewTab,
            display_mode: TabDisplayMode::Full,
        });
        tx_start += plus_w + 3.0;
    }
    let max_tx = pin_btn_rect.x - 4.0;
    let avail_w = (max_tx - tx_start).max(24.0);
    let tab_gap = 2.0;

    let mut candidates: Vec<(TabSlot, f32, f32)> = Vec::with_capacity(inp.ordered_tabs.len());
    for &slot in inp.ordered_tabs.iter().filter(|_| show_tab_row) {
        match slot {
            TabSlot::User(i) => {
                let label = inp.tab_labels.get(i).map(|s| s.as_str()).unwrap_or("");
                let full_w = estimate_pill_width(label, 12.0, 32.0, 82.0);
                candidates.push((slot, full_w, full_w));
            }
            TabSlot::Desktop => {
                let full_w = estimate_pill_width(inp.desktop_tab_label, 24.0, 48.0, 96.0);
                candidates.push((slot, full_w, 26.0));
            }
            TabSlot::StartMenu => {
                let full_w = estimate_pill_width(inp.start_menu_tab_label, 24.0, 46.0, 92.0);
                candidates.push((slot, full_w, 26.0));
            }
            TabSlot::NewTab => {}
        }
    }

    if !candidates.is_empty() {
        let full_gaps = (candidates.len().saturating_sub(1)) as f32 * tab_gap;
        let full_sum: f32 = candidates.iter().map(|(_, fw, _)| *fw).sum();

        if full_sum + full_gaps <= avail_w {
            // Tier 1: Spacious — show full icon + label for all tabs
            let mut tx = tx_start;
            for (slot, fw, _) in candidates {
                tabs.push(TabRect {
                    rect: RectF::new(tx, 3.0, fw, tab_bar_h - 3.0),
                    target: slot,
                    display_mode: TabDisplayMode::Full,
                });
                tx += fw + tab_gap;
            }
        } else {
            // Tier 2: Compact — virtual tabs turn icon-only; user tabs shrink/truncate if needed
            let min_icon_w = 22.0;
            let min_user_w = 22.0;
            let min_w_for = |slot: TabSlot| match slot {
                TabSlot::Desktop | TabSlot::StartMenu => min_icon_w,
                _ => min_user_w,
            };

            while candidates.len() > 1 {
                let gaps = (candidates.len() - 1) as f32 * tab_gap;
                let min_total: f32 = candidates.iter().map(|(s, _, _)| min_w_for(*s)).sum::<f32>() + gaps;
                if min_total <= avail_w {
                    break;
                }
                // Drop the last non-active tab so the active tab is always preserved
                if let Some(pos) = candidates.iter().rposition(|(s, _, _)| *s != inp.active_tab_slot) {
                    candidates.remove(pos);
                } else {
                    break;
                }
            }

            let n = candidates.len();
            let gaps = (n.saturating_sub(1)) as f32 * tab_gap;
            let n_virt = candidates
                .iter()
                .filter(|(s, _, _)| matches!(s, TabSlot::Desktop | TabSlot::StartMenu))
                .count();
            let n_user = n.saturating_sub(n_virt);
            let icon_w = if n_virt as f32 * 26.0 + n_user as f32 * min_user_w + gaps <= avail_w {
                26.0
            } else {
                min_icon_w
            };
            let rem_user = (avail_w - gaps - n_virt as f32 * icon_w).max(0.0);
            let sum_user_nat: f32 = candidates
                .iter()
                .filter(|(s, _, _)| matches!(s, TabSlot::User(_)))
                .map(|(_, fw, _)| *fw)
                .sum();
            let user_scale = if n_user > 0 && sum_user_nat > rem_user && sum_user_nat > 0.0 {
                (rem_user / sum_user_nat).min(1.0)
            } else {
                1.0
            };

            let mut tx = tx_start;
            let last_idx = n - 1;
            for (idx, (slot, fw, _)) in candidates.into_iter().enumerate() {
                let (mut tw, display_mode) = match slot {
                    TabSlot::Desktop | TabSlot::StartMenu => (icon_w, TabDisplayMode::IconOnly),
                    _ => ((fw * user_scale).max(min_user_w), TabDisplayMode::Full),
                };
                if idx == last_idx && tx + tw > max_tx {
                    tw = (max_tx - tx).max(min_w_for(slot));
                }
                tabs.push(TabRect {
                    rect: RectF::new(tx, 3.0, tw, tab_bar_h - 3.0),
                    target: slot,
                    display_mode,
                });
                tx += tw + tab_gap;
            }
        }
    }

    // 2. Row 2: collapsible full-width compact search box (32px when active, 0px when hidden)
    let top_y = tab_bar_h;
    let (top_h, top_bar_rect, search_rect, search_clear_rect) = if inp.show_search_bar {
        let th = SEARCH_BAR_H;
        let ctrl_h = 24.0;
        let ctrl_y = top_y + (th - ctrl_h) * 0.5;
        let sr = RectF::new(pad, ctrl_y, (w - pad * 2.0).max(80.0), ctrl_h);
        let scr = if inp.has_search_text {
            RectF::new(sr.right() - 22.0, ctrl_y + 2.0, 20.0, ctrl_h - 4.0)
        } else {
            RectF::default()
        };
        (th, RectF::new(0.0, top_y, w, th), sr, scr)
    } else {
        (0.0, RectF::default(), RectF::default(), RectF::default())
    };

    // 3. Row 3: mini content sub-bar (22px) with search toggle + '+' add + tiny sort icons + grid/list toggle
    let sub_y = top_y + top_h;
    let sub_h = SUB_BAR_H;
    let sub_bar_rect = RectF::new(0.0, sub_y, w, sub_h);
    let (mini_w, mini_gap) = if show_tab_row {
        (19.0, 2.0)
    } else {
        // Up to ten buttons, nine gaps and three wider gaps share the row.
        (((w - pad * 2.0 - 19.0) / 10.0).floor().min(19.0), 1.0)
    };
    let mini_h = 18.0;
    let mini_y = sub_y + (sub_h - mini_h) * 0.5;

    let mut mini_right = w - pad;
    if !show_tab_row {
        settings_btn_rect = RectF::new(mini_right - mini_w, mini_y, mini_w, mini_h);
        pin_btn_rect = RectF::new(settings_btn_rect.x - mini_gap - mini_w, mini_y, mini_w, mini_h);
        mini_right = pin_btn_rect.x - 4.0;
    }
    let view_toggle_rect = RectF::new(mini_right - mini_w, mini_y, mini_w, mini_h);
    let (tile_size_btn_rect, sort_right) = if inp.view_mode == ViewMode::Grid {
        let r = RectF::new(view_toggle_rect.x - mini_gap - mini_w, mini_y, mini_w, mini_h);
        (r, r.x - 4.0)
    } else {
        (RectF::default(), view_toggle_rect.x - 4.0)
    };
    let sort_modes = [
        SortMode::MostRecent,
        SortMode::Grouped,
        SortMode::Alphabetical,
        SortMode::Manual,
    ];
    let mut sort_btns = Vec::with_capacity(4);
    let mut bx = sort_right;
    for &mode in sort_modes.iter().rev() {
        bx -= mini_w;
        sort_btns.push(SortBtnRect {
            rect: RectF::new(bx, mini_y, mini_w, mini_h),
            mode,
        });
        bx -= mini_gap;
    }
    sort_btns.reverse();
    let add_btn_x = sort_btns
        .first()
        .map(|s| s.rect.x - 4.0 - mini_w)
        .unwrap_or(sort_right - mini_w);
    let (add_btn_rect, search_x) = if inp.can_add {
        (RectF::new(add_btn_x, mini_y, mini_w, mini_h), add_btn_x - mini_gap - mini_w)
    } else {
        (RectF::default(), add_btn_x)
    };
    let search_toggle_rect = RectF::new(search_x, mini_y, mini_w, mini_h);

    // 4. Row 5: ultra-slim footer (26px)
    let footer_h = FOOTER_H;
    let footer_rect = RectF::new(0.0, h - footer_h, w, footer_h);
    let mut system_btns = Vec::new();
    let sys_size = 22.0;
    let sys_gap = 2.0;
    let mut sx = w - pad;
    for &kind in inp.enabled_system_shortcuts.iter().rev() {
        sx -= sys_size;
        if sx < pad + 26.0 {
            break;
        }
        system_btns.push(SystemBtnRect {
            rect: RectF::new(sx, footer_rect.y + 2.0, sys_size, sys_size),
            kind,
        });
        sx -= sys_gap;
    }
    system_btns.reverse();
    let update_btn_rect = if inp.update_available {
        let free = system_btns.first().map_or(w - pad, |b| b.rect.x) - pad;
        let btn_w = if free >= UPDATE_BTN_WIDE + 4.0 { UPDATE_BTN_WIDE } else { sys_size };
        RectF::new(pad, footer_rect.y + 2.0, btn_w, sys_size)
    } else {
        RectF::default()
    };

    // 5. Row 4: tightly packed scrollable viewport
    let grid_y = sub_y + sub_h;
    let grid_h = (footer_rect.y - grid_y).max(40.0);
    let grid_viewport = RectF::new(0.0, grid_y, w, grid_h);

    let mut raw_tiles: Vec<TileRect> = Vec::new();
    let mut raw_headers: Vec<SectionHeaderRect> = Vec::new();
    let mut raw_add_tile: Option<RectF> = None;
    let mut cur_y = GRID_TOP;

    match inp.view_mode {
        ViewMode::Grid => {
            let (tile_w, tile_h, col_gap, row_gap) = tile_metrics(inp.tile_size);
            let inner_w = (w - pad * 2.0).max(tile_w);
            let cols = (((inner_w + col_gap) / (tile_w + col_gap)).floor() as usize).max(1);
            let used_row_w = cols as f32 * tile_w + (cols.saturating_sub(1)) as f32 * col_gap;
            let start_x = pad + ((inner_w - used_row_w) * 0.5).max(0.0);

            if let Some(sections) = inp.grouped_sections {
                for section in sections {
                    if section.item_indices.is_empty() {
                        continue;
                    }
                    raw_headers.push(SectionHeaderRect {
                        rect: RectF::new(start_x, cur_y, used_row_w, 20.0),
                        label: section.label.clone(),
                        count: section.item_indices.len(),
                    });
                    cur_y += 22.0;
                    for (pos, &item_idx) in section.item_indices.iter().enumerate() {
                        let col = pos % cols;
                        let row = pos / cols;
                        raw_tiles.push(TileRect {
                            rect: RectF::new(
                                start_x + col as f32 * (tile_w + col_gap),
                                cur_y + row as f32 * (tile_h + row_gap),
                                tile_w,
                                tile_h,
                            ),
                            item_index: item_idx,
                        });
                    }
                    let rows = (section.item_indices.len() + cols - 1) / cols;
                    cur_y += rows as f32 * tile_h + rows.saturating_sub(1) as f32 * row_gap + 8.0;
                }
                if inp.show_add_tile {
                    let cand = RectF::new(start_x, cur_y, tile_w, tile_h);
                    if cand.bottom() <= grid_h + 1.0 {
                        raw_add_tile = Some(cand);
                    }
                }
            } else {
                for (pos, &item_idx) in inp.flat_indices.iter().enumerate() {
                    let col = pos % cols;
                    let row = pos / cols;
                    raw_tiles.push(TileRect {
                        rect: RectF::new(
                            start_x + col as f32 * (tile_w + col_gap),
                            cur_y + row as f32 * (tile_h + row_gap),
                            tile_w,
                            tile_h,
                        ),
                        item_index: item_idx,
                    });
                }
                if inp.show_add_tile {
                    let pos = inp.flat_indices.len();
                    let col = pos % cols;
                    let row = pos / cols;
                    let cand = RectF::new(
                        start_x + col as f32 * (tile_w + col_gap),
                        cur_y + row as f32 * (tile_h + row_gap),
                        tile_w,
                        tile_h,
                    );
                    if col != 0 || cand.bottom() <= grid_h + 1.0 {
                        raw_add_tile = Some(cand);
                    }
                }
                let total = inp.flat_indices.len();
                if total > 0 {
                    let rows = (total + cols - 1) / cols;
                    cur_y += rows as f32 * tile_h + rows.saturating_sub(1) as f32 * row_gap + GRID_BOTTOM;
                }
            }
        }
        ViewMode::List => {
            let row_w = (w - pad * 2.0).max(100.0);
            let row_h = LIST_ROW_H;
            let row_gap = LIST_ROW_GAP;

            if let Some(sections) = inp.grouped_sections {
                for section in sections {
                    if section.item_indices.is_empty() {
                        continue;
                    }
                    raw_headers.push(SectionHeaderRect {
                        rect: RectF::new(pad, cur_y, row_w, 20.0),
                        label: section.label.clone(),
                        count: section.item_indices.len(),
                    });
                    cur_y += 22.0;
                    for &item_idx in &section.item_indices {
                        raw_tiles.push(TileRect {
                            rect: RectF::new(pad, cur_y, row_w, row_h),
                            item_index: item_idx,
                        });
                        cur_y += row_h + row_gap;
                    }
                    cur_y += 4.0;
                }
                if inp.show_add_tile {
                    let cand = RectF::new(pad, cur_y, row_w, row_h);
                    if cand.bottom() <= grid_h + 1.0 {
                        raw_add_tile = Some(cand);
                    }
                }
            } else {
                for &item_idx in inp.flat_indices {
                    raw_tiles.push(TileRect {
                        rect: RectF::new(pad, cur_y, row_w, row_h),
                        item_index: item_idx,
                    });
                    cur_y += row_h + row_gap;
                }
                if inp.show_add_tile {
                    let cand = RectF::new(pad, cur_y, row_w, row_h);
                    if cand.bottom() <= grid_h + 1.0 {
                        raw_add_tile = Some(cand);
                    }
                }
            }
        }
    }

    let content_height = cur_y;
    let max_scroll = (content_height - grid_h).max(0.0);
    let scroll_y = inp.scroll_y.clamp(0.0, max_scroll);

    let tiles = raw_tiles
        .into_iter()
        .map(|mut t| {
            t.rect.y += grid_y - scroll_y;
            t
        })
        .collect();
    let add_tile_rect = raw_add_tile.map(|mut r| {
        r.y += grid_y - scroll_y;
        r
    });
    let section_headers = raw_headers
        .into_iter()
        .map(|mut h| {
            h.rect.y += grid_y - scroll_y;
            h
        })
        .collect();

    Layout {
        width: w,
        height: h,
        tab_bar_rect,
        tabs,
        pin_btn_rect,
        settings_btn_rect,
        top_bar_rect,
        search_rect,
        search_clear_rect,
        add_btn_rect,
        sub_bar_rect,
        search_toggle_rect,
        sort_btns,
        tile_size_btn_rect,
        view_toggle_rect,
        grid_viewport,
        tiles,
        add_tile_rect,
        section_headers,
        content_height,
        scroll_y,
        footer_rect,
        system_btns,
        update_btn_rect,
    }
}

impl Layout {
    /// The tab under a point. The + button is not a tab.
    pub fn tab_at(&self, px: f32, py: f32) -> Option<TabSlot> {
        match self.hit_test(px, py) {
            HitTarget::Tab(i) => Some(TabSlot::User(i)),
            HitTarget::DesktopTab => Some(TabSlot::Desktop),
            HitTarget::StartMenuTab => Some(TabSlot::StartMenu),
            _ => None,
        }
    }

    pub fn hit_test(&self, px: f32, py: f32) -> HitTarget {
        if self.pin_btn_rect.contains(px, py) {
            return HitTarget::PinButton;
        }
        if self.settings_btn_rect.contains(px, py) {
            return HitTarget::SettingsButton;
        }
        for tab in &self.tabs {
            if tab.rect.contains(px, py) {
                return match tab.target {
                    TabSlot::User(i) => HitTarget::Tab(i),
                    TabSlot::Desktop => HitTarget::DesktopTab,
                    TabSlot::StartMenu => HitTarget::StartMenuTab,
                    TabSlot::NewTab => HitTarget::NewTabButton,
                };
            }
        }
        if self.search_clear_rect.w > 0.0 && self.search_clear_rect.contains(px, py) {
            return HitTarget::SearchClear;
        }
        if self.search_rect.w > 0.0 && self.search_rect.contains(px, py) {
            return HitTarget::SearchBox;
        }
        if self.search_toggle_rect.contains(px, py) {
            return HitTarget::SearchToggle;
        }
        if self.add_btn_rect.w > 0.0 && self.add_btn_rect.contains(px, py) {
            return HitTarget::AddButton;
        }
        if self.view_toggle_rect.contains(px, py) {
            return HitTarget::ViewModeToggle;
        }
        if self.tile_size_btn_rect.w > 0.0 && self.tile_size_btn_rect.contains(px, py) {
            return HitTarget::TileSizeToggle;
        }
        for sb in &self.sort_btns {
            if sb.rect.contains(px, py) {
                return HitTarget::SortModeBtn(sb.mode);
            }
        }
        if self.update_btn_rect.w > 0.0 && self.update_btn_rect.contains(px, py) {
            return HitTarget::UpdateNotice;
        }
        for btn in &self.system_btns {
            if btn.rect.contains(px, py) {
                return HitTarget::SystemShortcut(btn.kind);
            }
        }
        if self.grid_viewport.contains(px, py) {
            for tile in &self.tiles {
                if tile.rect.contains(px, py) {
                    return HitTarget::Tile(tile.item_index);
                }
            }
            if let Some(add_r) = self.add_tile_rect {
                if add_r.contains(px, py) {
                    return HitTarget::AddTile;
                }
            }
            return HitTarget::GridArea;
        }
        HitTarget::None
    }

    /// Position in `tiles` of the closest tile in the next row down or up, whatever the number of
    /// columns; `pos` itself when there is no such row.
    pub fn tile_in_next_row(&self, pos: usize, down: bool) -> usize {
        let Some(cur) = self.tiles.get(pos).map(|t| t.rect) else {
            return pos;
        };
        let distance = |r: &RectF| if down { r.y - cur.y } else { cur.y - r.y };
        self.tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| distance(&t.rect) > 0.5)
            .min_by(|(_, a), (_, b)| {
                let key = |r: &RectF| (distance(r).round() as i32, (r.x - cur.x).abs() as i32);
                key(&a.rect).cmp(&key(&b.rect))
            })
            .map_or(pos, |(i, _)| i)
    }

    /// Scroll position that brings the tile at `pos` fully into view.
    pub fn scroll_to_show(&self, pos: usize) -> f32 {
        let Some(rect) = self.tiles.get(pos).map(|t| t.rect) else {
            return self.scroll_y;
        };
        let above = self.grid_viewport.y - rect.y;
        let below = rect.bottom() - self.grid_viewport.bottom();
        if above > 0.0 {
            self.scroll_y - above - GRID_TOP
        } else if below > 0.0 {
            self.scroll_y + below + GRID_BOTTOM
        } else {
            self.scroll_y
        }
        .clamp(0.0, self.max_scroll())
    }

    pub fn max_scroll(&self) -> f32 {
        (self.content_height - self.grid_viewport.h).max(0.0)
    }
}

/// The tab a middle click closes: pressed and released on the same one.
pub fn middle_clicked_tab(pressed: Option<TabSlot>, released: Option<TabSlot>) -> Option<TabSlot> {
    pressed.filter(|_| pressed == released)
}

/// Emoji in one row of the emoji window.
pub const EMOJI_COLS: usize = 12;
const EMOJI_CELL: f32 = 32.0;
const EMOJI_PAD: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// Client size of the emoji window: the grid, and a row with "No emoji" and a hint.
pub fn emoji_window_size(count: usize) -> (i32, i32) {
    let last = emoji_cell(count, count);
    (
        (EMOJI_COLS as f32 * EMOJI_CELL + EMOJI_PAD * 2.0) as i32,
        (last.bottom() + EMOJI_PAD) as i32,
    )
}

/// Place of an emoji. `index == count` is the "No emoji" button below the grid.
pub fn emoji_cell(index: usize, count: usize) -> RectF {
    let row = |i: usize| EMOJI_PAD + (i / EMOJI_COLS) as f32 * EMOJI_CELL;
    if index >= count {
        let below = row(count.div_ceil(EMOJI_COLS) * EMOJI_COLS) + 6.0;
        return RectF::new(EMOJI_PAD, below, 104.0, 36.0);
    }
    let x = EMOJI_PAD + (index % EMOJI_COLS) as f32 * EMOJI_CELL;
    RectF::new(x, row(index), EMOJI_CELL, EMOJI_CELL)
}

pub fn emoji_hit(px: f32, py: f32, count: usize) -> Option<usize> {
    (0..=count).find(|&i| emoji_cell(i, count).contains(px, py))
}

/// The selection after an arrow key. Up and down keep the column and reach "No emoji" below.
pub fn emoji_move(index: usize, direction: Direction, count: usize) -> usize {
    match direction {
        Direction::Left => index.saturating_sub(1),
        Direction::Right => (index + 1).min(count),
        Direction::Up if index >= count => count.saturating_sub(EMOJI_COLS),
        Direction::Up => index.checked_sub(EMOJI_COLS).unwrap_or(index),
        Direction::Down => (index + EMOJI_COLS).min(count),
    }
}

fn estimate_pill_width(text: &str, pad_x: f32, min_w: f32, max_w: f32) -> f32 {
    let text_w: f32 = text
        .chars()
        .map(|c| match c {
            '\u{FE0F}' | '\u{200D}' => 0.0,
            // Emoji and East Asian characters are about as wide as they are tall.
            '\u{2190}'.. => 14.0,
            _ => 6.4,
        })
        .sum();
    (text_w + pad_x).clamp(min_w, max_w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user_tab(size: (f32, f32), count: usize, view_mode: ViewMode) -> Layout {
        let tabs = vec!["Genel".to_string()];
        let ordered = [TabSlot::User(0), TabSlot::Desktop, TabSlot::StartMenu];
        let indices: Vec<usize> = (0..count).collect();
        compute_layout(&LayoutInput {
            width: size.0,
            height: size.1,
            show_search_bar: false,
            has_search_text: false,
            tile_size: TileSize::Normal,
            view_mode,
            tab_labels: &tabs,
            ordered_tabs: &ordered,
            active_tab_slot: TabSlot::User(0),
            desktop_tab_label: "Masaüstü",
            start_menu_tab_label: "Başlat",
            enabled_system_shortcuts: &SystemShortcutKind::ALL[..4],
            flat_indices: &indices,
            grouped_sections: None,
            show_add_tile: true,
            can_add: true,
            can_add_tab: true,
            update_available: true,
            scroll_y: 0.0,
        })
    }

    #[test]
    fn default_window_shows_three_by_two_tiles_at_every_scaling() {
        for percent in [100, 125, 150, 175, 200, 225, 250, 300] {
            let scale = percent as f32 / 100.0;
            // The window has whole pixels, as in `flyout_rect`.
            let logical = |v: i32| (v as f32 * scale).round() / scale;
            let size = (logical(DEFAULT_WINDOW_SIZE.0), logical(DEFAULT_WINDOW_SIZE.1));
            let lay = user_tab(size, 6, ViewMode::Grid);
            assert_eq!(lay.tiles[2].rect.y, lay.tiles[0].rect.y, "{percent}%");
            assert_eq!(lay.tiles[3].rect.x, lay.tiles[0].rect.x, "{percent}%");
            assert_eq!(lay.max_scroll(), 0.0, "{percent}%");
            assert!(lay.tiles[5].rect.bottom() <= lay.footer_rect.y);
            // Tabs, toolbar, footer and update button all fit.
            assert_eq!(lay.tabs.len(), 4);
            assert!(lay.tabs[3].rect.right() <= lay.pin_btn_rect.x);
            assert!(lay.search_toggle_rect.x >= PAD);
            assert_eq!(lay.system_btns.len(), 4);
            assert!(lay.update_btn_rect.right() < lay.system_btns[0].rect.x);
        }
    }

    #[test]
    fn a_single_tab_needs_no_tab_row_and_keeps_every_button() {
        for (tab, can_add) in [(TabSlot::User(0), true), (TabSlot::Desktop, false), (TabSlot::StartMenu, false)] {
            for (width, view_mode) in [(185.0, ViewMode::Grid), (212.0, ViewMode::Grid), (212.0, ViewMode::List), (600.0, ViewMode::Grid)] {
                let height = height_for_tabs(DEFAULT_WINDOW_SIZE.1, 1) as f32;
                let lay = compute_layout(&LayoutInput {
                    width,
                    height,
                    show_search_bar: false,
                    has_search_text: false,
                    tile_size: TileSize::Normal,
                    view_mode,
                    tab_labels: &["Genel".to_string()],
                    ordered_tabs: &[tab],
                    active_tab_slot: tab,
                    desktop_tab_label: "Masaüstü",
                    start_menu_tab_label: "Başlat",
                    enabled_system_shortcuts: &SystemShortcutKind::ALL[..4],
                    flat_indices: &[0, 1, 2, 3, 4, 5],
                    grouped_sections: None,
                    show_add_tile: can_add,
                    can_add,
                    can_add_tab: can_add,
                    update_available: false,
                    scroll_y: 0.0,
                });
                assert!(lay.tabs.is_empty());
                assert_eq!((lay.tab_bar_rect.h, lay.sub_bar_rect.y), (0.0, 0.0));
                assert_eq!(lay.height, height, "the window is not cut");
                if width == 212.0 && view_mode == ViewMode::Grid {
                    assert_eq!(lay.max_scroll(), 0.0, "two rows still fit");
                }

                let mut row = vec![(lay.search_toggle_rect, HitTarget::SearchToggle)];
                if can_add {
                    row.push((lay.add_btn_rect, HitTarget::AddButton));
                }
                row.extend(lay.sort_btns.iter().map(|b| (b.rect, HitTarget::SortModeBtn(b.mode))));
                if view_mode == ViewMode::Grid {
                    row.push((lay.tile_size_btn_rect, HitTarget::TileSizeToggle));
                }
                row.push((lay.view_toggle_rect, HitTarget::ViewModeToggle));
                row.push((lay.pin_btn_rect, HitTarget::PinButton));
                row.push((lay.settings_btn_rect, HitTarget::SettingsButton));
                assert!(row[0].0.x >= PAD - 0.01, "{width} {tab:?} {}", row[0].0.x);
                assert!(row.windows(2).all(|p| p[0].0.right() < p[1].0.x));
                for (r, target) in row {
                    assert!(r.w >= 15.0);
                    assert_eq!(lay.hit_test(r.x + r.w / 2.0, r.y + 9.0), target);
                }
            }
        }
    }

    #[test]
    fn without_own_tabs_there_is_nothing_to_add() {
        let lay = compute_layout(&LayoutInput {
            width: 212.0,
            height: 481.0,
            show_search_bar: true,
            has_search_text: false,
            tile_size: TileSize::Normal,
            view_mode: ViewMode::Grid,
            tab_labels: &[],
            ordered_tabs: &[TabSlot::Desktop, TabSlot::StartMenu],
            active_tab_slot: TabSlot::Desktop,
            desktop_tab_label: "Masaüstü",
            start_menu_tab_label: "Başlat",
            enabled_system_shortcuts: &[],
            flat_indices: &[],
            grouped_sections: None,
            show_add_tile: false,
            can_add: false,
            can_add_tab: false,
            update_available: false,
            scroll_y: 0.0,
        });
        assert_eq!(lay.tabs.iter().map(|t| t.target).collect::<Vec<_>>(), [TabSlot::Desktop, TabSlot::StartMenu]);
        assert_eq!(lay.tabs[0].rect.x, PAD);
        assert_eq!(lay.add_btn_rect, RectF::default());
        assert!(lay.search_toggle_rect.right() < lay.sort_btns[0].rect.x);
    }

    #[test]
    fn sizes_are_remembered_as_if_the_tab_row_was_there() {
        for tabs in [1, 2, 5] {
            for height in [MIN_WINDOW_HEIGHT, 481, 564] {
                assert_eq!(height_with_tab_row(height_for_tabs(height, tabs), tabs), height);
            }
        }
        assert_eq!(height_for_tabs(481, 1), 455);
        assert_eq!(height_for_tabs(481, 2), 481);
    }

    #[test]
    fn emoji_window_works_with_mouse_and_arrow_keys() {
        use Direction::*;
        let count = 96;
        let (w, h) = emoji_window_size(count);
        for i in 0..=count {
            let r = emoji_cell(i, count);
            assert!(r.x >= 0.0 && r.right() <= w as f32 && r.bottom() <= h as f32);
            assert_eq!(emoji_hit(r.x + r.w / 2.0, r.y + r.h / 2.0, count), Some(i));
            for d in [Left, Right, Up, Down] {
                assert!(emoji_move(i, d, count) <= count);
            }
        }
        assert_eq!(emoji_hit(1.0, 1.0, count), None);
        assert_eq!(emoji_hit(w as f32 - 10.0, h as f32 - 12.0, count), None, "the hint");
        assert_eq!(emoji_move(5, Down, count), 17);
        assert_eq!(emoji_move(17, Up, count), 5);
        assert_eq!(emoji_move(5, Up, count), 5);
        assert_eq!(emoji_move(90, Down, count), count, "No emoji");
        assert_eq!(emoji_move(count, Up, count), 84);
        // A 1366 x 768 screen at 150% has 464 units above the taskbar.
        assert!(h + 40 < 464 && w < 900);
    }

    #[test]
    fn a_middle_click_needs_the_same_tab_twice() {
        let lay = user_tab((212.0, 206.0), 6, ViewMode::Grid);
        let at = |i: usize| {
            let r = lay.tabs[i].rect;
            lay.tab_at(r.x + r.w / 2.0, r.y + r.h / 2.0)
        };
        assert_eq!(at(0), None, "the + button");
        let (own, desktop, start) = (at(1), at(2), at(3));
        assert_eq!(own, Some(TabSlot::User(0)));
        for tab in [own, desktop, start] {
            assert!(tab.is_some());
            assert_eq!(middle_clicked_tab(tab, tab), tab);
        }
        assert_eq!(middle_clicked_tab(own, desktop), None);
        assert_eq!(middle_clicked_tab(own, None), None);
        assert_eq!(middle_clicked_tab(None, own), None);
        let tile = lay.tiles[0].rect;
        assert_eq!(lay.tab_at(tile.x + 5.0, tile.y + 5.0), None, "shortcuts are not closed");
    }

    #[test]
    fn arrow_keys_follow_the_real_columns() {
        let grid = user_tab((212.0, 206.0), 8, ViewMode::Grid);
        assert_eq!(grid.tile_in_next_row(1, true), 4);
        assert_eq!(grid.tile_in_next_row(4, false), 1);
        assert_eq!(grid.tile_in_next_row(5, true), 7, "last row is shorter");
        assert_eq!(grid.tile_in_next_row(7, true), 7);
        assert_eq!(grid.tile_in_next_row(1, false), 1);
        let wide = user_tab((400.0, 206.0), 12, ViewMode::Grid);
        assert_eq!(wide.tile_in_next_row(0, true), 5);
        let list = user_tab((212.0, 206.0), 8, ViewMode::List);
        assert_eq!(list.tile_in_next_row(3, true), 4);

        assert_eq!(grid.scroll_to_show(0), 0.0);
        assert_eq!(grid.scroll_to_show(7), grid.max_scroll());
        assert!(grid.max_scroll() > 0.0);
    }

    #[test]
    fn update_button_fits_beside_the_system_shortcuts() {
        let tabs = vec!["Genel".to_string()];
        let ordered = [TabSlot::User(0)];
        let layout = |width: f32, update_available: bool| {
            compute_layout(&LayoutInput {
                width,
                height: 300.0,
                show_search_bar: false,
                has_search_text: false,
                tile_size: TileSize::Normal,
                view_mode: ViewMode::Grid,
                tab_labels: &tabs,
                ordered_tabs: &ordered,
                active_tab_slot: TabSlot::User(0),
                desktop_tab_label: "",
                start_menu_tab_label: "",
                enabled_system_shortcuts: &SystemShortcutKind::ALL,
                flat_indices: &[],
                grouped_sections: None,
                show_add_tile: true,
            can_add: true,
            can_add_tab: true,
                update_available,
                scroll_y: 0.0,
            })
        };
        for (width, btn_w) in [(185.0, 22.0), (390.0, UPDATE_BTN_WIDE)] {
            let lay = layout(width, true);
            let btn = lay.update_btn_rect;
            assert_eq!(btn.w, btn_w);
            assert!(btn.right() < lay.system_btns[0].rect.x);
            assert_eq!(lay.hit_test(btn.x + 5.0, btn.y + 5.0), HitTarget::UpdateNotice);
        }
        let none = layout(390.0, false);
        assert_eq!(none.hit_test(10.0, none.footer_rect.y + 6.0), HitTarget::None);
    }

    #[test]
    fn compact_top_tab_layout_and_list_view() {
        let tabs = vec!["Genel".to_string(), "Oyun".to_string()];
        let ordered = vec![
            TabSlot::User(0),
            TabSlot::User(1),
            TabSlot::Desktop,
            TabSlot::StartMenu,
        ];
        let sys = vec![SystemShortcutKind::ThisPc, SystemShortcutKind::RecycleBin];
        let indices: Vec<usize> = (0..35).collect();

        let grid = compute_layout(&LayoutInput {
            width: 390.0,
            height: 360.0,
            show_search_bar: true,
            has_search_text: true,
            tile_size: TileSize::Normal,
            view_mode: ViewMode::Grid,
            tab_labels: &tabs,
            ordered_tabs: &ordered,
            active_tab_slot: TabSlot::User(0),
            desktop_tab_label: "Masaüstü",
            start_menu_tab_label: "Başlat",
            enabled_system_shortcuts: &sys,
            flat_indices: &indices,
            grouped_sections: None,
            show_add_tile: true,
            can_add: true,
            can_add_tab: true,
            update_available: false,
            scroll_y: 9999.0,
        });

        // Wide window (390px): Desktop & Start Menu display full icon + text
        let desk_tab = grid.tabs.iter().find(|t| t.target == TabSlot::Desktop).unwrap();
        let start_tab = grid.tabs.iter().find(|t| t.target == TabSlot::StartMenu).unwrap();
        assert_eq!(desk_tab.display_mode, TabDisplayMode::Full);
        assert_eq!(start_tab.display_mode, TabDisplayMode::Full);

        // Tabs are at the very top (y < 28), with '+' new-tab button on the far left
        assert_eq!(grid.tabs[0].target, TabSlot::NewTab);
        assert!(grid.tabs[0].rect.x < grid.tabs[1].rect.x);
        assert_eq!(
            grid.hit_test(grid.tabs[0].rect.x + 5.0, grid.tabs[0].rect.y + 5.0),
            HitTarget::NewTabButton
        );
        assert!(grid.tabs[0].rect.y < 10.0);
        // Full-width search box spans Row 2 edge-to-edge
        assert!(grid.search_rect.x <= 8.0);
        assert!(grid.scroll_y <= grid.max_scroll() + 0.01 && grid.scroll_y > 0.0);

        assert!(grid.search_rect.right() > grid.width - 12.0);
        let ab = &grid.add_btn_rect;
        assert!(grid.sub_bar_rect.contains(ab.x + 5.0, ab.y + 5.0));
        assert!(ab.right() <= grid.sort_btns[0].rect.x);
        assert_eq!(grid.hit_test(ab.x + 5.0, ab.y + 5.0), HitTarget::AddButton);
        let vt = &grid.view_toggle_rect;
        assert_eq!(grid.hit_test(vt.x + 5.0, vt.y + 5.0), HitTarget::ViewModeToggle);
        let ts = &grid.tile_size_btn_rect;
        assert!(ts.w > 0.0);
        assert_eq!(grid.hit_test(ts.x + 5.0, ts.y + 5.0), HitTarget::TileSizeToggle);
        let sb0 = &grid.sort_btns[0];
        assert_eq!(
            grid.hit_test(sb0.rect.x + 5.0, sb0.rect.y + 5.0),
            HitTarget::SortModeBtn(SortMode::MostRecent)
        );
        let set_b = &grid.settings_btn_rect;
        assert_eq!(
            grid.hit_test(set_b.x + 5.0, set_b.y + 5.0),
            HitTarget::SettingsButton
        );

        let list = compute_layout(&LayoutInput {
            width: 390.0,
            height: 360.0,
            show_search_bar: false,
            has_search_text: false,
            tile_size: TileSize::Normal,
            view_mode: ViewMode::List,
            tab_labels: &tabs,
            ordered_tabs: &ordered,
            active_tab_slot: TabSlot::User(0),
            desktop_tab_label: "Masaüstü",
            start_menu_tab_label: "Başlat",
            enabled_system_shortcuts: &sys,
            flat_indices: &indices,
            grouped_sections: None,
            show_add_tile: true,
            can_add: true,
            can_add_tab: true,
            update_available: false,
            scroll_y: 0.0,
        });
        assert!(list.tiles[0].rect.w > 300.0);
        assert_eq!(list.tiles[0].rect.h, 30.0);
        assert_eq!(list.tile_size_btn_rect.w, 0.0);
        assert_eq!(list.top_bar_rect.h, 0.0);
        assert_eq!(list.search_rect.w, 0.0);
        assert_eq!(
            list.hit_test(list.search_toggle_rect.x + 5.0, list.search_toggle_rect.y + 5.0),
            HitTarget::SearchToggle
        );
    }

    #[test]
    fn narrow_window_compact_tabs_and_tight_grid() {
        let tabs = vec!["Genel".to_string()];
        let ordered = vec![TabSlot::User(0), TabSlot::Desktop];
        let sys = vec![
            SystemShortcutKind::ThisPc,
            SystemShortcutKind::Documents,
            SystemShortcutKind::Network,
            SystemShortcutKind::RecycleBin,
        ];
        let indices: Vec<usize> = (0..6).collect();
        let lay = compute_layout(&LayoutInput {
            width: 210.0,
            height: 200.0,
            show_search_bar: true,
            has_search_text: false,
            tile_size: TileSize::Normal,
            view_mode: ViewMode::Grid,
            tab_labels: &tabs,
            ordered_tabs: &ordered,
            active_tab_slot: TabSlot::User(0),
            desktop_tab_label: "Masaüstü",
            start_menu_tab_label: "Başlat",
            enabled_system_shortcuts: &sys,
            flat_indices: &indices,
            grouped_sections: None,
            show_add_tile: true,
            can_add: true,
            can_add_tab: true,
            update_available: false,
            scroll_y: 0.0,
        });

        // 3 Normal tiles fit cleanly on row 0 with minimal side margin (< 8px each side)
        assert_eq!(lay.tiles[2].rect.y, lay.tiles[0].rect.y);
        assert!(lay.tiles[0].rect.x < 8.0);
        assert!(210.0 - lay.tiles[2].rect.right() < 8.0);

        // Both Genel and Masaüstü fit comfortably in Full mode at 210px without overlapping Pin button
        let user_tabs: Vec<&TabRect> = lay
            .tabs
            .iter()
            .filter(|t| t.target != TabSlot::NewTab)
            .collect();
        assert_eq!(user_tabs.len(), 2);
        assert_eq!(user_tabs[1].target, TabSlot::Desktop);
        assert_eq!(user_tabs[1].display_mode, TabDisplayMode::Full);
        for t in &user_tabs {
            assert!(t.rect.right() <= lay.pin_btn_rect.x + 0.01);
        }

        // Ultra-narrow (185px) with 2 user tabs + Desktop + StartMenu keeps all 4 in order & shrinks text tabs
        let tabs2 = vec!["Genel".to_string(), "Oyunlar".to_string()];
        let ordered2 = vec![
            TabSlot::StartMenu,
            TabSlot::User(0),
            TabSlot::Desktop,
            TabSlot::User(1),
        ];
        let ultra = compute_layout(&LayoutInput {
            width: 185.0,
            height: 200.0,
            show_search_bar: true,
            has_search_text: false,
            tile_size: TileSize::Normal,
            view_mode: ViewMode::Grid,
            tab_labels: &tabs2,
            ordered_tabs: &ordered2,
            active_tab_slot: TabSlot::StartMenu,
            desktop_tab_label: "Masaüstü",
            start_menu_tab_label: "Başlat",
            enabled_system_shortcuts: &sys,
            flat_indices: &indices,
            grouped_sections: None,
            show_add_tile: true,
            can_add: true,
            can_add_tab: true,
            update_available: false,
            scroll_y: 0.0,
        });
        let ultra_tabs: Vec<&TabRect> = ultra
            .tabs
            .iter()
            .filter(|t| t.target != TabSlot::NewTab)
            .collect();
        assert_eq!(ultra_tabs.len(), 4);
        assert_eq!(ultra_tabs[0].target, TabSlot::StartMenu);
        assert_eq!(ultra_tabs[0].display_mode, TabDisplayMode::IconOnly);
        assert_eq!(ultra_tabs[2].target, TabSlot::Desktop);
        assert_eq!(ultra_tabs[2].display_mode, TabDisplayMode::IconOnly);
        assert!(ultra_tabs[1].rect.w < 36.0);
        assert!(ultra_tabs[3].rect.w < 36.0);

        // Row 2 search shrinks dynamically & Row 3 '+' stays separated from sort icons
        assert!(lay.search_rect.w < 200.0);
        assert!(lay.search_toggle_rect.x >= 6.0);
        assert!(ultra.search_toggle_rect.x >= 6.0);
        assert!(lay.search_toggle_rect.right() <= lay.add_btn_rect.x);
        assert!(lay.add_btn_rect.right() <= lay.sort_btns[0].rect.x);
        assert_eq!(lay.system_btns.len(), 4);
    }
}
