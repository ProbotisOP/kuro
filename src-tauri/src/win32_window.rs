use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateRectRgn, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, SetWindowRgn,
    MONITORINFO, MONITOR_DEFAULTTOPRIMARY, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, IsWindowVisible,
    SetForegroundWindow, SetWindowLongW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST,
};

#[derive(Debug, Clone, Copy)]
pub struct HitRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct WindowController {
    pub hwnd: AtomicIsize,
    pub prev_hwnd: AtomicIsize,
    pub scale_milli: AtomicI32,
    pub align_mode: AtomicI32, // 0 = Center, 1 = Right, 2 = Left
    pub click_through: AtomicBool,
    pub typing_active: AtomicBool,
    pub hit_rect: Mutex<HitRect>,
}

impl WindowController {
    pub fn new() -> Self {
        Self {
            hwnd: AtomicIsize::new(0),
            prev_hwnd: AtomicIsize::new(0),
            scale_milli: AtomicI32::new(1000),
            align_mode: AtomicI32::new(0),
            click_through: AtomicBool::new(true),
            typing_active: AtomicBool::new(false),
            hit_rect: Mutex::new(HitRect {
                x: 280,
                y: 0,
                w: 160,
                h: 36,
            }),
        }
    }

    pub fn set_align(&self, align: i32) {
        self.align_mode.store(align, Ordering::SeqCst);
        self.recenter_primary();
    }

    pub fn init_hwnd(&self, raw: isize, scale: f64) {
        self.hwnd.store(raw, Ordering::SeqCst);
        self.scale_milli
            .store((scale * 1000.0).round() as i32, Ordering::SeqCst);
        unsafe {
            let hwnd = HWND(raw as *mut _);
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let target = ex
                | WS_EX_TOPMOST.0 as i32
                | WS_EX_TOOLWINDOW.0 as i32
                | WS_EX_NOACTIVATE.0 as i32;
            SetWindowLongW(hwnd, GWL_EXSTYLE, target);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        self.recenter_primary();
    }

    pub fn recenter_primary(&self) {
        let raw = self.hwnd.load(Ordering::SeqCst);
        if raw == 0 {
            return;
        }
        unsafe {
            let hwnd = HWND(raw as *mut _);
            let mut wr = RECT::default();
            if GetWindowRect(hwnd, &mut wr).is_err() {
                return;
            }
            let phys_w = (wr.right - wr.left).max(1);
            let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let r = mi.rcMonitor;
                let sw = r.right - r.left;
                let x = match self.align_mode.load(Ordering::SeqCst) {
                    1 => (r.right - phys_w).max(r.left), // Top-Right (empty titlebar zone)
                    2 => r.left,                         // Top-Left
                    _ => r.left + (sw - phys_w) / 2,     // Top-Center
                };
                let y = r.top;
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    pub fn update_scale(&self, scale: f64) {
        self.scale_milli
            .store((scale * 1000.0).round() as i32, Ordering::SeqCst);
        self.recenter_primary();
    }

    pub fn set_hit_rect(&self, x: i32, y: i32, w: i32, h: i32) {
        let changed = if let Ok(mut guard) = self.hit_rect.lock() {
            let prev = *guard;
            *guard = HitRect { x, y, w, h };
            prev.x != x || prev.y != y || prev.w != w || prev.h != h
        } else {
            false
        };
        if changed {
            self.apply_window_rgn(x, y, w, h);
        }
    }

    pub fn apply_window_rgn(&self, x: i32, y: i32, w: i32, h: i32) {
        let raw = self.hwnd.load(Ordering::SeqCst);
        if raw == 0 {
            return;
        }
        let scale = self.scale_milli.load(Ordering::SeqCst) as f64 / 1000.0;
        let px0 = (x as f64 * scale).floor() as i32;
        let py0 = (y as f64 * scale).floor() as i32;
        let px1 = ((x + w) as f64 * scale).ceil() as i32;
        let py1 = ((y + h) as f64 * scale).ceil() as i32;
        unsafe {
            let rgn = CreateRectRgn(px0, py0, px1, py1);
            if !rgn.is_invalid() {
                // SetWindowRgn takes ownership of rgn; pixels outside are 100% click-through
                SetWindowRgn(HWND(raw as *mut _), rgn, true);
            }
        }
    }

    pub fn capture_foreground_if_other(&self) {
        let self_raw = self.hwnd.load(Ordering::SeqCst);
        unsafe {
            let fg = GetForegroundWindow();
            let fg_raw = fg.0 as isize;
            if fg_raw != 0 && fg_raw != self_raw {
                self.prev_hwnd.store(fg_raw, Ordering::SeqCst);
            }
        }
    }

    pub fn set_typing_focus(&self, active: bool) {
        let raw = self.hwnd.load(Ordering::SeqCst);
        if raw == 0 {
            return;
        }
        if active {
            self.capture_foreground_if_other();
        }
        self.typing_active.store(active, Ordering::SeqCst);
        unsafe {
            let hwnd = HWND(raw as *mut _);
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            if active {
                SetWindowLongW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_NOACTIVATE.0 as i32));
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
                let _ = SetForegroundWindow(hwnd);
            } else {
                SetWindowLongW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as i32);
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
            }
        }
    }

    pub fn restore_previous_foreground(&self) {
        self.set_typing_focus(false);
        let prev = self.prev_hwnd.load(Ordering::SeqCst);
        if prev != 0 {
            unsafe {
                let _ = SetForegroundWindow(HWND(prev as *mut _));
            }
        }
    }

    pub fn set_click_through(&self, enable: bool) {
        self.click_through.store(enable, Ordering::SeqCst);
    }

    fn window_origin(&self) -> Option<(i32, i32)> {
        let raw = self.hwnd.load(Ordering::SeqCst);
        if raw == 0 {
            return None;
        }
        let mut wr = RECT::default();
        unsafe {
            if GetWindowRect(HWND(raw as *mut _), &mut wr).is_ok() {
                return Some((wr.left, wr.top));
            }
        }
        None
    }

    pub fn cursor_in_hit_rect(&self, screen_x: i32, screen_y: i32) -> bool {
        let Some((wx, wy)) = self.window_origin() else {
            return false;
        };
        let scale = self.scale_milli.load(Ordering::SeqCst) as f64 / 1000.0;
        let lx = ((screen_x - wx) as f64 / scale).round() as i32;
        let ly = ((screen_y - wy) as f64 / scale).round() as i32;
        if let Ok(r) = self.hit_rect.lock() {
            r.w > 0 && r.h > 0 && lx >= r.x && lx <= r.x + r.w && ly >= r.y && ly <= r.y + r.h
        } else {
            false
        }
    }

    #[allow(dead_code)]
    pub fn cursor_at_top_drag_zone(&self, screen_x: i32, screen_y: i32) -> bool {
        let Some((wx, wy)) = self.window_origin() else {
            return false;
        };
        let scale = self.scale_milli.load(Ordering::SeqCst) as f64 / 1000.0;
        let lx = ((screen_x - wx) as f64 / scale).round() as i32;
        let ly = ((screen_y - wy) as f64 / scale).round() as i32;
        ly >= 0 && ly <= 10 && lx >= 180 && lx <= 540
    }

    pub fn is_fullscreen_active(&self) -> bool {
        let self_raw = self.hwnd.load(Ordering::SeqCst);
        unsafe {
            if let Ok(state) = SHQueryUserNotificationState() {
                if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_BUSY {
                    return true;
                }
            }
            let fg = GetForegroundWindow();
            if fg.0.is_null() || fg.0 as isize == self_raw || !IsWindowVisible(fg).as_bool() {
                return false;
            }
            let mut cls = [0u16; 64];
            let len = GetClassNameW(fg, &mut cls) as usize;
            let class_name = String::from_utf16_lossy(&cls[..len]);
            if matches!(
                class_name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return false;
            }
            let mut wr = RECT::default();
            if GetWindowRect(fg, &mut wr).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return false;
            }
            let m = mi.rcMonitor;
            wr.left <= m.left && wr.top <= m.top && wr.right >= m.right && wr.bottom >= m.bottom
        }
    }
}
