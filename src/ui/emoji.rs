//! Small window with common emoji, drawn in colour. Nothing here runs before it is opened.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetSysColor, InvalidateRect, COLOR_BTNFACE, COLOR_BTNTEXT, COLOR_HIGHLIGHT,
    COLOR_WINDOW, HDC, PAINTSTRUCT, SYS_COLOR_INDEX,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, SetWindowLongPtrW,
    CW_USEDEFAULT, GWLP_USERDATA, WM_CLOSE, WM_ERASEBKGND, WM_GETDLGCODE, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WS_CAPTION, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_OVERLAPPED, WS_SYSMENU,
};

use crate::i18n::Strings;
use crate::platform::to_wide_null;
use crate::ui::dialogs::{
    center_on_owner, dpi_for_owner, register_dialog_class, run_modal_loop, window_size_for_client,
};
use crate::ui::layout::{
    emoji_cell, emoji_hit, emoji_move, emoji_window_size, Direction, RectF,
};
use crate::ui::renderer::{draw_text, fill_round_rect, make_format, stroke_round_rect};

/// Shown in rows of `EMOJI_COLS`. Some consist of several code points.
#[rustfmt::skip]
pub const EMOJI: &[&str] = &[
    "⭐", "❤️", "🔥", "✨", "🚀", "⚡", "🎯", "🏆", "💡", "📌", "✅", "❗",
    "💼", "🏢", "🏠", "🏦", "🏥", "🏫", "🏭", "🛒", "👤", "👥", "👨‍💻", "👨‍👩‍👧",
    "📁", "📂", "📄", "📝", "📊", "📈", "📅", "📋", "📎", "📚", "🗂️", "🗑️",
    "💻", "🖥️", "🖨️", "📱", "⌨️", "💾", "🔧", "🛠️", "⚙️", "🔒", "🔑", "🛡️",
    "🌐", "☁️", "📧", "💬", "📞", "🔗", "📡", "🔍", "🤖", "🧪", "🧮", "🐞",
    "🎮", "🎲", "🎵", "🎧", "🎬", "📺", "📷", "🎨", "✏️", "🖌️", "🎤", "📖",
    "💰", "💳", "📦", "🚗", "✈️", "🗺️", "⏰", "🎁", "☕", "🍕", "🍎", "⚽",
    "😀", "😎", "👍", "👋", "🐱", "🐶", "🌱", "🌍", "☀️", "🌙", "🎉", "🏁",
];

struct Picker {
    factory: ID2D1Factory,
    target: Option<ID2D1DCRenderTarget>,
    emoji_format: IDWriteTextFormat,
    text_format: IDWriteTextFormat,
    strings: &'static Strings,
    scale: f32,
    /// An index in `EMOJI`, or its length for "No emoji".
    selected: usize,
    result: Option<usize>,
}

/// Returns the chosen emoji, an empty text for "No emoji", or `None` if the user cancelled.
pub fn pick_emoji(owner: HWND, current: &str, strings: &'static Strings) -> Option<&'static str> {
    unsafe {
        let factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let format = |font: &str, size: f32, wrap: bool| {
            let (h, v) = (DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            make_format(&dwrite, font, size, DWRITE_FONT_WEIGHT_NORMAL, h, v, wrap)
        };
        let (dpi, scale) = dpi_for_owner(owner);
        let mut state = Picker {
            factory,
            target: None,
            emoji_format: format("Segoe UI Emoji", 18.0, false).ok()?,
            text_format: format("Segoe UI", 12.0, true).ok()?,
            strings,
            scale,
            selected: EMOJI.iter().position(|e| *e == current.trim()).unwrap_or(0),
            result: None,
        };

        let hinst = GetModuleHandleW(None).ok()?.into();
        let class = register_dialog_class(hinst, "angru_emoji_dlg", Some(picker_proc));
        let ex_style = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let (cw, ch) = emoji_window_size(EMOJI.len());
        let (w, h) = window_size_for_client(cw, ch, style, ex_style, dpi);
        let title = to_wide_null(strings.emoji_title);
        let dlg = CreateWindowExW(
            ex_style,
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            w,
            h,
            None,
            None,
            hinst,
            None,
        )
        .ok()?;
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut state as *mut _ as isize);
        center_on_owner(dlg, owner, w, h);
        run_modal_loop(owner, dlg);
        state.result.map(|i| EMOJI.get(i).copied().unwrap_or(""))
    }
}

fn sys_color(index: SYS_COLOR_INDEX) -> D2D1_COLOR_F {
    let c = unsafe { GetSysColor(index) };
    let part = |shift: u32| ((c >> shift) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r: part(0), g: part(8), b: part(16), a: 1.0 }
}

impl Picker {
    /// Draws only the cells in `dirty`: colour emoji are slow to draw.
    unsafe fn paint(&mut self, hdc: HDC, dirty: &RECT) -> windows::core::Result<()> {
        let (cw, ch) = emoji_window_size(EMOJI.len());
        if self.target.is_none() {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: self.scale * 96.0,
                dpiY: self.scale * 96.0,
                ..Default::default()
            };
            self.target = Some(self.factory.CreateDCRenderTarget(&props)?);
        }
        let Some(rt) = self.target.clone() else {
            return Ok(());
        };
        let px = |v: i32| (v as f32 * self.scale).round() as i32;
        rt.BindDC(hdc, &RECT { left: 0, top: 0, right: px(cw), bottom: px(ch) })?;
        let text = sys_color(COLOR_BTNTEXT);
        let brush = rt.CreateSolidColorBrush(&text, None)?;
        rt.BeginDraw();
        rt.Clear(Some(&sys_color(COLOR_BTNFACE)));
        for i in 0..=EMOJI.len() {
            let cell = emoji_cell(i, EMOJI.len());
            let r = self.pixels(cell);
            if r.right <= dirty.left || r.left >= dirty.right || r.bottom <= dirty.top || r.top >= dirty.bottom {
                continue;
            }
            if i == self.selected || i == EMOJI.len() {
                fill_round_rect(&rt, &brush, cell, 5.0, sys_color(COLOR_WINDOW));
            }
            if i == self.selected {
                let inner = RectF::new(cell.x + 1.0, cell.y + 1.0, cell.w - 2.0, cell.h - 2.0);
                stroke_round_rect(&rt, &brush, inner, 4.0, sys_color(COLOR_HIGHLIGHT), 2.0);
            }
            match EMOJI.get(i) {
                Some(e) => draw_text(&rt, &brush, e, &self.emoji_format, cell, text, true),
                None => draw_text(&rt, &brush, self.strings.emoji_none, &self.text_format, cell, text, false),
            }
        }
        let none = emoji_cell(EMOJI.len(), EMOJI.len());
        let hint = RectF::new(none.right() + 8.0, none.y, cw as f32 - none.right() - 16.0, none.h);
        draw_text(&rt, &brush, self.strings.emoji_more_hint, &self.text_format, hint, text, false);
        if rt.EndDraw(None, None).is_err() {
            self.target = None;
        }
        Ok(())
    }

    unsafe fn select(&mut self, hwnd: HWND, index: usize) {
        if self.selected != index {
            for i in [std::mem::replace(&mut self.selected, index), index] {
                let _ = InvalidateRect(hwnd, Some(&self.pixels(emoji_cell(i, EMOJI.len()))), false);
            }
        }
    }

    fn pixels(&self, r: RectF) -> RECT {
        let s = self.scale;
        RECT {
            left: (r.x * s).floor() as i32,
            top: (r.y * s).floor() as i32,
            right: (r.right() * s).ceil() as i32,
            bottom: (r.bottom() * s).ceil() as i32,
        }
    }

    fn hit(&self, lparam: LPARAM) -> Option<usize> {
        let x = (lparam.0 as i16) as f32 / self.scale;
        let y = ((lparam.0 >> 16) as i16) as f32 / self.scale;
        emoji_hit(x, y, EMOJI.len())
    }
}

unsafe extern "system" fn picker_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    /// All keys come here instead of moving between the controls of a dialog.
    const DLGC_WANTALLKEYS: isize = 4;
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Picker;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    match msg {
        WM_GETDLGCODE => return LRESULT(DLGC_WANTALLKEYS),
        // Painted in one go: erasing first would flicker.
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let _ = st.paint(hdc, &ps.rcPaint);
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            if let Some(i) = st.hit(lparam) {
                st.select(hwnd, i);
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            if let Some(i) = st.hit(lparam) {
                st.result = Some(i);
                let _ = DestroyWindow(hwnd);
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let direction = match vk {
                _ if vk == VK_LEFT.0 => Direction::Left,
                _ if vk == VK_RIGHT.0 => Direction::Right,
                _ if vk == VK_UP.0 => Direction::Up,
                _ if vk == VK_DOWN.0 => Direction::Down,
                _ => {
                    if vk == VK_RETURN.0 || vk == VK_SPACE.0 {
                        st.result = Some(st.selected);
                    }
                    if st.result.is_some() || vk == VK_ESCAPE.0 {
                        let _ = DestroyWindow(hwnd);
                    }
                    return LRESULT(0);
                }
            };
            st.select(hwnd, emoji_move(st.selected, direction, EMOJI.len()));
            return LRESULT(0);
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::layout::EMOJI_COLS;
    use std::collections::HashSet;

    #[test]
    fn the_grid_is_full_and_has_no_doubles() {
        assert_eq!(EMOJI.len() % EMOJI_COLS, 0);
        assert!((80..=120).contains(&EMOJI.len()));
        assert_eq!(EMOJI.iter().collect::<HashSet<_>>().len(), EMOJI.len());
        assert!(EMOJI.iter().all(|e| *e == e.trim() && !e.is_empty()));
    }
}
