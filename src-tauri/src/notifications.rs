use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    pub created_at: u64,
    pub read: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotificationsSnapshot {
    pub items: Vec<NotificationItem>,
    pub unread: usize,
    pub win_listener_status: String, // "allowed" | "denied" | "unspecified" | "unavailable"
}

pub struct NotificationHub {
    items: Mutex<Vec<NotificationItem>>,
    seen_win_ids: Mutex<HashSet<u32>>,
    status: Mutex<String>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl NotificationHub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            items: Mutex::new(Vec::new()),
            seen_win_ids: Mutex::new(HashSet::new()),
            status: Mutex::new("unspecified".into()),
        })
    }

    pub fn push(&self, app: String, title: String, body: String) -> NotificationItem {
        let ts = now_secs();
        let item = NotificationItem {
            id: format!("msg-{}-{}", ts, rand::random::<u16>()),
            app: if app.is_empty() { "Message".into() } else { app },
            title,
            body,
            created_at: ts,
            read: false,
        };
        if let Ok(mut g) = self.items.lock() {
            g.insert(0, item.clone());
            g.truncate(25);
        }
        item
    }

    pub fn dismiss(&self, id: &str) {
        if let Ok(mut g) = self.items.lock() {
            g.retain(|x| x.id != id);
        }
    }

    pub fn mark_all_read(&self) {
        if let Ok(mut g) = self.items.lock() {
            for item in g.iter_mut() {
                item.read = true;
            }
        }
    }

    pub fn clear_all(&self) {
        if let Ok(mut g) = self.items.lock() {
            g.clear();
        }
    }

    pub fn snapshot(&self) -> NotificationsSnapshot {
        let items = self.items.lock().map(|g| g.clone()).unwrap_or_default();
        let unread = items.iter().filter(|x| !x.read).count();
        let win_listener_status = self
            .status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| "unavailable".into());
        NotificationsSnapshot {
            items,
            unread,
            win_listener_status,
        }
    }

    fn set_status(&self, s: &str) {
        if let Ok(mut g) = self.status.lock() {
            *g = s.to_string();
        }
    }

    fn poll_windows_once(&self) -> Vec<NotificationItem> {
        let Ok(listener) = UserNotificationListener::Current() else {
            self.set_status("unavailable");
            return vec![];
        };
        let access = listener
            .GetAccessStatus()
            .unwrap_or(UserNotificationListenerAccessStatus::Unspecified);
        match access {
            UserNotificationListenerAccessStatus::Allowed => self.set_status("allowed"),
            UserNotificationListenerAccessStatus::Denied => {
                self.set_status("denied");
                return vec![];
            }
            _ => {
                // Attempt one-time request (succeeds if packaged/permitted, harmless otherwise)
                if let Ok(req) = listener.RequestAccessAsync() {
                    if let Ok(st) = req.get() {
                        if st == UserNotificationListenerAccessStatus::Allowed {
                            self.set_status("allowed");
                        } else {
                            self.set_status("denied");
                            return vec![];
                        }
                    } else {
                        self.set_status("unavailable");
                        return vec![];
                    }
                } else {
                    self.set_status("unavailable");
                    return vec![];
                }
            }
        }

        let Ok(async_op) = listener.GetNotificationsAsync(NotificationKinds::Toast) else {
            return vec![];
        };
        let Ok(list) = async_op.get() else {
            return vec![];
        };

        let mut newly_added = Vec::new();
        let count = list.Size().unwrap_or(0);
        for i in 0..count {
            let Ok(un) = list.GetAt(i) else {
                continue;
            };
            let wid = un.Id().unwrap_or(0);
            let is_new = self
                .seen_win_ids
                .lock()
                .map(|mut s| s.insert(wid))
                .unwrap_or(false);
            if !is_new {
                continue;
            }
            let app = un
                .AppInfo()
                .ok()
                .and_then(|ai| ai.DisplayInfo().ok())
                .and_then(|di| di.DisplayName().ok())
                .map(|s| s.to_string())
                .unwrap_or_else(|| "Windows".into());

            let mut title = String::new();
            let mut body = String::new();
            if let Ok(notif) = un.Notification() {
                if let Ok(visual) = notif.Visual() {
                    if let Ok(binding_name) = KnownNotificationBindings::ToastGeneric() {
                        if let Ok(binding) = visual.GetBinding(&binding_name) {
                            if let Ok(texts) = binding.GetTextElements() {
                                let tcount = texts.Size().unwrap_or(0);
                                if tcount >= 1 {
                                    title = texts
                                        .GetAt(0)
                                        .ok()
                                        .and_then(|t| t.Text().ok())
                                        .map(|s| s.to_string())
                                        .unwrap_or_default();
                                }
                                if tcount >= 2 {
                                    body = texts
                                        .GetAt(1)
                                        .ok()
                                        .and_then(|t| t.Text().ok())
                                        .map(|s| s.to_string())
                                        .unwrap_or_default();
                                }
                            }
                        }
                    }
                }
            }
            if !title.is_empty() || !body.is_empty() {
                let item = self.push(app, title, body);
                newly_added.push(item);
            }
        }
        newly_added
    }
}

pub fn spawn_notification_poller<F>(hub: Arc<NotificationHub>, on_new: F)
where
    F: Fn(NotificationItem) + Send + Sync + 'static,
{
    std::thread::Builder::new()
        .name("kuro-notifs".into())
        .spawn(move || {
            // Initial silent seed so old pre-existing notifications don't all pop as banners
            let _ = hub.poll_windows_once();
            hub.mark_all_read();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(2));
                let fresh = hub.poll_windows_once();
                for item in fresh {
                    on_new(item);
                }
            }
        })
        .ok();
}
