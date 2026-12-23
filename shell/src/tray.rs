//! System tray: Flakes is the StatusNotifierWatcher and host, shows the
//! items' icons and their menus (com.canonical.dbusmenu).

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use zbus::blocking::Connection;
use zbus::interface;
use zbus::message::Header;
use zbus::zvariant::{OwnedValue, Type, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub key: String,
    pub bus: String,
    pub path: String,
    pub title: String,
    pub icon_name: String,
    pub theme_path: String,
    /// ARGB32 pixmap (biggest), width, height
    pub pixmap: Option<(i32, i32, Vec<u8>)>,
    pub menu: String,
    pub is_menu: bool,
    pub passive: bool,
}

#[derive(Clone, Debug)]
pub struct MenuEntry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    pub checkable: bool,
    pub checked: bool,
    pub depth: i32,
}

type Items = Arc<Mutex<Vec<(String, String)>>>;

struct Watcher {
    items: Items,
    changed: Arc<dyn Fn() + Send + Sync>,
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: String, #[zbus(header)] hdr: Header<'_>) {
        let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
        let (bus, path) = if service.starts_with('/') { (sender, service) } else { (service, "/StatusNotifierItem".to_string()) };
        if let Ok(mut v) = self.items.lock() {
            if !v.iter().any(|(b, p)| *b == bus && *p == path) { v.push((bus, path)); }
        }
        (self.changed)();
    }
    fn register_status_notifier_host(&self, _service: String) {}
    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.lock().map(|v| v.iter().map(|(b, p)| format!("{b}{p}")).collect()).unwrap_or_default()
    }
    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool { true }
    #[zbus(property)]
    fn protocol_version(&self) -> i32 { 0 }
}

static STATE: OnceLock<(Connection, Items)> = OnceLock::new();

/// Starts the watcher; `changed` runs (on a D-Bus thread) when items come or go.
pub fn start(changed: impl Fn() + Send + Sync + 'static) -> bool {
    let items: Items = Arc::new(Mutex::new(Vec::new()));
    let changed: Arc<dyn Fn() + Send + Sync> = Arc::new(changed);
    let w = Watcher { items: items.clone(), changed: changed.clone() };
    let conn = zbus::blocking::connection::Builder::session()
        .and_then(|b| b.name("org.kde.StatusNotifierWatcher"))
        .and_then(|b| b.serve_at("/StatusNotifierWatcher", w))
        .and_then(|b| b.build());
    let conn = match conn {
        Ok(c) => c,
        Err(e) => { eprintln!("flakes: tray: {e} (another tray is running?)"); return false; }
    };
    let _ = conn.emit_signal(None::<&str>, "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher", "StatusNotifierHostRegistered", &());
    let _ = STATE.set((conn, items));
    // Items that quit disappear: check their bus names now and then.
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let Some((conn, items)) = STATE.get() else { return };
        let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(conn) else { continue };
        let mut gone = false;
        if let Ok(mut v) = items.lock() {
            v.retain(|(b, _)| {
                let alive = zbus::names::BusName::try_from(b.as_str()).ok().and_then(|n| dbus.name_has_owner(n).ok()).unwrap_or(false);
                gone |= !alive;
                alive
            });
        }
        if gone { changed(); }
    });
    true
}

fn get_str(m: &HashMap<String, OwnedValue>, k: &str) -> String {
    match m.get(k).map(|v| &**v) {
        Some(Value::Str(s)) => s.to_string(),
        Some(Value::ObjectPath(p)) => p.to_string(),
        _ => String::new(),
    }
}

/// The items and their current icons, titles and menus.
pub fn items() -> Vec<Item> {
    let Some((conn, list)) = STATE.get() else { return vec![] };
    let list = list.lock().map(|v| v.clone()).unwrap_or_default();
    let mut out = vec![];
    for (bus, path) in list {
        let props = conn.call_method(Some(bus.as_str()), path.as_str(), Some("org.freedesktop.DBus.Properties"), "GetAll", &("org.kde.StatusNotifierItem",))
            .ok()
            .and_then(|r| r.body().deserialize::<HashMap<String, OwnedValue>>().ok());
        let Some(p) = props else { continue };
        let pixmap = p.get("IconPixmap").and_then(|v| Vec::<(i32, i32, Vec<u8>)>::try_from(v.try_clone().ok()?).ok())
            .and_then(|mut v| { v.sort_by_key(|x| x.0); v.pop() });
        out.push(Item {
            key: format!("{bus}{path}"),
            title: { let t = get_str(&p, "Title"); if t.is_empty() { get_str(&p, "Id") } else { t } },
            icon_name: get_str(&p, "IconName"),
            theme_path: get_str(&p, "IconThemePath"),
            pixmap,
            menu: get_str(&p, "Menu"),
            is_menu: matches!(p.get("ItemIsMenu").map(|v| &**v), Some(Value::Bool(true))),
            passive: get_str(&p, "Status") == "Passive",
            bus,
            path,
        });
    }
    out
}

/// Left click: Activate (or the menu, for items that are only a menu).
pub fn activate(it: &Item, x: i32, y: i32) -> bool {
    let Some((conn, _)) = STATE.get() else { return false };
    if it.is_menu { return false; }
    conn.call_method(Some(it.bus.as_str()), it.path.as_str(), Some("org.kde.StatusNotifierItem"), "Activate", &(x, y)).is_ok()
}

#[derive(Deserialize, Type, Debug)]
struct Layout {
    id: i32,
    props: HashMap<String, OwnedValue>,
    children: Vec<OwnedValue>,
}

fn layout_from(v: &OwnedValue) -> Option<Layout> {
    let st = zbus::zvariant::Structure::try_from(v.try_clone().ok()?).ok()?;
    let f = st.fields();
    let id = match f.first()? { Value::I32(i) => *i, _ => return None };
    let props: HashMap<String, OwnedValue> = HashMap::try_from(f.get(1)?.try_clone().ok()?).ok()?;
    let children: Vec<OwnedValue> = match f.get(2)? {
        Value::Array(a) => a.iter().filter_map(|x| x.try_clone().ok()).filter_map(|x| OwnedValue::try_from(x).ok()).collect(),
        _ => vec![],
    };
    Some(Layout { id, props, children })
}

fn flatten(l: &Layout, depth: i32, out: &mut Vec<MenuEntry>) {
    for c in &l.children {
        let Some(c) = layout_from(c) else { continue };
        let p = &c.props;
        let visible = !matches!(p.get("visible").map(|v| &**v), Some(Value::Bool(false)));
        if !visible { continue; }
        let separator = get_str(p, "type") == "separator";
        let label = get_str(p, "label").replace("__", "\u{1}").replace('_', "").replace('\u{1}', "_");
        let toggle = get_str(p, "toggle-type");
        let checked = matches!(p.get("toggle-state").map(|v| &**v), Some(Value::I32(1)));
        let enabled = !matches!(p.get("enabled").map(|v| &**v), Some(Value::Bool(false)));
        let sub = get_str(p, "children-display") == "submenu" || !c.children.is_empty();
        out.push(MenuEntry { id: c.id, label, enabled: enabled && !sub, separator, checkable: !toggle.is_empty(), checked, depth });
        if sub { flatten(&c, depth + 1, out); }
    }
}

pub fn menu(it: &Item) -> Vec<MenuEntry> {
    let Some((conn, _)) = STATE.get() else { return vec![] };
    if it.menu.is_empty() || it.menu == "/" { return vec![]; }
    let _ = conn.call_method(Some(it.bus.as_str()), it.menu.as_str(), Some("com.canonical.dbusmenu"), "AboutToShow", &(0i32,));
    let reply = conn.call_method(Some(it.bus.as_str()), it.menu.as_str(), Some("com.canonical.dbusmenu"), "GetLayout", &(0i32, -1i32, Vec::<&str>::new()));
    let Ok(reply) = reply else { return vec![] };
    let Ok((_rev, root)) = reply.body().deserialize::<(u32, Layout)>() else { return vec![] };
    let mut out = vec![];
    flatten(&root, 0, &mut out);
    out
}

pub fn menu_click(it: &Item, id: i32) {
    if let Some((conn, _)) = STATE.get() {
        let _ = conn.call_method(Some(it.bus.as_str()), it.menu.as_str(), Some("com.canonical.dbusmenu"), "Event", &(id, "clicked", Value::from(0i32), 0u32));
    }
}

/// The item's icon as an image: pixmap, theme path or icon theme.
pub fn icon(it: &Item, icons: &mut crate::apps::Icons) -> slint::Image {
    if !it.theme_path.is_empty() && !it.icon_name.is_empty() {
        for ext in ["svg", "png"] {
            let p = std::path::Path::new(&it.theme_path).join(format!("{}.{ext}", it.icon_name));
            if let Ok(i) = slint::Image::load_from_path(&p) { return i; }
        }
    }
    if !it.icon_name.is_empty() && icons.path(&it.icon_name).is_some() { return icons.image(&it.icon_name); }
    if let Some((w, h, data)) = &it.pixmap {
        if *w > 0 && *h > 0 && data.len() >= (*w * *h * 4) as usize {
            let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(*w as u32, *h as u32);
            for (px, src) in buf.make_mut_slice().iter_mut().zip(data.chunks_exact(4)) {
                // network byte order ARGB
                *px = slint::Rgba8Pixel { r: src[1], g: src[2], b: src[3], a: src[0] };
            }
            return slint::Image::from_rgba8(buf);
        }
    }
    icons.image(if it.icon_name.is_empty() { "application-x-executable" } else { &it.icon_name })
}
