use std::{
    io, ptr,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CreatePen, CreateRoundRectRgn, DC_BRUSH, DeleteObject, EndPaint, FillRect,
            GetMonitorInfoW, GetStockObject, LineTo, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromPoint, MoveToEx, NULL_BRUSH, PAINTSTRUCT, PS_SOLID, RoundRect, SelectObject,
            SetDCBrushColor, SetWindowRgn,
        },
        System::{
            DataExchange::{
                AddClipboardFormatListener, IsClipboardFormatAvailable,
                RemoveClipboardFormatListener,
            },
            Ole::CF_UNICODETEXT,
        },
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
    w,
};

const CLASS: *const u16 = w!("Toolniblet.ClipboardPopup");
pub const TIMER: usize = 2;
const VISIBLE_FOR: Duration = Duration::from_secs(3);
const FADE_FOR: Duration = Duration::from_millis(220);

pub struct ClipPopup {
    hwnd: HWND,
    host: HWND,
    shown: Option<Instant>,
    fade_started: Option<Instant>,
    area: RECT,
    margin: i32,
}

impl ClipPopup {
    pub fn new(instance: HINSTANCE, host: HWND) -> io::Result<Self> {
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(window_proc),
            lpszClassName: CLASS,
            hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_HAND) },
            ..Default::default()
        };
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                CLASS,
                w!("ClipMarkFlow"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        let popup = Self {
            hwnd,
            host,
            shown: None,
            fade_started: None,
            area: RECT::default(),
            margin: 0,
        };
        if unsafe { AddClipboardFormatListener(host) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(popup)
    }

    pub fn clipboard_changed(&mut self) {
        self.hide();
        if !has_text() {
            return;
        }
        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) } == 0 {
            return;
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe {
            GetMonitorInfoW(
                MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST),
                &mut info,
            )
        } == 0
        {
            return;
        }
        unsafe {
            // Move the hidden HWND to the cursor's monitor before reading its DPI.
            SetWindowPos(
                self.hwnd,
                ptr::null_mut(),
                cursor.x,
                cursor.y,
                1,
                1,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32;
        let size = 36 * dpi / 96;
        self.area = popup_bounds(cursor, info.rcWork, size, 12 * dpi / 96);
        self.margin = 72 * dpi / 96;
        unsafe {
            let corner = 11 * dpi / 96;
            let region = CreateRoundRectRgn(0, 0, size + 1, size + 1, corner, corner);
            if !region.is_null() && SetWindowRgn(self.hwnd, region, 1) == 0 {
                DeleteObject(region);
            }
            if SetLayeredWindowAttributes(self.hwnd, 0, 255, LWA_ALPHA) == 0
                || SetTimer(self.host, TIMER, 20, None) == 0
            {
                return;
            }
            if SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                self.area.left,
                self.area.top,
                size,
                size,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) == 0
            {
                KillTimer(self.host, TIMER);
                return;
            }
        }
        self.shown = Some(Instant::now());
    }

    pub fn tick(&mut self) {
        let Some(shown) = self.shown else { return };
        let now = Instant::now();
        if self.fade_started.is_none() {
            let mut cursor = POINT::default();
            let away = unsafe { GetCursorPos(&mut cursor) } != 0
                && (cursor.x < self.area.left - self.margin
                    || cursor.x >= self.area.right + self.margin
                    || cursor.y < self.area.top - self.margin
                    || cursor.y >= self.area.bottom + self.margin);
            if now.duration_since(shown) >= VISIBLE_FOR || away {
                self.fade_started = Some(now);
            }
        }
        if let Some(start) = self.fade_started {
            let elapsed = now.duration_since(start);
            if elapsed >= FADE_FOR {
                self.hide();
            } else {
                let alpha = 255 - (255 * elapsed.as_millis() / FADE_FOR.as_millis()) as u8;
                unsafe { SetLayeredWindowAttributes(self.hwnd, 0, alpha, LWA_ALPHA) };
            }
        }
    }

    pub fn clicked(&mut self, hwnd: HWND, message: u32) -> bool {
        if hwnd == self.hwnd && message == WM_LBUTTONUP && self.shown.is_some() {
            self.hide();
            return true;
        }
        false
    }

    pub fn hide(&mut self) {
        self.fade_started = None;
        if self.shown.take().is_some() {
            unsafe {
                KillTimer(self.host, TIMER);
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

impl Drop for ClipPopup {
    fn drop(&mut self) {
        self.hide();
        unsafe {
            RemoveClipboardFormatListener(self.host);
            DestroyWindow(self.hwnd);
        }
    }
}

pub fn has_text() -> bool {
    unsafe { IsClipboardFormatAvailable(u32::from(CF_UNICODETEXT)) != 0 }
}

fn popup_bounds(cursor: POINT, work: RECT, size: i32, gap: i32) -> RECT {
    let axis = |point: i32, start: i32, end: i32| {
        let after = point + gap;
        let before = point - gap - size;
        let position = if after + size <= end { after } else { before };
        position.clamp(start, (end - size).max(start))
    };
    let left = axis(cursor.x, work.left, work.right);
    let top = axis(cursor.y, work.top, work.bottom);
    RECT {
        left,
        top,
        right: left + size,
        bottom: top + size,
    }
}

extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let mut bounds = RECT::default();
            unsafe {
                let dc = BeginPaint(hwnd, &mut paint);
                GetClientRect(hwnd, &mut bounds);
                SetDCBrushColor(dc, 0x003d4d21);
                FillRect(dc, &bounds, GetStockObject(DC_BRUSH));
                let scale = |value| value * bounds.right / 36;
                let pen = CreatePen(PS_SOLID, scale(2).max(1), 0x00eaf6fa);
                if !pen.is_null() {
                    let old_pen = SelectObject(dc, pen);
                    let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
                    RoundRect(
                        dc,
                        scale(10),
                        scale(9),
                        scale(26),
                        scale(28),
                        scale(4),
                        scale(4),
                    );
                    RoundRect(
                        dc,
                        scale(14),
                        scale(7),
                        scale(22),
                        scale(12),
                        scale(3),
                        scale(3),
                    );
                    for y in [17, 22] {
                        MoveToEx(dc, scale(14), scale(y), ptr::null_mut());
                        LineTo(dc, scale(22), scale(y));
                    }
                    SelectObject(dc, old_brush);
                    SelectObject(dc, old_pen);
                    DeleteObject(pen);
                }
                EndPaint(hwnd, &paint);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}
