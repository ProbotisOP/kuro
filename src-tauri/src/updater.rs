use serde_json::Value;
use std::ffi::c_void;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_PAGE: &str = "https://github.com/ProbotisOP/kuro/releases/latest";
const ALLOWED_URL_PREFIX: &str = "https://github.com/ProbotisOP/kuro/";
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const INITIAL_DELAY_SECS: u64 = 12;
const POLL_INTERVAL_SECS: u64 = 6 * 60 * 60;

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub notes: String,
    pub release_url: String,
    pub download_url: String,
}

#[derive(Debug, Clone, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Error(String),
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next().unwrap_or("0").parse().ok()?;
    let patch: u64 = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

pub fn is_safe_github_url(url: &str) -> bool {
    if !url.starts_with(ALLOWED_URL_PREFIX) || url.len() > 512 {
        return false;
    }
    url.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b':' | b'.' | b'-' | b'_' | b'~' | b'?' | b'=' | b'#' | b'%')
    })
}

pub fn open_github_url(url: &str) {
    let target = if is_safe_github_url(url) {
        url
    } else {
        RELEASES_PAGE
    };
    let verb = wide("open");
    let file = wide(target);
    unsafe {
        let _ = ShellExecuteW(
            HWND::default(),
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn fetch_latest_release_json() -> Result<String, String> {
    unsafe {
        let ua = wide(&format!("Kuro/{}", CURRENT_VERSION));
        let session_raw = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session_raw.is_null() {
            return Err("WinHTTP init failed".into());
        }
        let session = WinHttpHandle(session_raw);
        let _ = WinHttpSetTimeouts(session.0, 5000, 6000, 6000, 8000);

        let connect_raw = WinHttpConnect(
            session.0,
            w!("api.github.com"),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        );
        if connect_raw.is_null() {
            return Err("Connect failed".into());
        }
        let connect = WinHttpHandle(connect_raw);

        let req_raw = WinHttpOpenRequest(
            connect.0,
            w!("GET"),
            w!("/repos/ProbotisOP/kuro/releases/latest"),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req_raw.is_null() {
            return Err("Request init failed".into());
        }
        let req = WinHttpHandle(req_raw);

        let headers: Vec<u16> =
            "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n"
                .encode_utf16()
                .collect();
        let _ = WinHttpAddRequestHeaders(req.0, &headers, WINHTTP_ADDREQ_FLAG_ADD);

        WinHttpSendRequest(req.0, None, None, 0, 0, 0)
            .map_err(|_| "Network unreachable".to_string())?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut())
            .map_err(|_| "No response from GitHub".to_string())?;

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast::<c_void>()),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|_| "Status header error".to_string())?;

        if status != 200 {
            return Err(format!("GitHub HTTP {}", status));
        }

        let mut body = Vec::with_capacity(8192);
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|_| "Read query failed".to_string())?;
            if avail == 0 {
                break;
            }
            let remaining = MAX_RESPONSE_BYTES.saturating_sub(body.len());
            if remaining == 0 {
                break;
            }
            let to_read = (avail as usize).min(remaining).min(16384);
            let mut chunk = vec![0u8; to_read];
            let mut read: u32 = 0;
            WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast::<c_void>(),
                to_read as u32,
                &mut read,
            )
            .map_err(|_| "Read failed".to_string())?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }

        String::from_utf8(body).map_err(|_| "Invalid UTF-8 response".to_string())
    }
}

fn summarize_notes(raw: &str) -> String {
    for line in raw.lines() {
        let cleaned = line
            .trim()
            .trim_start_matches(['#', '-', '*', '•', ' '])
            .trim();
        if cleaned.len() >= 6 && !cleaned.starts_with("http") && !cleaned.starts_with("![") {
            let mut out: String = cleaned.chars().take(76).collect();
            if cleaned.chars().count() > 76 {
                out.push('…');
            }
            return out;
        }
    }
    String::new()
}

pub fn check_github_release() -> Result<Option<ReleaseInfo>, String> {
    let raw = fetch_latest_release_json()?;
    let val: Value = serde_json::from_str(&raw).map_err(|_| "Invalid release JSON".to_string())?;
    if val.get("draft").and_then(Value::as_bool).unwrap_or(false)
        || val.get("prerelease").and_then(Value::as_bool).unwrap_or(false)
    {
        return Ok(None);
    }

    let tag = val
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if tag.is_empty() || !is_newer(&tag, CURRENT_VERSION) {
        return Ok(None);
    }

    let notes = val
        .get("body")
        .and_then(Value::as_str)
        .map(summarize_notes)
        .unwrap_or_default();

    let release_url = val
        .get("html_url")
        .and_then(Value::as_str)
        .filter(|u| is_safe_github_url(u))
        .unwrap_or(RELEASES_PAGE)
        .to_string();

    let asset_url = val
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter().find_map(|a| {
                let name = a.get("name").and_then(Value::as_str)?;
                if name.eq_ignore_ascii_case("kuro.exe") {
                    let dl = a.get("browser_download_url").and_then(Value::as_str)?;
                    if is_safe_github_url(dl) {
                        return Some(dl.to_string());
                    }
                }
                None
            })
        });

    let download_url = asset_url.unwrap_or_else(|| release_url.clone());

    Ok(Some(ReleaseInfo {
        tag,
        notes,
        release_url,
        download_url,
    }))
}

pub fn spawn_update_bridge<F>(on_result: F)
where
    F: Fn(Result<Option<ReleaseInfo>, String>, bool) + Send + 'static,
{
    let _ = std::thread::Builder::new()
        .name("kuro-updater".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(INITIAL_DELAY_SECS));
            loop {
                let res = check_github_release();
                on_result(res, false);
                std::thread::sleep(Duration::from_secs(POLL_INTERVAL_SECS));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_and_guards_urls() {
        assert!(is_newer("v0.2.3", "0.2.2"));
        assert!(is_newer("v0.10.0", "0.2.9"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("v0.2.2", "0.2.2"));
        assert!(!is_newer("v0.2.1", "0.2.2"));
        assert!(!is_newer("not-a-ver", "0.2.2"));

        assert!(is_safe_github_url(
            "https://github.com/ProbotisOP/kuro/releases/download/v0.2.3/Kuro.exe"
        ));
        assert!(!is_safe_github_url("http://github.com/ProbotisOP/kuro/releases"));
        assert!(!is_safe_github_url("https://evil.example/ProbotisOP/kuro"));
        assert!(!is_safe_github_url(
            "https://github.com/ProbotisOP/kuro/releases&calc.exe"
        ));
    }
}
