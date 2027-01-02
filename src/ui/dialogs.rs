use std::path::{Path, PathBuf};
use std::sync::Arc;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetMonitorInfoW, MonitorFromWindow, COLOR_BTNFACE, HBRUSH, HFONT,
    MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_LISTVIEW_CLASSES, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, LVCF_WIDTH, LVCOLUMNW, LVIF_STATE,
    LVIF_TEXT, LVIS_STATEIMAGEMASK, LVITEMW, LVM_DELETEALLITEMS, LVM_GETITEMSTATE, LVM_INSERTCOLUMNW,
    LVM_INSERTITEMW, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMSTATE, LVN_ITEMCHANGED,
    LVS_EX_CHECKBOXES, LVS_EX_FULLROWSELECT, LVS_NOCOLUMNHEADER, LVS_REPORT, LVS_SHOWSELALWAYS,
    LVS_SINGLESEL, NMHDR, NMLISTVIEW, LIST_VIEW_ITEM_STATE_FLAGS, LVIS_FOCUSED, LVIS_SELECTED, LVM_GETITEMCOUNT, LVM_GETNEXTITEM, LVNI_SELECTED,
    LVN_KEYDOWN, NMITEMACTIVATE, NMLVKEYDOWN, NM_DBLCLK, TASKDIALOGCONFIG, TASKDIALOG_BUTTON, TASKDIALOG_NOTIFICATIONS,
    TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW, TDF_SIZE_TO_CONTENT,
    TDM_ENABLE_BUTTON, TDN_CREATED,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus, VK_DELETE, VK_F2};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW,
    IsWindow, LoadCursorW, MessageBoxW, MoveWindow, PostMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON,
    BS_DEFPUSHBUTTON, BS_PUSHBUTTON, GetPropW, RemovePropW, SetPropW, WM_LBUTTONUP, CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL,
    CW_USEDEFAULT, ES_AUTOHSCROLL, GWLP_USERDATA, HMENU, HWND_TOPMOST, IDCANCEL, IDC_ARROW, IDOK, IDYES, MB_DEFBUTTON2,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_OKCANCEL, MB_SETFOREGROUND, MB_TOPMOST,
    MB_YESNO, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MSG,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_CREATE, WM_DESTROY, WM_NOTIFY, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME,
    WS_EX_TOPMOST, WS_GROUP, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::i18n::{Strings, LANGUAGES};
use crate::icons::composite::rebuild_group_ico;
use crate::icons::IconCache;
use crate::model::storage::fold_for_search;
use crate::model::{
    AppConfig, DataPaths, GroupData, IconSpec, ItemKind, Sections, ShortcutItem, SortMode, StorageIssue,
    SystemShortcutKind, ThemeMode, TileSize,
};
use crate::platform::apps::{scan_installed_shortcuts, InstalledAppEntry};
use crate::platform::shell::{
    app_file_filter, create_group_taskbar_lnk, icon_file_filter, open_folder, pick_file_dialog,
    lnk_file_name, open_target, pick_folder_dialog,
};
use crate::platform::to_wide_null;
use crate::ui::emoji::pick_emoji;
use crate::update::{
    UpdateError, UpdateEvent, Updater, Version, CURRENT_VERSION, RELEASES_PAGE, WM_APP_UPDATE,
};

const WM_SETFONT: u32 = 0x0030;
const BST_CHECKED: usize = 1;
const BST_UNCHECKED: usize = 0;
const CBN_SELCHANGE: u16 = 1;
const EN_CHANGE: u16 = 0x0300;
const LBN_DBLCLK: u16 = 2;
const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_GETSELCOUNT: u32 = 0x0190;
const LB_GETSELITEMS: u32 = 0x0191;
const LB_GETCURSEL: u32 = 0x0188;
const LBS_NOTIFY: u32 = 0x0001;
const LBS_EXTENDEDSEL: u32 = 0x0800;
const WS_BORDER_FLAG: u32 = 0x0080_0000;
const CLEARTYPE_QUALITY: u32 = 5;

#[inline]
fn scale_px(dip: i32, scale: f32) -> i32 {
    (dip as f32 * scale).round() as i32
}

pub(super) unsafe fn dpi_for_owner(owner: HWND) -> (u32, f32) {
    let raw = GetDpiForWindow(owner);
    let dpi = if raw == 0 { 96 } else { raw };
    (dpi, dpi as f32 / 96.0)
}

pub(super) unsafe fn window_size_for_client(
    client_w_dip: i32,
    client_h_dip: i32,
    style: WINDOW_STYLE,
    ex_style: WINDOW_EX_STYLE,
    dpi: u32,
) -> (i32, i32) {
    let scale = dpi as f32 / 96.0;
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: scale_px(client_w_dip, scale),
        bottom: scale_px(client_h_dip, scale),
    };
    let _ = AdjustWindowRectExForDpi(&mut rc, style, false, ex_style, dpi);
    (rc.right - rc.left, rc.bottom - rc.top)
}

unsafe fn create_ui_font(scale: f32) -> HFONT {
    let face = to_wide_null("Segoe UI");
    let height = (-14.0 * scale).round() as i32;
    CreateFontW(
        height,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        0,
        0,
        0,
        CLEARTYPE_QUALITY,
        0,
        PCWSTR(face.as_ptr()),
    )
}

unsafe fn set_font(hwnd: HWND, font: HFONT) {
    SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
}

unsafe fn get_text(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = GetWindowTextW(hwnd, &mut buf);
    String::from_utf16_lossy(&buf[..copied.max(0) as usize])
}

#[allow(clippy::too_many_arguments)]
unsafe fn ctrl(
    parent: HWND,
    hinst: HINSTANCE,
    class: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    font: HFONT,
    scale: f32,
) -> HWND {
    let class_w = to_wide_null(class);
    let text_w = to_wide_null(text);
    let hwnd = CreateWindowExW(
        Default::default(),
        PCWSTR(class_w.as_ptr()),
        PCWSTR(text_w.as_ptr()),
        WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
        scale_px(x, scale),
        scale_px(y, scale),
        scale_px(w, scale),
        scale_px(h, scale),
        parent,
        HMENU(id as *mut _),
        hinst,
        None,
    )
    .unwrap_or_default();
    if !hwnd.is_invalid() {
        set_font(hwnd, font);
    }
    hwnd
}

pub(super) unsafe fn register_dialog_class(
    hinst: HINSTANCE,
    name: &str,
    proc_fn: windows::Win32::UI::WindowsAndMessaging::WNDPROC,
) -> Vec<u16> {
    // Loads the current Windows controls, which are not loaded at startup.
    let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES,
    });
    let class_w = to_wide_null(name);
    let wc = WNDCLASSW {
        lpfnWndProc: proc_fn,
        hInstance: hinst,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        // Match system dialog face so labels, checkboxes, and radio buttons blend cleanly.
        hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as *mut _),
        lpszClassName: PCWSTR(class_w.as_ptr()),
        ..Default::default()
    };
    let _ = RegisterClassW(&wc);
    class_w
}

/// Centers `dlg` over `owner` and clamps strictly inside monitor `rcWork` so the title bar is always draggable.
pub(super) unsafe fn center_on_owner(dlg: HWND, owner: HWND, w: i32, h: i32) {
    let mut rc = RECT::default();
    let ok = GetWindowRect(owner, &mut rc).is_ok();
    let (mut x, mut y) = if ok {
        (
            rc.left + ((rc.right - rc.left) - w) / 2,
            rc.top + ((rc.bottom - rc.top) - h) / 2,
        )
    } else {
        (120, 120)
    };

    let hmon = MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut mi).as_bool() {
        let work = mi.rcWork;
        let pad = 8;
        let max_x = (work.right - w - pad).max(work.left + pad);
        let max_y = (work.bottom - h - pad).max(work.top + pad);
        x = x.clamp(work.left + pad, max_x);
        y = y.clamp(work.top + pad, max_y);
    }
    let _ = MoveWindow(dlg, x, y, w, h, true);
}

pub(super) unsafe fn run_modal_loop(owner: HWND, dlg: HWND) {
    let _ = EnableWindow(owner, false);
    let _ = SetWindowPos(dlg, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
    let _ = ShowWindow(dlg, SW_SHOW);
    let _ = SetForegroundWindow(dlg);

    pump_modal_messages(dlg);

    let _ = EnableWindow(owner, true);
    let _ = SetForegroundWindow(owner);
}

const OFFER_PROP: PCWSTR = windows::core::w!("angru_offer");

/// The first click into the empty field also presses `button`, which opens the emoji window. Only
/// the first, so that a field left empty there can still be typed in.
unsafe fn offer_on_click(field: HWND, button: usize) {
    let _ = SetPropW(field, OFFER_PROP, windows::Win32::Foundation::HANDLE(button as *mut _));
}

/// Runs messages until `dlg` is gone. On return `dlg` is always destroyed, because its
/// `GWLP_USERDATA` points at state on the caller's stack. A `WM_QUIT` seen here is posted again
/// so that every outer loop, and finally the main loop, ends too.
unsafe fn pump_modal_messages(dlg: HWND) {
    let mut msg = MSG::default();
    while IsWindow(dlg).as_bool() {
        let ret = GetMessageW(&mut msg, None, 0, 0).0;
        if ret <= 0 {
            SetWindowLongPtrW(dlg, GWLP_USERDATA, 0);
            let _ = DestroyWindow(dlg);
            if ret == 0 {
                PostQuitMessage(msg.wParam.0 as i32);
            }
            break;
        }
        if !IsDialogMessageW(dlg, &msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if msg.message == WM_LBUTTONUP && msg.hwnd != dlg && IsWindow(msg.hwnd).as_bool() {
            let button = GetPropW(msg.hwnd, OFFER_PROP).0 as usize;
            if button != 0 && get_text(msg.hwnd).is_empty() {
                let _ = RemovePropW(msg.hwnd, OFFER_PROP);
                let _ = PostMessageW(dlg, WM_COMMAND, WPARAM(button), LPARAM(0));
            }
        }
    }
}

/// Tells the user about load/save problems that have not been shown yet.
pub fn show_storage_issues(owner: HWND, paths: &DataPaths, strings: &Strings) {
    for issue in paths.take_issues() {
        let text = match issue {
            StorageIssue::SaveFailed { path, error } => {
                format!("{}\n{}\n\n{error}", strings.err_save_failed, path.display())
            }
            StorageIssue::LoadFailed { kept_at } => {
                format!("{}\n{}", strings.err_load_failed, kept_at.display())
            }
        };
        message_box(owner, &text, MB_OK | MB_ICONWARNING);
    }
}

pub fn tell_shortcut_failed(owner: HWND, strings: &Strings, detail: &str) {
    message_box(owner, &format!("{}\n{detail}", strings.err_shortcut_failed), MB_OK | MB_ICONWARNING);
}

fn message_box(owner: HWND, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let text_w = to_wide_null(text);
    let title_w = to_wide_null("ANGRU");
    unsafe {
        MessageBoxW(
            owner,
            PCWSTR(text_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            style | MB_TOPMOST | MB_SETFOREGROUND,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseChoice {
    Cancel,
    Hide,
    Delete,
}

/// Whether the question about closing a tab also has a Delete button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteButton {
    None,
    /// The last own tab: the button is greyed, with the reason in the text.
    Disabled,
    Enabled,
}

const HIDE_BUTTON: i32 = 100;
const DELETE_BUTTON: i32 = 101;

type TaskDialogFn = unsafe extern "system" fn(
    *const TASKDIALOGCONFIG,
    *mut i32,
    *mut i32,
    *mut windows::Win32::Foundation::BOOL,
) -> windows::core::HRESULT;

/// Asks before a tab is closed. Enter hides it, Esc cancels.
pub fn ask_close_tab(owner: HWND, strings: &Strings, name: &str, delete: DeleteButton) -> CloseChoice {
    let text = strings.confirm_tab_hide.replace("{name}", name);
    // Looked up when needed: only version 6 of the library, chosen by the manifest, has it.
    let task_dialog = unsafe {
        LoadLibraryW(windows::core::w!("comctl32.dll"))
            .ok()
            .and_then(|lib| GetProcAddress(lib, windows::core::s!("TaskDialogIndirect")))
            .map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, TaskDialogFn>(f))
    };
    let answer = task_dialog.and_then(|show| unsafe { show_close_dialog(show, owner, strings, &text, delete) });
    answer.unwrap_or_else(|| match message_box(owner, &text, MB_OKCANCEL | MB_ICONQUESTION) {
        IDOK => CloseChoice::Hide,
        _ => CloseChoice::Cancel,
    })
}

unsafe fn show_close_dialog(
    show: TaskDialogFn,
    owner: HWND,
    strings: &Strings,
    text: &str,
    delete: DeleteButton,
) -> Option<CloseChoice> {
    let (question, kept) = text.split_once("\n\n").unwrap_or((text, ""));
    let body = match delete {
        DeleteButton::Disabled => format!("{kept}\n\n{}", strings.delete_last_tab),
        _ => kept.to_string(),
    };
    let wide = [question, &body, "ANGRU", strings.btn_hide, strings.btn_delete, strings.btn_cancel]
        .map(to_wide_null);
    let ptr = |i: usize| PCWSTR(wide[i].as_ptr());
    let mut buttons = vec![TASKDIALOG_BUTTON { nButtonID: HIDE_BUTTON, pszButtonText: ptr(3) }];
    if delete != DeleteButton::None {
        buttons.push(TASKDIALOG_BUTTON { nButtonID: DELETE_BUTTON, pszButtonText: ptr(4) });
    }
    buttons.push(TASKDIALOG_BUTTON { nButtonID: IDCANCEL.0, pszButtonText: ptr(5) });
    let config = TASKDIALOGCONFIG {
        cbSize: std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: owner,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW | TDF_SIZE_TO_CONTENT,
        pszWindowTitle: ptr(2),
        pszMainInstruction: ptr(0),
        pszContent: ptr(1),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: HIDE_BUTTON,
        pfCallback: Some(close_dialog_event),
        lpCallbackData: (delete == DeleteButton::Disabled) as isize,
        ..Default::default()
    };
    let mut pressed = 0;
    show(&config, &mut pressed, std::ptr::null_mut(), std::ptr::null_mut()).ok().ok()?;
    Some(match pressed {
        HIDE_BUTTON => CloseChoice::Hide,
        DELETE_BUTTON => CloseChoice::Delete,
        _ => CloseChoice::Cancel,
    })
}

unsafe extern "system" fn close_dialog_event(
    hwnd: HWND,
    event: TASKDIALOG_NOTIFICATIONS,
    _: WPARAM,
    _: LPARAM,
    grey_delete: isize,
) -> windows::core::HRESULT {
    if event == TDN_CREATED && grey_delete != 0 {
        SendMessageW(hwnd, TDM_ENABLE_BUTTON.0 as u32, WPARAM(DELETE_BUTTON as usize), LPARAM(0));
    }
    windows::Win32::Foundation::S_OK
}

/// `undoable`: nothing is saved yet, so the text does not say that this is final.
pub fn confirm_tab_delete(owner: HWND, strings: &Strings, name: &str, items: usize, undoable: bool) -> bool {
    let text = strings.confirm_tab_delete;
    let text = if undoable { text.split("\n\n").next().unwrap_or(text) } else { text };
    let text = text.replace("{count}", &items.to_string()).replace("{name}", name);
    message_box(owner, &text, MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES
}

pub fn explain_last_tab(owner: HWND, strings: &Strings) {
    message_box(owner, strings.sections_keep_one, MB_OK | MB_ICONINFORMATION);
}

/// Asked when a shortcut is added while the user's own tabs are hidden.
pub fn ask_show_own_tabs(owner: HWND, strings: &Strings) -> bool {
    message_box(owner, strings.ask_show_own_tabs, MB_YESNO | MB_ICONQUESTION) == IDYES
}

/// Asks before downloading anything. `owner` receives `WM_APP_UPDATE` when it is done.
pub fn confirm_and_install_update(
    owner: HWND,
    updater: &Arc<Updater>,
    strings: &Strings,
    version: Version,
) {
    let text = format!("{} {version}\n\n{}", strings.update_available, strings.update_confirm);
    if message_box(owner, &text, MB_YESNO | MB_ICONQUESTION) == IDYES {
        updater.start_install(owner);
    }
}

/// Shows the result of a check or installation the user started.
pub fn show_update_event(
    owner: HWND,
    updater: &Arc<Updater>,
    strings: &Strings,
    event: UpdateEvent,
) {
    let error = match event {
        UpdateEvent::Checked(Ok(Some(version))) => {
            return confirm_and_install_update(owner, updater, strings, version);
        }
        UpdateEvent::Checked(Ok(None)) | UpdateEvent::Installed(Ok(None)) => {
            message_box(owner, &format!("{} (v{CURRENT_VERSION})", strings.update_none), MB_OK);
            return;
        }
        UpdateEvent::Installed(Ok(Some(version))) => {
            message_box(owner, &format!("{} {version}", strings.update_done), MB_OK);
            return;
        }
        UpdateEvent::Checked(Err(e)) | UpdateEvent::Installed(Err(e)) => e,
    };
    let text = match error {
        UpdateError::Network => strings.err_update_check.to_string(),
        UpdateError::Verification => strings.err_update_verify.to_string(),
        UpdateError::Busy => strings.update_installing.to_string(),
        UpdateError::Install(detail) => format!("{}\n\n{detail}", strings.err_update_install),
        UpdateError::NoWriteAccess => {
            let answer = message_box(owner, strings.err_update_access, MB_YESNO | MB_ICONWARNING);
            if answer == IDYES {
                open_target(RELEASES_PAGE);
            }
            return;
        }
    };
    message_box(owner, &text, MB_OK | MB_ICONWARNING);
}

// ============================================================
// 1. Simple Name + Optional Emoji Dialog (Tabs / Groups / Emoji)
// ============================================================

const EMOJI_BUTTON: &str = "😀";

/// Opens the emoji window. Returns false if the user cancelled.
unsafe fn pick_emoji_into(edit: HWND, owner: HWND, strings: &'static Strings) -> bool {
    let picked = pick_emoji(owner, &get_text(edit), strings);
    // The Windows emoji panel (Win + .) types into the field with the focus.
    let _ = SetFocus(edit);
    let Some(emoji) = picked else {
        return false;
    };
    let w = to_wide_null(emoji);
    let _ = SetWindowTextW(edit, PCWSTR(w.as_ptr()));
    true
}

struct InputDialogState {
    name_edit: HWND,
    emoji_edit: HWND,
    strings: &'static Strings,
    accepted: bool,
    result_name: String,
    result_emoji: Option<String>,
}

/// Asks for a name and an emoji. `pick_now` opens the emoji window at once.
pub fn show_input_dialog(
    owner: HWND,
    title: &str,
    initial_name: &str,
    initial_emoji: Option<&str>,
    pick_now: bool,
    strings: &'static Strings,
) -> Option<(String, Option<String>)> {
    unsafe {
        let (dpi, s) = dpi_for_owner(owner);
        let hinst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class_name = register_dialog_class(hinst, "angru_input_dlg", Some(input_dlg_proc));

        let ex_style = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let (win_w, win_h) = window_size_for_client(324, 156, style, ex_style, dpi);

        let title_w = to_wide_null(title);
        let dlg = CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_w,
            win_h,
            None,
            None,
            hinst,
            None,
        )
        .ok()?;

        let font = create_ui_font(s);
        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_name, 0, 16, 14, 160, 20, 0, font, s);
        let name_edit = ctrl(
            dlg,
            hinst,
            "EDIT",
            initial_name,
            WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG,
            16,
            34,
            292,
            24,
            101,
            font,
            s,
        );
        let _ = ctrl(
            dlg,
            hinst,
            "STATIC",
            strings.lbl_emoji_optional,
            0,
            16,
            66,
            200,
            20,
            0,
            font,
            s,
        );
        let emoji_edit = ctrl(
            dlg,
            hinst,
            "EDIT",
            initial_emoji.unwrap_or(""),
            WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG,
            16,
            86,
            110,
            24,
            102,
            font,
            s,
        );
        let _ = ctrl(dlg, hinst, "BUTTON", EMOJI_BUTTON, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 130, 85, 40, 26, 103, font, s);
        offer_on_click(emoji_edit, 103);
        let _ = ctrl(
            dlg,
            hinst,
            "BUTTON",
            strings.btn_save,
            WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
            142,
            116,
            80,
            28,
            1,
            font,
            s,
        );
        let _ = ctrl(
            dlg,
            hinst,
            "BUTTON",
            strings.btn_cancel,
            WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
            228,
            116,
            80,
            28,
            2,
            font,
            s,
        );

        let mut state = InputDialogState {
            name_edit,
            emoji_edit,
            strings,
            accepted: false,
            result_name: String::new(),
            result_emoji: None,
        };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut state as *mut _ as isize);
        center_on_owner(dlg, owner, win_w, win_h);
        if pick_now {
            // Runs once the dialog is on the screen.
            let _ = PostMessageW(dlg, WM_COMMAND, WPARAM(103), LPARAM(0));
        }
        run_modal_loop(owner, dlg);
        let _ = DeleteObject(font);

        if state.accepted && !state.result_name.trim().is_empty() {
            Some((state.result_name.trim().to_string(), state.result_emoji))
        } else {
            None
        }
    }
}

unsafe extern "system" fn input_dlg_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut InputDialogState;
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as u16;
            if id == 1 && !state_ptr.is_null() {
                let st = &mut *state_ptr;
                st.result_name = get_text(st.name_edit);
                let em = get_text(st.emoji_edit).trim().to_string();
                st.result_emoji = if em.is_empty() { None } else { Some(em) };
                st.accepted = true;
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            } else if id == 103 && !state_ptr.is_null() {
                pick_emoji_into((*state_ptr).emoji_edit, hwnd, (*state_ptr).strings);
                return LRESULT(0);
            } else if id == 2 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_CREATE | WM_DESTROY => {}
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// ============================================================
// 2. Installed Apps / Start Menu Shortcut Picker (Multi-Select)
// ============================================================

struct AppsDlgState {
    search_edit: HWND,
    list_box: HWND,
    all_apps: Vec<InstalledAppEntry>,
    filtered_indices: Vec<usize>,
    selected_paths: Vec<PathBuf>,
}

pub fn show_installed_apps_dialog(owner: HWND, strings: &Strings) -> Vec<PathBuf> {
    let all_apps = scan_installed_shortcuts();
    unsafe {
        let (dpi, s) = dpi_for_owner(owner);
        let Some(hinst) = GetModuleHandleW(None).ok().map(HINSTANCE::from) else {
            return Vec::new();
        };
        let class_name = register_dialog_class(hinst, "angru_apps_dlg", Some(apps_dlg_proc));

        let ex_style = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let (win_w, win_h) = window_size_for_client(444, 450, style, ex_style, dpi);

        let title_w = to_wide_null(strings.installed_apps_title);
        let Ok(dlg) = CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_w,
            win_h,
            None,
            None,
            hinst,
            None,
        ) else {
            return Vec::new();
        };

        let font = create_ui_font(s);
        let search_edit = ctrl(
            dlg,
            hinst,
            "EDIT",
            "",
            WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG,
            16,
            14,
            412,
            26,
            501,
            font,
            s,
        );
        let list_box = ctrl(
            dlg,
            hinst,
            "LISTBOX",
            "",
            WS_TABSTOP.0 | WS_VSCROLL.0 | WS_BORDER_FLAG | LBS_NOTIFY | LBS_EXTENDEDSEL,
            16,
            48,
            412,
            346,
            502,
            font,
            s,
        );
        let _ = ctrl(
            dlg,
            hinst,
            "BUTTON",
            strings.btn_add,
            WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
            256,
            406,
            82,
            28,
            1,
            font,
            s,
        );
        let _ = ctrl(
            dlg,
            hinst,
            "BUTTON",
            strings.btn_cancel,
            WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
            346,
            406,
            82,
            28,
            2,
            font,
            s,
        );

        let filtered_indices: Vec<usize> = (0..all_apps.len()).collect();
        let mut state = AppsDlgState {
            search_edit,
            list_box,
            all_apps,
            filtered_indices,
            selected_paths: Vec::new(),
        };
        populate_apps_listbox(&mut state, "");
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut state as *mut _ as isize);
        center_on_owner(dlg, owner, win_w, win_h);
        run_modal_loop(owner, dlg);
        let _ = DeleteObject(font);

        state.selected_paths
    }
}

unsafe fn populate_apps_listbox(st: &mut AppsDlgState, query: &str) {
    let norm_q = fold_for_search(query.trim());
    st.filtered_indices.clear();
    SendMessageW(st.list_box, LB_RESETCONTENT, WPARAM(0), LPARAM(0));
    for (idx, entry) in st.all_apps.iter().enumerate() {
        if norm_q.is_empty() || fold_for_search(&entry.name).contains(&norm_q) {
            st.filtered_indices.push(idx);
            let w = to_wide_null(&entry.name);
            SendMessageW(st.list_box, LB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
        }
    }
}

unsafe fn collect_selected_app_paths(st: &AppsDlgState) -> Vec<PathBuf> {
    let count = SendMessageW(st.list_box, LB_GETSELCOUNT, WPARAM(0), LPARAM(0)).0;
    if count > 0 {
        let mut sel = vec![0i32; count as usize];
        let got = SendMessageW(
            st.list_box,
            LB_GETSELITEMS,
            WPARAM(count as usize),
            LPARAM(sel.as_mut_ptr() as isize),
        )
        .0;
        let mut out = Vec::new();
        for i in 0..got.max(0) as usize {
            if let Some(&app_idx) = st.filtered_indices.get(sel[i] as usize) {
                if let Some(entry) = st.all_apps.get(app_idx) {
                    out.push(entry.path.clone());
                }
            }
        }
        return out;
    }
    let cur = SendMessageW(st.list_box, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
    if cur >= 0 {
        if let Some(&app_idx) = st.filtered_indices.get(cur as usize) {
            if let Some(entry) = st.all_apps.get(app_idx) {
                return vec![entry.path.clone()];
            }
        }
    }
    Vec::new()
}

unsafe extern "system" fn apps_dlg_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppsDlgState;
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u16;
            if !ptr.is_null() {
                let st = &mut *ptr;
                if id == 501 && code == EN_CHANGE {
                    let q = get_text(st.search_edit);
                    populate_apps_listbox(st, &q);
                    return LRESULT(0);
                } else if id == 502 && code == LBN_DBLCLK {
                    let picked = collect_selected_app_paths(st);
                    if !picked.is_empty() {
                        st.selected_paths = picked;
                        let _ = DestroyWindow(hwnd);
                    }
                    return LRESULT(0);
                } else if id == 1 {
                    st.selected_paths = collect_selected_app_paths(st);
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                } else if id == 2 {
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
            }
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// ============================================================
// 3. Create / Edit Shortcut Item Dialog
// ============================================================

struct EditDlgState {
    name_edit: HWND,
    target_edit: HWND,
    args_edit: HWND,
    subgroup_edit: HWND,
    radio_auto: HWND,
    radio_custom: HWND,
    radio_emoji: HWND,
    custom_path_edit: HWND,
    emoji_edit: HWND,
    /// The emoji window opened by itself for the current choice of "Emoji".
    emoji_offered: bool,
    strings: &'static Strings,
    accepted: bool,
    updated: ShortcutItem,
}

pub fn show_edit_item_dialog(
    owner: HWND,
    item: &ShortcutItem,
    is_new: bool,
    strings: &'static Strings,
) -> Option<ShortcutItem> {
    unsafe {
        let (dpi, s) = dpi_for_owner(owner);
        let hinst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class_name = register_dialog_class(hinst, "angru_edit_dlg", Some(edit_dlg_proc));

        let ex_style = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let (win_w, win_h) = window_size_for_client(444, 388, style, ex_style, dpi);

        let title_str = if is_new {
            strings.create_title
        } else {
            strings.edit_title
        };
        let title_w = to_wide_null(title_str);
        let dlg = CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_w,
            win_h,
            None,
            None,
            hinst,
            None,
        )
        .ok()?;

        let font = create_ui_font(s);

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_name, 0, 16, 12, 160, 20, 0, font, s);
        let name_edit = ctrl(dlg, hinst, "EDIT", &item.name, WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG, 16, 32, 412, 24, 201, font, s);

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_target, 0, 16, 62, 160, 20, 0, font, s);
        let target_edit = ctrl(dlg, hinst, "EDIT", &item.target, WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG, 16, 82, 232, 24, 202, font, s);
        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_browse, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 254, 81, 84, 26, 210, font, s);
        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_browse_folder, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 344, 81, 84, 26, 211, font, s);
        let _ = ctrl(dlg, hinst, "STATIC", strings.target_hint, 0, 16, 110, 412, 20, 0, font, s);

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_arguments, 0, 16, 136, 200, 20, 0, font, s);
        let args_edit = ctrl(dlg, hinst, "EDIT", &item.arguments, WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG, 16, 156, 412, 24, 203, font, s);

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_subgroup, 0, 16, 186, 200, 20, 0, font, s);
        let subgroup_edit = ctrl(dlg, hinst, "EDIT", &item.subgroup, WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG, 16, 206, 412, 24, 204, font, s);

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_icon_mode, 0, 16, 238, 220, 20, 0, font, s);
        let radio_auto = ctrl(dlg, hinst, "BUTTON", strings.icon_auto, WS_GROUP.0 | WS_TABSTOP.0 | BS_AUTORADIOBUTTON as u32, 16, 260, 240, 20, 220, font, s);
        let radio_custom = ctrl(dlg, hinst, "BUTTON", strings.icon_custom, WS_TABSTOP.0 | BS_AUTORADIOBUTTON as u32, 16, 284, 166, 20, 221, font, s);
        let custom_initial = match &item.icon {
            IconSpec::CustomFile(p) => p.as_str(),
            _ => "",
        };
        let custom_path_edit = ctrl(dlg, hinst, "EDIT", custom_initial, WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG, 186, 282, 174, 24, 205, font, s);
        let _ = ctrl(dlg, hinst, "BUTTON", "...", WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 366, 281, 62, 26, 212, font, s);

        let radio_emoji = ctrl(dlg, hinst, "BUTTON", strings.icon_emoji, WS_TABSTOP.0 | BS_AUTORADIOBUTTON as u32, 16, 312, 166, 20, 222, font, s);
        let emoji_initial = match &item.icon {
            IconSpec::Emoji(e) => e.as_str(),
            _ => "",
        };
        let emoji_edit = ctrl(dlg, hinst, "EDIT", emoji_initial, WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | WS_BORDER_FLAG, 186, 310, 96, 24, 206, font, s);

        let _ = ctrl(dlg, hinst, "BUTTON", EMOJI_BUTTON, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 288, 309, 40, 26, 213, font, s);
        offer_on_click(emoji_edit, 213);

        match &item.icon {
            IconSpec::Auto => {
                SendMessageW(radio_auto, BM_SETCHECK, WPARAM(BST_CHECKED), LPARAM(0));
            }
            IconSpec::CustomFile(_) => {
                SendMessageW(radio_custom, BM_SETCHECK, WPARAM(BST_CHECKED), LPARAM(0));
            }
            IconSpec::Emoji(_) => {
                SendMessageW(radio_emoji, BM_SETCHECK, WPARAM(BST_CHECKED), LPARAM(0));
            }
        }

        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_save, WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, 256, 348, 82, 28, 1, font, s);
        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_cancel, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 346, 348, 82, 28, 2, font, s);

        let mut state = EditDlgState {
            name_edit,
            target_edit,
            args_edit,
            subgroup_edit,
            radio_auto,
            radio_custom,
            radio_emoji,
            custom_path_edit,
            emoji_edit,
            emoji_offered: false,
            strings,
            accepted: false,
            updated: item.clone(),
        };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut state as *mut _ as isize);
        center_on_owner(dlg, owner, win_w, win_h);
        run_modal_loop(owner, dlg);
        let _ = DeleteObject(font);

        if state.accepted {
            Some(state.updated)
        } else {
            None
        }
    }
}

unsafe fn autofill_name_if_empty(name_edit: HWND, chosen: &Path) {
    if get_text(name_edit).trim().is_empty() {
        if let Some(stem) = chosen
            .file_stem()
            .or_else(|| chosen.file_name())
            .and_then(|s| s.to_str())
        {
            let w = to_wide_null(stem);
            let _ = SetWindowTextW(name_edit, PCWSTR(w.as_ptr()));
        }
    }
}

unsafe extern "system" fn edit_dlg_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut EditDlgState;
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            if !ptr.is_null() {
                let st = &mut *ptr;
                if id == 210 {
                    if let Some(p) = pick_file_dialog(hwnd, &app_file_filter()) {
                        let w = to_wide_null(&p.to_string_lossy());
                        let _ = SetWindowTextW(st.target_edit, PCWSTR(w.as_ptr()));
                        autofill_name_if_empty(st.name_edit, &p);
                    }
                    return LRESULT(0);
                } else if id == 211 {
                    if let Some(p) = pick_folder_dialog(hwnd) {
                        let w = to_wide_null(&p.to_string_lossy());
                        let _ = SetWindowTextW(st.target_edit, PCWSTR(w.as_ptr()));
                        autofill_name_if_empty(st.name_edit, &p);
                    }
                    return LRESULT(0);
                } else if id == 212 {
                    if let Some(p) = pick_file_dialog(hwnd, &icon_file_filter()) {
                        let w = to_wide_null(&p.to_string_lossy());
                        let _ = SetWindowTextW(st.custom_path_edit, PCWSTR(w.as_ptr()));
                        SendMessageW(st.radio_auto, BM_SETCHECK, WPARAM(BST_UNCHECKED), LPARAM(0));
                        SendMessageW(st.radio_custom, BM_SETCHECK, WPARAM(BST_CHECKED), LPARAM(0));
                        SendMessageW(st.radio_emoji, BM_SETCHECK, WPARAM(BST_UNCHECKED), LPARAM(0));
                    }
                    return LRESULT(0);
                } else if (id == 220 || id == 221) && !is_checked(st.radio_emoji) {
                    st.emoji_offered = false;
                } else if id == 222 {
                    // Without an emoji yet, choosing "Emoji" asks for one. Windows also reports a
                    // click when the focus comes back to the button, hence only once.
                    if !st.emoji_offered && get_text(st.emoji_edit).trim().is_empty() {
                        st.emoji_offered = true;
                        let _ = PostMessageW(hwnd, WM_COMMAND, WPARAM(213), LPARAM(0));
                    }
                } else if id == 213 {
                    if pick_emoji_into(st.emoji_edit, hwnd, st.strings) {
                        // Without an emoji the icon of the program is used again.
                        let has_emoji = !get_text(st.emoji_edit).is_empty();
                        if has_emoji || is_checked(st.radio_emoji) {
                            set_checked(st.radio_auto, !has_emoji);
                            set_checked(st.radio_custom, false);
                            set_checked(st.radio_emoji, has_emoji);
                        }
                    }
                    return LRESULT(0);
                } else if id == 1 {
                    st.updated.name = get_text(st.name_edit).trim().to_string();
                    st.updated.target = get_text(st.target_edit).trim().to_string();
                    st.updated.arguments = get_text(st.args_edit).trim().to_string();
                    st.updated.subgroup = get_text(st.subgroup_edit).trim().to_string();
                    let lower_t = st.updated.target.to_lowercase();
                    st.updated.kind = if Path::new(&st.updated.target).is_dir() {
                        ItemKind::Folder
                    } else if lower_t.ends_with(".url")
                        || lower_t.starts_with("http://")
                        || lower_t.starts_with("https://")
                        || lower_t.starts_with("www.")
                    {
                        ItemKind::Url
                    } else {
                        ItemKind::App
                    };
                    let custom_checked =
                        SendMessageW(st.radio_custom, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize
                            == BST_CHECKED;
                    let emoji_checked =
                        SendMessageW(st.radio_emoji, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize
                            == BST_CHECKED;
                    st.updated.icon = if custom_checked {
                        let cp = get_text(st.custom_path_edit).trim().to_string();
                        if cp.is_empty() {
                            IconSpec::Auto
                        } else {
                            IconSpec::CustomFile(cp)
                        }
                    } else if emoji_checked {
                        let em = get_text(st.emoji_edit).trim().to_string();
                        if em.is_empty() {
                            IconSpec::Auto
                        } else {
                            IconSpec::Emoji(em)
                        }
                    } else {
                        IconSpec::Auto
                    };
                    st.accepted = true;
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                } else if id == 2 {
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
            }
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// ============================================================
// 4. Settings & Taskbar Group Manager Dialog
// ============================================================

pub struct SettingsResult {
    pub config: AppConfig,
    /// Groups whose sections or tabs were changed: as they were before, and as they should be.
    pub changed_groups: Vec<(GroupData, GroupData)>,
    pub switch_to_group: Option<String>,
}

/// Client size at 100%. Two columns, so that it also fits a 1366 x 768 screen at 150%.
const SETTINGS_SIZE: (i32, i32) = (860, 418);

struct SettingsDlgState {
    lang_combo: HWND,
    theme_combo: HWND,
    sort_combo: HWND,
    tile_combo: HWND,
    chk_close: HWND,
    chk_own_tabs: HWND,
    tab_list: HWND,
    tab_buttons: [HWND; 2],
    note: HWND,
    chk_desktop: HWND,
    chk_desktop_all: HWND,
    chk_start_menu: HWND,
    chk_dynamic_icon: HWND,
    chk_updates: HWND,
    updater: Arc<Updater>,
    chk_sys: [HWND; 6],
    groups_combo: HWND,
    groups: Vec<(String, String)>,
    /// Groups shown so far: as they are saved, and as set in the dialog.
    edited: Vec<(GroupData, GroupData)>,
    /// The switches are being set by the dialog and not by the user.
    filling: bool,
    active_group_id: String,
    paths: DataPaths,
    strings: &'static Strings,
    config: AppConfig,
    accepted: bool,
    switch_to_group: Option<String>,
}

pub fn show_settings_dialog(
    owner: HWND,
    config: &AppConfig,
    paths: &DataPaths,
    active_group_id: &str,
    strings: &'static Strings,
    updater: &Arc<Updater>,
) -> Option<SettingsResult> {
    unsafe {
        let (dpi, s) = dpi_for_owner(owner);
        let hinst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class_name =
            register_dialog_class(hinst, "angru_settings_dlg", Some(settings_dlg_proc));

        let ex_style = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let (win_w, win_h) = window_size_for_client(SETTINGS_SIZE.0, SETTINGS_SIZE.1, style, ex_style, dpi);

        let title_w = to_wide_null(&format!("{} (v{CURRENT_VERSION})", strings.settings_title));
        let dlg = CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_w,
            win_h,
            None,
            None,
            hinst,
            None,
        )
        .ok()?;

        let font = create_ui_font(s);
        let cb_style = WS_TABSTOP.0 | CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0;

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_language, 0, 16, 18, 152, 20, 0, font, s);
        let lang_combo = ctrl(dlg, hinst, "COMBOBOX", "", cb_style, 175, 14, 245, 220, 401, font, s);
        add_combo_item(lang_combo, strings.lbl_lang_auto);
        let mut lang_sel = 0usize;
        for (i, lang) in LANGUAGES.iter().enumerate() {
            add_combo_item(lang_combo, &format!("{} ({})", lang.native_name, lang.code));
            if config.language.eq_ignore_ascii_case(lang.code) {
                lang_sel = i + 1;
            }
        }
        SendMessageW(lang_combo, CB_SETCURSEL, WPARAM(lang_sel), LPARAM(0));

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_theme, 0, 16, 50, 152, 20, 0, font, s);
        let theme_combo = ctrl(dlg, hinst, "COMBOBOX", "", cb_style, 175, 46, 245, 120, 402, font, s);
        add_combo_item(theme_combo, strings.theme_auto);
        add_combo_item(theme_combo, strings.theme_dark);
        add_combo_item(theme_combo, strings.theme_light);
        let theme_sel = match config.theme {
            ThemeMode::Auto => 0,
            ThemeMode::Dark => 1,
            ThemeMode::Light => 2,
        };
        SendMessageW(theme_combo, CB_SETCURSEL, WPARAM(theme_sel), LPARAM(0));

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_default_sort, 0, 16, 82, 152, 20, 0, font, s);
        let sort_combo = ctrl(dlg, hinst, "COMBOBOX", "", cb_style, 175, 78, 245, 140, 403, font, s);
        add_combo_item(sort_combo, strings.sort_manual);
        add_combo_item(sort_combo, strings.sort_mru);
        add_combo_item(sort_combo, strings.sort_grouped);
        add_combo_item(sort_combo, strings.sort_alpha);
        let sort_sel = match config.default_sort {
            SortMode::Manual => 0,
            SortMode::MostRecent => 1,
            SortMode::Grouped => 2,
            SortMode::Alphabetical => 3,
        };
        SendMessageW(sort_combo, CB_SETCURSEL, WPARAM(sort_sel), LPARAM(0));

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_tile_size, 0, 16, 114, 152, 20, 0, font, s);
        let tile_combo = ctrl(dlg, hinst, "COMBOBOX", "", cb_style, 175, 110, 245, 120, 404, font, s);
        add_combo_item(tile_combo, strings.tile_compact);
        add_combo_item(tile_combo, strings.tile_normal);
        add_combo_item(tile_combo, strings.tile_large);
        let tile_sel = match config.tile_size {
            TileSize::Compact => 0,
            TileSize::Normal => 1,
            TileSize::Large => 2,
        };
        SendMessageW(tile_combo, CB_SETCURSEL, WPARAM(tile_sel), LPARAM(0));

        let chk_close = ctrl(dlg, hinst, "BUTTON", strings.chk_close_on_launch, WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, 16, 146, 404, 22, 410, font, s);
        SendMessageW(chk_close, BM_SETCHECK, WPARAM(if config.close_on_launch { BST_CHECKED } else { BST_UNCHECKED }), LPARAM(0));

        let chk_dynamic_icon = ctrl(dlg, hinst, "BUTTON", strings.chk_dynamic_group_icon, WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, 16, 172, 404, 22, 414, font, s);
        SendMessageW(chk_dynamic_icon, BM_SETCHECK, WPARAM(if config.dynamic_group_icon { BST_CHECKED } else { BST_UNCHECKED }), LPARAM(0));

        let chk_updates = ctrl(dlg, hinst, "BUTTON", strings.chk_check_updates, WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, 16, 198, 294, 22, 415, font, s);
        SendMessageW(chk_updates, BM_SETCHECK, WPARAM(if config.check_updates { BST_CHECKED } else { BST_UNCHECKED }), LPARAM(0));
        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_check_now, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 314, 196, 106, 26, 443, font, s);

        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_system_shortcuts, 0, 16, 236, 340, 20, 0, font, s);
        let mut chk_sys = [HWND::default(); 6];
        for (i, kind) in SystemShortcutKind::ALL.iter().enumerate() {
            let col = (i % 2) as i32;
            let row = (i / 2) as i32;
            let lbl = format!("{} {}", kind.emoji(), strings.system_shortcut_label(*kind));
            let h = ctrl(
                dlg,
                hinst,
                "BUTTON",
                &lbl,
                WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
                22 + col * 200,
                258 + row * 24,
                195,
                22,
                420 + i,
                font,
                s,
            );
            SendMessageW(
                h,
                BM_SETCHECK,
                WPARAM(if config.system_shortcuts.is_enabled(*kind) {
                    BST_CHECKED
                } else {
                    BST_UNCHECKED
                }),
                LPARAM(0),
            );
            chk_sys[i] = h;
        }

        // Taskbar Groups section
        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_groups, 0, 444, 18, 400, 20, 0, font, s);
        let groups_combo = ctrl(dlg, hinst, "COMBOBOX", "", cb_style, 444, 40, 400, 150, 430, font, s);
        let groups = paths.list_groups();
        let mut grp_sel = 0usize;
        for (i, (gid, gname)) in groups.iter().enumerate() {
            add_combo_item(groups_combo, &format!("{gname} ({gid})"));
            if gid == active_group_id {
                grp_sel = i;
            }
        }
        SendMessageW(groups_combo, CB_SETCURSEL, WPARAM(grp_sel), LPARAM(0));

        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_new_group, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 444, 74, 126, 28, 440, font, s);
        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_create_shortcut, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 576, 74, 132, 28, 441, font, s);
        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_open_shortcuts, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 714, 74, 130, 28, 442, font, s);

        // Sections of the chosen group
        let check = WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32;
        let _ = ctrl(dlg, hinst, "STATIC", strings.lbl_sections, 0, 444, 116, 400, 20, 0, font, s);
        let chk_own_tabs = ctrl(dlg, hinst, "BUTTON", strings.chk_show_own_tabs, check, 444, 138, 400, 22, 416, font, s);
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES,
        });
        let list_style = WS_TABSTOP.0
            | WS_BORDER_FLAG
            | LVS_REPORT
            | LVS_NOCOLUMNHEADER
            | LVS_SINGLESEL
            | LVS_SHOWSELALWAYS;
        let tab_list = ctrl(dlg, hinst, "SysListView32", "", list_style, 462, 162, 244, 86, 417, font, s);
        let list_ex = LPARAM((LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT) as isize);
        SendMessageW(tab_list, LVM_SETEXTENDEDLISTVIEWSTYLE, WPARAM(0), list_ex);
        let column = LVCOLUMNW { mask: LVCF_WIDTH, cx: scale_px(218, s), ..Default::default() };
        SendMessageW(tab_list, LVM_INSERTCOLUMNW, WPARAM(0), LPARAM(&column as *const _ as isize));
        let push = WS_TABSTOP.0 | BS_PUSHBUTTON as u32;
        let btn_rename = ctrl(dlg, hinst, "BUTTON", strings.btn_rename, push, 712, 161, 132, 28, 444, font, s);
        let btn_delete = ctrl(dlg, hinst, "BUTTON", strings.btn_delete, push, 712, 193, 132, 28, 445, font, s);
        let chk_desktop = ctrl(dlg, hinst, "BUTTON", strings.chk_show_desktop_tab, check, 444, 254, 400, 22, 411, font, s);
        let chk_desktop_all = ctrl(dlg, hinst, "BUTTON", strings.chk_desktop_show_all, check, 462, 278, 382, 22, 413, font, s);
        set_checked(chk_desktop_all, config.desktop_show_all_files);
        let chk_start_menu = ctrl(dlg, hinst, "BUTTON", strings.chk_show_start_menu_tab, check, 444, 302, 400, 22, 412, font, s);
        let note = ctrl(dlg, hinst, "STATIC", strings.sections_note, 0, 444, 328, 400, 44, 418, font, s);

        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_save, WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, 672, 378, 82, 28, 1, font, s);
        let _ = ctrl(dlg, hinst, "BUTTON", strings.btn_cancel, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 762, 378, 82, 28, 2, font, s);

        let mut state = SettingsDlgState {
            lang_combo,
            theme_combo,
            sort_combo,
            tile_combo,
            chk_close,
            chk_own_tabs,
            tab_list,
            tab_buttons: [btn_rename, btn_delete],
            note,
            chk_desktop,
            chk_desktop_all,
            chk_start_menu,
            chk_dynamic_icon,
            chk_updates,
            updater: Arc::clone(updater),
            chk_sys,
            groups_combo,
            groups,
            edited: Vec::new(),
            filling: false,
            active_group_id: active_group_id.to_string(),
            paths: paths.clone(),
            strings,
            config: config.clone(),
            accepted: false,
            switch_to_group: None,
        };
        state.fill_sections();
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut state as *mut _ as isize);
        center_on_owner(dlg, owner, win_w, win_h);
        run_modal_loop(owner, dlg);
        let _ = DeleteObject(font);

        if state.accepted || state.switch_to_group.is_some() {
            Some(SettingsResult {
                changed_groups: if state.accepted { state.changed_groups() } else { Vec::new() },
                config: state.config,
                switch_to_group: state.switch_to_group,
            })
        } else {
            None
        }
    }
}

unsafe fn set_checked(hwnd: HWND, on: bool) {
    SendMessageW(hwnd, BM_SETCHECK, WPARAM(if on { BST_CHECKED } else { BST_UNCHECKED }), LPARAM(0));
}

unsafe fn is_checked(hwnd: HWND) -> bool {
    SendMessageW(hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize == BST_CHECKED
}

/// State image 1 is an empty box, 2 a checked one.
fn check_state(on: bool) -> LVITEMW {
    LVITEMW {
        state: windows::Win32::UI::Controls::LIST_VIEW_ITEM_STATE_FLAGS(if on { 2 << 12 } else { 1 << 12 }),
        stateMask: LVIS_STATEIMAGEMASK,
        ..Default::default()
    }
}

impl SettingsDlgState {
    /// The group chosen in the combo box, as saved and as set in the dialog.
    unsafe fn shown_group(&mut self) -> Option<&mut (GroupData, GroupData)> {
        let sel = SendMessageW(self.groups_combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        let id = &self.groups.get(usize::try_from(sel).ok()?)?.0;
        let pos = match self.edited.iter().position(|(g, _)| &g.id == id) {
            Some(pos) => pos,
            None => {
                let group = self.paths.load_group(id, self.strings.tab_general);
                self.edited.push((group.clone(), group));
                self.edited.len() - 1
            }
        };
        self.edited.get_mut(pos)
    }

    /// Shows the switches of the chosen group.
    unsafe fn fill_sections(&mut self) {
        let Some((_, group)) = self.shown_group() else {
            return;
        };
        let group = group.clone();
        let show = group.visible_sections(&self.config);
        self.filling = true;
        set_checked(self.chk_own_tabs, show.groups);
        set_checked(self.chk_desktop, show.desktop);
        set_checked(self.chk_start_menu, show.start_menu);
        SendMessageW(self.tab_list, LVM_DELETEALLITEMS, WPARAM(0), LPARAM(0));
        for (i, tab) in group.tabs.iter().enumerate() {
            let mut text = to_wide_null(&tab.label());
            let item = LVITEMW {
                mask: LVIF_TEXT,
                iItem: i as i32,
                pszText: windows::core::PWSTR(text.as_mut_ptr()),
                ..Default::default()
            };
            SendMessageW(self.tab_list, LVM_INSERTITEMW, WPARAM(0), LPARAM(&item as *const _ as isize));
            self.check_tab(i, !tab.hidden);
        }
        self.filling = false;
        self.show_dependent(show);
        self.set_note(self.strings.sections_note);
    }

    unsafe fn check_tab(&self, i: usize, on: bool) {
        let item = LVITEMW { mask: LVIF_STATE, ..check_state(on) };
        SendMessageW(self.tab_list, LVM_SETITEMSTATE, WPARAM(i), LPARAM(&item as *const _ as isize));
    }

    unsafe fn is_tab_checked(&self, i: usize) -> bool {
        let mask = WPARAM(i);
        SendMessageW(self.tab_list, LVM_GETITEMSTATE, mask, LPARAM(LVIS_STATEIMAGEMASK.0 as isize)).0 >> 12 == 2
    }

    unsafe fn show_dependent(&self, show: Sections) {
        let _ = EnableWindow(self.tab_list, show.groups);
        let selected = show.groups && self.selected_tab().is_some();
        let _ = EnableWindow(self.tab_buttons[0], selected);
        let _ = EnableWindow(self.tab_buttons[1], selected && self.tab_count() > 1);
        let _ = EnableWindow(self.chk_desktop_all, show.desktop);
    }

    unsafe fn tab_count(&self) -> isize {
        SendMessageW(self.tab_list, LVM_GETITEMCOUNT, WPARAM(0), LPARAM(0)).0
    }

    unsafe fn selected_tab(&self) -> Option<usize> {
        let first = WPARAM(usize::MAX);
        let i = SendMessageW(self.tab_list, LVM_GETNEXTITEM, first, LPARAM(LVNI_SELECTED as isize)).0;
        usize::try_from(i).ok()
    }

    /// Also takes the focus from a button that may be greyed now.
    unsafe fn select_tab(&self, i: usize) {
        let _ = SetFocus(self.tab_list);
        let on = LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0);
        let item = LVITEMW { mask: LVIF_STATE, state: on, stateMask: on, ..Default::default() };
        SendMessageW(self.tab_list, LVM_SETITEMSTATE, WPARAM(i), LPARAM(&item as *const _ as isize));
    }

    /// Renames the selected tab. Saved only with the dialog, like everything here.
    unsafe fn rename_tab(&mut self, hwnd: HWND) {
        let (Some(i), strings) = (self.selected_tab(), self.strings) else {
            return;
        };
        let Some(tab) = self.shown_group().and_then(|(_, g)| g.tabs.get_mut(i)) else {
            return;
        };
        let (name, emoji) = (tab.name.clone(), tab.emoji.clone());
        let Some(input) = show_input_dialog(hwnd, strings.tab_rename, &name, emoji.as_deref(), false, strings) else {
            return;
        };
        if let Some(tab) = self.shown_group().and_then(|(_, g)| g.tabs.get_mut(i)) {
            (tab.name, tab.emoji) = input;
        }
        self.fill_sections();
        self.select_tab(i);
    }

    unsafe fn delete_tab(&mut self, hwnd: HWND) {
        let (Some(i), strings) = (self.selected_tab(), self.strings) else {
            return;
        };
        let Some((_, group)) = self.shown_group() else {
            return;
        };
        let (count, Some(tab)) = (group.tabs.len(), group.tabs.get(i)) else {
            return;
        };
        let (id, name, items) = (tab.id.clone(), tab.name.clone(), tab.items.len());
        if count < 2 {
            self.set_note(strings.delete_last_tab);
            return;
        }
        if !confirm_tab_delete(hwnd, strings, &name, items, true) {
            return;
        }
        let config = self.config.clone();
        if let Some((_, group)) = self.shown_group() {
            group.delete_tab(&id, &config);
        }
        self.fill_sections();
        self.select_tab(i.min(count - 2));
    }

    unsafe fn set_note(&self, text: &str) {
        let w = to_wide_null(text);
        let _ = SetWindowTextW(self.note, PCWSTR(w.as_ptr()));
    }

    /// Takes over a switch the user changed, or sets it back if nothing would be left.
    unsafe fn read_sections(&mut self) {
        let show = Sections {
            groups: is_checked(self.chk_own_tabs),
            desktop: is_checked(self.chk_desktop),
            start_menu: is_checked(self.chk_start_menu),
        };
        let Some((_, group)) = self.shown_group() else {
            return;
        };
        let mut next = group.clone();
        next.sections = Some(show);
        for (i, tab) in next.tabs.iter_mut().enumerate() {
            tab.hidden = !self.is_tab_checked(i);
        }
        if !next.has_visible_tab(show) {
            self.fill_sections();
            self.set_note(self.strings.sections_keep_one);
            return;
        }
        if let Some((_, group)) = self.shown_group() {
            *group = next;
        }
        self.show_dependent(show);
        self.set_note(self.strings.sections_note);
    }

    fn changed_groups(&self) -> Vec<(GroupData, GroupData)> {
        let changed = |(old, new): &&(GroupData, GroupData)| old.has_tab_edits(new, &self.config);
        self.edited.iter().filter(changed).cloned().collect()
    }
}

unsafe fn add_combo_item(combo: HWND, text: &str) {
    let w = to_wide_null(text);
    SendMessageW(combo, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
}

unsafe extern "system" fn settings_dlg_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsDlgState;
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            if !ptr.is_null() {
                let st = &mut *ptr;
                if id == 440 {
                    // Create new group
                    if let Some((name, emoji)) =
                        show_input_dialog(hwnd, st.strings.btn_new_group, "", None, false, st.strings)
                    {
                        let slug = st.paths.unique_group_id(&name, &st.active_group_id);
                        let mut grp = crate::model::GroupData::new_with_default_tab(
                            slug.clone(),
                            name.clone(),
                            st.strings.tab_general.to_string(),
                        );
                        grp.icon_emoji = emoji;
                        if st.paths.save_group(&grp).is_err() {
                            show_storage_issues(hwnd, &st.paths, st.strings);
                            return LRESULT(0);
                        }
                        st.groups = st.paths.list_groups();
                        SendMessageW(st.groups_combo, 0x014B /* CB_RESETCONTENT */, WPARAM(0), LPARAM(0));
                        let mut sel = 0usize;
                        for (i, (gid, gname)) in st.groups.iter().enumerate() {
                            add_combo_item(st.groups_combo, &format!("{gname} ({gid})"));
                            if gid == &slug {
                                sel = i;
                            }
                        }
                        SendMessageW(st.groups_combo, CB_SETCURSEL, WPARAM(sel), LPARAM(0));
                        st.switch_to_group = Some(slug);
                        st.fill_sections();
                    }
                    return LRESULT(0);
                } else if id == 441 {
                    // Create .lnk taskbar shortcut for selected group
                    let idx = SendMessageW(st.groups_combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                    if idx >= 0 {
                        if let Some((gid, gname)) = st.groups.get(idx as usize) {
                            if let Ok(exe_path) = std::env::current_exe() {
                                let grp = st.paths.load_group(gid, st.strings.tab_general);
                                let mut local_cache = IconCache::new(st.paths.icons_cache_dir.clone());
                                let ico_path = rebuild_group_ico(
                                    &st.paths,
                                    &grp,
                                    st.config.default_sort,
                                    st.config.dynamic_group_icon,
                                    &mut local_cache,
                                    false,
                                    false,
                                )
                                .map(|(p, _)| p);
                                let lnk_path = st.paths.shortcuts_dir.join(lnk_file_name(gname, gid));
                                if create_group_taskbar_lnk(
                                    &exe_path,
                                    gid,
                                    gname,
                                    &lnk_path,
                                    ico_path.as_deref(),
                                )
                                .is_ok()
                                {
                                    let _ = open_folder(&st.paths.shortcuts_dir);
                                    let msg_w = to_wide_null(st.strings.shortcut_created_msg);
                                    let title_w = to_wide_null("ANGRU");
                                    let _ = MessageBoxW(
                                        hwnd,
                                        PCWSTR(msg_w.as_ptr()),
                                        PCWSTR(title_w.as_ptr()),
                                        MB_OK,
                                    );
                                }
                            }
                        }
                    }
                    return LRESULT(0);
                } else if id == 442 {
                    let _ = std::fs::create_dir_all(&st.paths.shortcuts_dir);
                    open_folder(&st.paths.shortcuts_dir);
                    return LRESULT(0);
                } else if matches!(id, 411 | 412 | 416) {
                    st.read_sections();
                    return LRESULT(0);
                } else if id == 430 && (wparam.0 >> 16) as u16 == CBN_SELCHANGE {
                    st.fill_sections();
                    return LRESULT(0);
                } else if id == 444 {
                    st.rename_tab(hwnd);
                    return LRESULT(0);
                } else if id == 445 {
                    st.delete_tab(hwnd);
                    return LRESULT(0);
                } else if id == 443 {
                    st.updater.start_manual_check(hwnd);
                    return LRESULT(0);
                } else if id == 1 {
                    let lidx = SendMessageW(st.lang_combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                    st.config.language = if lidx <= 0 {
                        "auto".to_string()
                    } else {
                        LANGUAGES
                            .get((lidx - 1) as usize)
                            .map(|l| l.code.to_string())
                            .unwrap_or_else(|| "auto".to_string())
                    };

                    st.config.theme = match SendMessageW(st.theme_combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 {
                        1 => ThemeMode::Dark,
                        2 => ThemeMode::Light,
                        _ => ThemeMode::Auto,
                    };
                    st.config.default_sort = match SendMessageW(st.sort_combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 {
                        0 => SortMode::Manual,
                        2 => SortMode::Grouped,
                        3 => SortMode::Alphabetical,
                        _ => SortMode::MostRecent,
                    };
                    st.config.tile_size = match SendMessageW(st.tile_combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 {
                        0 => TileSize::Compact,
                        2 => TileSize::Large,
                        _ => TileSize::Normal,
                    };
                    st.config.close_on_launch =
                        SendMessageW(st.chk_close, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize == BST_CHECKED;
                    st.config.desktop_show_all_files =
                        SendMessageW(st.chk_desktop_all, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize == BST_CHECKED;
                    st.config.dynamic_group_icon =
                        SendMessageW(st.chk_dynamic_icon, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize == BST_CHECKED;

                    st.config.check_updates =
                        SendMessageW(st.chk_updates, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize == BST_CHECKED;

                    for (i, kind) in SystemShortcutKind::ALL.iter().enumerate() {
                        let checked = SendMessageW(st.chk_sys[i], BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize
                            == BST_CHECKED;
                        st.config.system_shortcuts.set_enabled(*kind, checked);
                    }

                    if st.switch_to_group.is_none() {
                        let gidx = SendMessageW(st.groups_combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                        if gidx >= 0 {
                            if let Some((gid, _)) = st.groups.get(gidx as usize) {
                                if gid != &st.active_group_id {
                                    st.switch_to_group = Some(gid.clone());
                                }
                            }
                        }
                    }

                    st.accepted = true;
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                    return LRESULT(0);
                } else if id == 2 {
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
            }
        }
        WM_NOTIFY => {
            let hdr = lparam.0 as *const NMHDR;
            if !ptr.is_null() && !hdr.is_null() && (*hdr).idFrom == 417 && (*hdr).code == LVN_ITEMCHANGED {
                // Other changes, such as the selection, also arrive here.
                let change = &*(lparam.0 as *const NMLISTVIEW);
                let was = change.uOldState & LVIS_STATEIMAGEMASK.0;
                let now = change.uNewState & LVIS_STATEIMAGEMASK.0;
                if !(*ptr).filling && was != 0 && was != now {
                    (*ptr).read_sections();
                } else if !(*ptr).filling {
                    let (groups, desktop) = (is_checked((*ptr).chk_own_tabs), is_checked((*ptr).chk_desktop));
                    (*ptr).show_dependent(Sections { groups, desktop, start_menu: false });
                    if (change.uNewState & !change.uOldState) & LVIS_SELECTED.0 != 0 {
                        // Says why Delete is greyed.
                        let last = (*ptr).tab_count() < 2;
                        let strings = (*ptr).strings;
                        (*ptr).set_note(if last { strings.delete_last_tab } else { strings.sections_note });
                    }
                }
                return LRESULT(0);
            }
            if !ptr.is_null() && !hdr.is_null() && (*hdr).idFrom == 417 {
                let key = match (*hdr).code {
                    LVN_KEYDOWN => (*(lparam.0 as *const NMLVKEYDOWN)).wVKey,
                    // Not on the check box.
                    NM_DBLCLK if (*(lparam.0 as *const NMITEMACTIVATE)).ptAction.x > scale_px(22, dpi_for_owner(hwnd).1) => VK_F2.0,
                    _ => 0,
                };
                // Posted, because the list is still handling the key or the click.
                let command = if key == VK_F2.0 { 444 } else if key == VK_DELETE.0 { 445 } else { 0 };
                if command != 0 {
                    let _ = PostMessageW(hwnd, WM_COMMAND, WPARAM(command), LPARAM(0));
                }
            }
        }
        WM_APP_UPDATE => {
            if !ptr.is_null() {
                let (updater, strings) = (Arc::clone(&(*ptr).updater), (*ptr).strings);
                if let Some(event) = updater.take_event() {
                    show_update_event(hwnd, &updater, strings, event);
                }
            }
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

#[allow(dead_code)]
fn _unused_colorref(_: COLORREF) {}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        PeekMessageW, HWND_MESSAGE, PM_REMOVE, WM_NULL, WM_QUIT,
    };

    #[test]
    fn quit_during_nested_dialogs_closes_them_and_reaches_the_main_loop() {
        unsafe {
            // Message-only windows: nothing is shown on screen.
            let make = || {
                let class_w = to_wide_null("STATIC");
                CreateWindowExW(
                    Default::default(),
                    PCWSTR(class_w.as_ptr()),
                    PCWSTR::null(),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    None,
                    None,
                    None,
                )
                .expect("message-only window")
            };
            let (outer, inner) = (make(), make());
            PostMessageW(inner, WM_NULL, WPARAM(0), LPARAM(0)).expect("post");
            PostQuitMessage(7);

            pump_modal_messages(inner);
            assert!(!IsWindow(inner).as_bool());
            pump_modal_messages(outer);
            assert!(!IsWindow(outer).as_bool());

            let mut msg = MSG::default();
            assert!(PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool());
            assert_eq!((msg.message, msg.wParam.0), (WM_QUIT, 7));
        }
    }

    #[test]
    fn settings_fit_small_screens() {
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let ex_style = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
        // Screen size, scaling in percent; 48 units are the taskbar.
        for (w, h, pct) in [(1366, 768, 150), (1920, 1080, 200), (1920, 1200, 200), (2880, 1800, 200)] {
            let (dlg_w, dlg_h) =
                unsafe { window_size_for_client(SETTINGS_SIZE.0, SETTINGS_SIZE.1, style, ex_style, 96 * pct / 100) };
            assert!(dlg_w <= w && dlg_h <= h - 48 * pct as i32 / 100, "{w}x{h} at {pct}%: {dlg_w}x{dlg_h}");
        }
    }

    #[test]
    fn dpi_scaling_and_client_rect_adjust() {
        assert_eq!(scale_px(100, 1.0), 100);
        assert_eq!(scale_px(100, 1.5), 150);
        assert_eq!(scale_px(100, 2.0), 200);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let ex_style = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
        let (w, h) = unsafe { window_size_for_client(436, 454, style, ex_style, 192) };
        assert!(w > 872, "expected outer width > 872 at 200% DPI, got {w}");
        assert!(h > 908, "expected outer height > 908 at 200% DPI, got {h}");
    }
}
