use windows::Win32::Foundation::{BOOL, HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMSBT_TRANSIENTWINDOW,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// Applies rounded corners, dark or light mode and the Acrylic backdrop, as far as Windows has them.
/// Returns whether there is a backdrop. Without one (Windows 10, first Windows 11 release) the
/// window must be drawn opaque.
pub fn apply_window_style(hwnd: HWND, dark_mode: bool) -> bool {
    unsafe {
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of_val(&corner) as u32,
        );

        let dark_val: BOOL = BOOL(if dark_mode { 1 } else { 0 });
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            std::mem::size_of_val(&dark_val) as u32,
        );

        let backdrop = DWMSBT_TRANSIENTWINDOW;
        let has_backdrop = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const _,
            std::mem::size_of_val(&backdrop) as u32,
        )
        .is_ok();
        if !has_backdrop {
            return false;
        }

        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        true
    }
}

/// Bounds and scaling of the monitor under a point, in physical pixels.
#[derive(Debug, Clone, Copy)]
struct Screen {
    /// Area without the taskbar.
    work: RECT,
    monitor: RECT,
    scale: f32,
}

impl Screen {
    fn at(point: POINT) -> Option<Self> {
        unsafe {
            let hmon = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
                return None;
            }
            let mut dpi_x = 0u32;
            let mut dpi_y = 0u32;
            let known = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok();
            let dpi = if known && dpi_x > 0 { dpi_x } else { GetDpiForSystem().max(96) };
            Some(Self {
                work: mi.rcWork,
                monitor: mi.rcMonitor,
                scale: dpi as f32 / 96.0,
            })
        }
    }

    fn gap(&self) -> i32 {
        (8.0 * self.scale).round() as i32
    }

    /// Physical window size, never larger than the work area.
    fn window_size(&self, logical: (i32, i32)) -> (i32, i32) {
        let px = |v: i32| (v as f32 * self.scale).round() as i32;
        let max_w = (self.work.right - self.work.left - self.gap() * 2).max(185);
        let max_h = (self.work.bottom - self.work.top - self.gap() * 2).max(180);
        (px(logical.0).min(max_w), px(logical.1).min(max_h))
    }

    fn taskbar_edge(&self) -> Edge {
        if self.work.bottom < self.monitor.bottom {
            Edge::Bottom
        } else if self.work.top > self.monitor.top {
            Edge::Top
        } else if self.work.left > self.monitor.left {
            Edge::Left
        } else if self.work.right < self.monitor.right {
            Edge::Right
        } else {
            // Hidden taskbar: open above the bottom edge.
            Edge::Bottom
        }
    }

    /// Where the window opens: beside the taskbar, near the cursor.
    fn flyout_rect(&self, cursor: POINT, logical: (i32, i32)) -> RECT {
        let (w, h) = self.window_size(logical);
        let (work, gap) = (self.work, self.gap());
        let (left, top) = match self.taskbar_edge() {
            Edge::Bottom => (cursor.x - w / 2, work.bottom - h - gap),
            Edge::Top => (cursor.x - w / 2, work.top + gap),
            Edge::Left => (work.left + gap, cursor.y - h / 2),
            Edge::Right => (work.right - w - gap, cursor.y - h / 2),
        };
        self.rect_inside(left, top, w, h, gap)
    }

    /// Resizes an open window. The side next to the taskbar stays in place.
    fn resized_rect(&self, cur: RECT, logical: (i32, i32)) -> RECT {
        let (w, h) = self.window_size(logical);
        let center_x = cur.left + (cur.right - cur.left - w) / 2;
        let (left, top) = match self.taskbar_edge() {
            Edge::Bottom => (center_x, cur.bottom - h),
            Edge::Top => (center_x, cur.top),
            Edge::Left => (cur.left, cur.top),
            Edge::Right => (cur.right - w, cur.top),
        };
        self.rect_inside(left, top, w, h, 0)
    }

    fn rect_inside(&self, left: i32, top: i32, w: i32, h: i32, gap: i32) -> RECT {
        let (min_x, min_y) = (self.work.left + gap, self.work.top + gap);
        let left = left.clamp(min_x, (self.work.right - w - gap).max(min_x));
        let top = top.clamp(min_y, (self.work.bottom - h - gap).max(min_y));
        RECT { left, top, right: left + w, bottom: top + h }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

/// Computes where the flyout opens for a logical window size.
pub fn compute_flyout_rect(logical: (i32, i32)) -> RECT {
    let mut cursor = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut cursor);
    }
    match Screen::at(cursor) {
        Some(screen) => screen.flyout_rect(cursor, logical),
        None => RECT { left: 100, top: 100, right: 100 + logical.0, bottom: 100 + logical.1 },
    }
}

/// Computes the new bounds of an open flyout whose logical size changes.
pub fn compute_resized_rect(cur: RECT, logical: (i32, i32)) -> Option<RECT> {
    let center = POINT {
        x: cur.left + (cur.right - cur.left) / 2,
        y: cur.top + (cur.bottom - cur.top) / 2,
    };
    Screen::at(center).map(|screen| screen.resized_rect(cur, logical))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::layout::{DEFAULT_WINDOW_SIZE, START_MENU_WINDOW_HEIGHT, TALL_WINDOW_HEIGHT};

    const SMALL: (i32, i32) = DEFAULT_WINDOW_SIZE;
    const TALL: (i32, i32) = (DEFAULT_WINDOW_SIZE.0, TALL_WINDOW_HEIGHT);

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    fn screen(work: RECT, scale: f32) -> Screen {
        Screen { work, monitor: rect(0, 0, 1920, 1080), scale }
    }

    #[test]
    fn growing_keeps_the_side_next_to_the_taskbar() {
        let cursor = POINT { x: 900, y: 500 };
        for (work, edge) in [
            (rect(0, 0, 1920, 1032), Edge::Bottom),
            (rect(0, 48, 1920, 1080), Edge::Top),
            (rect(60, 0, 1920, 1080), Edge::Left),
            (rect(0, 0, 1860, 1080), Edge::Right),
            (rect(0, 0, 1920, 1080), Edge::Bottom),
        ] {
            let s = screen(work, 1.0);
            assert_eq!(s.taskbar_edge(), edge);
            let small = s.flyout_rect(cursor, SMALL);
            let tall = s.resized_rect(small, TALL);
            assert_eq!(tall.bottom - tall.top, TALL.1);
            match edge {
                Edge::Bottom => assert_eq!(tall.bottom, small.bottom),
                Edge::Top => assert_eq!(tall.top, small.top),
                Edge::Left => assert_eq!(tall.left, small.left),
                Edge::Right => assert_eq!(tall.right, small.right),
            }
            if matches!(edge, Edge::Bottom | Edge::Top) {
                assert_eq!(s.resized_rect(tall, SMALL), small, "back to the start");
                assert_eq!(s.flyout_rect(cursor, TALL), tall, "same place when opened tall");
            }
        }
    }

    #[test]
    fn window_never_leaves_the_work_area() {
        let work = rect(0, 0, 1920, 1032);
        for scale in [1.0, 1.25, 1.5, 2.0, 2.5, 3.0] {
            let s = screen(work, scale);
            for x in [0, 960, 1919] {
                let small = s.flyout_rect(POINT { x, y: 1060 }, SMALL);
                let start = (DEFAULT_WINDOW_SIZE.0, START_MENU_WINDOW_HEIGHT);
                for r in [small, s.resized_rect(small, TALL), s.resized_rect(small, start), s.resized_rect(small, (1100, 900))] {
                    assert!(r.left >= work.left && r.right <= work.right, "{scale} {r:?}");
                    assert!(r.top >= work.top && r.bottom <= work.bottom, "{scale} {r:?}");
                }
            }
        }
        // The Start Menu tab fits a small laptop screen (1366 x 768) without being cut.
        let laptop = Screen { work: rect(0, 0, 1366, 720), monitor: rect(0, 0, 1366, 768), scale: 1.0 };
        assert_eq!(laptop.window_size((212, START_MENU_WINDOW_HEIGHT)).1, START_MENU_WINDOW_HEIGHT);
        // Moved to the top of the screen by hand: the tab row stays reachable.
        let s = screen(work, 1.0);
        let grown = s.resized_rect(rect(100, 10, 312, 214), TALL);
        assert_eq!((grown.top, grown.bottom), (0, TALL.1));
    }
}
