#![windows_subsystem = "windows"]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use ram_cleaner::{
    empty_all, empty_system_working_set, get_memory_stats, run_memory_list_command,
    MemoryStats, MEMORY_EMPTY_WORKING_SETS, MEMORY_FLUSH_MODIFIED_LIST,
    MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST, MEMORY_PURGE_STANDBY_LIST,
};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const W: i32 = 236;
const H: i32 = 108;
const COOLDOWN_SECS: u64 = 60;
const TIMER_POLL_ID: usize = 1;

const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_NCLBUTTONDOWN: u32 = 0x00A1;
const WM_APP_CLEAN_DONE: u32 = 0x8001;
const WM_APP_TRAY: u32 = 0x8002;

const HTCAPTION: usize = 2;
const WS_POPUP: u32 = 0x80000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_EX_TOPMOST: u32 = 0x00000008;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;

const SPI_GETWORKAREA: u32 = 0x0030;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SRCCOPY: u32 = 0x00CC0020;
const TRANSPARENT: i32 = 1;
const DT_CENTER: u32 = 0x0001;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_LEFT: u32 = 0x0000;
const FW_NORMAL: i32 = 400;
const FW_BOLD: i32 = 700;
const CLEARTYPE_QUALITY: u32 = 5;
const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;
const IDI_APPLICATION: usize = 32512;

const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;
const MF_STRING: u32 = 0x0000;
const MF_SEPARATOR: u32 = 0x0800;
const MF_CHECKED: u32 = 0x0008;
const MF_POPUP: u32 = 0x0010;

const NIM_ADD: u32 = 0x00000000;
const NIM_MODIFY: u32 = 0x00000001;
const NIM_DELETE: u32 = 0x00000002;
const NIF_MESSAGE: u32 = 0x00000001;
const NIF_ICON: u32 = 0x00000002;
const NIF_TIP: u32 = 0x00000004;

const SMOOTHING_MODE_ANTI_ALIAS: i32 = 4;
const LINE_CAP_ROUND: i32 = 2;

const CMD_CLEAN_ALL: usize = 1001;
const CMD_AUTO_OFF: usize = 1002;
const CMD_AUTO_70: usize = 1070;
const CMD_AUTO_75: usize = 1075;
const CMD_AUTO_80: usize = 1080;
const CMD_AUTO_85: usize = 1085;
const CMD_AUTO_90: usize = 1090;
const CMD_SINGLE_1: usize = 1101;
const CMD_SINGLE_2: usize = 1102;
const CMD_SINGLE_3: usize = 1103;
const CMD_SINGLE_4: usize = 1104;
const CMD_SINGLE_5: usize = 1105;
const CMD_HIDE_TRAY: usize = 1201;
const CMD_SHOW_WIDGET: usize = 1202;
const CMD_EXIT: usize = 1203;

type HWND = isize;
type HDC = isize;
type HBITMAP = isize;
type HFONT = isize;
type HBRUSH = isize;
type HICON = isize;
type HCURSOR = isize;
type HMENU = isize;
type HRGN = isize;
type HINSTANCE = isize;
type WndProc = extern "system" fn(HWND, u32, usize, isize) -> isize;

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: WndProc,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: HICON,
    h_cursor: HCURSOR,
    hbr_background: HBRUSH,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: HICON,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: POINT,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    f_erase: i32,
    rc_paint: RECT,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct NOTIFYICONDATAW {
    cb_size: u32,
    h_wnd: HWND,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: HICON,
    sz_tip: [u16; 128],
}

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: HWND,
        h_menu: HMENU,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    fn ShowWindow(h_wnd: HWND, n_cmd_show: i32) -> i32;
    fn UpdateWindow(h_wnd: HWND) -> i32;
    fn DestroyWindow(h_wnd: HWND) -> i32;
    fn PostQuitMessage(n_exit_code: i32);
    fn DefWindowProcW(h_wnd: HWND, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn GetMessageW(lp_msg: *mut MSG, h_wnd: HWND, w_msg_filter_min: u32, w_msg_filter_max: u32) -> i32;
    fn TranslateMessage(lp_msg: *const MSG) -> i32;
    fn DispatchMessageW(lp_msg: *const MSG) -> isize;
    fn BeginPaint(h_wnd: HWND, lp_paint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(h_wnd: HWND, lp_paint: *const PAINTSTRUCT) -> i32;
    fn InvalidateRect(h_wnd: HWND, lp_rect: *const RECT, b_erase: i32) -> i32;
    fn SetTimer(h_wnd: HWND, n_id_event: usize, u_elapse: u32, lp_timer_func: usize) -> usize;
    fn KillTimer(h_wnd: HWND, u_id_event: usize) -> i32;
    fn PostMessageW(h_wnd: HWND, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn SendMessageW(h_wnd: HWND, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn ReleaseCapture() -> i32;
    fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: usize) -> HCURSOR;
    fn LoadIconW(h_instance: HINSTANCE, lp_icon_name: usize) -> HICON;
    fn SetCursor(h_cursor: HCURSOR) -> HCURSOR;
    fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut c_void, f_win_ini: u32) -> i32;
    fn SetWindowRgn(h_wnd: HWND, h_rgn: HRGN, b_redraw: i32) -> i32;
    fn FillRect(h_dc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(h_dc: HDC, lpch_text: *const u16, cch_text: i32, lprc: *mut RECT, format: u32) -> i32;
    fn GetCursorPos(lp_point: *mut POINT) -> i32;
    fn SetForegroundWindow(h_wnd: HWND) -> i32;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(h_menu: HMENU, u_flags: u32, u_id_new_item: usize, lp_new_item: *const u16) -> i32;
    fn TrackPopupMenu(h_menu: HMENU, u_flags: u32, x: i32, y: i32, n_reserved: i32, h_wnd: HWND, prc_rect: *const RECT) -> i32;
    fn DestroyMenu(h_menu: HMENU) -> i32;
    fn IsWindowVisible(h_wnd: HWND) -> i32;
    fn SetWindowLongPtrW(h_wnd: HWND, n_index: i32, dw_new_long: isize) -> isize;
    fn GetWindowLongPtrW(h_wnd: HWND, n_index: i32) -> isize;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HRGN;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: isize) -> isize;
    fn DeleteObject(ho: isize) -> i32;
    fn DeleteDC(hdc: HDC) -> i32;
    fn BitBlt(hdc: HDC, x: i32, y: i32, cx: i32, cy: i32, hdc_src: HDC, x1: i32, y1: i32, rop: u32) -> i32;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn CreateFontW(
        c_height: i32, c_width: i32, c_escapement: i32, c_orientation: i32,
        c_weight: i32, b_italic: u32, b_underline: u32, b_strike_out: u32,
        i_char_set: u32, i_out_precision: u32, i_clip_precision: u32,
        i_quality: u32, i_pitch_and_family: u32, psz_face_name: *const u16,
    ) -> HFONT;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: u32, lp_data: *mut NOTIFYICONDATAW) -> i32;
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut c_void) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipSetSmoothingMode(graphics: *mut c_void, smoothing_mode: i32) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    fn GdipDeletePen(pen: *mut c_void) -> i32;
    fn GdipSetPenStartCap(pen: *mut c_void, start_cap: i32) -> i32;
    fn GdipSetPenEndCap(pen: *mut c_void, end_cap: i32) -> i32;
    fn GdipDrawArc(graphics: *mut c_void, pen: *mut c_void, x: f32, y: f32, width: f32, height: f32, start_angle: f32, sweep_angle: f32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
    fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    fn GdipCreatePath(fill_mode: i32, path: *mut *mut c_void) -> i32;
    fn GdipDeletePath(path: *mut c_void) -> i32;
    fn GdipAddPathArc(path: *mut c_void, x: f32, y: f32, width: f32, height: f32, start_angle: f32, sweep_angle: f32) -> i32;
    fn GdipClosePathFigure(path: *mut c_void) -> i32;
    fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
    fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
}

const GWLP_USERDATA: i32 = -21;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

fn pt_in_rect(x: i32, y: i32, r: &RECT) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

const RECT_MENU: RECT = RECT { left: 192, top: 4, right: 210, bottom: 22 };
const RECT_CLOSE: RECT = RECT { left: 212, top: 4, right: 230, bottom: 22 };
const RECT_CLEAN: RECT = RECT { left: 92, top: 72, right: 160, bottom: 98 };
const RECT_AUTO: RECT = RECT { left: 164, top: 72, right: 226, bottom: 98 };

#[derive(Copy, Clone, PartialEq, Eq)]
enum HoverTarget {
    None,
    Menu,
    Close,
    Clean,
    Auto,
}

struct CleanResult {
    label: String,
    ok_count: usize,
    total_steps: usize,
    delta_mb: i64,
    is_auto: bool,
}

struct AppState {
    hwnd: HWND,
    stats: MemoryStats,
    auto_enabled: bool,
    auto_threshold: u32,
    is_busy: AtomicBool,
    last_auto_clean: Instant,
    status_text: String,
    status_until: Instant,
    hover: HoverTarget,
    tray_added: bool,
}

impl AppState {
    fn new(hwnd: HWND) -> Self {
        let now = Instant::now();
        Self {
            hwnd,
            stats: get_memory_stats(),
            auto_enabled: true,
            auto_threshold: 80,
            is_busy: AtomicBool::new(false),
            last_auto_clean: now - Duration::from_secs(COOLDOWN_SECS),
            status_text: String::new(),
            status_until: now,
            hover: HoverTarget::None,
            tray_added: false,
        }
    }

    fn set_temp_status(&mut self, msg: String, secs: u64) {
        self.status_text = msg;
        self.status_until = Instant::now() + Duration::from_secs(secs);
        unsafe { InvalidateRect(self.hwnd, null(), 0); }
    }

    fn update_tray(&mut self) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cb_size = size_of::<NOTIFYICONDATAW>() as u32;
            nid.h_wnd = self.hwnd;
            nid.u_id = 1;
            nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.u_callback_message = WM_APP_TRAY;
            nid.h_icon = LoadIconW(0, IDI_APPLICATION);
            let tip = format!(
                "RAM: {}% ({})",
                self.stats.load_pct,
                if self.auto_enabled {
                    format!("Auto {}%", self.auto_threshold)
                } else {
                    "Auto Off".to_string()
                }
            );
            for (i, ch) in tip.encode_utf16().take(127).enumerate() {
                nid.sz_tip[i] = ch;
            }
            if !self.tray_added {
                Shell_NotifyIconW(NIM_ADD, &mut nid);
                self.tray_added = true;
            } else {
                Shell_NotifyIconW(NIM_MODIFY, &mut nid);
            }
        }
    }

    fn remove_tray(&mut self) {
        if self.tray_added {
            unsafe {
                let mut nid: NOTIFYICONDATAW = zeroed();
                nid.cb_size = size_of::<NOTIFYICONDATAW>() as u32;
                nid.h_wnd = self.hwnd;
                nid.u_id = 1;
                Shell_NotifyIconW(NIM_DELETE, &mut nid);
            }
            self.tray_added = false;
        }
    }

    fn start_clean_all(&mut self, is_auto: bool) {
        if self.is_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        if is_auto {
            self.last_auto_clean = Instant::now();
        }
        self.set_temp_status(
            if is_auto { "Auto cleaning..." } else { "Cleaning..." }.to_string(),
            10,
        );

        let hwnd = self.hwnd;
        let avail_before = self.stats.avail_bytes;
        thread::spawn(move || {
            let steps = empty_all();
            let ok_count = steps.iter().filter(|s| s.result.is_ok()).count();
            let after = get_memory_stats();
            let delta_mb = (after.avail_bytes as i64 - avail_before as i64) / (1024 * 1024);
            let res = Box::new(CleanResult {
                label: if is_auto { "Auto" } else { "Freed" }.to_string(),
                ok_count,
                total_steps: 5,
                delta_mb,
                is_auto,
            });
            unsafe {
                PostMessageW(hwnd, WM_APP_CLEAN_DONE, 0, Box::into_raw(res) as isize);
            }
        });
    }

    fn start_single(&mut self, name: &'static str, cmd: Option<i32>) {
        if self.is_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        self.set_temp_status(format!("{}...", name), 10);
        let hwnd = self.hwnd;
        let avail_before = self.stats.avail_bytes;
        thread::spawn(move || {
            let r = match cmd {
                Some(c) => run_memory_list_command(c),
                None => empty_system_working_set(),
            };
            let after = get_memory_stats();
            let delta_mb = (after.avail_bytes as i64 - avail_before as i64) / (1024 * 1024);
            let res = Box::new(CleanResult {
                label: name.to_string(),
                ok_count: if r.is_ok() { 1 } else { 0 },
                total_steps: 1,
                delta_mb,
                is_auto: false,
            });
            unsafe {
                PostMessageW(hwnd, WM_APP_CLEAN_DONE, 0, Box::into_raw(res) as isize);
            }
        });
    }
}

unsafe fn draw_round_rect(
    g: *mut c_void,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    fill_argb: Option<u32>,
    stroke_argb: Option<(u32, f32)>,
) {
    let mut path: *mut c_void = null_mut();
    if GdipCreatePath(0, &mut path) != 0 || path.is_null() {
        return;
    }
    let d = r * 2.0;
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);

    if let Some(col) = fill_argb {
        let mut brush: *mut c_void = null_mut();
        if GdipCreateSolidFill(col, &mut brush) == 0 && !brush.is_null() {
            GdipFillPath(g, brush, path);
            GdipDeleteBrush(brush);
        }
    }
    if let Some((col, width)) = stroke_argb {
        let mut pen: *mut c_void = null_mut();
        if GdipCreatePen1(col, width, 2, &mut pen) == 0 && !pen.is_null() {
            GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
        }
    }
    GdipDeletePath(path);
}

unsafe fn draw_text_rect(hdc: HDC, text: &str, mut rect: RECT, color: u32, size: i32, bold: bool, flags: u32) {
    let face = to_wide("Segoe UI");
    let font = CreateFontW(
        size, 0, 0, 0,
        if bold { FW_BOLD } else { FW_NORMAL },
        0, 0, 0, 1, 0, 0, CLEARTYPE_QUALITY, 0, face.as_ptr(),
    );
    let old_font = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    let wide = to_wide(text);
    DrawTextW(hdc, wide.as_ptr(), -1, &mut rect, flags);
    SelectObject(hdc, old_font);
    DeleteObject(font);
}

unsafe fn paint_widget(hwnd: HWND, state: &AppState) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc_screen = BeginPaint(hwnd, &mut ps);
    let hdc = CreateCompatibleDC(hdc_screen);
    let bmp = CreateCompatibleBitmap(hdc_screen, W, H);
    let old_bmp = SelectObject(hdc, bmp);

    let bg_brush = CreateSolidBrush(rgb(22, 24, 30));
    let full = RECT { left: 0, top: 0, right: W, bottom: H };
    FillRect(hdc, &full, bg_brush);
    DeleteObject(bg_brush);
    SetBkMode(hdc, TRANSPARENT);

    let mut g: *mut c_void = null_mut();
    if GdipCreateFromHDC(hdc, &mut g) == 0 && !g.is_null() {
        GdipSetSmoothingMode(g, SMOOTHING_MODE_ANTI_ALIAS);

        draw_round_rect(
            g, 1.0, 1.0, (W - 3) as f32, (H - 3) as f32, 13.0,
            None, Some((argb(255, 62, 68, 84), 1.5)),
        );

        let mut track_pen: *mut c_void = null_mut();
        if GdipCreatePen1(argb(255, 46, 50, 62), 6.5, 2, &mut track_pen) == 0 && !track_pen.is_null() {
            GdipDrawArc(g, track_pen, 15.0, 19.0, 66.0, 66.0, 0.0, 360.0);
            GdipDeletePen(track_pen);
        }

        let ring_col = if state.stats.load_pct >= 80 {
            argb(255, 245, 95, 95)
        } else if state.stats.load_pct >= 65 {
            argb(255, 245, 190, 70)
        } else {
            argb(255, 80, 215, 140)
        };
        let sweep = ((state.stats.load_pct as f32) / 100.0 * 360.0).min(360.0);
        if sweep > 0.0 {
            let mut arc_pen: *mut c_void = null_mut();
            if GdipCreatePen1(ring_col, 6.5, 2, &mut arc_pen) == 0 && !arc_pen.is_null() {
                GdipSetPenStartCap(arc_pen, LINE_CAP_ROUND);
                GdipSetPenEndCap(arc_pen, LINE_CAP_ROUND);
                GdipDrawArc(g, arc_pen, 15.0, 19.0, 66.0, 66.0, -90.0, sweep);
                GdipDeletePen(arc_pen);
            }
        }

        let clean_col = if state.is_busy.load(Ordering::SeqCst) {
            argb(255, 34, 84, 160)
        } else if state.hover == HoverTarget::Clean {
            argb(255, 66, 142, 255)
        } else {
            argb(255, 46, 125, 246)
        };
        draw_round_rect(g, 92.0, 72.0, 68.0, 26.0, 6.0, Some(clean_col), None);

        let auto_col = if state.auto_enabled {
            if state.hover == HoverTarget::Auto { argb(255, 45, 112, 78) } else { argb(255, 35, 90, 62) }
        } else if state.hover == HoverTarget::Auto {
            argb(255, 64, 70, 86)
        } else {
            argb(255, 48, 52, 64)
        };
        draw_round_rect(g, 164.0, 72.0, 62.0, 26.0, 6.0, Some(auto_col), None);

        GdipDeleteGraphics(g);
    }

    let pct_str = format!("{}%", state.stats.load_pct);
    draw_text_rect(
        hdc, &pct_str, RECT { left: 15, top: 19, right: 81, bottom: 85 },
        rgb(255, 255, 255), -17, true, DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    draw_text_rect(
        hdc, "RAM Monitor", RECT { left: 92, top: 8, right: 190, bottom: 26 },
        rgb(255, 255, 255), -13, true, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text_rect(
        hdc, "⋯", RECT_MENU,
        if state.hover == HoverTarget::Menu { rgb(255, 255, 255) } else { rgb(150, 158, 175) },
        -14, true, DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text_rect(
        hdc, "×", RECT_CLOSE,
        if state.hover == HoverTarget::Close { rgb(255, 105, 105) } else { rgb(150, 158, 175) },
        -15, true, DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let total_gb = state.stats.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let used_gb = state.stats.used_bytes() as f64 / (1024.0 * 1024.0 * 1024.0);
    let usage_str = format!("{:.1} / {:.1} GB used", used_gb, total_gb);
    draw_text_rect(
        hdc, &usage_str, RECT { left: 92, top: 29, right: 230, bottom: 46 },
        rgb(190, 198, 214), -11, false, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let show_temp = Instant::now() <= state.status_until && !state.status_text.is_empty();
    let status_line = if show_temp {
        state.status_text.clone()
    } else if state.auto_enabled {
        format!("Auto-clean @ {}%", state.auto_threshold)
    } else {
        "Auto-clean paused".to_string()
    };
    let status_col = if show_temp { rgb(120, 225, 175) } else { rgb(135, 144, 162) };
    draw_text_rect(
        hdc, &status_line, RECT { left: 92, top: 47, right: 230, bottom: 64 },
        status_col, -11, false, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let clean_label = if state.is_busy.load(Ordering::SeqCst) { "..." } else { "Clean 5x" };
    draw_text_rect(
        hdc, clean_label, RECT_CLEAN, rgb(255, 255, 255), -11, true,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    let auto_label = if state.auto_enabled {
        format!("Auto {}%", state.auto_threshold)
    } else {
        "Auto Off".to_string()
    };
    draw_text_rect(
        hdc, &auto_label, RECT_AUTO,
        if state.auto_enabled { rgb(165, 245, 195) } else { rgb(170, 178, 192) },
        -11, true, DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    BitBlt(hdc_screen, 0, 0, W, H, hdc, 0, 0, SRCCOPY);
    SelectObject(hdc, old_bmp);
    DeleteObject(bmp);
    DeleteDC(hdc);
    EndPaint(hwnd, &ps);
}

unsafe fn show_context_menu(hwnd: HWND, state: &AppState) {
    let menu = CreatePopupMenu();
    let sub_auto = CreatePopupMenu();
    let sub_single = CreatePopupMenu();

    let s_clean = to_wide("Empty All 5 Sections Now");
    AppendMenuW(menu, MF_STRING, CMD_CLEAN_ALL, s_clean.as_ptr());

    for &(pct, id) in &[
        (70, CMD_AUTO_70),
        (75, CMD_AUTO_75),
        (80, CMD_AUTO_80),
        (85, CMD_AUTO_85),
        (90, CMD_AUTO_90),
    ] {
        let lbl = to_wide(&format!("{}%", pct));
        let flags = MF_STRING | if state.auto_enabled && state.auto_threshold == pct { MF_CHECKED } else { 0 };
        AppendMenuW(sub_auto, flags, id, lbl.as_ptr());
    }
    AppendMenuW(sub_auto, MF_SEPARATOR, 0, null());
    let lbl_off = to_wide("Off");
    AppendMenuW(
        sub_auto,
        MF_STRING | if !state.auto_enabled { MF_CHECKED } else { 0 },
        CMD_AUTO_OFF,
        lbl_off.as_ptr(),
    );
    let s_auto = to_wide("Auto-Clean Threshold");
    AppendMenuW(menu, MF_POPUP, sub_auto as usize, s_auto.as_ptr());

    for &(label, id) in &[
        ("Empty Working Sets", CMD_SINGLE_1),
        ("Empty System Working Set", CMD_SINGLE_2),
        ("Empty Modified Page List", CMD_SINGLE_3),
        ("Empty Standby List", CMD_SINGLE_4),
        ("Empty Priority 0 Standby List", CMD_SINGLE_5),
    ] {
        let lbl = to_wide(label);
        AppendMenuW(sub_single, MF_STRING, id, lbl.as_ptr());
    }
    let s_single = to_wide("Run Individual Section");
    AppendMenuW(menu, MF_POPUP, sub_single as usize, s_single.as_ptr());

    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    if IsWindowVisible(hwnd) != 0 {
        let s_hide = to_wide("Hide to Tray");
        AppendMenuW(menu, MF_STRING, CMD_HIDE_TRAY, s_hide.as_ptr());
    } else {
        let s_show = to_wide("Show Widget");
        AppendMenuW(menu, MF_STRING, CMD_SHOW_WIDGET, s_show.as_ptr());
    }
    let s_exit = to_wide("Exit");
    AppendMenuW(menu, MF_STRING, CMD_EXIT, s_exit.as_ptr());

    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, null());
    DestroyMenu(menu);

    if cmd != 0 {
        SendMessageW(hwnd, WM_COMMAND, cmd as usize, 0);
    }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w_param: usize, l_param: isize) -> isize {
    unsafe {
        if msg == WM_CREATE {
            let state = Box::new(AppState::new(hwnd));
            let ptr = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
            (*ptr).update_tray();
            SetTimer(hwnd, TIMER_POLL_ID, 1500, 0);
            return 0;
        }

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, w_param, l_param);
        }
        let state = &mut *ptr;

        match msg {
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                paint_widget(hwnd, state);
                0
            }
            WM_TIMER => {
                if w_param == TIMER_POLL_ID {
                    state.stats = get_memory_stats();
                    state.update_tray();
                    InvalidateRect(hwnd, null(), 0);
                    if state.auto_enabled
                        && !state.is_busy.load(Ordering::SeqCst)
                        && state.stats.load_pct >= state.auto_threshold
                        && state.last_auto_clean.elapsed() >= Duration::from_secs(COOLDOWN_SECS)
                    {
                        state.start_clean_all(true);
                    }
                }
                0
            }
            WM_MOUSEMOVE => {
                let x = (l_param & 0xFFFF) as i16 as i32;
                let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
                let new_hover = if pt_in_rect(x, y, &RECT_MENU) {
                    HoverTarget::Menu
                } else if pt_in_rect(x, y, &RECT_CLOSE) {
                    HoverTarget::Close
                } else if pt_in_rect(x, y, &RECT_CLEAN) {
                    HoverTarget::Clean
                } else if pt_in_rect(x, y, &RECT_AUTO) {
                    HoverTarget::Auto
                } else {
                    HoverTarget::None
                };
                if new_hover != state.hover {
                    state.hover = new_hover;
                    let cur = LoadCursorW(0, if new_hover == HoverTarget::None { IDC_ARROW } else { IDC_HAND });
                    SetCursor(cur);
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_LBUTTONDOWN => {
                let x = (l_param & 0xFFFF) as i16 as i32;
                let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
                if pt_in_rect(x, y, &RECT_CLOSE) {
                    DestroyWindow(hwnd);
                } else if pt_in_rect(x, y, &RECT_MENU) {
                    show_context_menu(hwnd, state);
                } else if pt_in_rect(x, y, &RECT_CLEAN) {
                    state.start_clean_all(false);
                } else if pt_in_rect(x, y, &RECT_AUTO) {
                    state.auto_enabled = !state.auto_enabled;
                    let msg = if state.auto_enabled {
                        format!("Auto >= {}%", state.auto_threshold)
                    } else {
                        "Auto Off".to_string()
                    };
                    state.set_temp_status(msg, 3);
                    state.update_tray();
                } else {
                    ReleaseCapture();
                    SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, 0);
                }
                0
            }
            WM_RBUTTONUP => {
                show_context_menu(hwnd, state);
                0
            }
            WM_APP_TRAY => {
                let ev = (l_param & 0xFFFF) as u32;
                if ev == WM_LBUTTONDBLCLK {
                    ShowWindow(hwnd, SW_SHOW);
                    SetForegroundWindow(hwnd);
                } else if ev == WM_RBUTTONUP {
                    show_context_menu(hwnd, state);
                }
                0
            }
            WM_COMMAND => {
                match w_param & 0xFFFF {
                    CMD_CLEAN_ALL => state.start_clean_all(false),
                    CMD_AUTO_OFF => {
                        state.auto_enabled = false;
                        state.set_temp_status("Auto Off".to_string(), 3);
                        state.update_tray();
                    }
                    id @ (CMD_AUTO_70 | CMD_AUTO_75 | CMD_AUTO_80 | CMD_AUTO_85 | CMD_AUTO_90) => {
                        state.auto_threshold = (id - 1000) as u32;
                        state.auto_enabled = true;
                        state.set_temp_status(format!("Auto >= {}%", state.auto_threshold), 3);
                        state.update_tray();
                    }
                    CMD_SINGLE_1 => state.start_single("Working Sets", Some(MEMORY_EMPTY_WORKING_SETS)),
                    CMD_SINGLE_2 => state.start_single("Sys Working Set", None),
                    CMD_SINGLE_3 => state.start_single("Modified List", Some(MEMORY_FLUSH_MODIFIED_LIST)),
                    CMD_SINGLE_4 => state.start_single("Standby List", Some(MEMORY_PURGE_STANDBY_LIST)),
                    CMD_SINGLE_5 => state.start_single("P0 Standby", Some(MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST)),
                    CMD_HIDE_TRAY => { ShowWindow(hwnd, SW_HIDE); }
                    CMD_SHOW_WIDGET => {
                        ShowWindow(hwnd, SW_SHOW);
                        SetForegroundWindow(hwnd);
                    }
                    CMD_EXIT => { DestroyWindow(hwnd); }
                    _ => {}
                }
                0
            }
            WM_APP_CLEAN_DONE => {
                let res = Box::from_raw(l_param as *mut CleanResult);
                state.is_busy.store(false, Ordering::SeqCst);
                state.stats = get_memory_stats();
                state.update_tray();
                let msg = if res.total_steps > 1 {
                    format!(
                        "{}: {:+} MB ({}/{})",
                        res.label, res.delta_mb, res.ok_count, res.total_steps
                    )
                } else if res.ok_count == 1 {
                    format!("{}: {:+} MB", res.label, res.delta_mb)
                } else {
                    format!("Err: {}", res.label)
                };
                state.set_temp_status(msg, if res.is_auto { 6 } else { 5 });
                0
            }
            WM_DESTROY => {
                KillTimer(hwnd, TIMER_POLL_ID);
                state.remove_tray();
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }
}

fn main() {
    unsafe {
        let mut gdi_token: usize = 0;
        let gdi_input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        GdiplusStartup(&mut gdi_token, &gdi_input, null_mut());

        let h_inst = GetModuleHandleW(null());
        let cls_name = to_wide("RamCleanerWidgetClass");
        let title = to_wide("RAM Cleaner");

        let wc = WNDCLASSEXW {
            cb_size: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfn_wnd_proc: wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: LoadIconW(0, IDI_APPLICATION),
            h_cursor: LoadCursorW(0, IDC_ARROW),
            hbr_background: 0,
            lpsz_menu_name: null(),
            lpsz_class_name: cls_name.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExW(&wc);

        let mut wa = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as *mut c_void, 0);
        let x = wa.right - W - 18;
        let y = wa.bottom - H - 18;

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            x, y, W, H,
            0, 0, h_inst, null_mut(),
        );

        let rgn = CreateRoundRectRgn(0, 0, W + 1, H + 1, 28, 28);
        SetWindowRgn(hwnd, rgn, 1);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if gdi_token != 0 {
            GdiplusShutdown(gdi_token);
        }
    }
}
