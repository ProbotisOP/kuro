use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Response, Server, StatusCode};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentStatus {
    pub agent_id: String,
    pub name: String,
    pub state: String, // "thinking" | "running" | "approval" | "done" | "idle"
    pub message: String,
    pub context_pct: Option<f32>,
    pub cost_usd: Option<f32>,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApprovalItem {
    pub id: String,
    pub agent_id: String,
    pub agent_name: String,
    pub tool: String,
    pub summary: String,
    pub created_at: u64,
}

#[derive(Debug, Deserialize)]
struct ApprovalPayload {
    agent_id: Option<String>,
    agent_name: Option<String>,
    tool: String,
    summary: String,
    timeout_secs: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct NotifyPayload {
    app: Option<String>,
    title: String,
    body: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentsSnapshot {
    pub agents: Vec<AgentStatus>,
    pub approvals: Vec<ApprovalItem>,
    pub port: u16,
    pub token_path: String,
}

pub struct AgentHub {
    pub token: String,
    pub token_path: String,
    pub port: u16,
    agents: Mutex<HashMap<String, AgentStatus>>,
    approvals: Mutex<Vec<ApprovalItem>>,
    waiters: Mutex<HashMap<String, mpsc::Sender<String>>>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn load_or_create_token(data_dir: &PathBuf) -> (String, String) {
    let _ = std::fs::create_dir_all(data_dir);
    let path = data_dir.join("token");
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let t = existing.trim().to_string();
        if t.len() >= 32 {
            return (t, path.to_string_lossy().to_string());
        }
    }
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let tok: String = bytes.iter().map(|b| format!("{:02x}", b)).collect();
    let _ = std::fs::write(&path, &tok);
    (tok, path.to_string_lossy().to_string())
}

fn const_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

impl AgentHub {
    pub fn new(data_dir: &PathBuf) -> Arc<Self> {
        let (token, token_path) = load_or_create_token(data_dir);
        Arc::new(Self {
            token,
            token_path,
            port: 47821,
            agents: Mutex::new(HashMap::new()),
            approvals: Mutex::new(Vec::new()),
            waiters: Mutex::new(HashMap::new()),
        })
    }

    pub fn snapshot(&self) -> AgentsSnapshot {
        let mut agents: Vec<AgentStatus> = self
            .agents
            .lock()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default();
        agents.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        let approvals = self
            .approvals
            .lock()
            .map(|v| v.clone())
            .unwrap_or_default();
        AgentsSnapshot {
            agents,
            approvals,
            port: self.port,
            token_path: self.token_path.clone(),
        }
    }

    pub fn resolve_approval(&self, id: &str, decision: &str) -> bool {
        if let Ok(mut list) = self.approvals.lock() {
            list.retain(|a| a.id != id);
        }
        if let Ok(mut w) = self.waiters.lock() {
            if let Some(tx) = w.remove(id) {
                let _ = tx.send(decision.to_string());
                return true;
            }
        }
        false
    }

    pub fn clear_agent(&self, agent_id: &str) {
        if let Ok(mut m) = self.agents.lock() {
            m.remove(agent_id);
        }
    }

    pub fn inject_demo_approval(&self) {
        let id = format!("demo-{}", now_secs());
        if let Ok(mut m) = self.agents.lock() {
            m.insert(
                "claude-code".into(),
                AgentStatus {
                    agent_id: "claude-code".into(),
                    name: "Claude Code".into(),
                    state: "approval".into(),
                    message: "Waiting on shell tool".into(),
                    context_pct: Some(42.0),
                    cost_usd: Some(0.18),
                    updated_at: now_secs(),
                },
            );
        }
        if let Ok(mut a) = self.approvals.lock() {
            a.push(ApprovalItem {
                id,
                agent_id: "claude-code".into(),
                agent_name: "Claude Code".into(),
                tool: "Bash".into(),
                summary: "cargo test --workspace".into(),
                created_at: now_secs(),
            });
        }
    }
}

pub fn spawn_agent_server<F, N>(hub: Arc<AgentHub>, on_update: F, on_notify: N)
where
    F: Fn(bool) + Send + Sync + 'static,
    N: Fn(String, String, String) + Send + Sync + 'static,
{
    let on_update = Arc::new(on_update);
    let on_notify = Arc::new(on_notify);
    std::thread::Builder::new()
        .name("kuro-agent-http".into())
        .spawn(move || {
            let Ok(server) = Server::http(format!("127.0.0.1:{}", hub.port)) else {
                return;
            };
            for mut req in server.incoming_requests() {
                let hub_c = Arc::clone(&hub);
                let cb = Arc::clone(&on_update);
                let ncb = Arc::clone(&on_notify);
                // Handle each request on a short-lived thread so long-poll /api/approve never blocks other requests
                std::thread::spawn(move || {
                    // Reject browser cross-origin / CSRF / DNS rebinding attempts
                    let has_origin = req
                        .headers()
                        .iter()
                        .any(|h| h.field.equiv("Origin"));
                    if has_origin {
                        let _ = req.respond(
                            Response::from_string(r#"{"error":"origin forbidden"}"#)
                                .with_status_code(StatusCode(403)),
                        );
                        return;
                    }

                    // Enforce bearer token
                    let expected = format!("Bearer {}", hub_c.token);
                    let auth_ok = req
                        .headers()
                        .iter()
                        .find(|h| h.field.equiv("Authorization"))
                        .map(|h| const_eq(h.value.as_str(), &expected))
                        .unwrap_or(false);
                    if !auth_ok {
                        let _ = req.respond(
                            Response::from_string(r#"{"error":"unauthorized"}"#)
                                .with_status_code(StatusCode(401)),
                        );
                        return;
                    }

                    let json_hdr = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
                    let url = req.url().to_string();

                    if *req.method() == Method::Get && url == "/api/health" {
                        let _ = req.respond(Response::from_string(r#"{"ok":true}"#).with_header(json_hdr));
                        return;
                    }

                    if *req.method() == Method::Post && url == "/api/notify" {
                        let mut body = String::new();
                        let _ = req.as_reader().read_to_string(&mut body);
                        if let Ok(p) = serde_json::from_str::<NotifyPayload>(&body) {
                            ncb(
                                p.app.unwrap_or_else(|| "Message".into()),
                                p.title,
                                p.body.unwrap_or_default(),
                            );
                            let _ = req.respond(Response::from_string(r#"{"ok":true}"#).with_header(json_hdr));
                        } else {
                            let _ = req.respond(
                                Response::from_string(r#"{"error":"invalid json"}"#)
                                    .with_status_code(StatusCode(400)),
                            );
                        }
                        return;
                    }

                    if *req.method() == Method::Post && url == "/api/status" {
                        let mut body = String::new();
                        let _ = req.as_reader().read_to_string(&mut body);
                        if let Ok(mut st) = serde_json::from_str::<AgentStatus>(&body) {
                            st.updated_at = now_secs();
                            if let Ok(mut m) = hub_c.agents.lock() {
                                m.insert(st.agent_id.clone(), st);
                            }
                            cb(false);
                            let _ = req.respond(Response::from_string(r#"{"ok":true}"#).with_header(json_hdr));
                        } else {
                            let _ = req.respond(
                                Response::from_string(r#"{"error":"invalid json"}"#)
                                    .with_status_code(StatusCode(400)),
                            );
                        }
                        return;
                    }

                    if *req.method() == Method::Post && url == "/api/approve" {
                        let mut body = String::new();
                        let _ = req.as_reader().read_to_string(&mut body);
                        let Ok(payload) = serde_json::from_str::<ApprovalPayload>(&body) else {
                            let _ = req.respond(
                                Response::from_string(r#"{"error":"invalid json"}"#)
                                    .with_status_code(StatusCode(400)),
                            );
                            return;
                        };
                        let id = format!("apr-{}-{}", now_secs(), rand::thread_rng().next_u32());
                        let (tx, rx) = mpsc::channel::<String>();
                        let item = ApprovalItem {
                            id: id.clone(),
                            agent_id: payload.agent_id.unwrap_or_else(|| "agent".into()),
                            agent_name: payload.agent_name.unwrap_or_else(|| "Coding Agent".into()),
                            tool: payload.tool,
                            summary: payload.summary,
                            created_at: now_secs(),
                        };
                        if let Ok(mut w) = hub_c.waiters.lock() {
                            w.insert(id.clone(), tx);
                        }
                        if let Ok(mut a) = hub_c.approvals.lock() {
                            a.push(item);
                        }
                        cb(true);

                        let timeout = Duration::from_secs(payload.timeout_secs.unwrap_or(120).min(300));
                        let decision = rx.recv_timeout(timeout).unwrap_or_else(|_| "timeout".into());
                        if decision == "timeout" {
                            if let Ok(mut a) = hub_c.approvals.lock() {
                                a.retain(|x| x.id != id);
                            }
                            if let Ok(mut w) = hub_c.waiters.lock() {
                                w.remove(&id);
                            }
                            cb(false);
                        }
                        let resp = format!(r#"{{"decision":"{}"}}"#, decision);
                        let _ = req.respond(Response::from_string(resp).with_header(json_hdr));
                        return;
                    }

                    let _ = req.respond(
                        Response::from_string(r#"{"error":"not found"}"#)
                            .with_status_code(StatusCode(404)),
                    );
                });
            }
        })
        .ok();
}
