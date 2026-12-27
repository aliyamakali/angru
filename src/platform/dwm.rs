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

/// Applies Windows 11 rounded corners, immersive dark/light mode, and Acrylic transient backdrop.
pub fn apply_win11_style(hwnd: HWND, dark_mode: bool) {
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
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const _,
            std::mem::size_of_val(&backdrop) as u32,
        );

        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

/// Computes the popup flyout rect anchored cleanly beside the taskbar near the cursor.
pub fn compute_flyout_rect(logical_w: i32, logical_h: i32) -> (RECT, f32) {
    unsafe {
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);

        let hmon = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let ok = GetMonitorInfoW(hmon, &mut mi).as_bool();

        let mut dpi_x = 0u32;
        let mut dpi_y = 0u32;
        let dpi = if ok && GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() && dpi_x > 0 {
            dpi_x as f32
        } else {
            GetDpiForSystem().max(96) as f32
        };
        let scale = dpi / 96.0;
        let w = (logical_w as f32 * scale).round() as i32;
        let h = (logical_h as f32 * scale).round() as i32;
        let gap = (8.0 * scale).round() as i32;

        if !ok {
            return (
                RECT {
                    left: 100,
                    top: 100,
                    right: 100 + w,
                    bottom: 100 + h,
                },
                scale,
            );
        }

        let work = mi.rcWork;
        let mon = mi.rcMonitor;
        let w = w.min((work.right - work.left - gap * 2).max(185));
        let h = h.min((work.bottom - work.top - gap * 2).max(180));

        // Detect taskbar edge by comparing rcWork vs rcMonitor.
        let taskbar_bottom = work.bottom < mon.bottom;
        let taskbar_top = work.top > mon.top;
        let taskbar_left = work.left > mon.left;
        let taskbar_right = work.right < mon.right;

        let (mut left, mut top) = if taskbar_bottom {
            (cursor.x - w / 2, work.bottom - h - gap)
        } else if taskbar_top {
            (cursor.x - w / 2, work.top + gap)
        } else if taskbar_left {
            (work.left + gap, cursor.y - h / 2)
        } else if taskbar_right {
            (work.right - w - gap, cursor.y - h / 2)
        } else {
            // Auto-hidden taskbar or full monitor work area: anchor above bottom edge near cursor.
            (cursor.x - w / 2, work.bottom - h - gap)
        };

        // Clamp strictly inside work area.
        left = left.clamp(work.left + gap, (work.right - w - gap).max(work.left + gap));
        top = top.clamp(work.top + gap, (work.bottom - h - gap).max(work.top + gap));

        (
            RECT {
                left,
                top,
                right: left + w,
                bottom: top + h,
            },
            scale,
        )
    }
}


