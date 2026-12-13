use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{interface, Interface, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eMultimedia, eRender, IAudioCaptureClient, IAudioClient,
    IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_LOOPBACK, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};

#[derive(Debug, Clone, Serialize)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct VolumeState {
    pub level: u8,
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MicState {
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppAudioSession {
    pub pid: u32,
    pub name: String,
    pub level: u8,
    pub muted: bool,
}

// Undocumented standard Windows IPolicyConfig interface for 1-click default audio output switching
const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows::core::IUnknown {
    fn get_mix_format(&self) -> HRESULT;
    fn get_device_format(&self) -> HRESULT;
    fn reset_device_format(&self) -> HRESULT;
    fn set_device_format(&self) -> HRESULT;
    fn get_processing_period(&self) -> HRESULT;
    fn set_processing_period(&self) -> HRESULT;
    fn get_share_mode(&self) -> HRESULT;
    fn set_share_mode(&self) -> HRESULT;
    fn get_property_value(&self) -> HRESULT;
    fn set_property_value(&self) -> HRESULT;
    fn set_default_endpoint(&self, device_id: PCWSTR, role: u32) -> HRESULT;
    fn set_endpoint_visibility(&self) -> HRESULT;
}

unsafe fn get_default_endpoint(
    flow: windows::Win32::Media::Audio::EDataFlow,
) -> Option<IMMDevice> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let enumerator: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
    enumerator.GetDefaultAudioEndpoint(flow, eConsole).ok()
}

pub fn get_master_volume() -> VolumeState {
    unsafe {
        if let Some(dev) = get_default_endpoint(eRender) {
            if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                let scalar = vol.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                return VolumeState {
                    level: (scalar * 100.0).round().clamp(0.0, 100.0) as u8,
                    muted,
                };
            }
        }
    }
    VolumeState {
        level: 50,
        muted: false,
    }
}

pub fn set_master_volume(level: u8) -> VolumeState {
    let scalar = (level.min(100) as f32) / 100.0;
    unsafe {
        if let Some(dev) = get_default_endpoint(eRender) {
            if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                let _ = vol.SetMasterVolumeLevelScalar(scalar, std::ptr::null());
                if level > 0 {
                    let _ = vol.SetMute(false, std::ptr::null());
                }
            }
        }
    }
    get_master_volume()
}

pub fn step_master_volume(delta: i16) -> VolumeState {
    let cur = get_master_volume();
    let next = (cur.level as i16 + delta).clamp(0, 100) as u8;
    set_master_volume(next)
}

pub fn toggle_master_mute() -> VolumeState {
    unsafe {
        if let Some(dev) = get_default_endpoint(eRender) {
            if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let _ = vol.SetMute(!muted, std::ptr::null());
            }
        }
    }
    get_master_volume()
}

pub fn get_mic_mute() -> MicState {
    unsafe {
        if let Some(dev) = get_default_endpoint(eCapture) {
            if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                return MicState { muted };
            }
        }
    }
    MicState { muted: false }
}

pub fn toggle_mic_mute() -> MicState {
    unsafe {
        if let Some(dev) = get_default_endpoint(eCapture) {
            if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let _ = vol.SetMute(!muted, std::ptr::null());
            }
        }
    }
    get_mic_mute()
}

pub fn list_output_devices() -> Vec<AudioDevice> {
    list_devices_for_flow(eRender)
}

pub fn list_input_devices() -> Vec<AudioDevice> {
    list_devices_for_flow(eCapture)
}

fn list_devices_for_flow(flow: windows::Win32::Media::Audio::EDataFlow) -> Vec<AudioDevice> {
    let mut out = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };
        let default_id = enumerator
            .GetDefaultAudioEndpoint(flow, eConsole)
            .ok()
            .and_then(|d| d.GetId().ok())
            .map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                s
            })
            .unwrap_or_default();

        if let Ok(coll) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) {
            let count = coll.GetCount().unwrap_or(0);
            for i in 0..count {
                if let Ok(dev) = coll.Item(i) {
                    let id = dev
                        .GetId()
                        .ok()
                        .map(|p| {
                            let s = p.to_string().unwrap_or_default();
                            CoTaskMemFree(Some(p.0 as _));
                            s
                        })
                        .unwrap_or_default();
                    let name = dev
                        .OpenPropertyStore(STGM_READ)
                        .ok()
                        .and_then(|ps| ps.GetValue(&PKEY_DEVICE_FRIENDLY_NAME).ok())
                        .and_then(|pv| PropVariantToStringAlloc(&pv).ok())
                        .map(|p| {
                            let s = p.to_string().unwrap_or_default();
                            CoTaskMemFree(Some(p.0 as _));
                            s
                        })
                        .unwrap_or_else(|| "Audio Device".into());
                    if !id.is_empty() {
                        out.push(AudioDevice {
                            is_default: id == default_id,
                            id,
                            name,
                        });
                    }
                }
            }
        }
    }
    out
}

pub fn set_default_output_device(device_id: &str) -> bool {
    let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Ok(policy) =
            CoCreateInstance::<_, IPolicyConfig>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)
        {
            let p = PCWSTR(wide.as_ptr());
            let r1 = policy.set_default_endpoint(p, eConsole.0 as u32);
            let r2 = policy.set_default_endpoint(p, eMultimedia.0 as u32);
            return r1.is_ok() || r2.is_ok();
        }
    }
    false
}

unsafe fn proc_friendly_name(pid: u32) -> String {
    if pid == 0 {
        return "System Sounds".into();
    }
    let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return format!("App ({})", pid);
    };
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        h,
        PROCESS_NAME_FORMAT(0),
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = windows::Win32::Foundation::CloseHandle(h);
    if !ok {
        return format!("App ({})", pid);
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    let stem = std::path::Path::new(&full)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "App".into());
    match stem.to_lowercase().as_str() {
        "chrome" => "Google Chrome".into(),
        "brave" => "Brave Browser".into(),
        "msedge" => "Microsoft Edge".into(),
        "spotify" => "Spotify".into(),
        "discord" => "Discord".into(),
        "firefox" => "Firefox".into(),
        "vlc" => "VLC Media Player".into(),
        _ => {
            let mut c = stem.chars();
            match c.next() {
                None => stem,
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        }
    }
}

pub fn list_app_audio_sessions() -> Vec<AppAudioSession> {
    let mut out = Vec::new();
    unsafe {
        let Some(dev) = get_default_endpoint(eRender) else {
            return out;
        };
        let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return out;
        };
        let Ok(enum_s) = mgr.GetSessionEnumerator() else {
            return out;
        };
        let count = enum_s.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(ctrl) = enum_s.GetSession(i) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if out.iter().any(|s: &AppAudioSession| s.pid == pid) {
                continue;
            }
            let level = (vol.GetMasterVolume().unwrap_or(1.0) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8;
            let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let name = if ctrl2.IsSystemSoundsSession().is_ok() {
                "System Sounds".into()
            } else {
                proc_friendly_name(pid)
            };
            out.push(AppAudioSession {
                pid,
                name,
                level,
                muted,
            });
        }
    }
    out
}

pub fn set_app_session_volume(pid: u32, level: u8) -> Vec<AppAudioSession> {
    let scalar = (level.min(100) as f32) / 100.0;
    unsafe {
        if let Some(dev) = get_default_endpoint(eRender) {
            if let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                if let Ok(enum_s) = mgr.GetSessionEnumerator() {
                    let count = enum_s.GetCount().unwrap_or(0);
                    for i in 0..count {
                        if let Ok(ctrl) = enum_s.GetSession(i) {
                            if let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() {
                                if ctrl2.GetProcessId().unwrap_or(u32::MAX) == pid {
                                    if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                                        let _ = vol.SetMasterVolume(scalar, std::ptr::null());
                                        if level > 0 {
                                            let _ = vol.SetMute(false, std::ptr::null());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    list_app_audio_sessions()
}

/// Real-time WASAPI loopback 8-band audio spectrum (pauses completely when `active` is false).
pub fn spawn_visualizer<F>(active: Arc<AtomicBool>, on_bars: F)
where
    F: Fn([f32; 8]) + Send + 'static,
{
    std::thread::Builder::new()
        .name("kuro-wasapi-fft".into())
        .spawn(move || {
            let mut smooth = [0.0f32; 8];
            loop {
                if !active.load(Ordering::Relaxed) {
                    if smooth.iter().any(|&v| v > 0.01) {
                        smooth = [0.0; 8];
                        on_bars(smooth);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    continue;
                }

                // Open loopback session while active
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                    let Some(dev) = get_default_endpoint(eRender) else {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        continue;
                    };
                    let Ok(client) = dev.Activate::<IAudioClient>(CLSCTX_ALL, None) else {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        continue;
                    };
                    let Ok(fmt_ptr) = client.GetMixFormat() else {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        continue;
                    };
                    let channels = (*fmt_ptr).nChannels.max(1) as usize;
                    let init_ok = client
                        .Initialize(
                            AUDCLNT_SHAREMODE_SHARED,
                            AUDCLNT_STREAMFLAGS_LOOPBACK,
                            300_000, // 30ms buffer
                            0,
                            fmt_ptr,
                            None,
                        )
                        .is_ok();
                    CoTaskMemFree(Some(fmt_ptr as _));
                    if !init_ok {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        continue;
                    }
                    let Ok(cap) = client.GetService::<IAudioCaptureClient>() else {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        continue;
                    };
                    if client.Start().is_err() {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        continue;
                    }

                    let mut ring = [0.0f32; 256];
                    let mut pos = 0usize;
                    while active.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(40));
                        let mut got_audio = false;
                        while let Ok(pkt) = cap.GetNextPacketSize() {
                            if pkt == 0 {
                                break;
                            }
                            let mut data_ptr = std::ptr::null_mut();
                            let mut frames = 0u32;
                            let mut flags = 0u32;
                            if cap
                                .GetBuffer(&mut data_ptr, &mut frames, &mut flags, None, None)
                                .is_ok()
                            {
                                if !data_ptr.is_null() && frames > 0 && (flags & 2) == 0 {
                                    let floats = std::slice::from_raw_parts(
                                        data_ptr as *const f32,
                                        frames as usize * channels,
                                    );
                                    for frame in floats.chunks(channels) {
                                        let mono = frame.iter().sum::<f32>() / channels as f32;
                                        ring[pos] = mono;
                                        pos = (pos + 1) & 255;
                                    }
                                    got_audio = true;
                                }
                                let _ = cap.ReleaseBuffer(frames);
                            } else {
                                break;
                            }
                        }

                        // Compute 8 perceptual log-spaced Goertzel/DFT bands over 256 samples
                        let bins: [usize; 8] = [1, 2, 4, 7, 12, 20, 34, 58];
                        for (b_idx, &k) in bins.iter().enumerate() {
                            let target = if got_audio {
                                let mut re = 0.0f32;
                                let mut im = 0.0f32;
                                let w = std::f32::consts::TAU * k as f32 / 256.0;
                                for (n, &sample) in ring.iter().enumerate() {
                                    let ang = w * n as f32;
                                    re += sample * ang.cos();
                                    im -= sample * ang.sin();
                                }
                                ((re * re + im * im).sqrt() / 22.0).clamp(0.06, 1.0)
                            } else {
                                0.06
                            };
                            smooth[b_idx] = smooth[b_idx] * 0.55 + target * 0.45;
                        }
                        on_bars(smooth);
                    }
                    let _ = client.Stop();
                }
            }
        })
        .ok();
}
