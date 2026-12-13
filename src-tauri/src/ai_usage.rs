use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
pub struct QuotaWindow {
    pub label: String,
    pub pct: f64,
    pub detail: String,
    pub reset_text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolQuota {
    pub id: String,
    pub name: String,
    pub badge: String,
    pub subtitle: String,
    pub primary: QuotaWindow,
    pub secondary: QuotaWindow,
    pub today_usd: f64,
    pub month_usd: f64,
    pub has_activity: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiUsageSnapshot {
    pub month_spend_usd: f64,
    pub month_forecast_usd: f64,
    pub today_spend_usd: f64,
    pub today_sessions: u32,
    pub tools: Vec<ToolQuota>,
    pub updated_at: u64,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Fast, dependency-free ISO-8601 UTC parser (YYYY-MM-DDTHH:MM:SS[.fff]Z) -> unix seconds.
fn parse_iso_utc(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b' ') {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: i64 = s[5..7].parse().ok()?;
    let d: i64 = s[8..10].parse().ok()?;
    let hh: i64 = s[11..13].parse().ok()?;
    let mm: i64 = s[14..16].parse().ok()?;
    let ss: i64 = s[17..19].parse().ok()?;
    // Howard Hinnant's civil-from-days inverse (exact Gregorian days since 1970-01-01)
    let yr = if m <= 2 { y - 1 } else { y };
    let era = if yr >= 0 { yr } else { yr - 399 } / 400;
    let yoe = yr - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hh * 3600 + mm * 60 + ss)
}

fn fmt_reset_in(target_unix: i64, now: i64) -> String {
    let rem = target_unix - now;
    if rem <= 0 {
        return "resets soon".into();
    }
    let mins = rem / 60;
    let hours = mins / 60;
    let days = hours / 24;
    if days >= 1 {
        format!("resets in {}d {}h", days, hours % 24)
    } else if hours >= 1 {
        format!("resets in {}h {}m", hours, mins % 60)
    } else {
        format!("resets in {}m", mins.max(1))
    }
}

fn fmt_tokens(toks: u64) -> String {
    if toks >= 1_000_000 {
        format!("{:.1}M tok", toks as f64 / 1_000_000.0)
    } else if toks >= 1_000 {
        format!("{:.0}K tok", toks as f64 / 1_000.0)
    } else {
        format!("{} tok", toks)
    }
}

fn collect_recent_files(root: &Path, filename_filter: Option<&str>, ext: &str, max_age_secs: i64, out: &mut Vec<PathBuf>) {
    let now = now_unix();
    let Ok(rd) = std::fs::read_dir(root) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_recent_files(&p, filename_filter, ext, max_age_secs, out);
        } else {
            let name_ok = match filename_filter {
                Some(f) => p.file_name().and_then(|n| n.to_str()) == Some(f),
                None => p.extension().and_then(|e| e.to_str()) == Some(ext),
            };
            if !name_ok {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                if now - mtime <= max_age_secs {
                    out.push(p);
                }
            }
        }
    }
}

fn estimate_claude_cost(model: &str, inp: u64, out: u64, cache_w: u64, cache_r: u64) -> f64 {
    let m = model.to_lowercase();
    let (pi, po) = if m.contains("opus") {
        (15.0, 75.0)
    } else if m.contains("haiku") {
        (0.80, 4.0)
    } else {
        (3.0, 15.0) // Sonnet default
    };
    (inp as f64 * pi + out as f64 * po + cache_w as f64 * pi * 1.25 + cache_r as f64 * pi * 0.10)
        / 1_000_000.0
}

fn estimate_gemini_cost(model: &str, inp: u64, out: u64, cache_r: u64) -> f64 {
    let m = model.to_lowercase();
    let (pi, po) = if m.contains("flash") {
        (0.15, 0.60)
    } else {
        (1.25, 10.0) // Gemini Pro / Neon
    };
    // Antigravity logs input_tokens as uncached input separately from cache_read_tokens
    (inp as f64 * pi + cache_r as f64 * pi * 0.25 + out as f64 * po) / 1_000_000.0
}

fn estimate_openai_cost(inp: u64, cached: u64, out: u64) -> f64 {
    let uncached = inp.saturating_sub(cached);
    (uncached as f64 * 2.50 + cached as f64 * 0.625 + out as f64 * 10.0) / 1_000_000.0
}

fn read_agy_hud_live_quota(home: &Path, now: i64) -> Option<(f64, String, f64, String, String)> {
    let p = home
        .join(".gemini")
        .join("antigravity-cli")
        .join("agy-hud-data")
        .join("kuro-quota.json");
    let raw = std::fs::read_to_string(p).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    if v.get("version").and_then(|x| x.as_i64()) != Some(1) {
        return None;
    }
    let observed_ms = v.get("time").and_then(|x| x.as_i64()).unwrap_or(0);
    let observed_s = observed_ms / 1000;
    // Ignore snapshots older than 12 hours
    if observed_s <= 0 || now - observed_s > 12 * 3600 {
        return None;
    }
    let parse_win = |key: &str| -> Option<(f64, String)> {
        let w = v.get(key)?;
        if w.is_null() {
            return None;
        }
        let reset_s = w.get("resetAt").and_then(|x| x.as_i64()).unwrap_or(0) / 1000;
        let used = w.get("used").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let expired = reset_s > 0 && reset_s <= now;
        let pct = if expired { 0.0 } else { used.clamp(0.0, 100.0) };
        let reset_txt = if reset_s > now {
            fmt_reset_in(reset_s, now)
        } else {
            "window clear".into()
        };
        Some((pct, reset_txt))
    };
    let (p5, r5) = parse_win("short").unwrap_or((0.0, "window clear".into()));
    let (p7, r7) = parse_win("weekly").unwrap_or((0.0, "window clear".into()));
    let group = v.get("key").and_then(|x| x.as_str()).unwrap_or("gemini").to_string();
    Some((p5, r5, p7, r7, group))
}

fn scan_antigravity(home: &Path, now: i64) -> (ToolQuota, u32) {
    let mut files = Vec::new();
    for base in [
        home.join(".gemini").join("antigravity-cli").join("brain"),
        home.join(".gemini").join("antigravity").join("brain"),
    ] {
        if base.exists() {
            collect_recent_files(&base, Some("transcript.jsonl"), "jsonl", 31 * 86400, &mut files);
        }
    }

    let cutoff_5h = now - 5 * 3600;
    let cutoff_24h = now - 86400;
    let cutoff_7d = now - 7 * 86400;
    let cutoff_30d = now - 30 * 86400;

    let mut usd_5h = 0.0;
    let mut usd_24h = 0.0;
    let mut usd_7d = 0.0;
    let mut usd_30d = 0.0;
    let mut tok_5h = 0u64;
    let mut tok_7d = 0u64;
    let mut oldest_5h = i64::MAX;
    let mut oldest_7d = i64::MAX;
    let mut today_sessions = 0u32;

    for f in &files {
        let Ok(file) = File::open(f) else {
            continue;
        };
        let mut session_today = false;
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if !line.contains("PLANNER_RESPONSE") {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if v.get("type").and_then(|x| x.as_str()) != Some("PLANNER_RESPONSE") {
                continue;
            }
            let Some(ts) = v.get("created_at").and_then(|x| x.as_str()).and_then(parse_iso_utc) else {
                continue;
            };
            if ts < cutoff_30d {
                continue;
            }
            let model = v.get("model").and_then(|x| x.as_str()).unwrap_or("gemini-pro");
            let inp = v.get("input_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
            let cr = v.get("cache_read_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
            let out = v.get("output_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
            let cost = estimate_gemini_cost(model, inp, out, cr);
            let billable_toks = inp + out * 4 + cr / 10;

            usd_30d += cost;
            if ts >= cutoff_7d {
                usd_7d += cost;
                tok_7d += billable_toks;
                oldest_7d = oldest_7d.min(ts);
            }
            if ts >= cutoff_24h {
                usd_24h += cost;
                session_today = true;
            }
            if ts >= cutoff_5h {
                usd_5h += cost;
                tok_5h += billable_toks;
                oldest_5h = oldest_5h.min(ts);
            }
        }
        if session_today {
            today_sessions += 1;
        }
    }

    // Prefer exact server-supplied Antigravity quota exported by agy-hud when available
    let (pct_5h, reset_5h, pct_7d, reset_7d, subtitle, detail_5h) =
        if let Some((p5, r5, p7, r7, group)) = read_agy_hud_live_quota(home, now) {
            (
                p5,
                r5,
                p7,
                r7,
                format!("Live {} quota · ≈${:.2} today", group, usd_24h),
                format!("{} · live", fmt_tokens(tok_5h)),
            )
        } else {
            let p5 = ((usd_5h / 50.0) * 100.0).min(100.0);
            let p7 = ((usd_7d / 350.0) * 100.0).min(100.0);
            let r5 = if oldest_5h < i64::MAX {
                fmt_reset_in(oldest_5h + 5 * 3600, now)
            } else {
                "window clear".into()
            };
            let r7 = if oldest_7d < i64::MAX {
                fmt_reset_in(oldest_7d + 7 * 86400, now)
            } else {
                "window clear".into()
            };
            (
                p5,
                r5,
                p7,
                r7,
                format!("Local logs · ≈${:.2} today", usd_24h),
                fmt_tokens(tok_5h),
            )
        };

    (
        ToolQuota {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            badge: "AGY".into(),
            subtitle,
            primary: QuotaWindow {
                label: "5-hour".into(),
                pct: pct_5h,
                detail: detail_5h,
                reset_text: reset_5h,
            },
            secondary: QuotaWindow {
                label: "7-day".into(),
                pct: pct_7d,
                detail: fmt_tokens(tok_7d),
                reset_text: reset_7d,
            },
            today_usd: usd_24h,
            month_usd: usd_30d,
            has_activity: usd_30d > 0.0 || !files.is_empty(),
        },
        today_sessions,
    )
}

fn scan_claude_code(home: &Path, now: i64) -> (ToolQuota, u32) {
    let mut files = Vec::new();
    let root = home.join(".claude").join("projects");
    if root.exists() {
        collect_recent_files(&root, None, "jsonl", 31 * 86400, &mut files);
    }

    let cutoff_5h = now - 5 * 3600;
    let cutoff_24h = now - 86400;
    let cutoff_7d = now - 7 * 86400;
    let cutoff_30d = now - 30 * 86400;

    let mut seen_ids = HashSet::new();
    let mut usd_5h = 0.0;
    let mut usd_24h = 0.0;
    let mut usd_7d = 0.0;
    let mut usd_30d = 0.0;
    let mut tok_5h = 0u64;
    let mut tok_7d = 0u64;
    let mut oldest_5h = i64::MAX;
    let mut oldest_7d = i64::MAX;
    let mut today_sessions = 0u32;

    for f in &files {
        let Ok(file) = File::open(f) else {
            continue;
        };
        let mut session_today = false;
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if !line.contains("\"usage\"") {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Some(msg) = v.get("message") else {
                continue;
            };
            let Some(usage) = msg.get("usage") else {
                continue;
            };
            // Deduplicate split streaming chunks by message.id
            if let Some(mid) = msg.get("id").and_then(|x| x.as_str()) {
                if !seen_ids.insert(mid.to_string()) {
                    continue;
                }
            }
            let Some(ts) = v.get("timestamp").and_then(|x| x.as_str()).and_then(parse_iso_utc) else {
                continue;
            };
            if ts < cutoff_30d {
                continue;
            }
            let model = msg.get("model").and_then(|x| x.as_str()).unwrap_or("sonnet");
            if model == "<synthetic>" {
                continue;
            }
            let inp = usage.get("input_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
            let out = usage.get("output_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
            let cw = usage
                .get("cache_creation_input_tokens")
                .and_then(|x| x.as_u64())
                .unwrap_or(0);
            let cr = usage
                .get("cache_read_input_tokens")
                .and_then(|x| x.as_u64())
                .unwrap_or(0);
            let cost = estimate_claude_cost(model, inp, out, cw, cr);
            let toks = inp + out + cw + cr;

            usd_30d += cost;
            if ts >= cutoff_7d {
                usd_7d += cost;
                tok_7d += toks;
                oldest_7d = oldest_7d.min(ts);
            }
            if ts >= cutoff_24h {
                usd_24h += cost;
                session_today = true;
            }
            if ts >= cutoff_5h {
                usd_5h += cost;
                tok_5h += toks;
                oldest_5h = oldest_5h.min(ts);
            }
        }
        if session_today {
            today_sessions += 1;
        }
    }

    // Claude Pro/Max rolling reference caps ($20 / 5h window, $160 / 7d window)
    let pct_5h = ((usd_5h / 20.0) * 100.0).min(100.0);
    let pct_7d = ((usd_7d / 160.0) * 100.0).min(100.0);

    let reset_5h = if oldest_5h < i64::MAX {
        fmt_reset_in(oldest_5h + 5 * 3600, now)
    } else {
        "window clear".into()
    };
    let reset_7d = if oldest_7d < i64::MAX {
        fmt_reset_in(oldest_7d + 7 * 86400, now)
    } else {
        "window clear".into()
    };

    (
        ToolQuota {
            id: "claude".into(),
            name: "Claude Code".into(),
            badge: "CC".into(),
            subtitle: format!("API ≈${:.2} today", usd_24h),
            primary: QuotaWindow {
                label: "5-hour".into(),
                pct: pct_5h,
                detail: fmt_tokens(tok_5h),
                reset_text: reset_5h,
            },
            secondary: QuotaWindow {
                label: "7-day".into(),
                pct: pct_7d,
                detail: fmt_tokens(tok_7d),
                reset_text: reset_7d,
            },
            today_usd: usd_24h,
            month_usd: usd_30d,
            has_activity: usd_30d > 0.0 || !files.is_empty(),
        },
        today_sessions,
    )
}

fn scan_codex(home: &Path, now: i64) -> (ToolQuota, u32) {
    let mut files = Vec::new();
    let root = home.join(".codex").join("sessions");
    if root.exists() {
        collect_recent_files(&root, None, "jsonl", 31 * 86400, &mut files);
    }

    let cutoff_24h = now - 86400;
    let mut latest_rl_ts = 0i64;
    let mut primary_pct = 0.0;
    let mut primary_label = "5-hour".to_string();
    let mut primary_reset = "window clear".to_string();
    let mut secondary_pct = 0.0;
    let mut secondary_label = "7-day".to_string();
    let mut secondary_reset = "window clear".to_string();
    let mut plan_type = String::new();
    let mut usd_24h = 0.0;
    let mut usd_30d = 0.0;
    let mut today_sessions = 0u32;

    for f in &files {
        let Ok(file) = File::open(f) else {
            continue;
        };
        let mut session_max_cost = 0.0f64;
        let mut session_today = false;
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if !line.contains("token_count") && !line.contains("rate_limits") {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let ts = v
                .get("timestamp")
                .and_then(|x| x.as_str())
                .and_then(parse_iso_utc)
                .unwrap_or(0);
            if ts >= cutoff_24h {
                session_today = true;
            }
            let payload = v.get("payload").unwrap_or(&v);

            if let Some(tot) = payload.pointer("/info/total_token_usage") {
                let inp = tot.get("input_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
                let cached = tot.get("cached_input_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
                let out = tot.get("output_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
                let c = estimate_openai_cost(inp, cached, out);
                if c > session_max_cost {
                    session_max_cost = c;
                }
            }

            if ts >= latest_rl_ts {
                if let Some(rl) = payload.get("rate_limits") {
                    latest_rl_ts = ts;
                    if let Some(pt) = rl.get("plan_type").and_then(|x| x.as_str()) {
                        plan_type = pt.to_string();
                    }
                    if let Some(p) = rl.get("primary") {
                        let used = p.get("used_percent").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let win_m = p.get("window_minutes").and_then(|x| x.as_i64()).unwrap_or(300);
                        let resets = p.get("resets_at").and_then(|x| x.as_i64()).unwrap_or(0);
                        primary_pct = if resets > 0 && resets <= now { 0.0 } else { used };
                        primary_label = if win_m >= 10080 {
                            format!("{}-day", win_m / 1440)
                        } else {
                            format!("{}-hour", (win_m / 60).max(1))
                        };
                        primary_reset = if resets > now {
                            fmt_reset_in(resets, now)
                        } else {
                            "window clear".into()
                        };
                    }
                    if let Some(s) = rl.get("secondary") {
                        if !s.is_null() {
                            let used = s.get("used_percent").and_then(|x| x.as_f64()).unwrap_or(0.0);
                            let win_m = s.get("window_minutes").and_then(|x| x.as_i64()).unwrap_or(10080);
                            let resets = s.get("resets_at").and_then(|x| x.as_i64()).unwrap_or(0);
                            secondary_pct = if resets > 0 && resets <= now { 0.0 } else { used };
                            secondary_label = if win_m >= 1440 {
                                format!("{}-day", win_m / 1440)
                            } else {
                                format!("{}-hour", (win_m / 60).max(1))
                            };
                            secondary_reset = if resets > now {
                                fmt_reset_in(resets, now)
                            } else {
                                "window clear".into()
                            };
                        }
                    }
                }
            }
        }
        usd_30d += session_max_cost;
        if session_today {
            usd_24h += session_max_cost;
            today_sessions += 1;
        }
    }

    let sub = if !plan_type.is_empty() {
        format!("Plan: {} · ≈${:.2} mo", plan_type, usd_30d)
    } else {
        format!("API ≈${:.2} today", usd_24h)
    };

    (
        ToolQuota {
            id: "codex".into(),
            name: "Codex CLI".into(),
            badge: "CX".into(),
            subtitle: sub,
            primary: QuotaWindow {
                label: primary_label,
                pct: primary_pct,
                detail: "live limit".into(),
                reset_text: primary_reset,
            },
            secondary: QuotaWindow {
                label: secondary_label,
                pct: secondary_pct,
                detail: "secondary".into(),
                reset_text: secondary_reset,
            },
            today_usd: usd_24h,
            month_usd: usd_30d,
            has_activity: !files.is_empty() || primary_pct > 0.0,
        },
        today_sessions,
    )
}

fn scan_cursor(home: &Path, now: i64) -> ToolQuota {
    let db_path = home.join(".cursor").join("ai-tracking").join("ai-code-tracking.db");
    let mut req_7d = 0u64;
    let mut req_30d = 0u64;
    if let Ok(conn) = Connection::open(db_path) {
        let c7 = (now - 7 * 86400) * 1000;
        let c30 = (now - 30 * 86400) * 1000;
        req_7d = conn
            .query_row(
                "SELECT COUNT(DISTINCT requestId) FROM ai_code_hashes WHERE timestamp >= ?1",
                [c7],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as u64;
        req_30d = conn
            .query_row(
                "SELECT COUNT(DISTINCT requestId) FROM ai_code_hashes WHERE timestamp >= ?1",
                [c30],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as u64;
    }

    let pct_week = ((req_7d as f64 / 150.0) * 100.0).min(100.0);
    let pct_plan = ((req_30d as f64 / 500.0) * 100.0).min(100.0);

    ToolQuota {
        id: "cursor".into(),
        name: "Cursor".into(),
        badge: "CR".into(),
        subtitle: format!("{} requests (30d)", req_30d),
        primary: QuotaWindow {
            label: "Plan (30d)".into(),
            pct: pct_plan,
            detail: format!("{}/500 req", req_30d),
            reset_text: "rolling 30d".into(),
        },
        secondary: QuotaWindow {
            label: "Weekly".into(),
            pct: pct_week,
            detail: format!("{} req", req_7d),
            reset_text: "rolling 7d".into(),
        },
        today_usd: 0.0,
        month_usd: 0.0,
        has_activity: req_30d > 0,
    }
}

pub fn scan_all_ai_usage() -> AiUsageSnapshot {
    let now = now_unix();
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    let (agy, agy_sess) = scan_antigravity(&home, now);
    let (claude, claude_sess) = scan_claude_code(&home, now);
    let (codex, codex_sess) = scan_codex(&home, now);
    let cursor = scan_cursor(&home, now);

    let tools = vec![agy, claude, codex, cursor];
    let today_spend_usd: f64 = tools.iter().map(|t| t.today_usd).sum();
    let month_spend_usd: f64 = tools.iter().map(|t| t.month_usd).sum();
    // Day-of-month pace forecast (simple linear run-rate from 30d or today)
    let month_forecast_usd = (month_spend_usd * 1.15).max(today_spend_usd * 30.0);

    AiUsageSnapshot {
        month_spend_usd,
        month_forecast_usd,
        today_spend_usd,
        today_sessions: agy_sess + claude_sess + codex_sess,
        tools,
        updated_at: now as u64,
    }
}
