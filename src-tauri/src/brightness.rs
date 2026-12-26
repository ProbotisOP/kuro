use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, POINT};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};

const GENERIC_READ_WRITE: u32 = 0xC000_0000;
const FILE_SHARE_READ_WRITE: u32 = 0x0000_0003;
const OPEN_EXISTING: u32 = 3;
const IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: u32 = 0x0023_0498;
const IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS: u32 = 0x0023_049C;
const DISPLAYPOLICY_BOTH: u8 = 3;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DisplayBrightness {
    display_policy: u8,
    ac_brightness: u8,
    dc_brightness: u8,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(
        lp_file_name: *const u16,
        dw_desired_access: u32,
        dw_share_mode: u32,
        lp_security_attributes: *const std::ffi::c_void,
        dw_creation_disposition: u32,
        dw_flags_and_attributes: u32,
        h_template_file: *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_void;

    fn DeviceIoControl(
        h_device: *mut std::ffi::c_void,
        dw_io_control_code: u32,
        lp_in_buffer: *const std::ffi::c_void,
        n_in_buffer_size: u32,
        lp_out_buffer: *mut std::ffi::c_void,
        n_out_buffer_size: u32,
        lp_bytes_returned: *mut u32,
        lp_overlapped: *mut std::ffi::c_void,
    ) -> i32;
}

struct BrightSignal {
    lock: Mutex<Option<u8>>,
    cv: Condvar,
}

static SIGNAL: OnceLock<BrightSignal> = OnceLock::new();
static CACHED_BRIGHTNESS: AtomicU8 = AtomicU8::new(75);
static WORKER_STARTED: AtomicBool = AtomicBool::new(false);

fn open_lcd_handle() -> Option<HANDLE> {
    let path: Vec<u16> = "\\\\.\\LCD\0".encode_utf16().collect();
    unsafe {
        let raw = CreateFileW(
            path.as_ptr(),
            GENERIC_READ_WRITE,
            FILE_SHARE_READ_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        let h = HANDLE(raw);
        if h.is_invalid() || h == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(h)
        }
    }
}

fn lcd_query(h: HANDLE) -> Option<u8> {
    let mut out = DisplayBrightness::default();
    let mut ret = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            h.0,
            IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
            std::ptr::null(),
            0,
            &mut out as *mut _ as *mut _,
            std::mem::size_of::<DisplayBrightness>() as u32,
            &mut ret,
            std::ptr::null_mut(),
        ) != 0
    };
    if ok {
        let v = if out.display_policy == 2 {
            out.dc_brightness
        } else {
            out.ac_brightness
        };
        Some(v.min(100))
    } else {
        None
    }
}

fn lcd_set(h: HANDLE, pct: u8) -> bool {
    let v = pct.min(100);
    let inp = DisplayBrightness {
        display_policy: DISPLAYPOLICY_BOTH,
        ac_brightness: v,
        dc_brightness: v,
    };
    let mut ret = 0u32;
    unsafe {
        DeviceIoControl(
            h.0,
            IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
            &inp as *const _ as *const _,
            std::mem::size_of::<DisplayBrightness>() as u32,
            std::ptr::null_mut(),
            0,
            &mut ret,
            std::ptr::null_mut(),
        ) != 0
    }
}

fn ddc_get_brightness() -> Option<u8> {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(mon, &mut count).is_err() || count == 0 {
            return None;
        }
        let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
        if GetPhysicalMonitorsFromHMONITOR(mon, &mut list).is_err() {
            return None;
        }
        let mut min_b = 0u32;
        let mut cur_b = 0u32;
        let mut max_b = 0u32;
        let ok = GetMonitorBrightness(list[0].hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b)
            != 0;
        let _ = DestroyPhysicalMonitors(&list);
        if ok && max_b > min_b {
            let pct = ((cur_b.saturating_sub(min_b)) * 100) / (max_b - min_b);
            Some(pct.min(100) as u8)
        } else {
            None
        }
    }
}

fn ddc_set_brightness(pct: u8) -> bool {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(mon, &mut count).is_err() || count == 0 {
            return false;
        }
        let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
        if GetPhysicalMonitorsFromHMONITOR(mon, &mut list).is_err() {
            return false;
        }
        let mut min_b = 0u32;
        let mut cur_b = 0u32;
        let mut max_b = 0u32;
        let ok = if GetMonitorBrightness(
            list[0].hPhysicalMonitor,
            &mut min_b,
            &mut cur_b,
            &mut max_b,
        ) != 0
            && max_b > min_b
        {
            let target = min_b + ((max_b - min_b) * (pct.min(100) as u32)) / 100;
            SetMonitorBrightness(list[0].hPhysicalMonitor, target) != 0
        } else {
            false
        };
        let _ = DestroyPhysicalMonitors(&list);
        ok
    }
}

pub fn init_brightness_worker() {
    if WORKER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = SIGNAL.set(BrightSignal {
        lock: Mutex::new(None),
        cv: Condvar::new(),
    });
    std::thread::Builder::new()
        .name("kuro-brightness".into())
        .spawn(move || {
            let mut lcd_handle = open_lcd_handle();
            if let Some(h) = lcd_handle {
                if let Some(b) = lcd_query(h) {
                    CACHED_BRIGHTNESS.store(b, Ordering::Relaxed);
                }
            } else if let Some(b) = ddc_get_brightness() {
                CACHED_BRIGHTNESS.store(b, Ordering::Relaxed);
            }

            let Some(sig) = SIGNAL.get() else {
                return;
            };
            let mut last_applied: Option<u8> = None;
            loop {
                let target = {
                    let Ok(mut guard) = sig.lock.lock() else {
                        break;
                    };
                    while guard.is_none() {
                        guard = match sig.cv.wait(guard) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    }
                    guard.take().unwrap()
                };

                if last_applied == Some(target) {
                    continue;
                }

                // Instant (<0.2ms) kernel IOCTL on laptop internal LCD — zero console, zero lag
                let mut applied = false;
                if let Some(h) = lcd_handle {
                    if lcd_set(h, target) {
                        applied = true;
                    } else {
                        unsafe {
                            let _ = CloseHandle(h);
                        }
                        lcd_handle = open_lcd_handle();
                        if let Some(nh) = lcd_handle {
                            applied = lcd_set(nh, target);
                        }
                    }
                } else {
                    lcd_handle = open_lcd_handle();
                    if let Some(nh) = lcd_handle {
                        applied = lcd_set(nh, target);
                    }
                }

                if !applied {
                    // External DDC/CI monitors need a brief coalesce window so hardware I2C stays responsive
                    std::thread::sleep(Duration::from_millis(28));
                    let latest = sig
                        .lock
                        .lock()
                        .ok()
                        .and_then(|mut g| g.take())
                        .unwrap_or(target);
                    let _ = ddc_set_brightness(latest);
                    last_applied = Some(latest);
                    CACHED_BRIGHTNESS.store(latest, Ordering::Relaxed);
                } else {
                    last_applied = Some(target);
                    CACHED_BRIGHTNESS.store(target, Ordering::Relaxed);
                }
            }
            if let Some(h) = lcd_handle {
                unsafe {
                    let _ = CloseHandle(h);
                }
            }
        })
        .ok();
}

pub fn get_brightness() -> u8 {
    CACHED_BRIGHTNESS.load(Ordering::Relaxed)
}

pub fn set_brightness(pct: u8) -> u8 {
    let clamped = pct.min(100);
    CACHED_BRIGHTNESS.store(clamped, Ordering::Relaxed);
    if let Some(sig) = SIGNAL.get() {
        if let Ok(mut guard) = sig.lock.lock() {
            *guard = Some(clamped);
            sig.cv.notify_one();
        }
    }
    clamped
}
