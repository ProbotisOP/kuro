use crossbeam_channel::{bounded, Receiver, Sender};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LBUTTON, VK_MENU, VK_VOLUME_DOWN, VK_VOLUME_MUTE,
    VK_VOLUME_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_SYSKEYDOWN,
};

#[derive(Debug, Clone, Copy)]
pub enum HookEvent {
    VolumeUp,
    VolumeDown,
    VolumeMute,
    ToggleDock,
    OpenClipboard,
    OpenQuick,
    OpenSearch,
    CursorMove {
        x: i32,
        y: i32,
        lbutton_down: bool,
    },
}

static HOOK_TX: OnceLock<Sender<HookEvent>> = OnceLock::new();
static LBUTTON_DOWN: AtomicBool = AtomicBool::new(false);
static LAST_TICK_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let vk = kb.vkCode as u16;
            if let Some(tx) = HOOK_TX.get() {
                if vk == VK_VOLUME_UP.0 {
                    let _ = tx.try_send(HookEvent::VolumeUp);
                    return LRESULT(1); // Swallow to suppress native Windows 11 OSD
                }
                if vk == VK_VOLUME_DOWN.0 {
                    let _ = tx.try_send(HookEvent::VolumeDown);
                    return LRESULT(1);
                }
                if vk == VK_VOLUME_MUTE.0 {
                    let _ = tx.try_send(HookEvent::VolumeMute);
                    return LRESULT(1);
                }
                let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
                if ctrl && alt {
                    if vk == 0x20 {
                        let _ = tx.try_send(HookEvent::ToggleDock);
                        return LRESULT(1);
                    }
                    if vk == 0x56 {
                        // Ctrl+Alt+V -> Master-Detail Clipboard
                        let _ = tx.try_send(HookEvent::OpenClipboard);
                        return LRESULT(1);
                    }
                    if vk == 0x41 {
                        // Ctrl+Alt+A -> Smooth Quick Settings
                        let _ = tx.try_send(HookEvent::OpenQuick);
                        return LRESULT(1);
                    }
                    if vk == 0x53 {
                        // Ctrl+Alt+S -> Spotlight Search
                        let _ = tx.try_send(HookEvent::OpenSearch);
                        return LRESULT(1);
                    }
                }
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        let ms = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        match msg {
            WM_LBUTTONDOWN => {
                LBUTTON_DOWN.store(true, Ordering::Relaxed);
            }
            WM_LBUTTONUP => {
                LBUTTON_DOWN.store(false, Ordering::Relaxed);
            }
            WM_MOUSEMOVE => {
                let held = LBUTTON_DOWN.load(Ordering::Relaxed)
                    || ((GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0);
                if let Some(tx) = HOOK_TX.get() {
                    let _ = tx.try_send(HookEvent::CursorMove {
                        x: ms.pt.x,
                        y: ms.pt.y,
                        lbutton_down: held,
                    });
                }
            }
            _ => {}
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

pub fn spawn_hooks() -> Receiver<HookEvent> {
    let (tx, rx) = bounded::<HookEvent>(256);
    let _ = HOOK_TX.set(tx);
    LAST_TICK_MS.store(now_ms(), Ordering::Relaxed);

    std::thread::Builder::new()
        .name("kuro-hooks".into())
        .spawn(move || unsafe {
            let kb_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0).ok();
            let ms_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0).ok();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                LAST_TICK_MS.store(now_ms(), Ordering::Relaxed);
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if let Some(h) = kb_hook {
                let _ = UnhookWindowsHookEx(h);
            }
            if let Some(h) = ms_hook {
                let _ = UnhookWindowsHookEx(h);
            }
        })
        .ok();

    rx
}

pub fn hook_alive_ms_ago() -> u64 {
    now_ms().saturating_sub(LAST_TICK_MS.load(Ordering::Relaxed))
}
