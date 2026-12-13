use crossbeam_channel::{bounded, Sender};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};

static BRIGHT_TX: OnceLock<Sender<u8>> = OnceLock::new();
static CACHED_BRIGHTNESS: AtomicU8 = AtomicU8::new(75);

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

fn wmi_set_brightness(pct: u8) {
    let val = pct.min(100);
    let _ = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &format!(
                "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{})",
                val
            ),
        ])
        .output();
}

pub fn init_brightness_worker() {
    let (tx, rx) = bounded::<u8>(32);
    if BRIGHT_TX.set(tx).is_err() {
        return;
    }
    let _flag = Arc::new(());
    std::thread::Builder::new()
        .name("kuro-brightness".into())
        .spawn(move || {
            if let Some(b) = ddc_get_brightness() {
                CACHED_BRIGHTNESS.store(b, Ordering::Relaxed);
            }
            while let Ok(mut latest) = rx.recv() {
                // Debounce rapid slider drags (DDC/CI calls block 30-50ms each)
                std::thread::sleep(Duration::from_millis(65));
                while let Ok(newer) = rx.try_recv() {
                    latest = newer;
                }
                if !ddc_set_brightness(latest) {
                    wmi_set_brightness(latest);
                }
                CACHED_BRIGHTNESS.store(latest, Ordering::Relaxed);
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
    if let Some(tx) = BRIGHT_TX.get() {
        let _ = tx.try_send(clamped);
    }
    clamped
}
