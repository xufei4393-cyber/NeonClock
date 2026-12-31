#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::process::Command;
use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant};

mod lunar;
mod lunar_data;

// ---------- Win32 FFI ----------
type HWND = *mut c_void;
type HDC = *mut c_void;
type HINSTANCE = *mut c_void;
type HFONT = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HBITMAP = *mut c_void;
type HRGN = *mut c_void;
type HMENU = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type DWORD = u32;
type BOOL = i32;
type UINT = u32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type COLORREF = u32;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT { x: i32, y: i32 }
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct RECT { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)]
#[derive(Default)]
struct MSG {
    hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM,
    time: DWORD, pt: POINT, lprivate: DWORD,
}
#[repr(C)]
#[derive(Default)]
struct PAINTSTRUCT {
    hdc: HDC, ferase: BOOL, rc_paint: RECT, f_restore: BOOL,
    f_inc_update: BOOL, rgb_reserved: [u8; 32],
}
#[repr(C)]
#[derive(Clone, Copy)]
struct BITMAPINFOHEADER {
    bi_size: DWORD, bi_width: i32, bi_height: i32, bi_planes: u16,
    bi_bit_count: u16, bi_compression: DWORD, bi_size_image: DWORD,
    bi_x_pels_per_meter: i32, bi_y_pels_per_meter: i32,
    bi_clr_used: DWORD, bi_clr_important: DWORD,
}
#[repr(C)]
struct BITMAPINFO { bmi_header: BITMAPINFOHEADER, bmi_colors: [u32; 1] }
#[repr(C)]
struct WNDCLASSW {
    style: UINT, lpfn_wnd_proc: usize, cb_cls_extra: i32, cb_wnd_extra: i32,
    h_instance: HINSTANCE, h_icon: HICON, h_cursor: HCURSOR,
    hbr_background: HBRUSH, lpsz_menu_name: *const u16, lpsz_class_name: *const u16,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct LOGFONTW {
    lf_height: i32, lf_width: i32, lf_escapement: i32, lf_orientation: i32,
    lf_weight: i32, lf_italic: u8, lf_underline: u8, lf_strike_out: u8,
    lf_char_set: u8, lf_out_precision: u8, lf_clip_precision: u8,
    lf_quality: u8, lf_pitch_and_family: u8, lf_face_name: [u16; 32],
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SYSTEMTIME {
    w_year: u16, w_month: u16, w_day_of_week: u16, w_day: u16,
    w_hour: u16, w_minute: u16, w_second: u16, w_milliseconds: u16,
}
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct FILETIME { dw_low_date_time: u32, dw_high_date_time: u32 }
#[repr(C)]
#[derive(Default)]
struct WIN32_FILE_ATTRIBUTE_DATA {
    attributes: DWORD, creation_time: FILETIME, last_access_time: FILETIME,
    last_write_time: FILETIME, file_size: DWORD, file_size_high: DWORD,
}
#[repr(C)]
struct DRAWITEMSTRUCT {
    ctl_type: UINT, ctl_id: UINT, item_id: UINT, item_state: UINT,
    hwnd_item: HWND, hdc_item: HDC, rc_item: RECT, item_data: usize,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(wc: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(ex: DWORD, class: *const u16, name: *const u16, style: DWORD,
        x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: HMENU,
        inst: HINSTANCE, param: *mut c_void) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn PostQuitMessage(code: i32);
    fn PostMessageW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> BOOL;
    fn SendMessageW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(msg: *const MSG) -> BOOL;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn GetClientRect(hwnd: HWND, rc: *mut RECT) -> BOOL;
    fn GetWindowRect(hwnd: HWND, rc: *mut RECT) -> BOOL;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, w: i32, h: i32, flags: UINT) -> BOOL;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn SetWindowLongPtrW(hwnd: HWND, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    fn InvalidateRect(hwnd: HWND, rc: *const RECT, erase: BOOL) -> BOOL;
    fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> BOOL;
    fn ValidateRect(hwnd: HWND, rc: *const RECT) -> BOOL;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn SetCursor(cursor: HCURSOR) -> HCURSOR;
    fn GetCursorPos(pt: *mut POINT) -> BOOL;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn SetTimer(hwnd: HWND, id: usize, elapsed: UINT, proc: usize) -> usize;
    fn KillTimer(hwnd: HWND, id: usize) -> BOOL;
    fn LoadCursorW(inst: HINSTANCE, name: *const u16) -> HCURSOR;
    fn LoadIconW(inst: HINSTANCE, name: *const u16) -> HICON;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HRGN;
    fn SetWindowRgn(hwnd: HWND, rgn: HRGN, redraw: BOOL) -> i32;
    fn SystemParametersInfoW(action: UINT, param: UINT, data: *mut c_void, flags: UINT) -> BOOL;
    fn GetSystemMetrics(index: i32) -> i32;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(menu: HMENU, flags: UINT, id: usize, text: *const u16) -> BOOL;
    fn TrackPopupMenu(menu: HMENU, flags: UINT, x: i32, y: i32, reserved: i32,
        hwnd: HWND, rect: *const RECT) -> UINT;
    fn DestroyMenu(menu: HMENU) -> BOOL;
    fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, kind: UINT) -> i32;
    fn GetDlgItem(hwnd: HWND, id: i32) -> HWND;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn GetWindowTextW(hwnd: HWND, text: *mut u16, max: i32) -> i32;
    fn SetWindowTextW(hwnd: HWND, text: *const u16) -> BOOL;
}
#[link(name = "imm32")]
extern "system" {
    fn ImmAssociateContext(hwnd: HWND, ctx: *mut c_void) -> *mut c_void;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, w: i32, h: i32) -> HBITMAP;
    fn DeleteObject(obj: *mut c_void) -> BOOL;
    fn SelectObject(hdc: HDC, obj: *mut c_void) -> *mut c_void;
    fn GetStockObject(index: i32) -> *mut c_void;
    fn SetDCBrushColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn SetDCPenColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn BitBlt(dst: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC,
        sx: i32, sy: i32, rop: DWORD) -> BOOL;
    fn StretchDIBits(hdc: HDC, x: i32, y: i32, w: i32, h: i32,
        sx: i32, sy: i32, sw: i32, sh: i32, bits: *const c_void,
        info: *const BITMAPINFO, usage: UINT, rop: DWORD) -> i32;
    fn FillRect(hdc: HDC, rc: *const RECT, brush: HBRUSH) -> i32;
    fn Rectangle(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
    fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> BOOL;
    fn Ellipse(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, pt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn Polygon(hdc: HDC, pts: *const POINT, count: i32) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn SetBkColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rc: *mut RECT, fmt: UINT) -> i32;
    fn CreateFontIndirectW(lf: *const LOGFONTW) -> HFONT;
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn SystemTimeToFileTime(st: *const SYSTEMTIME, ft: *mut FILETIME) -> BOOL;
    fn FileTimeToSystemTime(ft: *const FILETIME, st: *mut SYSTEMTIME) -> BOOL;
    fn GetFileAttributesExW(name: *const u16, level: i32, data: *mut WIN32_FILE_ATTRIBUTE_DATA) -> BOOL;
}

// ---------- constants ----------
const BG: COLORREF = 0x00140b06;
const PANEL: COLORREF = 0x0024160c;      // #0C1624
const PANEL_ALT: COLORREF = 0x002b1c11;  // #111B2B
const GRID: COLORREF = 0x001d140c;
const CYAN: COLORREF = 0x00ffd72b;
const WHITE: COLORREF = 0x00f4f7fb;
const MUTED: COLORREF = 0x00b8a794;
const DIM: COLORREF = 0x0076685a;
const WARN: COLORREF = 0x004db8ff;
const HOT: COLORREF = 0x00473212;        // #123247
const BORDER: COLORREF = 0x006b521e;     // #1E526B
const BORDER_SOFT: COLORREF = 0x003a2c17;
const EDIT_BG: COLORREF = 0x001e120a;    // #0A121E
const BTN_BG: COLORREF = 0x001b130c;     // #0C131B 按钮底色
const BTN_DEL_BG: COLORREF = 0x0022162e; // #2E1622 删除按钮暗红底
const DEL_ACCENT: COLORREF = 0x004a6eff; // #FF6E4A 删除强调色
const WEEKDAYS: [&str; 7] = ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"];
const DIAL_SIZE: i32 = 1024;
const DIAL_BYTES: &[u8] = include_bytes!("../assets/dial.bgra");
const REMINDER_WAV: &[u8] = include_bytes!("../assets/reminder.wav");
const TODO_TEMPLATE: &str = include_str!("../../待办.txt");

const WS_POPUP: DWORD = 0x80000000;
const WS_VISIBLE: DWORD = 0x10000000;
const WS_CHILD: DWORD = 0x40000000;
const WS_BORDER: DWORD = 0x00800000;
const WS_TABSTOP: DWORD = 0x00010000;
const WS_EX_TOPMOST: DWORD = 0x00000008;
const WS_EX_TOOLWINDOW: DWORD = 0x00000080;
const WS_EX_NOACTIVATE: DWORD = 0x08000000;
const WS_EX_APPWINDOW: DWORD = 0x00040000;
const WS_EX_CLIENTEDGE: DWORD = 0x00000200;
const ES_AUTOHSCROLL: DWORD = 0x0080;
const ES_NUMBER: DWORD = 0x00002000;
const BS_PUSHBUTTON: DWORD = 0x00000000;
const BS_OWNERDRAW: DWORD = 0x0000000b;
const ODS_SELECTED: UINT = 0x0001;
const ODS_HOTLIGHT: UINT = 0x0040;
const CS_HREDRAW: UINT = 2;
const CS_VREDRAW: UINT = 1;
const CS_DBLCLKS: UINT = 8;
const NULL_BRUSH: i32 = 5;
const COLOR_WINDOW: i32 = 5;
const DC_BRUSH: i32 = 18;
const DC_PEN: i32 = 19;
const TRANSPARENT: i32 = 1;
const SRCCOPY: DWORD = 0x00cc0020;
const HALFTONE: DWORD = 4;
const DIB_RGB_COLORS: UINT = 0;
const DT_LEFT: UINT = 0;
const DT_CENTER: UINT = 1;
const DT_RIGHT: UINT = 2;
const DT_TOP: UINT = 0;
const DT_VCENTER: UINT = 4;
const DT_SINGLELINE: UINT = 0x20;
const DT_WORDBREAK: UINT = 0x10;
const DT_END_ELLIPSIS: UINT = 0x8000;
const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_PAINT: UINT = 0x000f;
const WM_SETTEXT: UINT = 0x000c;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_TIMER: UINT = 0x0113;
const WM_COMMAND: UINT = 0x0111;
const WM_KEYDOWN: UINT = 0x0100;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_LBUTTONDBLCLK: UINT = 0x0203;
const WM_MOUSEWHEEL: UINT = 0x020a;
const WM_CAPTURECHANGED: UINT = 0x0215;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_RBUTTONUP: UINT = 0x0205;
const WM_NCHITTEST: UINT = 0x0084;
const WM_NEXT_ALERT: UINT = 0x0400;
const WM_SETFONT: UINT = 0x0030;
const WM_CTLCOLOREDIT: UINT = 0x0133;
const WM_CTLCOLORBTN: UINT = 0x0135;
const WM_DRAWITEM: UINT = 0x002b;
const VK_ESCAPE: usize = 0x1b;
const VK_F9: usize = 0x78;
const VK_F10: usize = 0x79;
const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;
const IDC_SIZENS: usize = 32645;
const IDC_SIZEWE: usize = 32644;
const IDC_SIZENWSE: usize = 32642;
const IDC_SIZENESW: usize = 32643;
const IDM_TOPMOST: usize = 1001;
const IDM_DESKTOP: usize = 1002;
const IDM_MINI: usize = 1003;
const IDM_EXIT: usize = 1004;
const IDOK: isize = 1;
const IDCANCEL: isize = 2;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_MINIMIZE: i32 = 6;
const SWP_NOSIZE: UINT = 1;
const SWP_NOMOVE: UINT = 2;
const SWP_NOZORDER: UINT = 4;
const SWP_SHOWWINDOW: UINT = 0x40;
const SPI_GETWORKAREA: UINT = 0x0030;
const HTCLIENT: LRESULT = 1;
const HTCAPTION: LRESULT = 2;
const HTLEFT: LRESULT = 10;
const HTRIGHT: LRESULT = 11;
const HTTOP: LRESULT = 12;
const HTTOPLEFT: LRESULT = 13;
const HTTOPRIGHT: LRESULT = 14;
const HTBOTTOM: LRESULT = 15;
const HTBOTTOMLEFT: LRESULT = 16;
const HTBOTTOMRIGHT: LRESULT = 17;

// ---------- helpers ----------
fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect()
}
unsafe fn set_brush(hdc: HDC, color: COLORREF) -> *mut c_void {
    let old = SelectObject(hdc, GetStockObject(DC_BRUSH));
    SetDCBrushColor(hdc, color);
    old
}
unsafe fn set_pen(hdc: HDC, color: COLORREF) -> *mut c_void {
    let old = SelectObject(hdc, GetStockObject(DC_PEN));
    SetDCPenColor(hdc, color);
    old
}
unsafe fn fill_rect(hdc: HDC, rc: RECT, color: COLORREF) {
    let old = set_brush(hdc, color);
    FillRect(hdc, &rc, GetStockObject(DC_BRUSH));
    SelectObject(hdc, old);
}
unsafe fn round_rect(hdc: HDC, rc: RECT, fill: COLORREF, line: COLORREF, radius: i32) {
    let ob = set_brush(hdc, fill);
    let op = set_pen(hdc, line);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
    SelectObject(hdc, op);
    SelectObject(hdc, ob);
}
unsafe fn ellipse(hdc: HDC, rc: RECT, fill: COLORREF, line: COLORREF, width: i32) {
    let ob = set_brush(hdc, fill);
    let op = set_pen(hdc, line);
    if width > 1 {
        // Stock DC pen is 1px; a wider outline is approximated with a filled outer ellipse.
        Ellipse(hdc, rc.left, rc.top, rc.right, rc.bottom);
        let inner = RECT { left: rc.left + width, top: rc.top + width,
            right: rc.right - width, bottom: rc.bottom - width };
        Ellipse(hdc, inner.left, inner.top, inner.right, inner.bottom);
    } else {
        Ellipse(hdc, rc.left, rc.top, rc.right, rc.bottom);
    }
    SelectObject(hdc, op);
    SelectObject(hdc, ob);
}
unsafe fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF) {
    let op = set_pen(hdc, color);
    let mut p = POINT::default();
    MoveToEx(hdc, x1, y1, &mut p);
    LineTo(hdc, x2, y2);
    SelectObject(hdc, op);
}
unsafe fn draw_text(hdc: HDC, text: &str, font: HFONT, color: COLORREF, rc: RECT, flags: UINT) {
    if font.is_null() { return; }
    let w = wide(text);
    let old = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT);
    let mut r = rc;
    DrawTextW(hdc, w.as_ptr(), -1, &mut r, flags);
    SelectObject(hdc, old);
}
unsafe fn make_font(size: i32, bold: bool, face: &str) -> HFONT {
    let mut lf: LOGFONTW = std::mem::zeroed();
    lf.lf_height = -size;
    lf.lf_weight = if bold { 700 } else { 400 };
    lf.lf_char_set = 1;
    lf.lf_quality = 2; // CLEARTYPE_QUALITY
    let f = wide(face);
    let n = f.len().min(32);
    lf.lf_face_name[..n].copy_from_slice(&f[..n]);
    CreateFontIndirectW(&lf)
}
unsafe fn scale_for(w: i32, h: i32) -> f32 {
    (w as f32 / 780.0).min(h as f32 / 400.0).max(0.46).min(3.2)
}
unsafe fn beijing_time() -> SYSTEMTIME {
    let mut utc = SYSTEMTIME::default();
    // GetSystemTime is a macro on some SDKs; resolve the exported function explicitly.
    GetSystemTime(&mut utc);
    let mut ft = FILETIME::default();
    SystemTimeToFileTime(&utc, &mut ft);
    let mut ticks = ((ft.dw_high_date_time as u64) << 32) | ft.dw_low_date_time as u64;
    ticks += 8 * 3600 * 10_000_000u64;
    ft.dw_low_date_time = ticks as u32;
    ft.dw_high_date_time = (ticks >> 32) as u32;
    let mut out = SYSTEMTIME::default();
    FileTimeToSystemTime(&ft, &mut out);
    out
}
unsafe fn point_in(p: POINT, r: RECT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}
unsafe fn cursor_pos() -> POINT {
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    p
}
unsafe fn exe_dir() -> PathBuf {
    let mut buf = vec![0u16; 32768];
    let n = GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32);
    if n > 0 {
        PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]))
            .parent().unwrap().to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

fn speak_reminder(text: &str) {
    let _ = text;
    unsafe {
        // 内嵌录音「有提醒，有提醒！」，直接由系统混音播放，不依赖 PowerShell/语音包
        PlaySoundW(REMINDER_WAV.as_ptr() as *const c_void, null_mut(), SND_ASYNC | SND_NODEFAULT | SND_MEMORY);
    }
}

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const c_void, hmod: HINSTANCE, flags: DWORD) -> BOOL;
}
const SND_ASYNC: DWORD = 0x0001;
const SND_NODEFAULT: DWORD = 0x0002;
const SND_MEMORY: DWORD = 0x0004;

// GetSystemTime/GetModuleFileNameW are kernel32 exports but are declared separately
// because winapi-style macros hide them in C headers.
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTime(st: *mut SYSTEMTIME);
    fn GetModuleFileNameW(module: HINSTANCE, name: *mut u16, size: u32) -> u32;
}

// ---------- font set ----------
struct Fonts {
    date: HFONT, label: HFONT, small: HFONT, num: HFONT,
    todo: HFONT, clock: HFONT, btn: HFONT,
    mini_clock: HFONT, mini_date: HFONT,
    alert_title: HFONT, alert_body: HFONT, alert_btn: HFONT,
}
impl Fonts {
    unsafe fn new(scale: f32) -> Self {
        let bpx = (13.0 * if scale < 1.6 { scale } else { 1.6 }) as i32;
        Self {
            date: make_font((23.0 * scale) as i32, false, "Microsoft YaHei"),
            label: make_font((15.0 * scale) as i32, true, "Microsoft YaHei"),
            small: make_font((13.0 * scale) as i32, false, "Microsoft YaHei"),
            num: make_font((16.0 * scale) as i32, true, "Consolas"),
            todo: make_font((14.0 * scale) as i32, false, "Microsoft YaHei"),
            clock: make_font((24.0 * scale) as i32, true, "Consolas"),
            btn: make_font(bpx.max(11), false, "Microsoft YaHei"),
            mini_clock: make_font(30, true, "Consolas"),
            mini_date: make_font(14, false, "Microsoft YaHei"),
            alert_title: make_font(16, true, "Microsoft YaHei"),
            alert_body: make_font(14, false, "Microsoft YaHei"),
            alert_btn: make_font(13, false, "Microsoft YaHei"),
        }
    }
    unsafe fn delete(&mut self) {
        for f in [&mut self.date, &mut self.label, &mut self.small, &mut self.num,
            &mut self.todo, &mut self.clock, &mut self.btn, &mut self.mini_clock, &mut self.mini_date] {
            if !f.is_null() { DeleteObject(*f); *f = null_mut(); }
        }
        for f in [&mut self.alert_title, &mut self.alert_body, &mut self.alert_btn] {
            if !f.is_null() { DeleteObject(*f); *f = null_mut(); }
        }
    }
}

// ---------- todo ----------
#[derive(Clone, Debug)]
struct Todo { done: bool, due: String, text: String, has_due: bool, due_date: String, due_min: i32, reminded: bool }
fn parse_due(spec: &str) -> (bool, String, i32) {
    let s = spec.trim();
    let digits = |i: usize| s.as_bytes().get(i).map_or(false, |b| b.is_ascii_digit());
    if s.len() == 16 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' &&
       s.as_bytes()[10] == b' ' && s.as_bytes()[13] == b':' &&
       (0..16).all(|i| i == 4 || i == 7 || i == 10 || i == 13 || digits(i)) {
        let hh = (s.as_bytes()[11] - b'0') as i32 * 10 + (s.as_bytes()[12] - b'0') as i32;
        let mm = (s.as_bytes()[14] - b'0') as i32 * 10 + (s.as_bytes()[15] - b'0') as i32;
        if hh <= 23 && mm <= 59 { return (true, s[..10].to_string(), hh * 60 + mm); }
    } else if s.len() == 5 && s.as_bytes()[2] == b':' && digits(0) && digits(1) && digits(3) && digits(4) {
        let hh = (s.as_bytes()[0] - b'0') as i32 * 10 + (s.as_bytes()[1] - b'0') as i32;
        let mm = (s.as_bytes()[3] - b'0') as i32 * 10 + (s.as_bytes()[4] - b'0') as i32;
        if hh <= 23 && mm <= 59 { return (true, String::new(), hh * 60 + mm); }
    }
    (false, String::new(), -1)
}
impl Todo {
    fn parse(line: &str) -> Option<Self> {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') { return None; }
        let (done, rest) = if let Some(x) = line.strip_prefix("[x]") { (true, x.trim()) }
            else if let Some(x) = line.strip_prefix("[X]") { (true, x.trim()) }
            else if let Some(x) = line.strip_prefix("[ ]") { (false, x.trim()) }
            else { (false, line) };
        let (due, text) = if let Some((a, b)) = rest.split_once('|') {
            (a.trim().to_string(), b.trim().to_string())
        } else {
            // 兼容 "14:30 内容" 与 "YYYY-MM-DD HH:MM 内容"
            let b = rest.as_bytes();
            let dig = |i: usize| b.get(i).map_or(false, |c| c.is_ascii_digit());
            let cut = if rest.len() >= 5 && b[2] == b':' && dig(0) && dig(1) && dig(3) && dig(4) { Some(5) }
                else if rest.len() >= 16 && b[4] == b'-' && b[7] == b'-' && b[10] == b' ' && b[13] == b':' &&
                    (0..16).all(|i| i == 4 || i == 7 || i == 10 || i == 13 || dig(i)) { Some(16) }
                else { None };
            match cut { Some(n) => (rest[..n].to_string(), rest[n..].trim().to_string()),
                None => ("-".to_string(), rest.to_string()) }
        };
        let (has_due, due_date, due_min) = parse_due(&due);
        Some(Self { done, due, text, has_due, due_date, due_min, reminded: false })
    }
    fn encode(&self) -> String {
        format!("{}]{}|{}", if self.done { "[x" } else { "[ " }, self.due, self.text)
    }
}

// ---------- app ----------
struct App {
    hwnd: HWND, hinst: HINSTANCE,
    w: i32, h: i32,
    base_dc: HDC, frame_dc: HDC, base_bmp: HBITMAP, frame_bmp: HBITMAP,
    base_old: HBITMAP, frame_old: HBITMAP,
    fonts: Option<Fonts>, font_scale: i32,
    topmost: bool, desktop_max: bool, mini: bool,
    normal_rect: RECT, mini_rect: RECT,
    hover_btn: i32, hover_add: bool,
    hover_row: Option<usize>,
    hover_del: Option<usize>,
    todo_scroll: usize,
    todo_path: PathBuf, todos: Vec<Todo>, todo_mtime: Option<FILETIME>,
    last_second: i32,
    alerts: VecDeque<(String, String)>, alert_retry_at: Option<Instant>,
    alert_hwnd: HWND, alert_text: String,
    input_pending: bool, input_path: PathBuf, input_child: Option<std::process::Child>,
    edit_target: Option<usize>,
    confirm_hwnd: HWND, confirm_target: Option<usize>,
    resizing: Option<i32>, resize_start: RECT, resize_pt: POINT,
}
impl App {
    fn new() -> Self {
        Self {
            hwnd: null_mut(), hinst: null_mut(), w: 0, h: 0,
            base_dc: null_mut(), frame_dc: null_mut(), base_bmp: null_mut(), frame_bmp: null_mut(),
            base_old: null_mut(), frame_old: null_mut(), fonts: None, font_scale: -1,
            topmost: false, desktop_max: false, mini: false,
            normal_rect: RECT::default(), mini_rect: RECT::default(),
            hover_btn: -1, hover_add: false,
            hover_row: None,
            hover_del: None,
            todo_scroll: 0,
            todo_path: PathBuf::new(), todos: Vec::new(), todo_mtime: None,
            last_second: -1, alerts: VecDeque::new(), alert_retry_at: None,
            alert_hwnd: null_mut(), alert_text: String::new(),
            input_pending: false, input_path: PathBuf::new(), input_child: None,
            edit_target: None,
            confirm_hwnd: null_mut(), confirm_target: None,
            resizing: None, resize_start: RECT::default(), resize_pt: POINT::default(),
        }
    }
    unsafe fn init(&mut self, hwnd: HWND, hinst: HINSTANCE) {
        self.hwnd = hwnd; self.hinst = hinst;
        let dir = exe_dir();
        self.todo_path = dir.join("待办.txt");
        self.input_path = dir.join("待办-input.tmp");
        if !self.todo_path.exists() {
            let _ = fs::write(&self.todo_path, TODO_TEMPLATE);
        }
        self.todo_mtime = file_mtime(&self.todo_path);
        self.reload_todos();
        SetTimer(hwnd, 1, 100, 0);
    }
    unsafe fn reload_todos(&mut self) {
        let already: std::collections::HashSet<String> = self.todos.iter()
            .filter(|t| t.reminded)
            .map(|t| format!("{}|{}", t.due, t.text))
            .collect();
        if let Ok(s) = fs::read_to_string(&self.todo_path) {
            self.todos = s.lines().filter_map(Todo::parse).collect();
            for t in &mut self.todos {
                t.reminded = already.contains(&format!("{}|{}", t.due, t.text));
            }
        }
        self.todo_mtime = file_mtime(&self.todo_path);
    }
    fn visible_todo_indices(&self, st: &SYSTEMTIME) -> Vec<usize> {
        let today = format!("{:04}-{:02}-{:02}", st.w_year, st.w_month, st.w_day);
        let mut items: Vec<usize> = self.todos.iter().enumerate().filter_map(|(i, t)| {
            if t.has_due && (t.due_date.is_empty() || t.due_date >= today) {
                Some(i)
            } else {
                None
            }
        }).collect();
        items.sort_by(|&a, &b| {
            let da = if self.todos[a].due_date.is_empty() { today.as_str() } else { &self.todos[a].due_date };
            let db = if self.todos[b].due_date.is_empty() { today.as_str() } else { &self.todos[b].due_date };
            da.cmp(db).then(self.todos[a].due_min.cmp(&self.todos[b].due_min))
        });
        items
    }
    unsafe fn max_todo_rows(&self) -> usize {
        if self.mini { return 0; }
        let s = scale_for(self.w as i32, self.h as i32);
        let row_y = (self.h as f32 * 0.365) as i32 + (26.0 * s).max(22.0) as i32 + (12.0 * s) as i32;
        let row_h = (30.0 * s).max(24.0) as i32;
        let bottom = self.h - (26.0 * s) as i32;
        ((bottom - row_y) / row_h).max(0) as usize
    }
    unsafe fn save_todos(&mut self) {
        let old = fs::read_to_string(&self.todo_path).unwrap_or_default();
        let mut s = String::new();
        for line in old.lines() {
            let t = line.trim_start_matches('\u{feff}').trim_start();
            if t.is_empty() || t.starts_with('#') {
                s.push_str(line.trim_end_matches('\r'));
                s.push_str("\r\n");
            }
        }
        for t in &self.todos { s.push_str(&t.encode()); s.push_str("\r\n"); }
        let _ = fs::write(&self.todo_path, s);
        self.todo_mtime = file_mtime(&self.todo_path);
    }
    unsafe fn poll_input(&mut self) {
        if self.input_pending && self.input_path.exists() {
            if let Ok(s) = fs::read_to_string(&self.input_path) {
                if let Some(line) = s.lines().find(|l| !l.trim().is_empty()) {
                    if let Some(idx) = self.edit_target {
                        if let Some(new_todo) = Todo::parse(line.trim()) {
                            if idx < self.todos.len() {
                                self.todos[idx] = new_todo;
                                self.save_todos();
                            }
                        }
                    } else if let Ok(mut f) = fs::OpenOptions::new().append(true).open(&self.todo_path) {
                        use std::io::Write;
                        let _ = writeln!(f, "{}", line.trim());
                    }
                }
            }
            let _ = fs::remove_file(&self.input_path);
            self.input_pending = false;
            self.reload_todos();
            let visible = self.visible_todo_indices(&beijing_time());
            let newest = self.todos.len().saturating_sub(1);
            if let Some(pos) = visible.iter().position(|&i| i == newest) {
                let rows = self.max_todo_rows();
                self.todo_scroll = pos.saturating_sub(rows.saturating_sub(1));
            }
            InvalidateRect(self.hwnd, null(), 0);
        }
        if let Some(child) = self.input_child.as_mut() {
            if matches!(child.try_wait(), Ok(Some(_))) {
                self.input_child = None;
                self.input_pending = false;
                self.edit_target = None;
            }
        }
    }
    unsafe fn start_input(&mut self, target: Option<usize>) {
        if self.input_pending { return; }
        let _ = fs::remove_file(&self.input_path);
        let edit_path = exe_dir().join("待办-edit.tmp");
        match target {
            Some(i) if i < self.todos.len() => {
                let t = &self.todos[i];
                let digits: String = t.due.chars().filter(|c| c.is_ascii_digit()).collect();
                let _ = fs::write(&edit_path, format!("{}\n{}\n", digits, t.text));
                self.edit_target = Some(i);
            }
            _ => {
                let _ = fs::remove_file(&edit_path);
                self.edit_target = None;
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Ok(child) = Command::new(exe).arg("--todo-input")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn() {
                self.input_child = Some(child);
                self.input_pending = true;
            } else {
                let _ = fs::remove_file(&edit_path);
                self.edit_target = None;
            }
        }
    }
    unsafe fn ensure_fonts(&mut self, w: i32, h: i32) {
        let s = scale_for(w, h);
        let key = (s * 10.0 + 0.5) as i32;
        if key != self.font_scale {
            if let Some(f) = &mut self.fonts { f.delete(); }
            self.fonts = Some(Fonts::new(s));
            self.font_scale = key;
        }
    }
    unsafe fn ensure_buffers(&mut self) {
        if self.w <= 0 || self.h <= 0 { return; }
        let screen = GetDC(self.hwnd);
        if screen.is_null() { return; }
        if !self.base_dc.is_null() {
            if !self.base_bmp.is_null() {
                SelectObject(self.base_dc, self.base_old);
                DeleteObject(self.base_bmp);
            }
            DeleteDC(self.base_dc);
        }
        if !self.frame_dc.is_null() {
            if !self.frame_bmp.is_null() {
                SelectObject(self.frame_dc, self.frame_old);
                DeleteObject(self.frame_bmp);
            }
            DeleteDC(self.frame_dc);
        }
        self.base_dc = CreateCompatibleDC(screen);
        self.frame_dc = CreateCompatibleDC(screen);
        self.base_bmp = CreateCompatibleBitmap(screen, self.w, self.h);
        self.frame_bmp = CreateCompatibleBitmap(screen, self.w, self.h);
        self.base_old = SelectObject(self.base_dc, self.base_bmp);
        self.frame_old = SelectObject(self.frame_dc, self.frame_bmp);
        ReleaseDC(self.hwnd, screen);
        self.render_base();
    }
    unsafe fn apply_region(&self) {
        if self.hwnd.is_null() || self.w <= 0 || self.h <= 0 { return; }
        let r = if self.mini { 18 } else { 28 };
        let rgn = CreateRoundRectRgn(0, 0, self.w + 1, self.h + 1, r, r);
        if !rgn.is_null() {
            SetWindowRgn(self.hwnd, rgn, 0);
            // Windows owns the region after SetWindowRgn.
        }
    }
    unsafe fn buttons(&self) -> [RECT; 3] {
        let s = scale_for(self.w, self.h);
        let margin = (28.0 * s).max(14.0) as i32;
        let rw = (40.0 * s).max(26.0) as i32;
        let rh = (26.0 * s).max(20.0) as i32;
        let y = ((self.h as f32 * 0.022) as i32).max(8);
        let gap = (3.0 * s).max(2.0) as i32;
        let x3 = self.w - margin - rw;
        let x2 = x3 - rw - gap;
        let x1 = x2 - rw - gap;
        [RECT { left: x1, top: y, right: x1 + rw, bottom: y + rh },
         RECT { left: x2, top: y, right: x2 + rw, bottom: y + rh },
         RECT { left: x3, top: y, right: x3 + rw, bottom: y + rh }]
    }
    unsafe fn add_rect(&self) -> RECT {
        let s = scale_for(self.w, self.h);
        let margin = (30.0 * s).max(16.0) as i32;
        let rx = (self.w as f32 * 0.50) as i32;
        let rw = self.w - margin - rx;
        let add_w = (64.0 * s).max(48.0) as i32;
        let add_h = (26.0 * s).max(22.0) as i32;
        let left = rx + rw - add_w;
        let top = (self.h as f32 * 0.365) as i32;
        RECT { left, top, right: left + add_w, bottom: top + add_h }
    }
    unsafe fn layout(&self) -> (i32, i32, i32) {
        // 圆盘在左半边空白区正中
        let cx = (self.w as f32 * 0.25) as i32;
        let cy = (self.h as f32 * 0.50) as i32;
        let r = ((self.w as f32 * 0.21).min(self.h as f32 * 0.38)) as i32;
        (cx, cy, r)
    }
    unsafe fn edit_rect(&self, vis_i: usize) -> RECT {
        self.row_btn_rect(vis_i, 1) // 修改在左
    }
    unsafe fn row_btn_rect(&self, vis_i: usize, slot: i32) -> RECT {
        let s = scale_for(self.w as i32, self.h as i32);
        let margin = (30.0 * s).max(16.0) as i32;
        let rx = (self.w as f32 * 0.50) as i32;
        let rw = self.w - margin - rx;
        let row_y = self.add_rect().bottom + (12.0 * s) as i32;
        let row_h = (30.0 * s).max(24.0) as i32;
        let y = row_y + vis_i as i32 * row_h;
        let btn_w = (38.0 * s).max(34.0) as i32;
        let right = rx + rw - (6.0 * s) as i32 - slot * (btn_w + (6.0 * s) as i32);
        RECT { left: right - btn_w, top: y + 2, right, bottom: y + row_h - 2 }
    }
    unsafe fn render_base(&mut self) {
        if self.base_dc.is_null() { return; }
        self.ensure_fonts(self.w, self.h);
        let dc = self.base_dc;
        fill_rect(dc, RECT { left: 0, top: 0, right: self.w, bottom: self.h }, BG);
        let s = scale_for(self.w, self.h);
        if !self.mini {
            let step = (40.0 * s).max(28.0) as i32;
            let mut x = step;
            while x < self.w { draw_line(dc, x, 0, x, self.h, GRID); x += step; }
            let mut y = step;
            while y < self.h { draw_line(dc, 0, y, self.w, y, GRID); y += step; }
        }
        // Top title.
        draw_text(dc, "NEON CLOCK / BEIJING", self.fonts.as_ref().unwrap().label,
            CYAN, RECT { left: (30.0*s) as i32, top: 14, right: 520, bottom: 48 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        draw_text(dc, "北京时间 · 东八区", self.fonts.as_ref().unwrap().small,
            MUTED, RECT { left: (30.0*s) as i32, top: 48, right: 420, bottom: 76 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        // Static dial image.
        let (cx, cy, r) = self.layout();
        let dest = RECT { left: cx - r, top: cy - r, right: cx + r, bottom: cy + r };
        let mut bmi = BITMAPINFO {
            bmi_header: BITMAPINFOHEADER {
                bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                bi_width: DIAL_SIZE, bi_height: -DIAL_SIZE, bi_planes: 1,
                bi_bit_count: 32, bi_compression: 0, bi_size_image: (DIAL_SIZE*DIAL_SIZE*4) as u32,
                bi_x_pels_per_meter: 0, bi_y_pels_per_meter: 0,
                bi_clr_used: 0, bi_clr_important: 0,
            }, bmi_colors: [0],
        };
        StretchDIBits(dc, dest.left, dest.top, dest.right-dest.left, dest.bottom-dest.top,
            0, 0, DIAL_SIZE, DIAL_SIZE, DIAL_BYTES.as_ptr() as *const c_void,
            &mut bmi, DIB_RGB_COLORS, SRCCOPY);
        // Right panel.
        if !self.mini {
            let margin = (30.0 * s).max(16.0) as i32;
            let rx = (self.w as f32 * 0.50) as i32;
            let rw = self.w - margin - rx;
            let sep = (self.h as f32 * 0.348) as i32;
            draw_line(dc, rx, sep, rx + rw, sep, BORDER_SOFT);
            // Add button.
            let ar = self.add_rect();
            round_rect(dc, ar, PANEL, BORDER, (6.0*s) as i32);
            draw_text(dc, "添加", self.fonts.as_ref().unwrap().btn, CYAN, ar,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            // Section label shares the row with the Add button (no overlap).
            draw_text(dc, "待办提醒", self.fonts.as_ref().unwrap().label, WHITE,
                RECT { left: rx, top: ar.top, right: ar.left - (10.0*s) as i32, bottom: ar.bottom },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }
        // Window buttons.
        let bs = self.buttons();
        let labels = ["简", "—", "×"];
        for (i, r) in bs.iter().enumerate() {
            draw_text(dc, labels[i], self.fonts.as_ref().unwrap().btn, MUTED, *r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        // Outer border.
        let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let orig_pen = set_pen(dc, BORDER);
        RoundRect(dc, 0, 0, self.w, self.h, 28, 28);
        set_pen(dc, BORDER_SOFT);
        RoundRect(dc, 3, 3, self.w-3, self.h-3, 25, 25);
        // Corner accents.
        let a = (20.0 * s).max(14.0) as i32;
        let m = 10;
        draw_line(dc, m + a, m, self.w - m - a, m, BORDER_SOFT);
        draw_line(dc, m + a, self.h - m, self.w - m - a, self.h - m, BORDER_SOFT);
        draw_line(dc, m, m + a, m, self.h - m - a, BORDER_SOFT);
        draw_line(dc, self.w - m, m + a, self.w - m, self.h - m - a, BORDER_SOFT);
        draw_line(dc, m + a, m, m + a*2, m, CYAN);
        draw_line(dc, self.w - m - a*2, m, self.w - m - a, m, CYAN);
        draw_line(dc, m + a, self.h - m, m + a*2, self.h - m, CYAN);
        draw_line(dc, self.w - m - a*2, self.h - m, self.w - m - a, self.h - m, CYAN);
        SelectObject(dc, orig_pen);
        SelectObject(dc, ob);
    }
    unsafe fn render_frame(&mut self, st: SYSTEMTIME) {
        if self.frame_dc.is_null() { return; }
        BitBlt(self.frame_dc, 0, 0, self.w, self.h, self.base_dc, 0, 0, SRCCOPY);
        let dc = self.frame_dc;
        let f = self.fonts.as_ref().unwrap();
        let s = scale_for(self.w, self.h);
        let (cx, cy, r) = self.layout();
        // Hover overlays.
        if self.hover_btn >= 0 {
            let bs = self.buttons();
            let r = bs[self.hover_btn as usize];
            round_rect(dc, r, HOT, BORDER, (6.0*s) as i32);
        let labels = ["简", "—", "×"];
            draw_text(dc, labels[self.hover_btn as usize], f.btn, WHITE, r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        if self.hover_add && !self.mini {
            let ar = self.add_rect();
            round_rect(dc, ar, HOT, CYAN, (6.0*s) as i32);
            draw_text(dc, "添加", f.btn, CYAN, ar, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        let lunar = lunar::lunar_text(st.w_year, st.w_month, st.w_day)
            .unwrap_or_else(|| "农历 --".to_string());
        if self.mini {
            let left = ((self.w as f32*0.45) as i32).max(cx + r + 12);
            let ts = format!("{:02}:{:02}:{:02}", st.w_hour, st.w_minute, st.w_second);
            draw_text(dc, &ts, f.mini_clock, CYAN,
                RECT { left, top: (self.h as f32*0.20) as i32,
                    right: self.w-10, bottom: (self.h as f32*0.62) as i32 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let ds = format!("{:02}月{:02}日 {}", st.w_month, st.w_day, WEEKDAYS[st.w_day_of_week as usize % 7]);
            draw_text(dc, &ds, f.mini_date, WHITE,
                RECT { left, top: (self.h as f32*0.60) as i32,
                    right: self.w-10, bottom: (self.h as f32*0.88) as i32 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        } else {
            let margin = (30.0 * s).max(16.0) as i32;
            let rx = (self.w as f32 * 0.50) as i32;
            let rw = self.w - margin - rx;
            let ds = format!("{:04}年{:02}月{:02}日  {}", st.w_year, st.w_month, st.w_day,
                WEEKDAYS[st.w_day_of_week as usize % 7]);
            draw_text(dc, &ds, f.date, WHITE,
                RECT { left: rx, top: (self.h as f32*0.095) as i32, right: rx+rw, bottom: (self.h as f32*0.155) as i32 },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            draw_text(dc, &lunar, f.small, CYAN,
                RECT { left: rx, top: (self.h as f32*0.158) as i32, right: rx+rw, bottom: (self.h as f32*0.198) as i32 },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let ts = format!("{:02}:{:02}:{:02}", st.w_hour, st.w_minute, st.w_second);
            draw_text(dc, &ts, f.clock, CYAN,
                RECT { left: rx, top: (self.h as f32*0.202) as i32, right: rx+rw, bottom: (self.h as f32*0.262) as i32 },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let secs = st.w_hour as f32*3600.0 + st.w_minute as f32*60.0 + st.w_second as f32;
            let pct = secs / 86400.0 * 100.0;
            let ps = format!("今日进度 {:.1}%  |  东8区", pct);
            draw_text(dc, &ps, f.small, MUTED,
                RECT { left: rx, top: (self.h as f32*0.270) as i32, right: rx+rw, bottom: (self.h as f32*0.312) as i32 },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let bar = RECT { left: rx, top: (self.h as f32*0.318) as i32,
                right: rx+rw, bottom: (self.h as f32*0.318) as i32 + (3.0*s).max(2.0) as i32 };
            fill_rect(dc, bar, BORDER_SOFT);
            let filled = RECT { left: bar.left, top: bar.top,
                right: bar.left + ((bar.right-bar.left) as f32*pct/100.0) as i32, bottom: bar.bottom };
            if filled.right > filled.left { fill_rect(dc, filled, CYAN); }
            draw_hands(dc, cx, cy, r, st);
            // Todo rows.
            let row_y = self.add_rect().bottom + (12.0*s) as i32;
            let row_h = (30.0 * s).max(24.0) as i32;
            let max_rows = self.max_todo_rows();
            let visible = self.visible_todo_indices(&st);
            let scroll = self.todo_scroll.min(visible.len().saturating_sub(1));
            for (i, &idx) in visible.iter().skip(scroll).take(max_rows).enumerate() {
                let t = &self.todos[idx];
                let y = row_y + i as i32 * row_h;
                let row = RECT { left: rx, top: y, right: rx+rw, bottom: y+row_h };
                if i % 2 == 0 { fill_rect(dc, row, PANEL); }
                draw_line(dc, rx, y, rx+rw, y, BORDER_SOFT);
                let bw = (13.0*s).max(10.0) as i32;
                let bx = rx + (8.0*s).max(5.0) as i32;
                let box_r = RECT { left: bx, top: y+row_h/2-bw/2,
                    right: bx+bw, bottom: y+row_h/2+bw/2 };
                round_rect(dc, box_r, BG, if t.done { CYAN } else { BORDER }, 3);
                if t.done { draw_text(dc, "✓", f.todo, CYAN, box_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE); }
                let now_min = st.w_hour as i32 * 60 + st.w_minute as i32;
                let today = format!("{:04}-{:02}-{:02}", st.w_year, st.w_month, st.w_day);
                let overdue = t.has_due && (t.due_date.is_empty() || t.due_date == today) && t.due_min <= now_min;
                let due_color = if t.done || !t.has_due { DIM } else if overdue { WARN } else { CYAN };
                let label = if t.has_due { t.due.as_str() } else { "无提醒" };
                let due_x = box_r.right + (10.0*s).max(6.0) as i32;
                let text_x = due_x + (70.0*s).max(48.0) as i32;
                draw_text(dc, label, f.small, due_color,
                    RECT { left: due_x, top: y, right: text_x-4, bottom: y+row_h },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                let right_edge = rx + rw - (6.0*s) as i32;
                let tag_w = (46.0*s).max(44.0) as i32;
                let eb = self.edit_rect(i);
                let db = self.row_btn_rect(i, 0); // 删除在右
                let he = self.hover_row == Some(scroll + i);
                let hd = self.hover_del == Some(scroll + i);
                round_rect(dc, eb, if he { HOT } else { PANEL }, if he { CYAN } else { BORDER }, 6);
                draw_text(dc, "修改", f.small, if he { CYAN } else { MUTED },
                    eb, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                round_rect(dc, db, if hd { BTN_DEL_BG } else { PANEL }, if hd { DEL_ACCENT } else { BORDER }, 6);
                draw_text(dc, "删除", f.small, if hd { DEL_ACCENT } else { MUTED },
                    db, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                let tag_right = eb.left - (6.0*s) as i32;
                if t.reminded {
                    draw_text(dc, "已提醒", f.small, if t.done { MUTED } else { CYAN },
                        RECT { left: tag_right-tag_w, top: y, right: tag_right, bottom: y+row_h },
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
                }
                draw_text(dc, &t.text, f.todo, if t.done { MUTED } else { WHITE },
                    RECT { left: text_x, top: y, right: if t.reminded { tag_right-tag_w-(6.0*s) as i32 } else { eb.left-(6.0*s) as i32 }, bottom: y+row_h },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            }
            if visible.is_empty() {
                draw_text(dc, "暂无提醒", f.todo, DIM,
                    RECT { left: rx, top: row_y, right: rx+rw, bottom: row_y+row_h },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            }
        }
        if self.mini { draw_hands(dc, cx, cy, r, st); }
        // Bottom hint.
        if !self.mini {
            draw_text(dc, "拖动移动 · 四边缩放 · 双击铺满桌面 · 右键菜单", f.small, DIM,
                RECT { left: 30, top: self.h-(34.0*s) as i32, right: self.w-30, bottom: self.h-8 },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }
    }
    unsafe fn paint(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(self.hwnd, &mut ps);
        if !hdc.is_null() && !self.frame_dc.is_null() {
            let mut r = ps.rc_paint;
            if r.right <= r.left || r.bottom <= r.top {
                r = RECT { left: 0, top: 0, right: self.w, bottom: self.h };
            }
            BitBlt(hdc, r.left, r.top, r.right-r.left, r.bottom-r.top,
                self.frame_dc, r.left, r.top, SRCCOPY);
        }
        EndPaint(self.hwnd, &ps);
    }
    unsafe fn tick(&mut self) {
        self.poll_input();
        // External edits reload.
        if self.todo_mtime != file_mtime(&self.todo_path) { self.reload_todos(); }
        let st = beijing_time();
        let second = st.w_hour as i32*3600 + st.w_minute as i32*60 + st.w_second as i32;
        if second != self.last_second {
            self.last_second = second;
            self.check_reminders(&st);
            self.render_frame(st);
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
    unsafe fn check_reminders(&mut self, st: &SYSTEMTIME) {
        let now = Instant::now();
        if !self.alert_hwnd.is_null() {
            if self.alert_retry_at.map_or(false, |t| now >= t) {
                speak_reminder(&self.alert_text);
                self.alert_retry_at = Some(now + Duration::from_secs(10));
            }
            return;
        }
        if !self.alerts.is_empty() { self.show_next_alert(); return; }
        if self.alert_retry_at.map_or(false, |t| now < t) { return; }
        let hm = format!("{:02}:{:02}", st.w_hour, st.w_minute);
        let date = format!("{:04}-{:02}-{:02}", st.w_year, st.w_month, st.w_day);
        let mut found = Vec::new();
        for i in 0..self.todos.len() {
            let t = &self.todos[i];
            if t.done || !t.has_due { continue; }
            let hit = if t.due.contains(' ') { t.due == format!("{} {}", date, hm) } else { t.due == hm };
            if hit {
                let key = format!("{}|{}", t.due, t.text);
                found.push((key, t.text.clone()));
                self.todos[i].reminded = true;
            }
        }
        if !found.is_empty() {
            for item in found { self.alerts.push_back(item); }
            self.show_next_alert();
        }
    }
    unsafe fn show_next_alert(&mut self) {
        if !self.alert_hwnd.is_null() || self.alerts.is_empty() { return; }
        let (key, text) = self.alerts.front().unwrap().clone();
        ALERT.with(|a| {
            let mut s = a.borrow_mut();
            s.0 = text.clone();
            s.1 = key.clone();
        });
        let x = GetSystemMetrics(0) - 530;
        let y = GetSystemMetrics(1) - 190;
        let class = wide("NeonClockRustAlert");
        let name = wide("待办提醒");
        let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.as_ptr(), name.as_ptr(), WS_POPUP | WS_VISIBLE,
            x, y, 500, 160, null_mut(), null_mut(), self.hinst, null_mut());
        if hwnd.is_null() { return; } // 创建失败时保留队列，避免提醒丢失
        self.alert_text = self.alerts.pop_front().unwrap().1;
        self.alert_hwnd = hwnd;
        self.alert_retry_at = Some(Instant::now() + Duration::from_secs(10));
        speak_reminder(&self.alert_text);
    }
    unsafe fn close_alert(&mut self) {
        if !self.alert_hwnd.is_null() { PostMessageW(self.alert_hwnd, WM_CLOSE, 0, 0); }
    }
    unsafe fn show_delete_confirm(&mut self, idx: usize) {
        if !self.confirm_hwnd.is_null() || idx >= self.todos.len() { return; }
        self.confirm_target = Some(idx);
        let body = self.todos[idx].text.clone();
        CONFIRM.with(|c| c.borrow_mut().0 = body);
        let mut r = RECT::default(); GetWindowRect(self.hwnd, &mut r);
        let x = r.left + (r.right - r.left - 420) / 2;
        let y = r.top + (r.bottom - r.top - 160) / 2;
        let class = wide("NeonClockRustConfirm");
        let name = wide("确认删除");
        let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_APPWINDOW,
            class.as_ptr(), name.as_ptr(), WS_POPUP | WS_VISIBLE,
            x, y, 420, 160, null_mut(), null_mut(), self.hinst, null_mut());
        if hwnd.is_null() { self.confirm_target = None; return; }
        self.confirm_hwnd = hwnd;
        SetForegroundWindow(hwnd);
    }
    unsafe fn confirm_delete(&mut self) {
        if let Some(idx) = self.confirm_target {
            if idx < self.todos.len() {
                self.todos.remove(idx);
                self.save_todos();
                self.todo_scroll = self.todo_scroll.min(
                    self.visible_todo_indices(&beijing_time()).len().saturating_sub(1));
            }
        }
        self.confirm_target = None;
    }
    unsafe fn toggle_mini(&mut self) {
        let mut r = RECT::default();
        GetWindowRect(self.hwnd, &mut r);
        if self.mini {
            let nw = (self.mini_rect.right - self.mini_rect.left).max(340);
            let nh = (self.mini_rect.bottom - self.mini_rect.top).max(130);
            self.mini = false;
            SetWindowPos(self.hwnd, null_mut(), r.left, r.top,
                nw, nh, SWP_NOZORDER);
        } else {
            self.mini_rect = r;
            self.mini = true;
            SetWindowPos(self.hwnd, null_mut(), r.left, r.top, 340, 130, SWP_NOZORDER);
        }
    }
    /// 拖动缩放时在精简版与正常版之间自动切换
    unsafe fn update_auto_mode(&mut self) {
        let w = self.w; let h = self.h;
        if self.mini {
            if w >= 640 && h >= 360 {
                self.mini = false;
                self.hover_add = false; self.hover_row = None; self.hover_del = None;
            }
        } else if w <= 480 || h <= 240 {
            self.mini = true;
            self.hover_add = false; self.hover_row = None; self.hover_del = None;
        }
        if !self.mini && !(w <= 480 || h <= 240) {
            // 记住最近一次正常版大小，供「简」/F10 还原
            self.mini_rect = RECT { left: 0, top: 0, right: w, bottom: h };
        }
    }
    unsafe fn toggle_desktop(&mut self) {
        let mut r = RECT::default();
        GetWindowRect(self.hwnd, &mut r);
        if self.desktop_max {
            SetWindowPos(self.hwnd, null_mut(), self.normal_rect.left, self.normal_rect.top,
                self.normal_rect.right-self.normal_rect.left, self.normal_rect.bottom-self.normal_rect.top, SWP_NOZORDER);
        } else {
            self.normal_rect = r;
            let mut wa = RECT::default();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut c_void, 0);
            SetWindowPos(self.hwnd, null_mut(), wa.left, wa.top,
                wa.right-wa.left, wa.bottom-wa.top, SWP_NOZORDER);
        }
        self.desktop_max = !self.desktop_max;
    }
    unsafe fn toggle_topmost(&mut self) {
        self.topmost = !self.topmost;
        SetWindowPos(self.hwnd, if self.topmost { -1isize as HWND } else { -2isize as HWND },
            0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
    }
    unsafe fn message(&mut self, hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_CREATE => { self.init(hwnd, self.hinst); 0 }
            WM_SIZE => {
                self.w = (lp & 0xffff) as i32; self.h = ((lp >> 16) & 0xffff) as i32;
                self.update_auto_mode();
                self.ensure_buffers(); self.apply_region();
                self.render_frame(beijing_time()); InvalidateRect(hwnd, null(), 0); 0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => { self.paint(); 0 }
            WM_SETCURSOR => {
                let p = cursor_pos();
                let over_btn = self.buttons().iter().any(|&r| point_in(p, r))
                    || (!self.mini && (point_in(p, self.add_rect())
                        || (0..self.max_todo_rows()).any(|i|
                            point_in(p, self.row_btn_rect(i, 0)) || point_in(p, self.edit_rect(i)))));
                if over_btn {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND as *const u16));
                    1
                } else {
                    let mut r = RECT::default(); GetWindowRect(hwnd, &mut r);
                    let e = 14;
                    let left = p.x-r.left < e; let right = r.right-p.x < e;
                    let top = p.y-r.top < e; let bottom = r.bottom-p.y < e;
                    let idc = if (left && top) || (right && bottom) { IDC_SIZENWSE }
                        else if (right && top) || (left && bottom) { IDC_SIZENESW }
                        else if left || right { IDC_SIZEWE }
                        else if top || bottom { IDC_SIZENS }
                        else { 0 };
                    if idc != 0 {
                        SetCursor(LoadCursorW(null_mut(), idc as *const u16));
                        1
                    } else {
                        DefWindowProcW(hwnd, msg, wp, lp)
                    }
                }
            }
            WM_TIMER => { if wp == 1 { self.tick(); } 0 }
            WM_NEXT_ALERT => { self.show_next_alert(); 0 }
            WM_MOUSEMOVE => {
                let p = POINT { x: (lp & 0xffff) as u16 as i16 as i32,
                    y: ((lp >> 16) & 0xffff) as u16 as i16 as i32 };
                if let Some(mask) = self.resizing {
                    let cur = cursor_pos();
                    let dx = cur.x - self.resize_pt.x;
                    let dy = cur.y - self.resize_pt.y;
                    let mut l = self.resize_start.left + if mask & 1 != 0 { dx } else { 0 };
                    let mut r = self.resize_start.right + if mask & 2 != 0 { dx } else { 0 };
                    let mut t = self.resize_start.top + if mask & 4 != 0 { dy } else { 0 };
                    let mut b = self.resize_start.bottom + if mask & 8 != 0 { dy } else { 0 };
                    let min_w = 340; let min_h = 130;
                    if r - l < min_w { if mask & 1 != 0 { l = r - min_w; } else { r = l + min_w; } }
                    if b - t < min_h { if mask & 4 != 0 { t = b - min_h; } else { b = t + min_h; } }
                    SetWindowPos(hwnd, null_mut(), l, t, r - l, b - t, SWP_NOZORDER);
                    return 0;
                }
                let bs = self.buttons();
                let mut hb = -1;
                for (i, r) in bs.iter().enumerate() { if point_in(p, *r) { hb = i as i32; } }
                let ha = !self.mini && point_in(p, self.add_rect());
                let visible = self.visible_todo_indices(&beijing_time());
                let scroll = self.todo_scroll.min(visible.len().saturating_sub(1));
                let mut hr = None;
                let mut hd = None;
                for i in 0..self.max_todo_rows() {
                    let vi = scroll + i;
                    if point_in(p, self.row_btn_rect(i, 0)) { hd = Some(vi); break; }
                    if point_in(p, self.edit_rect(i)) { hr = Some(vi); break; }
                }
                if hb != self.hover_btn || ha != self.hover_add || hr != self.hover_row || hd != self.hover_del {
                    self.hover_btn = hb; self.hover_add = ha;
                    self.hover_row = hr;
                    self.hover_del = hd;
                    // 立即同步重绘，不等低优先级 WM_PAINT，悬停高亮零延迟
                    self.render_frame(beijing_time());
                    let dc = GetDC(hwnd);
                    if !dc.is_null() {
                        BitBlt(dc, 0, 0, self.w, self.h, self.frame_dc, 0, 0, SRCCOPY);
                        ReleaseDC(hwnd, dc);
                    }
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_LBUTTONDOWN => {
                let p = POINT { x: (lp & 0xffff) as u16 as i16 as i32,
                    y: ((lp >> 16) & 0xffff) as u16 as i16 as i32 };
                let bs = self.buttons();
                for (i, r) in bs.iter().enumerate() {
                    if point_in(p, *r) {
                        match i {
                            0 => self.toggle_mini(),
                            1 => { ShowWindow(hwnd, SW_MINIMIZE); },
                            _ => { PostMessageW(hwnd, WM_CLOSE, 0, 0); },
                        }
                        return 0;
                    }
                }
                // 四边/四角缩放：手动捕获鼠标调整窗口矩形，圆角裁切也不影响命中
                {
                    let mut r = RECT::default(); GetWindowRect(hwnd, &mut r);
                    let e = 14;
                    let mut mask = 0;
                    let cur = cursor_pos();
                    if cur.x - r.left <= e { mask |= 1; }
                    if r.right - cur.x <= e { mask |= 2; }
                    if cur.y - r.top <= e { mask |= 4; }
                    if r.bottom - cur.y <= e { mask |= 8; }
                    if mask != 0 {
                        self.resizing = Some(mask);
                        self.resize_start = r;
                        self.resize_pt = cur;
                        SetCapture(hwnd);
                        return 0;
                    }
                }
                if !self.mini && point_in(p, self.add_rect()) { self.start_input(None); return 0; }
                if !self.mini {
                    let s = scale_for(self.w, self.h);
                    let rx = (self.w as f32*0.50) as i32;
                    let row_y = self.add_rect().bottom + (12.0*s).max(6.0) as i32;
                    let row_h = (30.0*s).max(24.0) as i32;
                    if p.x >= rx && p.y >= row_y {
                        let idx = ((p.y-row_y)/row_h) as usize;
                        let visible = self.visible_todo_indices(&beijing_time());
                        let scroll = self.todo_scroll.min(visible.len().saturating_sub(1));
                        if idx < self.max_todo_rows() {
                            if point_in(p, self.row_btn_rect(idx, 0)) {
                                if let Some(&real) = visible.get(scroll + idx) {
                                    self.show_delete_confirm(real);
                                }
                            } else if point_in(p, self.edit_rect(idx)) {
                                if let Some(&real) = visible.get(scroll + idx) {
                                    self.start_input(Some(real));
                                }
                            } else if let Some(&real) = visible.get(scroll + idx) {
                                self.todos[real].done = !self.todos[real].done;
                                self.save_todos();
                            }
                        }
                        return 0;
                    }
                }
                ReleaseCapture();
                SendMessageW(hwnd, 0x00a1, HTCAPTION as usize, 0); // WM_NCLBUTTONDOWN
                0
            }
            WM_LBUTTONDBLCLK => { self.toggle_desktop(); 0 }
            WM_LBUTTONUP => { if self.resizing.is_some() { self.resizing = None; ReleaseCapture(); } 0 }
            WM_CAPTURECHANGED => { self.resizing = None; 0 }
            WM_MOUSEWHEEL => {
                let delta = ((wp >> 16) as i16) as i32;
                let visible = self.visible_todo_indices(&beijing_time());
                let max_scroll = visible.len().saturating_sub(self.max_todo_rows());
                let step = (delta / 120).abs().max(1) as usize;
                self.todo_scroll = if delta > 0 { self.todo_scroll.saturating_sub(step) }
                    else { (self.todo_scroll + step).min(max_scroll) };
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                let a = wide("置顶"); let b = wide("铺满桌面"); let c = wide("迷你窗口"); let d = wide("退出");
                AppendMenuW(menu, 0, IDM_TOPMOST, a.as_ptr());
                AppendMenuW(menu, 0, IDM_DESKTOP, b.as_ptr());
                AppendMenuW(menu, 0, IDM_MINI, c.as_ptr());
                AppendMenuW(menu, 0x800, 0, null());
                AppendMenuW(menu, 0, IDM_EXIT, d.as_ptr());
                let p = cursor_pos();
                let cmd = TrackPopupMenu(menu, 0x0100, p.x, p.y, 0, hwnd, null()) as usize;
                DestroyMenu(menu);
                match cmd {
                    IDM_TOPMOST => self.toggle_topmost(),
                    IDM_DESKTOP => self.toggle_desktop(),
                    IDM_MINI => self.toggle_mini(),
                    IDM_EXIT => { PostMessageW(hwnd, WM_CLOSE, 0, 0); },
                    _ => {},
                }
                0
            }
            WM_COMMAND => 0,
            WM_NCHITTEST => {
                HTCLIENT
            }
            WM_KEYDOWN => {
                if wp == VK_ESCAPE { PostMessageW(hwnd, WM_CLOSE, 0, 0); }
                else if wp == VK_F10 { self.toggle_mini(); }
                else if wp == VK_F9 { self.toggle_topmost(); }
                0
            }
            WM_CLOSE => { DestroyWindow(hwnd); 0 }
            WM_DESTROY => { KillTimer(hwnd, 1); PostQuitMessage(0); 0 }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn file_mtime(path: &std::path::Path) -> Option<FILETIME> {
    let w = wide(path.to_string_lossy().as_ref());
    let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
    if GetFileAttributesExW(w.as_ptr(), 0, &mut data) != 0 { Some(data.last_write_time) } else { None }
}

unsafe fn draw_hands(hdc: HDC, cx: i32, cy: i32, r: i32, st: SYSTEMTIME) {
    let ms = st.w_milliseconds as f32 / 1000.0;
    let sec = st.w_second as f32 + ms;
    let minute = st.w_minute as f32 + sec / 60.0;
    let hour = (st.w_hour % 12) as f32 + minute / 60.0;
    draw_hand(hdc, cx, cy, r as f32 * 0.50, (r as f32 * 0.055).max(6.0),
        hour / 12.0 * std::f32::consts::TAU, 0x00b9681f, WHITE);
    draw_hand(hdc, cx, cy, r as f32 * 0.72, (r as f32 * 0.040).max(5.0),
        minute / 60.0 * std::f32::consts::TAU, 0x00d7a52b, WHITE);
    draw_hand(hdc, cx, cy, r as f32 * 0.82, (r as f32 * 0.016).max(2.0),
        sec / 60.0 * std::f32::consts::TAU, 0x00e85b3c, WARN);
    ellipse(hdc, RECT { left: cx-(r as f32*0.045) as i32, top: cy-(r as f32*0.045) as i32,
        right: cx+(r as f32*0.045) as i32, bottom: cy+(r as f32*0.045) as i32 }, BG, CYAN, 2);
    ellipse(hdc, RECT { left: cx-3, top: cy-3, right: cx+3, bottom: cy+3 }, CYAN, CYAN, 1);
}
unsafe fn draw_hand(hdc: HDC, cx: i32, cy: i32, len: f32, width: f32, angle: f32, glow: COLORREF, color: COLORREF) {
    let ux = angle.sin(); let uy = -angle.cos();
    let px = angle.cos(); let py = angle.sin();
    let tail = len * 0.16;
    let local = [(-tail, -width*0.55), (len*0.78, -width*0.5), (len, 0.0),
        (len*0.78, width*0.5), (-tail, width*0.55), (-tail*0.6, width), (-tail, -width)];
    let mut pts = [POINT::default(); 7];
    for (i, (a, b)) in local.iter().enumerate() {
        pts[i] = POINT { x: (cx as f32 + ux*a + px*b) as i32, y: (cy as f32 + uy*a + py*b) as i32 };
    }
    // Soft outer hand.
    let ob = set_brush(hdc, glow);
    let op = set_pen(hdc, glow);
    Polygon(hdc, pts.as_ptr(), pts.len() as i32);
    SelectObject(hdc, op); SelectObject(hdc, ob);
    // Bright inner hand.
    let mut inner = pts;
    for p in &mut inner {
        let dx = (p.x-cx) as f32; let dy = (p.y-cy) as f32;
        let d = (dx*dx+dy*dy).sqrt().max(1.0);
        let shrink = if d > len*0.2 { 0.72 } else { 1.0 };
        p.x = (cx as f32 + dx*shrink) as i32; p.y = (cy as f32 + dy*shrink) as i32;
    }
    let ob = set_brush(hdc, color);
    let op = set_pen(hdc, color);
    Polygon(hdc, inner.as_ptr(), inner.len() as i32);
    SelectObject(hdc, op); SelectObject(hdc, ob);
}

// ---------- alert window ----------
thread_local! { static APP: RefCell<App> = RefCell::new(App::new()); }
thread_local! { static REENTRY_SIZE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }

unsafe extern "system" fn main_wndproc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SetWindowRgn 及跨进程 SetWindowPos 会同步重入本过程；借用冲突时把新的 WM_SIZE 重新投递，避免丢尺寸
    let size_key = (lp as u32) & 0x000f_ffff;
    APP.try_with(|a| match a.try_borrow_mut() {
        Ok(mut app) => {
            if msg == WM_SIZE { REENTRY_SIZE.with(|c| c.set(size_key)); }
            let r = app.message(hwnd, msg, wp, lp);
            if msg == WM_SIZE { REENTRY_SIZE.with(|c| c.set(0)); }
            r
        }
        Err(_) => {
            if msg == WM_SIZE && REENTRY_SIZE.with(|c| c.get()) != size_key {
                REENTRY_SIZE.with(|c| c.set(size_key));
                PostMessageW(hwnd, WM_SIZE, wp, lp);
                0
            } else {
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        },
    }).unwrap_or_else(|_| DefWindowProcW(hwnd, msg, wp, lp))
}
struct AlertFonts { title: HFONT, body: HFONT, btn: HFONT }
impl AlertFonts {
    unsafe fn new() -> Self {
        Self {
            title: make_font(16, true, "Microsoft YaHei"),
            body: make_font(14, false, "Microsoft YaHei"),
            btn: make_font(13, false, "Microsoft YaHei"),
        }
    }
}
thread_local! { static ALERT: RefCell<(String, String, Option<AlertFonts>)> = RefCell::new((String::new(), String::new(), None)); }
unsafe extern "system" fn alert_wndproc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => { ImmAssociateContext(hwnd, null_mut()); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            ALERT.with(|a| {
                let mut s = a.borrow_mut();
                if s.2.is_none() { s.2 = Some(AlertFonts::new()); }
                let f = s.2.as_ref().unwrap();
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                fill_rect(dc, RECT { left: 0, top: 0, right: 500, bottom: 160 }, BG);
                let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
                let op = set_pen(dc, BORDER);
                RoundRect(dc, 0, 0, 500, 160, 20, 20);
                SelectObject(dc, op); SelectObject(dc, ob);
                draw_line(dc, 24, 46, 476, 46, BORDER_SOFT);
                draw_text(dc, "待办提醒", f.title, CYAN,
                    RECT { left: 24, top: 16, right: 476, bottom: 42 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                draw_text(dc, &s.0, f.body, WHITE,
                    RECT { left: 24, top: 50, right: 476, bottom: 114 }, DT_LEFT | DT_TOP | DT_WORDBREAK);
                let br = RECT { left: 390, top: 118, right: 476, bottom: 148 };
                round_rect(dc, br, PANEL, BORDER, 6);
                draw_text(dc, "知道了", f.btn, CYAN, br, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                EndPaint(hwnd, &ps);
            });
            0
        }
        WM_LBUTTONUP => {
            let p = POINT { x: (lp & 0xffff) as u16 as i16 as i32,
                y: ((lp >> 16) & 0xffff) as u16 as i16 as i32 };
            if point_in(p, RECT { left: 390, top: 118, right: 476, bottom: 148 }) {
                let key = ALERT.with(|a| a.borrow().1.clone());
                let _ = APP.try_with(|a| match a.try_borrow_mut() {
                    Ok(mut app) => {
                        if let Some(t) = app.todos.iter_mut().find(|t| {
                            !t.done && format!("{}|{}", t.due, t.text) == key
                        }) {
                            t.done = true;
                            app.save_todos();
                        }
                    }
                    Err(_) => {}
                });
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_KEYDOWN => { if wp == VK_ESCAPE { PostMessageW(hwnd, WM_CLOSE, 0, 0); } 0 }
        WM_CLOSE => { DestroyWindow(hwnd); 0 }
        WM_DESTROY => {
            let _ = APP.try_with(|a| match a.try_borrow_mut() {
                Ok(mut app) => {
                    app.alert_hwnd = null_mut();
                    app.alert_retry_at = Some(Instant::now() + Duration::from_secs(10));
                    if !app.hwnd.is_null() { PostMessageW(app.hwnd, WM_NEXT_ALERT, 0, 0); }
                }
                Err(_) => {}
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---------- input helper ----------
struct ConfirmFonts { title: HFONT, body: HFONT, btn: HFONT }
impl ConfirmFonts {
    unsafe fn new() -> Self {
        Self {
            title: make_font(16, true, "Microsoft YaHei"),
            body: make_font(13, false, "Microsoft YaHei"),
            btn: make_font(13, false, "Microsoft YaHei"),
        }
    }
}
thread_local! { static CONFIRM: RefCell<(String, Option<ConfirmFonts>)> = RefCell::new((String::new(), None)); }
unsafe fn confirm_buttons() -> [RECT; 2] {
    [RECT { left: 240, top: 112, right: 316, bottom: 142 },
     RECT { left: 326, top: 112, right: 396, bottom: 142 }]
}
unsafe extern "system" fn confirm_wndproc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => { ImmAssociateContext(hwnd, null_mut()); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            CONFIRM.with(|c| {
                let mut s = c.borrow_mut();
                if s.1.is_none() { s.1 = Some(ConfirmFonts::new()); }
                let f = s.1.as_ref().unwrap();
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                fill_rect(dc, RECT { left: 0, top: 0, right: 420, bottom: 160 }, BG);
                let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
                let op = set_pen(dc, BORDER);
                RoundRect(dc, 0, 0, 420, 160, 18, 18);
                SelectObject(dc, op); SelectObject(dc, ob);
                draw_line(dc, 24, 46, 396, 46, BORDER_SOFT);
                draw_text(dc, "确认删除", f.title, DEL_ACCENT,
                    RECT { left: 24, top: 14, right: 396, bottom: 44 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let body = format!("确定删除这条待办吗？\n{}", s.0);
                draw_text(dc, &body, f.body, WHITE,
                    RECT { left: 24, top: 52, right: 396, bottom: 106 }, DT_LEFT | DT_TOP | DT_WORDBREAK);
                let bs = confirm_buttons();
                round_rect(dc, bs[0], PANEL, BORDER, 6);
                draw_text(dc, "取消", f.btn, MUTED, bs[0], DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                round_rect(dc, bs[1], BTN_DEL_BG, DEL_ACCENT, 6);
                draw_text(dc, "确定删除", f.btn, DEL_ACCENT, bs[1], DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                EndPaint(hwnd, &ps);
            });
            0
        }
        WM_LBUTTONUP => {
            let p = POINT { x: (lp & 0xffff) as u16 as i16 as i32,
                y: ((lp >> 16) & 0xffff) as u16 as i16 as i32 };
            let bs = confirm_buttons();
            if point_in(p, bs[1]) {
                let _ = APP.try_with(|a| match a.try_borrow_mut() {
                    Ok(mut app) => app.confirm_delete(),
                    Err(_) => {}
                });
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            } else if point_in(p, bs[0]) {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_KEYDOWN => { if wp == VK_ESCAPE { PostMessageW(hwnd, WM_CLOSE, 0, 0); } 0 }
        WM_CLOSE => { DestroyWindow(hwnd); 0 }
        WM_DESTROY => {
            let _ = APP.try_with(|a| match a.try_borrow_mut() {
                Ok(mut app) => { app.confirm_hwnd = null_mut(); app.confirm_target = None; }
                Err(_) => {}
            });
            CONFIRM.with(|c| {
                let mut s = c.borrow_mut();
                if let Some(f) = s.1.take() {
                    DeleteObject(f.title); DeleteObject(f.body); DeleteObject(f.btn);
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
// ---------- input helper ----------
struct Helper { hwnd: HWND, edit_time: HWND, edit_text: HWND, font: HFONT, brush: HBRUSH, hover: i32, editing: bool }
thread_local! { static HELPER: RefCell<Helper> = RefCell::new(Helper {
    hwnd: null_mut(), edit_time: null_mut(), edit_text: null_mut(), font: null_mut(), brush: null_mut(), hover: -1, editing: false,
}); }
fn helper_buttons() -> [RECT; 2] {
    [RECT { left: 336, top: 162, right: 412, bottom: 192 },
     RECT { left: 420, top: 162, right: 494, bottom: 192 }]
}
unsafe fn helper_submit(hwnd: HWND) {
    let (et, ex, path) = HELPER.with(|x| {
        let h = x.borrow();
        (h.edit_time, h.edit_text, exe_dir().join("待办-input.tmp"))
    });
    let get = |c: HWND| -> String {
        let mut buf = vec![0u16; 2048];
        let n = GetWindowTextW(c, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    };
    let time = get(et).trim().to_string();
    let text = get(ex).trim().to_string();
    if !text.is_empty() {
        let digits: String = time.chars().filter(|c| c.is_ascii_digit()).collect();
        let due = if digits.len() >= 12 {
            let hh = digits[8..10].parse::<i32>().unwrap_or(0);
            let mm = digits[10..12].parse::<i32>().unwrap_or(0);
            let total = (hh * 60 + mm).rem_euclid(1440);
            format!("{}-{}-{} {:02}:{:02}", &digits[..4], &digits[4..6], &digits[6..8], total / 60, total % 60)
        } else if digits.len() >= 4 {
            let hh = digits[..2].parse::<i32>().unwrap_or(0);
            let mm = digits[2..4].parse::<i32>().unwrap_or(0);
            let total = (hh * 60 + mm).rem_euclid(1440);
            format!("{:02}:{:02}", total / 60, total % 60)
        } else if digits.len() == 12 {
            let hh = digits[8..10].parse::<i32>().unwrap_or(0);
            let mm = digits[10..12].parse::<i32>().unwrap_or(0);
            let total = (hh * 60 + mm).rem_euclid(1440);
            format!("{}-{}-{} {:02}:{:02}", &digits[..4], &digits[4..6], &digits[6..8], total / 60, total % 60)
        } else if time.is_empty() {
            "-".to_string()
        } else {
            time
        };
        let _ = fs::write(path, format!("[ ]{}|{}\r\n", due, text));
    }
    PostMessageW(hwnd, WM_CLOSE, 0, 0);
}
unsafe extern "system" fn helper_wndproc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let (e1, e2, font) = HELPER.with(|x| {
                let mut h = x.borrow_mut();
                h.hwnd = hwnd;
                h.font = make_font(14, false, "Microsoft YaHei");
                h.brush = CreateSolidBrush(EDIT_BG);
                let e1 = CreateWindowExW(0, wide("EDIT").as_ptr(), null(),
                    WS_CHILD|WS_VISIBLE|WS_TABSTOP|ES_AUTOHSCROLL,
                    26, 84, 468, 30, hwnd, 100isize as HMENU, GetModuleHandleW(null()), null_mut());
                let e2 = CreateWindowExW(0, wide("EDIT").as_ptr(), null(),
                    WS_CHILD|WS_VISIBLE|WS_TABSTOP|ES_AUTOHSCROLL,
                    26, 162, 296, 30, hwnd, 101isize as HMENU, GetModuleHandleW(null()), null_mut());
                h.edit_time = e1; h.edit_text = e2;
                (e1, e2, h.font)
            });
            // 在 HELPER 借用释放后再设置文本，避免 SetWindowTextW 同步触发 EN_CHANGE 重入
            for c in [e1, e2] { SendMessageW(c, WM_SETFONT, font as usize, 0); }
            let st = beijing_time();
            let edit_path = exe_dir().join("待办-edit.tmp");
            let (prefill, text_prefill) = if let Ok(s) = fs::read_to_string(&edit_path) {
                let mut lines = s.lines();
                let a = lines.next().unwrap_or("").to_string();
                let b = lines.next().unwrap_or("").to_string();
                let _ = fs::remove_file(&edit_path);
                HELPER.with(|x| x.borrow_mut().editing = true);
                (a, b)
            } else {
                (format!("{:02}{:02}", st.w_hour, st.w_minute), String::new())
            };
            let w1 = wide(&prefill);
            SendMessageW(e1, WM_SETTEXT, 0, w1.as_ptr() as LPARAM);
            if !text_prefill.is_empty() {
                let w2 = wide(&text_prefill);
                SendMessageW(e2, WM_SETTEXT, 0, w2.as_ptr() as LPARAM);
            }
            SendMessageW(e1, 0x00b1, 0, -1); // EM_SETSEL 全选预填时间，直接输入即替换
            SetFocus(if text_prefill.is_empty() { e2 } else { e1 });
            0
        }
        WM_PAINT => {
            HELPER.with(|x| {
                let h = x.borrow();
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                fill_rect(dc, RECT { left: 0, top: 0, right: 520, bottom: 270 }, BG);
                let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
                let op = set_pen(dc, BORDER);
                RoundRect(dc, 0, 0, 520, 270, 18, 18);
                SelectObject(dc, op); SelectObject(dc, ob);
                draw_line(dc, 24, 52, 496, 52, BORDER_SOFT);
                draw_text(dc, if h.editing { "修改待办" } else { "添加待办" }, h.font, CYAN,
                    RECT { left: 24, top: 18, right: 496, bottom: 50 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                draw_text(dc, "提醒时间（只填数字：1630 或 202701010900，留空不提醒）", h.font, MUTED,
                    RECT { left: 26, top: 54, right: 496, bottom: 80 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                round_rect(dc, RECT { left: 25, top: 83, right: 495, bottom: 115 }, EDIT_BG, BORDER, 4);
                draw_text(dc, "待办内容", h.font, MUTED,
                    RECT { left: 26, top: 128, right: 496, bottom: 154 }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                round_rect(dc, RECT { left: 25, top: 161, right: 323, bottom: 193 }, EDIT_BG, BORDER, 4);
                let bs = helper_buttons();
                let ok = if h.hover == 0 { HOT } else { PANEL };
                round_rect(dc, bs[0], ok, CYAN, 5);
                draw_text(dc, "确定", h.font, CYAN, bs[0], DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                let cancel = if h.hover == 1 { HOT } else { BG };
                round_rect(dc, bs[1], cancel, BORDER, 5);
                draw_text(dc, "取消", h.font, WHITE, bs[1], DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                EndPaint(hwnd, &ps);
            });
            0
        }
        WM_CTLCOLOREDIT => {
            HELPER.with(|x| {
                let dc = wp as HDC;
                SetBkColor(dc, EDIT_BG); SetTextColor(dc, WHITE);
            });
            HELPER.with(|x| x.borrow().brush as LRESULT)
        }
        WM_COMMAND => {
            // 时间框只留数字
            if ((wp >> 16) & 0xffff) == 0x0300 && (wp & 0xffff) == 100 {
                HELPER.with(|x| {
                    let et = x.borrow().edit_time;
                    let mut buf = vec![0u16; 256];
                    let n = GetWindowTextW(et, buf.as_mut_ptr(), buf.len() as i32);
                    let cur = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                    let digits: String = cur.chars().filter(|c| c.is_ascii_digit()).take(12).collect();
                    if digits != cur {
                        let w = wide(&digits);
                        SetWindowTextW(et, w.as_ptr());
                        SendMessageW(et, 0x00b1, cur.len(), -1); // EM_SETSEL 光标到末尾
                    }
                });
            }
            0
        }
        WM_MOUSEMOVE => {
            let p = POINT { x: (lp & 0xffff) as u16 as i16 as i32,
                y: ((lp >> 16) & 0xffff) as u16 as i16 as i32 };
            let bs = helper_buttons();
            let hv = if point_in(p, bs[0]) { 0 } else if point_in(p, bs[1]) { 1 } else { -1 };
            let changed = HELPER.with(|x| {
                let mut h = x.borrow_mut();
                let c = h.hover != hv;
                h.hover = hv;
                c
            });
            if changed { InvalidateRect(hwnd, null(), 0); UpdateWindow(hwnd); }
            0
        }
        WM_SETCURSOR => {
            let p = cursor_pos();
            if helper_buttons().iter().any(|&r| point_in(p, r)) {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND as *const u16));
                1
            } else {
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        WM_LBUTTONUP => {
            let p = POINT { x: (lp & 0xffff) as u16 as i16 as i32,
                y: ((lp >> 16) & 0xffff) as u16 as i16 as i32 };
            let bs = helper_buttons();
            if point_in(p, bs[0]) { helper_submit(hwnd); }
            else if point_in(p, bs[1]) { PostMessageW(hwnd, WM_CLOSE, 0, 0); }
            0
        }
        WM_KEYDOWN => {
            if wp == VK_ESCAPE { PostMessageW(hwnd, WM_CLOSE, 0, 0); }
            else if wp == 0x0d { helper_submit(hwnd); }
            0
        }
        WM_CLOSE => { DestroyWindow(hwnd); 0 }
        WM_DESTROY => {
            HELPER.with(|x| {
                let mut h = x.borrow_mut();
                if !h.font.is_null() { DeleteObject(h.font); h.font = null_mut(); }
                if !h.brush.is_null() { DeleteObject(h.brush); h.brush = null_mut(); }
            });
            PostQuitMessage(0); 0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn run_main() {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class = wide("NeonClockRust");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfn_wnd_proc: main_wndproc as usize,
            cb_cls_extra: 0, cb_wnd_extra: 0, h_instance: hinst,
            h_icon: LoadIconW(hinst, 1usize as *const u16),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: null_mut(), lpsz_menu_name: null(), lpsz_class_name: class.as_ptr(),
        };
        RegisterClassW(&wc);
        // 提醒窗类必须注册，否则 CreateWindowExW 返回 NULL、提醒被静默丢弃
        let alert_class = wide("NeonClockRustAlert");
        let awc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: alert_wndproc as usize,
            cb_cls_extra: 0, cb_wnd_extra: 0, h_instance: hinst,
            h_icon: LoadIconW(hinst, 1usize as *const u16),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: GetStockObject(COLOR_WINDOW), lpsz_menu_name: null(),
            lpsz_class_name: alert_class.as_ptr(),
        };
        RegisterClassW(&awc);
        let confirm_class = wide("NeonClockRustConfirm");
        let cwc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: confirm_wndproc as *const () as usize,
            cb_cls_extra: 0, cb_wnd_extra: 0, h_instance: hinst,
            h_icon: LoadIconW(hinst, 1usize as *const u16),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: GetStockObject(COLOR_WINDOW), lpsz_menu_name: null(),
            lpsz_class_name: confirm_class.as_ptr(),
        };
        RegisterClassW(&cwc);
        let name = wide("NeonClock · 北京时间");
        let hwnd = CreateWindowExW(WS_EX_APPWINDOW, class.as_ptr(), name.as_ptr(),
            WS_POPUP | WS_VISIBLE, 260, 160, 1180, 650,
            null_mut(), null_mut(), hinst, null_mut());
        APP.with(|a| a.borrow_mut().hinst = hinst);
        let mut wa = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut c_void, 0);
        if wa.right-wa.left > 1180 && wa.bottom-wa.top > 650 {
            SetWindowPos(hwnd, null_mut(), (wa.right-wa.left-1180)/2,
                80, 1180, 650, SWP_NOZORDER);
        }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg); DispatchMessageW(&msg);
        }
    }
}
fn run_helper() {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class = wide("NeonClockRustInput");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW, lpfn_wnd_proc: helper_wndproc as usize,
            cb_cls_extra: 0, cb_wnd_extra: 0, h_instance: hinst,
            h_icon: LoadIconW(hinst, 1usize as *const u16),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: GetStockObject(COLOR_WINDOW), lpsz_menu_name: null(),
            lpsz_class_name: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(WS_EX_APPWINDOW | WS_EX_TOPMOST, class.as_ptr(),
            wide("添加待办").as_ptr(), WS_POPUP | WS_VISIBLE, 0, 0, 520, 270,
            null_mut(), null_mut(), hinst, null_mut());
        let mut wa = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut c_void, 0);
        SetWindowPos(hwnd, null_mut(), (wa.right-wa.left-520)/2,
            (wa.bottom-wa.top-270)/2, 520, 270, SWP_NOZORDER);
        ShowWindow(hwnd, SW_SHOW); UpdateWindow(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg); DispatchMessageW(&msg);
        }
    }
}
fn main() {
    if std::env::args().any(|a| a == "--todo-input") { run_helper(); } else { run_main(); }
}
