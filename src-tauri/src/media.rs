use base64::Engine;
use serde::Serialize;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};

#[derive(Debug, Clone, Serialize)]
pub struct MediaSessionSummary {
    pub app_id: String,
    pub label: String,
    pub title: String,
    pub is_playing: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct MediaSnapshot {
    pub active: bool,
    pub app_id: String,
    pub app_label: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub is_playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub thumbnail_b64: Option<String>,
    pub accent_rgb: [u8; 3],
    pub sessions: Vec<MediaSessionSummary>,
}

fn friendly_app_name(raw: &str) -> String {
    let low = raw.to_lowercase();
    if low.contains("spotify") {
        "Spotify".into()
    } else if low.contains("youtube") || low.contains("music.youtube") {
        "YouTube Music".into()
    } else if low.contains("chrome") {
        "Chrome".into()
    } else if low.contains("msedge") || low.contains("edge") {
        "Edge".into()
    } else if low.contains("brave") {
        "Brave".into()
    } else if low.contains("firefox") {
        "Firefox".into()
    } else if low.contains("vlc") {
        "VLC".into()
    } else if low.contains("applemusic") {
        "Apple Music".into()
    } else {
        raw.split(['\\', '/', '!', '.'])
            .filter(|s| !s.is_empty() && *s != "exe")
            .last()
            .unwrap_or("Media")
            .to_string()
    }
}

fn read_thumbnail(
    session: &GlobalSystemMediaTransportControlsSession,
) -> Option<(String, [u8; 3])> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 2_000_000 {
        return None;
    }
    let buf = Buffer::Create(size).ok()?;
    stream
        .ReadAsync(&buf, size, InputStreamOptions::None)
        .ok()?
        .get()
        .ok()?;
    let reader = DataReader::FromBuffer(&buf).ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;

    let mime = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else {
        "image/jpeg"
    };

    // Derive deterministic vibrant accent from image bytes hash (fast, zero-decode)
    let mut h: u32 = 2166136261;
    for b in bytes.iter().step_by((bytes.len() / 64).max(1)) {
        h ^= *b as u32;
        h = h.wrapping_mul(16777619);
    }
    let palette: [[u8; 3]; 6] = [
        [56, 189, 248],  // sky
        [167, 139, 250], // violet
        [52, 211, 153],  // emerald
        [251, 146, 60],  // amber
        [244, 114, 182], // rose
        [96, 165, 250],  // blue
    ];
    let accent = palette[(h as usize) % palette.len()];
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some((format!("data:{};base64,{}", mime, b64), accent))
}

fn find_session(
    preferred_app: Option<&str>,
) -> Option<(
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSession,
)> {
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    if let Some(pref) = preferred_app {
        if let Ok(list) = mgr.GetSessions() {
            let count = list.Size().unwrap_or(0);
            for i in 0..count {
                if let Ok(s) = list.GetAt(i) {
                    let id = s.SourceAppUserModelId().unwrap_or_default().to_string();
                    if id == pref {
                        return Some((mgr, s));
                    }
                }
            }
        }
    }
    let current = mgr.GetCurrentSession().ok()?;
    Some((mgr, current))
}

pub fn poll_media(
    preferred_app: Option<&str>,
    cached_key: &mut String,
    cached_thumb: &mut Option<(String, [u8; 3])>,
) -> MediaSnapshot {
    let Some((mgr, current)) = find_session(preferred_app) else {
        return MediaSnapshot::default();
    };

    let mut sessions = Vec::new();
    if let Ok(list) = mgr.GetSessions() {
        let count = list.Size().unwrap_or(0);
        for i in 0..count {
            if let Ok(s) = list.GetAt(i) {
                let app_id = s.SourceAppUserModelId().unwrap_or_default().to_string();
                let title = s
                    .TryGetMediaPropertiesAsync()
                    .ok()
                    .and_then(|a| a.get().ok())
                    .and_then(|p| p.Title().ok())
                    .map(|t| t.to_string())
                    .unwrap_or_default();
                let is_playing = s
                    .GetPlaybackInfo()
                    .ok()
                    .and_then(|pi| pi.PlaybackStatus().ok())
                    .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    .unwrap_or(false);
                sessions.push(MediaSessionSummary {
                    label: friendly_app_name(&app_id),
                    app_id,
                    title,
                    is_playing,
                });
            }
        }
    }

    let app_id = current
        .SourceAppUserModelId()
        .unwrap_or_default()
        .to_string();
    let app_label = friendly_app_name(&app_id);

    let (title, artist, album) = current
        .TryGetMediaPropertiesAsync()
        .ok()
        .and_then(|a| a.get().ok())
        .map(|p| {
            (
                p.Title().unwrap_or_default().to_string(),
                p.Artist().unwrap_or_default().to_string(),
                p.AlbumTitle().unwrap_or_default().to_string(),
            )
        })
        .unwrap_or_default();

    let is_playing = current
        .GetPlaybackInfo()
        .ok()
        .and_then(|pi| pi.PlaybackStatus().ok())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (position_secs, duration_secs) = current
        .GetTimelineProperties()
        .ok()
        .map(|tl| {
            let pos = tl.Position().map(|d| d.Duration as f64 / 1e7).unwrap_or(0.0);
            let dur = tl.EndTime().map(|d| d.Duration as f64 / 1e7).unwrap_or(0.0);
            (pos.max(0.0), dur.max(0.0))
        })
        .unwrap_or((0.0, 0.0));

    let key = format!("{}|{}|{}", app_id, title, artist);
    if key != *cached_key {
        *cached_key = key;
        *cached_thumb = read_thumbnail(&current);
    }

    let (thumbnail_b64, accent_rgb) = match cached_thumb {
        Some((t, rgb)) => (Some(t.clone()), *rgb),
        None => (None, [56, 189, 248]),
    };

    MediaSnapshot {
        active: !title.is_empty() || !sessions.is_empty(),
        app_id,
        app_label,
        title,
        artist,
        album,
        is_playing,
        position_secs,
        duration_secs,
        thumbnail_b64,
        accent_rgb,
        sessions,
    }
}

pub fn media_action(preferred_app: Option<&str>, action: &str, seek_secs: Option<f64>) -> bool {
    let Some((_, session)) = find_session(preferred_app) else {
        return false;
    };
    match action {
        "play_pause" => session
            .TryTogglePlayPauseAsync()
            .ok()
            .and_then(|a| a.get().ok())
            .unwrap_or(false),
        "next" => session
            .TrySkipNextAsync()
            .ok()
            .and_then(|a| a.get().ok())
            .unwrap_or(false),
        "prev" => session
            .TrySkipPreviousAsync()
            .ok()
            .and_then(|a| a.get().ok())
            .unwrap_or(false),
        "seek" => {
            if let Some(secs) = seek_secs {
                let ticks = (secs.max(0.0) * 1e7) as i64;
                session
                    .TryChangePlaybackPositionAsync(ticks)
                    .ok()
                    .and_then(|a| a.get().ok())
                    .unwrap_or(false)
            } else {
                false
            }
        }
        _ => false,
    }
}
