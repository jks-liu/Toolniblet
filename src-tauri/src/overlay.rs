use crate::settings::Settings;
use std::{io, ptr};
use windows_sys::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::{
            Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::*,
        },
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
    w,
};

const CLASS: *const u16 = w!("Toolniblet.Border");

pub fn register_class(instance: HINSTANCE) -> io::Result<()> {
    let class = WNDCLASSW {
        hInstance: instance,
        lpfnWndProc: Some(window_proc),
        lpszClassName: CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Rect(i32, i32, i32, i32);

impl Rect {
    fn width(self) -> i32 {
        self.2 - self.0
    }
    fn height(self) -> i32 {
        self.3 - self.1
    }

    fn inset(self, amount: i32) -> Self {
        Self(
            self.0 + amount,
            self.1 + amount,
            self.2 - amount,
            self.3 - amount,
        )
    }

    fn intersection(self, other: Self) -> Self {
        Self(
            self.0.max(other.0),
            self.1.max(other.1),
            self.2.min(other.2),
            self.3.min(other.3),
        )
    }

    fn union(self, other: Self) -> Self {
        Self(
            self.0.min(other.0),
            self.1.min(other.1),
            self.2.max(other.2),
            self.3.max(other.3),
        )
    }

    fn relative_to(self, origin: Self) -> Self {
        Self(
            self.0 - origin.0,
            self.1 - origin.1,
            self.2 - origin.0,
            self.3 - origin.1,
        )
    }

    fn contains(self, point: POINT) -> bool {
        (self.0..self.2).contains(&point.x) && (self.1..self.3).contains(&point.y)
    }
}

impl From<RECT> for Rect {
    fn from(value: RECT) -> Self {
        Self(value.left, value.top, value.right, value.bottom)
    }
}

impl From<Rect> for RECT {
    fn from(Rect(left, top, right, bottom): Rect) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Layout {
    frame: Rect,
    border: i32,
    label: Option<Rect>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    fn preference(self) -> [Self; 4] {
        use Corner::*;
        match self {
            TopLeft => [TopLeft, TopRight, BottomLeft, BottomRight],
            TopRight => [TopRight, TopLeft, BottomRight, BottomLeft],
            BottomLeft => [BottomLeft, BottomRight, TopLeft, TopRight],
            BottomRight => [BottomRight, BottomLeft, TopRight, TopLeft],
        }
    }

    fn place(self, area: Rect, width: i32, height: i32) -> Rect {
        let left = match self {
            Self::TopLeft | Self::BottomLeft => area.0,
            Self::TopRight | Self::BottomRight => area.2 - width,
        };
        let top = match self {
            Self::TopLeft | Self::TopRight => area.1,
            Self::BottomLeft | Self::BottomRight => area.3 - height,
        };
        Rect(left, top, left + width, top + height)
    }
}

#[derive(Clone, Copy)]
struct LabelSize {
    width: i32,
    height: i32,
    min_width: i32,
}

struct Paint {
    layout: Option<Layout>,
    color: Option<[u8; 3]>,
    title: Vec<u16>,
    font: HFONT,
    dpi: u32,
    text_width: i32,
}

pub struct Overlay {
    hwnd: HWND,
    paint: Box<Paint>,
    bounds: Option<Rect>,
    inside_corner: Corner,
}

impl Overlay {
    pub fn new(instance: HINSTANCE, target: HWND) -> io::Result<Self> {
        let Rect(x, y, _, _) = bounds(target).unwrap_or(Rect(0, 0, 0, 0));
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                CLASS,
                w!(""),
                WS_POPUP,
                x,
                y,
                1,
                1,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        if unsafe { SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA) } == 0 {
            let error = io::Error::last_os_error();
            unsafe { DestroyWindow(hwnd) };
            return Err(error);
        }
        let mut paint = Box::new(Paint {
            layout: None,
            color: None,
            title: Vec::new(),
            font: ptr::null_mut(),
            dpi: 0,
            text_width: 0,
        });
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *paint as *mut Paint) as isize) };
        Ok(Self {
            hwnd,
            paint,
            bounds: None,
            inside_corner: Corner::default(),
        })
    }

    pub fn hide(&mut self) {
        if unsafe { IsWindowVisible(self.hwnd) } != 0 {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }

    pub fn sync(
        &mut self,
        target: HWND,
        title: &[u16],
        settings: &Settings,
        cursor: Option<POINT>,
    ) {
        let Some(frame) = bounds(target) else {
            self.hide();
            return;
        };
        let monitor = unsafe { MonitorFromRect(&frame.into(), MONITOR_DEFAULTTONULL) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if monitor.is_null() || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            self.hide();
            return;
        }
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let text_changed = self.paint.dpi != dpi || self.paint.title != title;
        if text_changed {
            self.update_text(title, dpi);
        }
        let border = scale(settings.border_width as i32, dpi)
            .min((frame.width().min(frame.height()) / 2).max(1));
        let width = self.paint.text_width + scale(18, dpi);
        let size = LabelSize {
            width,
            height: scale(25, dpi),
            min_width: width.min(scale(60, dpi)),
        };
        let area = Rect::from(info.rcWork);
        let external = if unsafe { IsZoomed(target) } == 0 {
            outside_label(frame, area, size)
        } else {
            None
        };
        let label = if external.is_some() {
            self.inside_corner = Corner::default();
            external
        } else {
            self.inner_label(target, frame.inset(border).intersection(area), size, cursor)
        };
        let canvas = label.map_or(frame, |label| frame.union(label));
        let layout = Layout {
            frame: frame.relative_to(canvas),
            border,
            label: label.map(|label| label.relative_to(canvas)),
        };
        let color = if settings.rainbow {
            None
        } else {
            settings.rgb()
        };
        let geometry_changed = self.paint.layout != Some(layout);
        let redraw = geometry_changed || self.paint.color != color || text_changed;
        self.paint.layout = Some(layout);
        self.paint.color = color;
        if geometry_changed {
            self.update_region(layout);
        }
        self.position(target, canvas);
        if redraw {
            unsafe { InvalidateRect(self.hwnd, ptr::null(), 0) };
        }
    }

    fn inner_label(
        &mut self,
        target: HWND,
        area: Rect,
        size: LabelSize,
        cursor: Option<POINT>,
    ) -> Option<Rect> {
        let current = inside_label(area, size, self.inside_corner, None)?.1;
        let hovered = cursor.filter(|point| {
            if !current.contains(*point) {
                return false;
            }
            // The overlay is transparent to input. Check the underlying window for occlusion.
            let hit = unsafe { WindowFromPoint(*point) };
            hit == self.hwnd || unsafe { GetAncestor(hit, GA_ROOT) } == target
        });
        let (corner, label) = inside_label(area, size, self.inside_corner, hovered)?;
        self.inside_corner = corner;
        Some(label)
    }

    fn update_text(&mut self, title: &[u16], dpi: u32) {
        if self.paint.dpi != dpi {
            unsafe { DeleteObject(self.paint.font) };
            self.paint.font = unsafe {
                CreateFontW(
                    -scale(13, dpi),
                    0,
                    0,
                    0,
                    FW_SEMIBOLD as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    0,
                    0,
                    ANTIALIASED_QUALITY as u32,
                    0,
                    w!("Segoe UI"),
                )
            };
            self.paint.dpi = dpi;
        }
        self.paint.title = title.to_vec();
        let mut size = SIZE::default();
        unsafe {
            let dc = GetDC(self.hwnd);
            if !dc.is_null() {
                let previous = SelectObject(dc, self.paint.font);
                GetTextExtentPoint32W(dc, title.as_ptr(), title.len() as i32, &mut size);
                SelectObject(dc, previous);
                ReleaseDC(self.hwnd, dc);
            }
        }
        self.paint.text_width = size.cx;
    }

    fn update_region(&self, layout: Layout) {
        let Rect(left, top, right, bottom) = layout.frame;
        let inner_bounds = layout.frame.inset(layout.border);
        unsafe {
            let outer = CreateRectRgn(left, top, right, bottom);
            if outer.is_null() {
                return;
            }
            if inner_bounds.width() > 0 && inner_bounds.height() > 0 {
                let Rect(left, top, right, bottom) = inner_bounds;
                let inner = CreateRectRgn(left, top, right, bottom);
                if !inner.is_null() {
                    CombineRgn(outer, outer, inner, RGN_DIFF);
                    DeleteObject(inner);
                }
            }
            if let Some(Rect(left, top, right, bottom)) = layout.label {
                let label = CreateRectRgn(left, top, right, bottom);
                if !label.is_null() {
                    CombineRgn(outer, outer, label, RGN_OR);
                    DeleteObject(label);
                }
            }
            if SetWindowRgn(self.hwnd, outer, 1) == 0 {
                DeleteObject(outer);
            }
        }
    }

    fn position(&mut self, target: HWND, canvas: Rect) {
        unsafe {
            let topmost = is_topmost(target);
            if !topmost && is_topmost(self.hwnd) {
                SetWindowPos(
                    self.hwnd,
                    HWND_NOTOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            let ordered =
                GetWindow(self.hwnd, GW_HWNDNEXT) == target && is_topmost(self.hwnd) == topmost;
            let mut flags = SWP_NOACTIVATE;
            if self.bounds == Some(canvas) {
                flags |= SWP_NOMOVE | SWP_NOSIZE;
            }
            if IsWindowVisible(self.hwnd) == 0 {
                flags |= SWP_SHOWWINDOW;
            }
            if ordered {
                flags |= SWP_NOZORDER;
            }
            if flags == (SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER) {
                return;
            }

            // Place the overlay directly above its target in the same topmost band.
            let mut previous = GetWindow(target, GW_HWNDPREV);
            if previous == self.hwnd {
                previous = GetWindow(previous, GW_HWNDPREV);
            }
            let insert_after = if previous.is_null() || is_topmost(previous) != topmost {
                if topmost { HWND_TOPMOST } else { HWND_TOP }
            } else {
                previous
            };
            if SetWindowPos(
                self.hwnd,
                insert_after,
                canvas.0,
                canvas.1,
                canvas.width(),
                canvas.height(),
                flags,
            ) != 0
            {
                self.bounds = Some(canvas);
            }
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            DestroyWindow(self.hwnd);
            DeleteObject(self.paint.font);
        }
    }
}

fn is_topmost(hwnd: HWND) -> bool {
    (unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST) != 0
}

fn bounds(target: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    let dwm = unsafe {
        DwmGetWindowAttribute(
            target,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
    };
    if dwm < 0 && unsafe { GetWindowRect(target, &mut rect) } == 0 {
        return None;
    }
    let rect = Rect::from(rect);
    (rect.width() > 0 && rect.height() > 0).then_some(rect)
}

fn outside_label(frame: Rect, area: Rect, size: LabelSize) -> Option<Rect> {
    if area.width() < size.min_width || area.height() < size.height {
        return None;
    }
    let horizontal = |top| {
        let left = frame.0.clamp(area.0, area.2 - size.min_width);
        let right = (left + size.width).min(area.2);
        (top >= area.1 && top + size.height <= area.3 && left < frame.2 && right > frame.0)
            .then_some(Rect(left, top, right, top + size.height))
    };
    let side_top = frame.1.clamp(area.1, area.3 - size.height);
    let sides = [
        Rect(
            frame.2,
            side_top,
            (frame.2 + size.width).min(area.2),
            side_top + size.height,
        ),
        Rect(
            (frame.0 - size.width).max(area.0),
            side_top,
            frame.0,
            side_top + size.height,
        ),
    ];
    let side = sides
        .into_iter()
        .filter(|label| label.width() >= size.min_width && label.intersection(area) == *label)
        .max_by_key(|label| label.width());

    horizontal(frame.1 - size.height)
        .or_else(|| side.filter(|label| label.width() == size.width))
        .or_else(|| horizontal(frame.3))
        .or(side)
}

fn inside_label(
    area: Rect,
    size: LabelSize,
    corner: Corner,
    cursor: Option<POINT>,
) -> Option<(Corner, Rect)> {
    let width = size.width.min(area.width());
    let height = size.height.min(area.height());
    if width <= 0 || height < size.height / 2 {
        return None;
    }
    corner.preference().into_iter().find_map(|corner| {
        let label = corner.place(area, width, height);
        (!cursor.is_some_and(|point| label.contains(point))).then_some((corner, label))
    })
}

fn scale(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut paint_struct = PAINTSTRUCT::default();
            unsafe {
                let dc = BeginPaint(hwnd, &mut paint_struct);
                let paint = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Paint;
                if let Some(paint) = paint.as_ref() {
                    draw(dc, paint);
                }
                EndPaint(hwnd, &paint_struct);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn draw(dc: HDC, paint: &Paint) {
    let Some(Layout {
        frame,
        border,
        label,
    }) = paint.layout
    else {
        return;
    };
    let brush = unsafe { GetStockObject(DC_BRUSH) };
    if let Some(color) = paint.color {
        fill(dc, brush, frame, color);
    } else {
        let Rect(left, top, right, bottom) = frame;
        let (width, height) = (frame.width(), frame.height());
        let perimeter = (width + height) * 2;
        let edges = [
            (width, 0),
            (height, width),
            (width, width + height),
            (height, width * 2 + height),
        ];
        for (edge, (length, offset)) in edges.into_iter().enumerate() {
            let steps = length.clamp(1, 96);
            for step in 0..steps {
                let start = step * length / steps;
                let end = (step + 1) * length / steps;
                let stripe = match edge {
                    0 => Rect(left + start, top, left + end, top + border),
                    1 => Rect(right - border, top + start, right, top + end),
                    2 => Rect(right - end, bottom - border, right - start, bottom),
                    _ => Rect(left, bottom - end, left + border, bottom - start),
                };
                fill(dc, brush, stripe, rainbow(offset + start, perimeter));
            }
        }
    }
    if let Some(label) = label {
        fill(dc, brush, label, [23, 31, 28]);
        let pad = scale(9, paint.dpi).min((label.width() / 4).max(1));
        let mut text = Rect(label.0 + pad, label.1, label.2 - pad, label.3).into();
        unsafe {
            let previous = SelectObject(dc, paint.font);
            SetTextColor(dc, rgb([250, 250, 245]));
            SetBkMode(dc, TRANSPARENT as i32);
            DrawTextW(
                dc,
                paint.title.as_ptr(),
                paint.title.len() as i32,
                &mut text,
                DT_END_ELLIPSIS | DT_NOPREFIX | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(dc, previous);
        }
    }
}

fn fill(dc: HDC, brush: HBRUSH, rect: Rect, color: [u8; 3]) {
    unsafe {
        SetDCBrushColor(dc, rgb(color));
        FillRect(dc, &rect.into(), brush);
    }
}

fn rgb([red, green, blue]: [u8; 3]) -> COLORREF {
    u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16)
}

fn rainbow(position: i32, perimeter: i32) -> [u8; 3] {
    const STOPS: [[u8; 3]; 7] = [
        [244, 94, 98],
        [251, 165, 73],
        [245, 211, 78],
        [94, 209, 139],
        [83, 179, 247],
        [167, 119, 242],
        [244, 94, 98],
    ];
    let coordinate = position * 6;
    let index = (coordinate / perimeter) as usize;
    let fraction = coordinate % perimeter;
    std::array::from_fn(|channel| {
        let start = i32::from(STOPS[index][channel]);
        let end = i32::from(STOPS[index + 1][channel]);
        (start + (end - start) * fraction / perimeter) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL: LabelSize = LabelSize {
        width: 120,
        height: 25,
        min_width: 60,
    };

    #[test]
    fn outside_title_prefers_above_and_stays_on_its_monitor() {
        let monitor = Rect(-1920, -80, 0, 1000);
        assert_eq!(
            outside_label(Rect(-2000, 100, -600, 600), monitor, LABEL),
            Some(Rect(-1920, 75, -1800, 100))
        );
        assert_eq!(
            outside_label(Rect(-2000, -130, -600, 600), monitor, LABEL),
            Some(Rect(-600, -80, -480, -55))
        );
        assert_eq!(
            outside_label(Rect(-1920, -80, 0, 600), monitor, LABEL),
            Some(Rect(-1920, 600, -1800, 625))
        );
        assert_eq!(outside_label(monitor, monitor, LABEL), None);
    }

    #[test]
    fn inside_title_moves_to_an_uncovered_corner_and_stays_there() {
        let area = Rect(-980, 4, -4, 496);
        let cursor = POINT { x: -965, y: 10 };
        assert_eq!(
            inside_label(area, LABEL, Corner::TopLeft, None),
            Some((Corner::TopLeft, Rect(-980, 4, -860, 29)))
        );
        let moved = inside_label(area, LABEL, Corner::TopLeft, Some(cursor)).unwrap();
        assert_eq!(moved, (Corner::TopRight, Rect(-124, 4, -4, 29)));
        assert_eq!(inside_label(area, LABEL, moved.0, None), Some(moved));

        let narrow = Rect(0, 0, 100, 300);
        assert_eq!(
            inside_label(narrow, LABEL, Corner::TopLeft, Some(POINT { x: 55, y: 12 })),
            Some((Corner::BottomLeft, Rect(0, 275, 100, 300)))
        );
        assert_eq!(
            inside_label(Rect(4, 4, 4, 6), LABEL, Corner::TopLeft, None),
            None
        );
    }
}
