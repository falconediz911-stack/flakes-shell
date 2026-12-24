//! Installed apps (.desktop files), their icons, search and launching.

use crate::config::{cache_dir, home};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub generic: String,
    pub comment: String,
    pub icon: String,
    pub exec: String,
    pub terminal: bool,
    pub keywords: String,
    pub wm_class: String,
}

fn data_dirs() -> Vec<PathBuf> {
    let mut v = vec![std::env::var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|_| home().join(".local/share"))];
    let sys = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    v.extend(sys.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    for extra in ["/var/lib/flatpak/exports/share", "/usr/share"] {
        let p = PathBuf::from(extra);
        if !v.contains(&p) { v.push(p); }
    }
    v.push(home().join(".local/share/flatpak/exports/share"));
    v
}

fn parse(path: &Path, id: &str) -> Option<App> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut a = App { id: id.into(), ..Default::default() };
    let mut in_entry = false;
    let mut hidden = false;
    let mut kind_app = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') { in_entry = line == "[Desktop Entry]"; continue; }
        if !in_entry { continue; }
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim();
        match k.trim() {
            "Name" => a.name = v.into(),
            "GenericName" => a.generic = v.into(),
            "Comment" => a.comment = v.into(),
            "Icon" => a.icon = v.into(),
            "Exec" => a.exec = v.into(),
            "Terminal" => a.terminal = v == "true",
            "Keywords" => a.keywords = v.replace(';', " "),
            "StartupWMClass" => a.wm_class = v.into(),
            "Type" => kind_app = v == "Application",
            "NoDisplay" | "Hidden" => hidden |= v == "true",
            "OnlyShowIn" => hidden |= !v.split(';').any(|d| d.eq_ignore_ascii_case("Hyprland") || d.is_empty()),
            _ => {}
        }
    }
    (kind_app && !hidden && !a.name.is_empty() && !a.exec.is_empty()).then_some(a)
}

pub fn all() -> Vec<App> {
    let mut seen: HashMap<String, App> = HashMap::new();
    for d in data_dirs() {
        let dir = d.join("applications");
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "desktop") { continue; }
            let id = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if seen.contains_key(&id) { continue; }
            if let Some(a) = parse(&p, &id) { seen.insert(id, a); }
        }
    }
    let mut v: Vec<App> = seen.into_values().collect();
    v.sort_by_key(|a| a.name.to_lowercase());
    v
}

/// The command without desktop-entry field codes (%U, %f ...).
pub fn command(a: &App, terminal: &str) -> String {
    let cmd: Vec<&str> = a.exec.split_whitespace().filter(|w| !(w.len() == 2 && w.starts_with('%'))).collect();
    let cmd = cmd.join(" ");
    if a.terminal { format!("{terminal} -e {cmd}") } else { cmd }
}

// ------------------------------------------------------------ usage counts

fn counts_path() -> PathBuf { cache_dir().join("launch-counts.json") }

pub fn counts() -> HashMap<String, u32> {
    std::fs::read_to_string(counts_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn count_launch(id: &str) {
    let mut c = counts();
    *c.entry(id.into()).or_insert(0) += 1;
    let _ = std::fs::write(counts_path(), serde_json::to_string(&c).unwrap_or_default());
}

/// Best matches first: name start, word start, anywhere, then letters in order.
pub fn search<'a>(apps: &'a [App], q: &str, counts: &HashMap<String, u32>) -> Vec<&'a App> {
    let q = q.trim().to_lowercase();
    let mut scored: Vec<(i64, &App)> = apps
        .iter()
        .filter_map(|a| {
            let boost = (*counts.get(&a.id).unwrap_or(&0) as i64).min(50) * 3;
            if q.is_empty() { return Some((boost, a)); }
            let name = a.name.to_lowercase();
            let s = if name.starts_with(&q) { 1000 }
                else if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q)) { 800 }
                else if name.contains(&q) { 600 }
                else if a.generic.to_lowercase().contains(&q) || a.keywords.to_lowercase().contains(&q) || a.id.to_lowercase().contains(&q) { 400 }
                else if a.comment.to_lowercase().contains(&q) { 200 }
                else if subsequence(&name, &q) { 100 }
                else { return None };
            Some((s + boost - name.len() as i64 / 4, a))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().map(|(_, a)| a).collect()
}

fn subsequence(hay: &str, needle: &str) -> bool {
    let mut it = hay.chars();
    needle.chars().all(|c| it.any(|h| h == c))
}

/// The app for a window class (Hyprland's `class`).
pub fn for_class<'a>(apps: &'a [App], class: &str) -> Option<&'a App> {
    if class.is_empty() { return None; }
    let c = class.to_lowercase();
    apps.iter().find(|a| a.wm_class.eq_ignore_ascii_case(class))
        .or_else(|| apps.iter().find(|a| a.id.to_lowercase() == c))
        .or_else(|| apps.iter().find(|a| a.id.to_lowercase().ends_with(&format!(".{c}"))))
        .or_else(|| apps.iter().find(|a| a.name.to_lowercase() == c))
        .or_else(|| apps.iter().find(|a| a.exec.split_whitespace().next().is_some_and(|e| e.rsplit('/').next().is_some_and(|b| b.to_lowercase() == c))))
}

// ------------------------------------------------------------ icons

pub struct Icons {
    themes: Vec<String>,
    index: HashMap<String, PathBuf>,
    cache: HashMap<String, slint::Image>,
}

fn icon_theme() -> String {
    let kde = home().join(".config/kdeglobals");
    if let Ok(t) = std::fs::read_to_string(kde) {
        let mut in_icons = false;
        for l in t.lines() {
            if l.starts_with('[') { in_icons = l == "[Icons]"; continue; }
            if in_icons { if let Some(v) = l.strip_prefix("Theme=") { return v.trim().into(); } }
        }
    }
    if let Ok(t) = std::fs::read_to_string(home().join(".config/gtk-3.0/settings.ini")) {
        for l in t.lines() { if let Some(v) = l.strip_prefix("gtk-icon-theme-name=") { return v.trim().into(); } }
    }
    "breeze-dark".into()
}

fn size_rank(path: &Path) -> i32 {
    let s = path.to_string_lossy();
    if s.ends_with(".svg") || s.contains("scalable") { return 1000; }
    for part in s.split('/') {
        let n: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(v) = n.parse::<i32>() { if (16..=1024).contains(&v) { return v.min(256); } }
    }
    10
}

impl Icons {
    pub fn new() -> Self {
        let t = icon_theme();
        let mut themes = vec![t.clone()];
        for f in ["breeze-dark", "breeze", "Papirus-Dark", "Adwaita", "hicolor"] {
            if !themes.iter().any(|x| x == f) { themes.push(f.into()); }
        }
        let mut me = Icons { themes, index: HashMap::new(), cache: HashMap::new() };
        me.build_index();
        me
    }

    fn build_index(&mut self) {
        let mut roots: Vec<PathBuf> = vec![home().join(".local/share/icons"), home().join(".icons")];
        for d in data_dirs() { roots.push(d.join("icons")); }
        // Themes in order: the best size within a theme, and later themes
        // only fill the names earlier ones lack.
        for theme in self.themes.clone() {
            let mut here: HashMap<String, PathBuf> = HashMap::new();
            for r in &roots {
                let dir = r.join(&theme);
                if !dir.is_dir() { continue; }
                walk(&dir, &mut |p| {
                    let s = p.to_string_lossy();
                    if !(s.contains("/apps") || s.contains("/applications") || s.contains("/places") || s.contains("/devices") || s.contains("/status")) { return; }
                    let Some(stem) = p.file_stem().map(|x| x.to_string_lossy().into_owned()) else { return };
                    if here.get(&stem).is_none_or(|old| size_rank(old) < size_rank(p)) { here.insert(stem, p.to_path_buf()); }
                }, 0);
            }
            for (k, v) in here { self.index.entry(k).or_insert(v); }
        }
        let mut pixmaps: Vec<PathBuf> = data_dirs().iter().map(|d| d.join("pixmaps")).collect();
        pixmaps.dedup();
        for px in pixmaps {
            if let Ok(rd) = std::fs::read_dir(px) {
                for e in rd.flatten() {
                    if let Some(stem) = e.path().file_stem().map(|x| x.to_string_lossy().into_owned()) {
                        self.index.entry(stem).or_insert(e.path());
                    }
                }
            }
        }
    }

    pub fn path(&self, name: &str) -> Option<PathBuf> {
        if name.starts_with('/') { return Path::new(name).exists().then(|| PathBuf::from(name)); }
        self.index.get(name).cloned()
            .or_else(|| self.index.get(&name.to_lowercase()).cloned())
    }

    /// The icon as a Slint image (cached); a generic one when not found.
    pub fn image(&mut self, name: &str) -> slint::Image {
        if let Some(i) = self.cache.get(name) { return i.clone(); }
        let img = self.path(name).or_else(|| self.path("application-x-executable")).or_else(|| self.path("applications-other"))
            .and_then(|p| slint::Image::load_from_path(&p).ok())
            .unwrap_or_default();
        self.cache.insert(name.into(), img.clone());
        img
    }
}

fn walk(dir: &Path, f: &mut impl FnMut(&Path), depth: u32) {
    if depth > 5 { return; }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let ft = e.file_type();
        if ft.as_ref().is_ok_and(|t| t.is_dir()) { walk(&p, f, depth + 1); }
        else if p.extension().is_some_and(|x| x == "svg" || x == "png") { f(&p); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(id: &str, name: &str) -> App { App { id: id.into(), name: name.into(), exec: id.into(), ..Default::default() } }
    #[test]
    fn ranking() {
        let apps = vec![app("org.kde.dolphin", "Dolphin"), app("firefox", "Firefox"), app("fileroller", "File Roller")];
        let c = HashMap::new();
        let r = search(&apps, "fi", &c);
        assert_eq!(r[0].name, "Firefox");
        assert_eq!(r[1].name, "File Roller");
        assert_eq!(search(&apps, "dlp", &c)[0].name, "Dolphin");
        assert_eq!(for_class(&apps, "dolphin").unwrap().id, "org.kde.dolphin");
    }
    #[test]
    fn exec_codes() {
        let mut a = app("x", "X");
        a.exec = "kate %U --new".into();
        assert_eq!(command(&a, "kitty"), "kate --new");
        a.terminal = true;
        assert_eq!(command(&a, "kitty"), "kitty -e kate --new");
    }
}
