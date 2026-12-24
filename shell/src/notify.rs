//! org.freedesktop.Notifications: Flakes shows the notifications itself.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use zbus::interface;
use zbus::zvariant::{OwnedValue, Structure, Value};

#[derive(Clone, Debug, Default)]
pub struct Notification {
    pub id: u32,
    pub app: String,
    pub icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<(String, String)>,
    pub urgency: u8,
    pub timeout_ms: i32,
    /// width, height, rowstride, has alpha, bytes (RGB or RGBA)
    pub image: Option<(i32, i32, i32, bool, Vec<u8>)>,
    pub image_path: String,
    pub desktop_entry: String,
    pub transient: bool,
}

pub enum Event {
    Show(Notification),
    Close(u32),
}

type Sink = Box<dyn Fn(Event) + Send + Sync>;

struct Server {
    next: AtomicU32,
    sink: Sink,
}

fn hint_u8(h: &HashMap<String, OwnedValue>, k: &str) -> Option<u8> {
    match &**h.get(k)? {
        Value::U8(v) => Some(*v),
        Value::U32(v) => Some(*v as u8),
        Value::I32(v) => Some(*v as u8),
        _ => None,
    }
}
fn hint_str(h: &HashMap<String, OwnedValue>, k: &str) -> String {
    match h.get(k).map(|v| &**v) { Some(Value::Str(s)) => s.to_string(), _ => String::new() }
}
fn hint_bool(h: &HashMap<String, OwnedValue>, k: &str) -> bool {
    matches!(h.get(k).map(|v| &**v), Some(Value::Bool(true)))
}

fn image_data(v: &OwnedValue) -> Option<(i32, i32, i32, bool, Vec<u8>)> {
    let st = Structure::try_from(v.try_clone().ok()?).ok()?;
    let f = st.fields();
    let i = |n: usize| match f.get(n) { Some(Value::I32(x)) => Some(*x), _ => None };
    let alpha = matches!(f.get(3), Some(Value::Bool(true)));
    let bytes: Vec<u8> = Vec::try_from(f.get(6)?.try_clone().ok()?).ok()?;
    Some((i(0)?, i(1)?, i(2)?, alpha, bytes))
}

/// Strips the little HTML some apps put in bodies.
pub fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").trim().to_string()
}

#[interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<String> {
        ["body", "actions", "icon-static", "persistence", "body-markup"].map(String::from).to_vec()
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id > 0 { replaces_id } else { self.next.fetch_add(1, Ordering::Relaxed) };
        let image = hints.get("image-data").or_else(|| hints.get("image_data")).or_else(|| hints.get("icon_data")).and_then(image_data);
        let mut image_path = hint_str(&hints, "image-path");
        if image_path.is_empty() { image_path = hint_str(&hints, "image_path"); }
        // notify-send passes its -i value as image-path too; a name is an icon
        let mut app_icon = app_icon;
        let image_path = image_path.trim_start_matches("file://").to_string();
        let image_path = if image_path.starts_with('/') { image_path } else {
            if app_icon.is_empty() { app_icon = image_path; }
            String::new()
        };
        let n = Notification {
            id,
            app: app_name,
            icon: app_icon,
            summary: plain(&summary),
            body: plain(&body),
            actions: actions.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].clone(), c[1].clone())).collect(),
            urgency: hint_u8(&hints, "urgency").unwrap_or(1),
            timeout_ms: expire_timeout,
            image,
            image_path,
            desktop_entry: hint_str(&hints, "desktop-entry"),
            transient: hint_bool(&hints, "transient"),
        };
        (self.sink)(Event::Show(n));
        id
    }

    fn close_notification(&self, id: u32) {
        (self.sink)(Event::Close(id));
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        ("Flakes".into(), "Flakes".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into())
    }
}

static CONN: OnceLock<zbus::blocking::Connection> = OnceLock::new();

/// Becomes the notification daemon. False if another one already runs.
pub fn serve(sink: impl Fn(Event) + Send + Sync + 'static) -> bool {
    let server = Server { next: AtomicU32::new(1), sink: Box::new(sink) };
    let conn = zbus::blocking::connection::Builder::session()
        .and_then(|b| b.name("org.freedesktop.Notifications"))
        .and_then(|b| b.serve_at("/org/freedesktop/Notifications", server))
        .and_then(|b| b.build());
    match conn {
        Ok(c) => { let _ = CONN.set(c); true }
        Err(e) => { eprintln!("flakes: notifications: {e} (another notification daemon is running?)"); false }
    }
}

/// reason: 1 expired, 2 dismissed, 3 closed by a call
pub fn closed(id: u32, reason: u32) {
    if let Some(c) = CONN.get() {
        let _ = c.emit_signal(None::<&str>, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "NotificationClosed", &(id, reason));
    }
}

pub fn action(id: u32, key: &str) {
    if let Some(c) = CONN.get() {
        let _ = c.emit_signal(None::<&str>, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "ActionInvoked", &(id, key));
    }
}

/// Sends a notification to whoever runs the daemon (Flakes itself, usually).
pub fn send(app: &str, icon: &str, summary: &str, body: &str) {
    let Ok(c) = zbus::blocking::Connection::session() else { return };
    let hints: HashMap<&str, Value> = HashMap::new();
    let _ = c.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &(app, 0u32, icon, summary, body, Vec::<&str>::new(), hints, 5000i32),
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn markup() {
        assert_eq!(super::plain("<b>Hi</b> &amp; <a href=\"x\">bye</a>"), "Hi & bye");
    }
}
