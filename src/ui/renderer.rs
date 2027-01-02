use std::collections::HashMap;
use std::ffi::c_void;
use std::thread::JoinHandle;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, E_FAIL, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::i18n::Strings;
use crate::icons::IconCache;
use crate::model::{IconSpec, ItemKind, ShortcutItem, SortMode, TileSize, ViewMode};
use crate::ui::layout::{HitTarget, Layout, RectF, TabDisplayMode, TabSlot, UPDATE_BTN_WIDE};
use crate::ui::theme::{select_palette, Palette};

/// Icons kept on the drawing surface, each of about 36 KB. More than one view shows.
const MAX_BITMAPS: usize = 192;

pub struct DrawContext<'a> {
    pub dark_mode: bool,
    /// Whether Windows draws a backdrop behind the translucent surface.
    pub has_backdrop: bool,
    pub layout: &'a Layout,
    pub items: &'a [ShortcutItem],
    pub search_query: &'a str,
    pub show_search_bar: bool,
    pub search_focused: bool,
    pub sort_mode: SortMode,
    pub view_mode: ViewMode,
    pub tile_size: TileSize,
    pub pinned: bool,
    pub active_tab_slot: TabSlot,
    pub tab_labels: &'a [String],
    pub hovered: &'a HitTarget,
    pub selected_item_index: Option<usize>,
    pub dragging_item_index: Option<usize>,
    pub drop_target_item_index: Option<usize>,
    pub dragging_tab: Option<TabSlot>,
    pub drop_target_tab: Option<TabSlot>,
    pub status_hint: Option<&'a str>,
    /// Version shown on the footer's update button.
    pub update_label: Option<&'a str>,
    pub strings: &'a Strings,
}

pub struct Renderer {
    d2d_factory: ID2D1Factory,
    target: Option<ID2D1HwndRenderTarget>,
    brush: Option<ID2D1SolidColorBrush>,
    /// Still loading until the first frame.
    loading: Option<JoinHandle<windows::core::Result<Fonts>>>,
    fonts: Option<Fonts>,
    bitmaps: HashMap<String, Option<ID2D1Bitmap>>,
}

/// DirectWrite with the text formats of the window.
pub struct Fonts {
    dwrite_factory: IDWriteFactory,
    fmt_ui: IDWriteTextFormat,
    fmt_ui_bold: IDWriteTextFormat,
    fmt_list_meta: IDWriteTextFormat,
    fmt_small: IDWriteTextFormat,
    fmt_mini: IDWriteTextFormat,
    fmt_tile_label: IDWriteTextFormat,
    fmt_emoji_lg: IDWriteTextFormat,
    fmt_emoji_md: IDWriteTextFormat,
    fmt_emoji_sm: IDWriteTextFormat,
    fmt_emoji_xs: IDWriteTextFormat,
}

// SAFETY: DirectWrite objects may be used from any thread, and only one thread has them at a time.
unsafe impl Send for Fonts {}

impl Fonts {
    /// Loads the fonts on a thread of its own.
    pub fn start_loading() -> JoinHandle<windows::core::Result<Fonts>> {
        std::thread::spawn(Self::load)
    }

    fn load() -> windows::core::Result<Self> {
        unsafe {
            let dwrite_factory: IDWriteFactory =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let fmt_ui = make_format(
                &dwrite_factory,
                "Segoe UI",
                12.0,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_ui_bold = make_format(
                &dwrite_factory,
                "Segoe UI",
                11.0,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_list_meta = make_format(
                &dwrite_factory,
                "Segoe UI",
                10.5,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_small = make_format(
                &dwrite_factory,
                "Segoe UI",
                10.5,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_mini = make_format(
                &dwrite_factory,
                "Segoe UI",
                10.0,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_tile_label = make_format(
                &dwrite_factory,
                "Segoe UI",
                10.5,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_emoji_lg = make_format(
                &dwrite_factory,
                "Segoe UI Emoji",
                28.0,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_emoji_md = make_format(
                &dwrite_factory,
                "Segoe UI Emoji",
                22.0,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_emoji_sm = make_format(
                &dwrite_factory,
                "Segoe UI Emoji",
                13.0,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;
            let fmt_emoji_xs = make_format(
                &dwrite_factory,
                "Segoe UI Emoji",
                9.5,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                false,
            )?;

            // Opens the font files now and not in the first frame.
            for (text, fmt) in [("Ag", &fmt_ui), ("📌", &fmt_emoji_xs)] {
                let wide: Vec<u16> = text.encode_utf16().collect();
                let layout = dwrite_factory.CreateTextLayout(&wide, fmt, 100.0, 30.0)?;
                let _ = layout.GetMetrics(&mut Default::default());
            }
            Ok(Self {
                dwrite_factory,
                fmt_ui,
                fmt_ui_bold,
                fmt_list_meta,
                fmt_small,
                fmt_mini,
                fmt_tile_label,
                fmt_emoji_lg,
                fmt_emoji_md,
                fmt_emoji_sm,
                fmt_emoji_xs,
            })
        }
    }
}

impl Renderer {
    pub fn new(fonts: JoinHandle<windows::core::Result<Fonts>>) -> windows::core::Result<Self> {
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            Ok(Self {
                d2d_factory,
                target: None,
                brush: None,
                loading: Some(fonts),
                fonts: None,
                bitmaps: HashMap::new(),
            })
        }
    }

    /// Waits for the fonts.
    fn take_fonts(&mut self) -> windows::core::Result<()> {
        if let Some(job) = self.loading.take() {
            self.fonts = Some(job.join().map_err(|_| windows::core::Error::from(E_FAIL))??);
        }
        if self.fonts.is_some() { Ok(()) } else { Err(E_FAIL.into()) }
    }

    /// Only for drawing, which starts after `take_fonts`.
    fn fonts(&self) -> &Fonts {
        self.fonts.as_ref().expect("fonts are loaded before drawing")
    }

    pub fn invalidate_bitmap(&mut self, key: &str) {
        self.bitmaps.remove(key);
    }

    pub fn clear_bitmaps(&mut self) {
        self.bitmaps.clear();
    }

    fn ensure_target(&mut self, hwnd: HWND, width_px: u32, height_px: u32, dpi_scale: f32) -> windows::core::Result<()> {
        if let Some(ref rt) = self.target {
            unsafe {
                let _ = rt.Resize(&D2D_SIZE_U {
                    width: width_px.max(1),
                    height: height_px.max(1),
                });
                let dpi = dpi_scale * 96.0;
                rt.SetDpi(dpi, dpi);
            }
            return Ok(());
        }

        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi_scale * 96.0,
            dpiY: dpi_scale * 96.0,
            ..Default::default()
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: width_px.max(1),
                height: height_px.max(1),
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        unsafe {
            let rt = self.d2d_factory.CreateHwndRenderTarget(&rt_props, &hwnd_props)?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let brush = rt.CreateSolidColorBrush(
                &D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
                None,
            )?;
            self.take_fonts()?;
            self.target = Some(rt);
            self.brush = Some(brush);
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        hwnd: HWND,
        width_px: u32,
        height_px: u32,
        dpi_scale: f32,
        icon_cache: &mut IconCache,
        ctx: &DrawContext<'_>,
    ) -> Option<f64> {
        let rt_start = std::time::Instant::now();
        let created_target = self.target.is_none();
        if self.ensure_target(hwnd, width_px, height_px, dpi_scale).is_err() {
            return None;
        }
        let rt_ms = if created_target {
            Some(rt_start.elapsed().as_secs_f64() * 1000.0)
        } else {
            None
        };
        let palette = select_palette(ctx.dark_mode);
        let rt = self.target.as_ref().unwrap().clone();
        let brush = self.brush.as_ref().unwrap().clone();

        unsafe {
            // Before the drawing starts, because uploads in the middle of it are slower.
            let vp = ctx.layout.grid_viewport;
            for tile in &ctx.layout.tiles {
                if tile.rect.bottom() >= vp.y && tile.rect.y <= vp.bottom() {
                    if let Some(item) = ctx.items.get(tile.item_index) {
                        let _ = self.get_or_create_bitmap(&rt, icon_cache, item);
                    }
                }
            }
            rt.BeginDraw();
            let clear = if ctx.has_backdrop {
                D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }
            } else {
                D2D1_COLOR_F { a: 1.0, ..palette.surface_bg }
            };
            rt.Clear(Some(&clear));

            let full_rect = RectF::new(0.0, 0.0, ctx.layout.width, ctx.layout.height);
            fill_rect(&rt, &brush, full_rect, palette.surface_bg);
            stroke_rect(&rt, &brush, RectF::new(0.5, 0.5, ctx.layout.width - 1.0, ctx.layout.height - 1.0), palette.surface_border, 1.0);

            self.draw_tab_bar(&rt, &brush, palette, ctx);
            self.draw_search_bar(&rt, &brush, palette, ctx);
            self.draw_sub_bar(&rt, &brush, palette, ctx);
            self.draw_window_buttons(&rt, &brush, palette, ctx);
            self.draw_content(&rt, &brush, palette, icon_cache, ctx);
            self.draw_footer(&rt, &brush, palette, ctx);

            let res = rt.EndDraw(None, None);
            if let Err(err) = res {
                if err.code() == D2DERR_RECREATE_TARGET {
                    self.target = None;
                    self.brush = None;
                    self.bitmaps.clear();
                }
            }
        }
        rt_ms
    }

    /// Row 1: Browser/folder-style tab strip at the very top. Left out when there is a single tab.
    unsafe fn draw_tab_bar(
        &self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        ctx: &DrawContext<'_>,
    ) {
        let lay = ctx.layout;
        if lay.tab_bar_rect.h <= 0.0 {
            return;
        }
        // Slightly darker strip behind inactive tabs so the active folder tab pops.
        let strip_tint = D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: if p.surface_bg.r < 0.5 { 0.22 } else { 0.05 },
        };
        fill_rect(rt, brush, lay.tab_bar_rect, strip_tint);
        draw_hline(rt, brush, 0.0, lay.width, lay.tab_bar_rect.bottom(), p.divider);

        // The emoji font of Windows 10 has no window emoji.
        let start_icon = if ctx.has_backdrop { "🪟" } else { "💠" };
        for tab in &lay.tabs {
            let (is_active, is_hovered, label_owned) = match tab.target {
                TabSlot::User(i) => (
                    ctx.active_tab_slot == TabSlot::User(i),
                    *ctx.hovered == HitTarget::Tab(i),
                    ctx.tab_labels.get(i).cloned().unwrap_or_default(),
                ),
                TabSlot::Desktop => (
                    ctx.active_tab_slot == TabSlot::Desktop,
                    *ctx.hovered == HitTarget::DesktopTab,
                    if tab.display_mode == TabDisplayMode::IconOnly {
                        "🖥️".to_string()
                    } else {
                        format!("🖥️ {}", ctx.strings.tab_desktop)
                    },
                ),
                TabSlot::StartMenu => (
                    ctx.active_tab_slot == TabSlot::StartMenu,
                    *ctx.hovered == HitTarget::StartMenuTab,
                    if tab.display_mode == TabDisplayMode::IconOnly {
                        start_icon.to_string()
                    } else {
                        format!("{start_icon} {}", ctx.strings.tab_start_menu)
                    },
                ),
                TabSlot::NewTab => (
                    false,
                    *ctx.hovered == HitTarget::NewTabButton,
                    "+".to_string(),
                ),
            };

            let is_dragging_tab = ctx.dragging_tab == Some(tab.target);
            let is_drop_target_tab =
                ctx.drop_target_tab == Some(tab.target) && !is_dragging_tab;

            if is_active {
                // True folder/browser tab: rounded top corners connecting smoothly into Row 2 below!
                let rr = D2D1_ROUNDED_RECT {
                    rect: to_d2d_rect(RectF::new(tab.rect.x, tab.rect.y, tab.rect.w, tab.rect.h + 6.0)),
                    radiusX: 6.0,
                    radiusY: 6.0,
                };
                let active_bg = if ctx.show_search_bar { p.top_bar_bg } else { p.surface_bg };
                rt.PushAxisAlignedClip(&to_d2d_rect(tab.rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                brush.SetColor(&active_bg);
                rt.FillRoundedRectangle(&rr, brush);
                brush.SetColor(&p.surface_border);
                rt.DrawRoundedRectangle(&rr, brush, 1.0, None);
                rt.PopAxisAlignedClip();
                // Blend bottom seam cleanly into the bar directly below
                draw_hline(rt, brush, tab.rect.x + 1.0, tab.rect.right() - 1.0, lay.tab_bar_rect.bottom(), active_bg);
                // Crisp subtle accent cap at top edge of active tab
                fill_round_rect(
                    rt,
                    brush,
                    RectF::new(tab.rect.x + 6.0, tab.rect.y + 0.5, (tab.rect.w - 12.0).max(8.0), 2.0),
                    1.0,
                    p.accent,
                );
            } else if tab.target == TabSlot::NewTab {
                let bg = if is_hovered { p.pill_hover } else { p.pill_bg };
                fill_round_rect(rt, brush, tab.rect, 5.0, bg);
            } else if is_hovered {
                fill_round_rect(rt, brush, tab.rect, 5.0, p.pill_hover);
            }

            if is_dragging_tab {
                stroke_round_rect(rt, brush, tab.rect, 5.0, p.search_border, 1.0);
            }
            if is_drop_target_tab {
                let bar = RectF::new(tab.rect.x - 1.0, tab.rect.y + 3.0, 2.0, (tab.rect.h - 6.0).max(8.0));
                fill_round_rect(rt, brush, bar, 1.0, p.accent);
            }

            let fg = if is_active { p.text_primary } else { p.text_secondary };
            if tab.display_mode == TabDisplayMode::IconOnly {
                draw_text(rt, brush, &label_owned, &self.fonts().fmt_emoji_sm, tab.rect, fg, true);
            } else {
                let text_rect = if tab.target == TabSlot::NewTab {
                    tab.rect
                } else {
                    RectF::new(
                        tab.rect.x + 3.0,
                        tab.rect.y,
                        (tab.rect.w - 6.0).max(8.0),
                        tab.rect.h,
                    )
                };
                draw_text(rt, brush, &label_owned, &self.fonts().fmt_small, text_rect, fg, true);
            }
        }

    }

    /// Tiny Pin & Settings buttons, on the right of the tab row or of the toolbar.
    unsafe fn draw_window_buttons(
        &self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        ctx: &DrawContext<'_>,
    ) {
        let lay = ctx.layout;
        let pin_bg = if ctx.pinned {
            p.tile_selected
        } else if *ctx.hovered == HitTarget::PinButton {
            p.pill_hover
        } else {
            p.pill_bg
        };
        fill_round_rect(rt, brush, lay.pin_btn_rect, 5.0, pin_bg);
        draw_text(rt, brush, "📌", &self.fonts().fmt_emoji_xs, lay.pin_btn_rect, p.text_primary, true);

        let set_bg = if *ctx.hovered == HitTarget::SettingsButton {
            p.pill_hover
        } else {
            p.pill_bg
        };
        fill_round_rect(rt, brush, lay.settings_btn_rect, 5.0, set_bg);
        // The color glyph is nearly invisible on the light theme.
        draw_text(rt, brush, "⚙", &self.fonts().fmt_emoji_xs, lay.settings_btn_rect, p.text_primary, ctx.dark_mode);
    }

    /// Row 2: Full-width compact search box.
    unsafe fn draw_search_bar(
        &self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        ctx: &DrawContext<'_>,
    ) {
        let lay = ctx.layout;
        if lay.top_bar_rect.h <= 0.0 {
            return;
        }
        fill_rect(rt, brush, lay.top_bar_rect, p.top_bar_bg);

        // Compact Search box
        let is_search_active = ctx.search_focused || *ctx.hovered == HitTarget::SearchBox;
        let search_border = if is_search_active {
            p.accent
        } else {
            p.search_border
        };
        fill_round_rect(rt, brush, lay.search_rect, 6.0, p.search_bg);
        stroke_round_rect(
            rt,
            brush,
            lay.search_rect,
            6.0,
            search_border,
            if ctx.search_focused { 1.25 } else { 1.0 },
        );

        let mag_rect = RectF::new(lay.search_rect.x + 4.0, lay.search_rect.y, 20.0, lay.search_rect.h);
        draw_text(rt, brush, "🔍", &self.fonts().fmt_emoji_xs, mag_rect, p.text_secondary, true);

        let text_pad_right = if lay.search_clear_rect.w > 0.0 { 24.0 } else { 6.0 };
        let text_rect = RectF::new(
            lay.search_rect.x + 24.0,
            lay.search_rect.y,
            (lay.search_rect.w - 24.0 - text_pad_right).max(20.0),
            lay.search_rect.h,
        );
        if ctx.search_query.is_empty() {
            draw_text(rt, brush, ctx.strings.search_placeholder, &self.fonts().fmt_ui, text_rect, p.text_secondary, false);
        } else {
            draw_text(rt, brush, ctx.search_query, &self.fonts().fmt_ui, text_rect, p.text_primary, false);
        }

        // Crisp vertical text caret (zero timer / zero idle CPU)
        if ctx.search_focused || !ctx.search_query.is_empty() {
            let caret_offset = if ctx.search_query.is_empty() {
                0.0
            } else {
                self.measure_text_width(ctx.search_query, &self.fonts().fmt_ui, text_rect.w)
            };
            let cx = (text_rect.x + caret_offset + 1.0).clamp(text_rect.x, text_rect.right() - 1.0);
            brush.SetColor(&p.accent);
            rt.DrawLine(
                D2D_POINT_2F { x: cx, y: lay.search_rect.y + 5.0 },
                D2D_POINT_2F { x: cx, y: lay.search_rect.bottom() - 5.0 },
                brush,
                1.5,
                None,
            );
        }

        if lay.search_clear_rect.w > 0.0 {
            if *ctx.hovered == HitTarget::SearchClear {
                fill_round_rect(rt, brush, lay.search_clear_rect, 4.0, p.pill_hover);
            }
            draw_text(rt, brush, "✕", &self.fonts().fmt_mini, lay.search_clear_rect, p.text_secondary, false);
        }

        draw_hline(rt, brush, 0.0, lay.width, lay.top_bar_rect.bottom(), p.divider);
    }

    /// Row 3: Tiny item count + mini '+' add + modern mini icon buttons for sorting & Grid/List toggle.
    unsafe fn draw_sub_bar(
        &self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        ctx: &DrawContext<'_>,
    ) {
        let lay = ctx.layout;
        let count_w = lay.search_toggle_rect.x - 10.0;
        if count_w >= 64.0 {
            let count_str = format!("{} {}", lay.tiles.len(), ctx.strings.items_count_label);
            let count_rect = RectF::new(8.0, lay.sub_bar_rect.y, count_w, lay.sub_bar_rect.h);
            draw_text(rt, brush, &count_str, &self.fonts().fmt_ui_bold, count_rect, p.text_secondary, false);
        } else if count_w >= 18.0 {
            let count_str = format!("{}", lay.tiles.len());
            let count_rect = RectF::new(8.0, lay.sub_bar_rect.y, count_w, lay.sub_bar_rect.h);
            draw_text(rt, brush, &count_str, &self.fonts().fmt_ui_bold, count_rect, p.text_secondary, false);
        }

        // Mini search-bar toggle button ('🔍')
        let st_hov = *ctx.hovered == HitTarget::SearchToggle;
        let st_bg = if ctx.show_search_bar {
            p.tile_selected
        } else if st_hov {
            p.pill_hover
        } else {
            p.pill_bg
        };
        fill_round_rect(rt, brush, lay.search_toggle_rect, 4.0, st_bg);
        if st_hov {
            stroke_round_rect(rt, brush, lay.search_toggle_rect, 4.0, p.accent, 1.0);
        }
        draw_text(rt, brush, "🔍", &self.fonts().fmt_emoji_xs, lay.search_toggle_rect, p.text_primary, true);

        // Mini '+' add button on the far left of the sort icons
        let add_hov = *ctx.hovered == HitTarget::AddButton;
        if lay.add_btn_rect.w > 0.0 {
            fill_round_rect(
                rt,
                brush,
                lay.add_btn_rect,
                4.0,
                if add_hov { p.tile_selected } else { p.pill_bg },
            );
            if add_hov {
                stroke_round_rect(rt, brush, lay.add_btn_rect, 4.0, p.accent, 1.0);
            }
            draw_text(rt, brush, "+", &self.fonts().fmt_small, lay.add_btn_rect, p.accent, false);
        }

        // Subtle separator before the sort icons
        let add_sep_x = lay.sort_btns[0].rect.x - 2.0;
        brush.SetColor(&p.divider);
        rt.DrawLine(
            D2D_POINT_2F { x: add_sep_x, y: lay.sub_bar_rect.y + 5.0 },
            D2D_POINT_2F { x: add_sep_x, y: lay.sub_bar_rect.bottom() - 5.0 },
            brush,
            1.0,
            None,
        );

        for sb in &lay.sort_btns {
            let active = ctx.sort_mode == sb.mode;
            let hovered = *ctx.hovered == HitTarget::SortModeBtn(sb.mode);
            if active {
                fill_round_rect(rt, brush, sb.rect, 4.0, p.tile_selected);
            } else if hovered {
                fill_round_rect(rt, brush, sb.rect, 4.0, p.pill_hover);
            }
            let (glyph, use_emoji) = match sb.mode {
                SortMode::MostRecent => ("⏱", false),
                SortMode::Grouped => ("◫", false),
                SortMode::Alphabetical => ("Az", false),
                SortMode::Manual => ("⋮⋮", false),
            };
            let fg = if active { p.accent } else { p.text_secondary };
            draw_text(rt, brush, glyph, &self.fonts().fmt_mini, sb.rect, fg, use_emoji);
        }

        // Subtle separator between sort icons and size/view toggles
        let sep_anchor = if lay.tile_size_btn_rect.w > 0.0 {
            lay.tile_size_btn_rect.x
        } else {
            lay.view_toggle_rect.x
        };
        let sep_x = sep_anchor - 2.0;
        brush.SetColor(&p.divider);
        rt.DrawLine(
            D2D_POINT_2F { x: sep_x, y: lay.sub_bar_rect.y + 5.0 },
            D2D_POINT_2F { x: sep_x, y: lay.sub_bar_rect.bottom() - 5.0 },
            brush,
            1.0,
            None,
        );

        if lay.tile_size_btn_rect.w > 0.0 {
            if *ctx.hovered == HitTarget::TileSizeToggle {
                fill_round_rect(rt, brush, lay.tile_size_btn_rect, 4.0, p.pill_hover);
            }
            draw_text(
                rt,
                brush,
                ctx.tile_size.short_label(),
                &self.fonts().fmt_mini,
                lay.tile_size_btn_rect,
                p.text_secondary,
                false,
            );
        }

        let vt_hov = *ctx.hovered == HitTarget::ViewModeToggle;
        if vt_hov {
            fill_round_rect(rt, brush, lay.view_toggle_rect, 4.0, p.pill_hover);
        }
        let vt_glyph = match ctx.view_mode {
            ViewMode::Grid => "☰",
            ViewMode::List => "▦",
        };
        draw_text(rt, brush, vt_glyph, &self.fonts().fmt_small, lay.view_toggle_rect, p.text_secondary, false);
    }

    unsafe fn draw_content(
        &mut self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        icon_cache: &mut IconCache,
        ctx: &DrawContext<'_>,
    ) {
        let vp = ctx.layout.grid_viewport;
        rt.PushAxisAlignedClip(&to_d2d_rect(vp), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        if ctx.layout.tiles.is_empty() {
            if let Some(add_r) = ctx.layout.add_tile_rect {
                if *ctx.hovered == HitTarget::AddTile {
                    self.draw_add_entry(rt, brush, p, ctx, add_r);
                }
                let hint_y = add_r.bottom() + 10.0;
                let msg_rect = RectF::new(vp.x + 20.0, hint_y, (vp.w - 40.0).max(60.0), (vp.bottom() - hint_y - 10.0).max(32.0));
                draw_text(rt, brush, ctx.strings.empty_drop_hint, &self.fonts().fmt_small, msg_rect, p.text_secondary, false);
            } else {
                let msg = if !ctx.search_query.is_empty() {
                    ctx.strings.no_results
                } else {
                    ctx.strings.empty_desktop_hint
                };
                let msg_rect = RectF::new(vp.x + 20.0, vp.y + 30.0, (vp.w - 40.0).max(60.0), (vp.h - 60.0).max(40.0));
                draw_text(rt, brush, msg, &self.fonts().fmt_small, msg_rect, p.text_secondary, false);
            }
        } else {
            for hdr in &ctx.layout.section_headers {
                if hdr.rect.bottom() < vp.y || hdr.rect.y > vp.bottom() {
                    continue;
                }
                let text = format!("{}  ({})", hdr.label, hdr.count);
                draw_text(rt, brush, &text, &self.fonts().fmt_ui_bold, hdr.rect, p.accent, false);
            }

            match ctx.view_mode {
                ViewMode::Grid => self.draw_grid_tiles(rt, brush, p, icon_cache, ctx, vp),
                ViewMode::List => self.draw_list_rows(rt, brush, p, icon_cache, ctx, vp),
            }

            if let Some(add_r) = ctx.layout.add_tile_rect {
                if *ctx.hovered == HitTarget::AddTile && add_r.bottom() >= vp.y && add_r.y <= vp.bottom() {
                    self.draw_add_entry(rt, brush, p, ctx, add_r);
                }
            }
        }

        if ctx.layout.content_height > vp.h + 1.0 {
            let ratio = (vp.h / ctx.layout.content_height).clamp(0.12, 1.0);
            let thumb_h = vp.h * ratio;
            let max_scroll = (ctx.layout.content_height - vp.h).max(1.0);
            let thumb_y = vp.y + (ctx.layout.scroll_y / max_scroll) * (vp.h - thumb_h);
            let thumb_rect = RectF::new(vp.right() - 5.0, thumb_y + 2.0, 3.0, (thumb_h - 4.0).max(12.0));
            fill_round_rect(rt, brush, thumb_rect, 1.5, p.scrollbar_thumb);
        }

        rt.PopAxisAlignedClip();
    }

    unsafe fn draw_grid_tiles(
        &mut self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        icon_cache: &mut IconCache,
        ctx: &DrawContext<'_>,
        vp: RectF,
    ) {
        let (icon_sz, top_pad, emoji_fmt_lg) = match ctx.tile_size {
            TileSize::Compact => (26.0, 4.0, false),
            TileSize::Normal => (32.0, 4.0, true),
            TileSize::Large => (40.0, 5.0, true),
        };

        for tile in &ctx.layout.tiles {
            if tile.rect.bottom() < vp.y || tile.rect.y > vp.bottom() {
                continue;
            }
            let Some(item) = ctx.items.get(tile.item_index) else {
                continue;
            };

            let is_dragging = ctx.dragging_item_index == Some(tile.item_index);
            let is_drop_target =
                ctx.drop_target_item_index == Some(tile.item_index) && !is_dragging;
            let is_hovered = *ctx.hovered == HitTarget::Tile(tile.item_index);
            let is_selected = ctx.selected_item_index == Some(tile.item_index);

            if is_dragging {
                fill_round_rect(rt, brush, tile.rect, 6.0, p.pill_bg);
                stroke_round_rect(rt, brush, tile.rect, 6.0, p.search_border, 1.0);
            } else if is_drop_target {
                fill_round_rect(rt, brush, tile.rect, 6.0, p.tile_selected);
                stroke_round_rect(rt, brush, tile.rect, 6.0, p.accent, 1.75);
                let bar = RectF::new(tile.rect.x - 2.0, tile.rect.y + 6.0, 2.5, tile.rect.h - 12.0);
                fill_round_rect(rt, brush, bar, 1.25, p.accent);
            } else if is_selected {
                fill_round_rect(rt, brush, tile.rect, 6.0, p.tile_selected);
                stroke_round_rect(rt, brush, tile.rect, 6.0, p.accent, 1.0);
            } else if is_hovered {
                fill_round_rect(rt, brush, tile.rect, 6.0, p.tile_hover);
            }

            let icon_rect = RectF::new(
                tile.rect.x + (tile.rect.w - icon_sz) * 0.5,
                tile.rect.y + top_pad,
                icon_sz,
                icon_sz,
            );
            self.draw_item_icon(rt, brush, p, icon_cache, item, icon_rect, emoji_fmt_lg);

            if item.pinned {
                let badge = RectF::new(tile.rect.right() - 14.0, tile.rect.y + 1.0, 12.0, 12.0);
                draw_text(rt, brush, "📌", &self.fonts().fmt_emoji_xs, badge, p.accent, true);
            }

            let label_y = icon_rect.bottom() + 2.0;
            let label_rect = RectF::new(
                tile.rect.x + 1.0,
                label_y,
                (tile.rect.w - 2.0).max(16.0),
                (tile.rect.bottom() - label_y - 1.0).max(12.0),
            );
            draw_text(rt, brush, &item.name, &self.fonts().fmt_tile_label, label_rect, p.text_primary, false);
        }
    }

    unsafe fn draw_list_rows(
        &mut self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        icon_cache: &mut IconCache,
        ctx: &DrawContext<'_>,
        vp: RectF,
    ) {
        for tile in &ctx.layout.tiles {
            if tile.rect.bottom() < vp.y || tile.rect.y > vp.bottom() {
                continue;
            }
            let Some(item) = ctx.items.get(tile.item_index) else {
                continue;
            };

            let is_dragging = ctx.dragging_item_index == Some(tile.item_index);
            let is_drop_target =
                ctx.drop_target_item_index == Some(tile.item_index) && !is_dragging;
            let is_hovered = *ctx.hovered == HitTarget::Tile(tile.item_index);
            let is_selected = ctx.selected_item_index == Some(tile.item_index);
            if is_dragging {
                fill_round_rect(rt, brush, tile.rect, 5.0, p.pill_bg);
                stroke_round_rect(rt, brush, tile.rect, 5.0, p.search_border, 1.0);
            } else if is_drop_target {
                fill_round_rect(rt, brush, tile.rect, 5.0, p.tile_selected);
                let line = RectF::new(tile.rect.x + 4.0, tile.rect.y - 1.0, tile.rect.w - 8.0, 2.0);
                fill_round_rect(rt, brush, line, 1.0, p.accent);
            } else if is_selected {
                fill_round_rect(rt, brush, tile.rect, 5.0, p.tile_selected);
                stroke_round_rect(rt, brush, tile.rect, 5.0, p.accent, 1.0);
            } else if is_hovered {
                fill_round_rect(rt, brush, tile.rect, 5.0, p.tile_hover);
            }

            let icon_rect = RectF::new(tile.rect.x + 6.0, tile.rect.y + 5.0, 20.0, 20.0);
            self.draw_item_icon(rt, brush, p, icon_cache, item, icon_rect, false);

            let meta_w = if item.pinned || !item.subgroup.trim().is_empty() { 76.0 } else { 0.0 };
            let label_rect = RectF::new(
                icon_rect.right() + 8.0,
                tile.rect.y,
                (tile.rect.right() - icon_rect.right() - 14.0 - meta_w).max(30.0),
                tile.rect.h,
            );
            draw_text(rt, brush, &item.name, &self.fonts().fmt_ui, label_rect, p.text_primary, false);

            if meta_w > 0.0 {
                let meta = if item.pinned {
                    format!("📌 {}", item.subgroup.trim())
                } else {
                    item.subgroup.trim().to_string()
                };
                let meta_rect = RectF::new(tile.rect.right() - meta_w - 6.0, tile.rect.y, meta_w, tile.rect.h);
                draw_text(rt, brush, meta.trim(), &self.fonts().fmt_list_meta, meta_rect, p.text_secondary, true);
            }
        }
    }

    unsafe fn draw_add_entry(
        &self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        ctx: &DrawContext<'_>,
        add_r: RectF,
    ) {
        let is_hov = *ctx.hovered == HitTarget::AddTile;
        let bg = if is_hov { p.tile_hover } else { p.pill_bg };
        let border = if is_hov { p.accent } else { p.search_border };
        fill_round_rect(rt, brush, add_r, 6.0, bg);
        stroke_round_rect(rt, brush, add_r, 6.0, border, 1.0);

        match ctx.view_mode {
            ViewMode::Grid => {
                let plus_rect = RectF::new(add_r.x, add_r.y + 4.0, add_r.w, add_r.h * 0.56);
                draw_text(rt, brush, "+", &self.fonts().fmt_emoji_md, plus_rect, p.accent, false);
                let lbl_rect = RectF::new(add_r.x + 2.0, add_r.y + add_r.h * 0.60, (add_r.w - 4.0).max(16.0), add_r.h * 0.34);
                draw_text(rt, brush, ctx.strings.btn_add, &self.fonts().fmt_small, lbl_rect, p.text_secondary, false);
            }
            ViewMode::List => {
                let plus_rect = RectF::new(add_r.x + 6.0, add_r.y, 20.0, add_r.h);
                draw_text(rt, brush, "+", &self.fonts().fmt_small, plus_rect, p.accent, false);
                let lbl_rect = RectF::new(add_r.x + 34.0, add_r.y, (add_r.w - 42.0).max(40.0), add_r.h);
                draw_text(rt, brush, ctx.strings.btn_add, &self.fonts().fmt_ui, lbl_rect, p.text_secondary, false);
            }
        }
    }

    unsafe fn draw_item_icon(
        &mut self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        icon_cache: &mut IconCache,
        item: &ShortcutItem,
        icon_rect: RectF,
        emoji_lg: bool,
    ) {
        let small = icon_rect.w <= 22.0;
        match &item.icon {
            IconSpec::Emoji(em) if !em.trim().is_empty() => {
                let fmt = if small {
                    &self.fonts().fmt_emoji_sm
                } else if emoji_lg {
                    &self.fonts().fmt_emoji_lg
                } else {
                    &self.fonts().fmt_emoji_md
                };
                draw_text(rt, brush, em.trim(), fmt, icon_rect, p.text_primary, true);
            }
            _ => {
                let bmp = self.get_or_create_bitmap(rt, icon_cache, item);
                if let Some(bm) = bmp {
                    rt.DrawBitmap(
                        &bm,
                        Some(&to_d2d_rect(icon_rect)),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                } else {
                    let fallback = match item.kind {
                        ItemKind::Folder => "📁",
                        ItemKind::Url => "🌐",
                        ItemKind::App => "📦",
                    };
                    let fmt = if small {
                        &self.fonts().fmt_emoji_sm
                    } else if emoji_lg {
                        &self.fonts().fmt_emoji_lg
                    } else {
                        &self.fonts().fmt_emoji_md
                    };
                    draw_text(rt, brush, fallback, fmt, icon_rect, p.text_primary, true);
                }
            }
        }
    }

    unsafe fn draw_footer(
        &self,
        rt: &ID2D1HwndRenderTarget,
        brush: &ID2D1SolidColorBrush,
        p: &Palette,
        ctx: &DrawContext<'_>,
    ) {
        let lay = ctx.layout;
        draw_hline(rt, brush, 0.0, lay.width, lay.footer_rect.y, p.divider);
        fill_rect(rt, brush, lay.footer_rect, p.top_bar_bg);

        let upd = lay.update_btn_rect;
        if let Some(label) = ctx.update_label.filter(|_| upd.w > 0.0) {
            let hovered = *ctx.hovered == HitTarget::UpdateNotice;
            fill_round_rect(rt, brush, upd, 5.0, if hovered { p.pill_hover } else { p.pill_bg });
            let text = if upd.w >= UPDATE_BTN_WIDE { label } else { "↑" };
            draw_text(rt, brush, text, &self.fonts().fmt_mini, upd, p.accent, true);
        }

        let status_left = if upd.w > 0.0 { upd.right() + 6.0 } else { 10.0 };
        let status_right = lay
            .system_btns
            .first()
            .map(|b| b.rect.x - 6.0)
            .unwrap_or(lay.width - 10.0);
        if status_right > status_left + 20.0 {
            if let Some(hint) = ctx.status_hint {
                let srect = RectF::new(status_left, lay.footer_rect.y, status_right - status_left, lay.footer_rect.h);
                draw_text(rt, brush, hint, &self.fonts().fmt_ui, srect, p.text_secondary, false);
            }
        }

        for btn in &lay.system_btns {
            if *ctx.hovered == HitTarget::SystemShortcut(btn.kind) {
                fill_round_rect(rt, brush, btn.rect, 5.0, p.pill_hover);
            }
            draw_text(rt, brush, btn.kind.emoji(), &self.fonts().fmt_emoji_xs, btn.rect, p.text_primary, true);
        }
    }

    unsafe fn measure_text_width(&self, text: &str, fmt: &IDWriteTextFormat, max_w: f32) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        if let Ok(layout) = self
            .fonts()
            .dwrite_factory
            .CreateTextLayout(&wide, fmt, max_w.max(1.0), 30.0)
        {
            let mut metrics = windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                return metrics.widthIncludingTrailingWhitespace;
            }
        }
        0.0
    }

    unsafe fn get_or_create_bitmap(
        &mut self,
        rt: &ID2D1HwndRenderTarget,
        icon_cache: &mut IconCache,
        item: &ShortcutItem,
    ) -> Option<ID2D1Bitmap> {
        let key = item.icon_cache_key()?;
        if let Some(cached) = self.bitmaps.get(&key) {
            return cached.clone();
        }
        let (source_path, is_custom) = match &item.icon {
            IconSpec::CustomFile(p) if !p.is_empty() => (p.as_str(), true),
            _ => (item.target.as_str(), false),
        };
        let img = icon_cache.get_or_extract(&key, source_path, is_custom);
        let bmp = img.and_then(|im| {
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            rt.CreateBitmap(
                D2D_SIZE_U {
                    width: im.width,
                    height: im.height,
                },
                Some(im.pixels.as_ptr() as *const c_void),
                im.width * 4,
                &props,
            )
            .ok()
        });
        icon_cache.free_pixels(&key);
        if self.bitmaps.len() >= MAX_BITMAPS {
            // A long list leaves many behind. Notes of missing icons stay.
            self.bitmaps.retain(|_, b| b.is_none());
        }
        self.bitmaps.insert(key, bmp.clone());
        bmp
    }
}

pub(super) unsafe fn make_format(
    factory: &IDWriteFactory,
    font_name: &str,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
    valign: windows::Win32::Graphics::DirectWrite::DWRITE_PARAGRAPH_ALIGNMENT,
    wrap: bool,
) -> windows::core::Result<IDWriteTextFormat> {
    let wide_font: Vec<u16> = font_name.encode_utf16().chain(std::iter::once(0)).collect();
    let locale: Vec<u16> = "en-US".encode_utf16().chain(std::iter::once(0)).collect();
    let fmt = factory.CreateTextFormat(
        PCWSTR(wide_font.as_ptr()),
        None,
        weight,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        PCWSTR(locale.as_ptr()),
    )?;
    fmt.SetTextAlignment(align)?;
    fmt.SetParagraphAlignment(valign)?;
    fmt.SetWordWrapping(if wrap {
        DWRITE_WORD_WRAPPING_WRAP
    } else {
        DWRITE_WORD_WRAPPING_NO_WRAP
    })?;
    let trimming = DWRITE_TRIMMING {
        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
        delimiter: 0,
        delimiterCount: 0,
    };
    if let Ok(ellipsis) = factory.CreateEllipsisTrimmingSign(&fmt) {
        let _ = fmt.SetTrimming(&trimming, &ellipsis);
    }
    Ok(fmt)
}

fn to_d2d_rect(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

unsafe fn fill_rect(rt: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, r: RectF, color: D2D1_COLOR_F) {
    brush.SetColor(&color);
    rt.FillRectangle(&to_d2d_rect(r), brush);
}

unsafe fn stroke_rect(
    rt: &ID2D1HwndRenderTarget,
    brush: &ID2D1SolidColorBrush,
    r: RectF,
    color: D2D1_COLOR_F,
    width: f32,
) {
    brush.SetColor(&color);
    rt.DrawRectangle(&to_d2d_rect(r), brush, width, None);
}

pub(super) unsafe fn fill_round_rect(
    rt: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    r: RectF,
    radius: f32,
    color: D2D1_COLOR_F,
) {
    brush.SetColor(&color);
    let rr = D2D1_ROUNDED_RECT {
        rect: to_d2d_rect(r),
        radiusX: radius,
        radiusY: radius,
    };
    rt.FillRoundedRectangle(&rr, brush);
}

pub(super) unsafe fn stroke_round_rect(
    rt: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    r: RectF,
    radius: f32,
    color: D2D1_COLOR_F,
    width: f32,
) {
    brush.SetColor(&color);
    let rr = D2D1_ROUNDED_RECT {
        rect: to_d2d_rect(r),
        radiusX: radius,
        radiusY: radius,
    };
    rt.DrawRoundedRectangle(&rr, brush, width, None);
}

unsafe fn draw_hline(
    rt: &ID2D1HwndRenderTarget,
    brush: &ID2D1SolidColorBrush,
    x0: f32,
    x1: f32,
    y: f32,
    color: D2D1_COLOR_F,
) {
    brush.SetColor(&color);
    rt.DrawLine(D2D_POINT_2F { x: x0, y }, D2D_POINT_2F { x: x1, y }, brush, 1.0, None);
}

pub(super) unsafe fn draw_text(
    rt: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    text: &str,
    fmt: &IDWriteTextFormat,
    r: RectF,
    color: D2D1_COLOR_F,
    color_emoji: bool,
) {
    if text.is_empty() {
        return;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    brush.SetColor(&color);
    let opts = if color_emoji {
        D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT
    } else {
        D2D1_DRAW_TEXT_OPTIONS_CLIP
    };
    rt.DrawText(&wide, fmt, &to_d2d_rect(r), brush, opts, windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL);
}
