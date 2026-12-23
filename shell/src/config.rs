//! ~/.config/flakes/config.toml and the presets (a whole look in one file,
//! shareable: `flakes preset export NAME FILE`, `flakes preset import FILE`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/root".into())) }

pub fn config_dir() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME").ok().filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("flakes")
}

pub fn cache_dir() -> PathBuf {
    let d = std::env::var("XDG_CACHE_HOME").ok().filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("flakes");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn expand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") { home().join(rest) } else { PathBuf::from(p) }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Look {
    /// "wallpaper": colours follow the wallpaper; "preset": the preset's own
    pub colors: String,
    pub accent: String,
    pub accent2: String,
    pub base: String,
    pub glass: f32,
    pub radius: f32,
    /// animation length multiplier (1 = normal)
    pub slow: f32,
    pub font: String,
}

impl Default for Look {
    fn default() -> Self {
        Look { colors: "wallpaper".into(), accent: String::new(), accent2: String::new(), base: String::new(), glass: 0.70, radius: 16.0, slow: 1.0, font: "Inter".into() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct BarCfg {
    pub position: String,
    pub style: String,
    pub height: u32,
}
impl Default for BarCfg {
    fn default() -> Self { BarCfg { position: "top".into(), style: "floating".into(), height: 44 } }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct DockCfg {
    /// "autohide", "always" or "off"
    pub mode: String,
    pub icon_size: u32,
    pub pinned: Vec<String>,
}
impl Default for DockCfg {
    fn default() -> Self {
        DockCfg {
            mode: "autohide".into(),
            icon_size: 50,
            pinned: ["firefox", "org.kde.dolphin", "kitty", "steam", "code", "nanoos-control-center"].map(String::from).to_vec(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WidgetsCfg {
    pub clock: bool,
    pub card: bool,
    pub media: bool,
    pub clock_pos: [f32; 2],
    pub card_pos: [f32; 2],
    pub media_pos: [f32; 2],
}
impl Default for WidgetsCfg {
    fn default() -> Self {
        WidgetsCfg { clock: true, card: true, media: true, clock_pos: [0.04, 0.08], card_pos: [0.74, 0.08], media_pos: [0.04, 0.72] }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WallCfg {
    /// Your folders (pictures and videos are found in all of them)
    pub dirs: Vec<String>,
    /// "path", "live:snow" ... (the wallpaper daemon keeps the per-monitor state)
    pub current: String,
    pub pause_when_covered: bool,
}
impl Default for WallCfg {
    fn default() -> Self { WallCfg { dirs: vec!["~/Pictures/Wallpapers".into()], current: String::new(), pause_when_covered: true } }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AppsCfg {
    pub terminal: String,
    pub files: String,
    pub browser: String,
}
impl Default for AppsCfg {
    fn default() -> Self { AppsCfg { terminal: "kitty".into(), files: "xdg-open ~".into(), browser: "firefox".into() } }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Config {
    pub preset: String,
    pub look: Look,
    pub bar: BarCfg,
    pub dock: DockCfg,
    pub widgets: WidgetsCfg,
    pub wallpaper: WallCfg,
    pub apps: AppsCfg,
}

pub fn config_path() -> PathBuf { config_dir().join("config.toml") }

impl Config {
    pub fn load() -> Config {
        std::fs::read_to_string(config_path()).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_else(|| {
            let mut c = Config::default();
            c.preset = "Frost".into();
            c
        })
    }
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        if let Ok(s) = toml::to_string_pretty(self) {
            let _ = std::fs::write(config_path(), format!("# Flakes settings (also in Flakes Settings). Saved by Flakes.\n{s}"));
        }
    }
}

/// A preset: the look parts of the config (not your folders or apps).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    pub description: String,
    pub look: Look,
    pub bar: BarCfg,
    pub dock: DockCfg,
    pub widgets: WidgetsCfg,
    /// a NanoOS wallpaper or live wallpaper to go with it (optional)
    pub wallpaper: String,
}

pub fn builtin_presets() -> Vec<Preset> {
    let mut frost = Preset { name: "Frost".into(), description: "Icy glass, colours from your wallpaper".into(), ..Default::default() };
    frost.wallpaper = "live:snow".into();
    let midnight = Preset {
        name: "Midnight".into(),
        description: "Deep and solid, violet glow".into(),
        look: Look { colors: "preset".into(), base: "#07070f".into(), accent: "#a78bfa".into(), accent2: "#f472b6".into(), glass: 0.88, radius: 12.0, ..Default::default() },
        bar: BarCfg { style: "full".into(), ..Default::default() },
        wallpaper: "live:aurora".into(),
        ..Default::default()
    };
    let minimal = Preset {
        name: "Minimal".into(),
        description: "Thin, quiet, just the clock".into(),
        look: Look { glass: 0.55, radius: 8.0, slow: 0.8, ..Default::default() },
        bar: BarCfg { height: 36, ..Default::default() },
        dock: DockCfg { mode: "off".into(), ..Default::default() },
        widgets: WidgetsCfg { card: false, media: false, ..Default::default() },
        ..Default::default()
    };
    let aurora = Preset {
        name: "Aurora".into(),
        description: "Bottom bar, green and violet lights, slow and dreamy".into(),
        look: Look { colors: "preset".into(), base: "#061317".into(), accent: "#5eead4".into(), accent2: "#c084fc".into(), glass: 0.62, radius: 22.0, slow: 1.4, ..Default::default() },
        bar: BarCfg { position: "bottom".into(), ..Default::default() },
        dock: DockCfg { mode: "autohide".into(), ..Default::default() },
        wallpaper: "live:aurora".into(),
        ..Default::default()
    };
    let sunset = Preset {
        name: "Sunset".into(),
        description: "Warm mountain evening".into(),
        look: Look { colors: "preset".into(), base: "#170c12".into(), accent: "#ffb26b".into(), accent2: "#ff6b9a".into(), glass: 0.66, radius: 18.0, ..Default::default() },
        wallpaper: "live:sunset".into(),
        ..Default::default()
    };
    vec![frost, midnight, minimal, aurora, sunset]
}

pub fn user_presets() -> Vec<Preset> {
    let dir = config_dir().join("presets");
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if e.path().extension().is_some_and(|x| x == "toml") {
                if let Some(p) = std::fs::read_to_string(e.path()).ok().and_then(|s| toml::from_str::<Preset>(&s).ok()) { out.push(p); }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn all_presets() -> Vec<Preset> {
    let mut v = builtin_presets();
    for p in user_presets() {
        v.retain(|b| b.name != p.name);
        v.push(p);
    }
    v
}

pub fn find_preset(name: &str) -> Option<Preset> {
    all_presets().into_iter().find(|p| p.name.eq_ignore_ascii_case(name))
}

impl Config {
    pub fn apply_preset(&mut self, p: &Preset) {
        self.preset = p.name.clone();
        self.look = p.look.clone();
        self.bar = p.bar.clone();
        let pinned = self.dock.pinned.clone();
        self.dock = p.dock.clone();
        self.dock.pinned = pinned;
        let pos = (self.widgets.clock_pos, self.widgets.card_pos, self.widgets.media_pos);
        self.widgets = p.widgets.clone();
        (self.widgets.clock_pos, self.widgets.card_pos, self.widgets.media_pos) = pos;
        if !p.wallpaper.is_empty() { self.wallpaper.current = p.wallpaper.clone(); }
    }
    pub fn as_preset(&self, name: &str) -> Preset {
        Preset {
            name: name.into(),
            description: format!("Shared from Flakes ({})", self.preset),
            look: self.look.clone(),
            bar: self.bar.clone(),
            dock: self.dock.clone(),
            widgets: self.widgets.clone(),
            wallpaper: if self.wallpaper.current.starts_with("live:") { self.wallpaper.current.clone() } else { String::new() },
        }
    }
}

pub fn save_preset(p: &Preset) -> std::io::Result<PathBuf> {
    let dir = config_dir().join("presets");
    std::fs::create_dir_all(&dir)?;
    let safe: String = p.name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let path = dir.join(format!("{safe}.toml"));
    std::fs::write(&path, toml::to_string_pretty(p).unwrap_or_default())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_round_trip() {
        let p = find_preset("midnight").unwrap();
        let s = toml::to_string_pretty(&p).unwrap();
        let back: Preset = toml::from_str(&s).unwrap();
        assert_eq!(back.look, p.look);
        let mut c = Config::default();
        c.dock.pinned = vec!["x".into()];
        c.apply_preset(&p);
        assert_eq!(c.preset, "Midnight");
        assert_eq!(c.dock.pinned, vec!["x".to_string()]);
        assert_eq!(c.wallpaper.current, "live:aurora");
    }
    #[test]
    fn partial_config_uses_defaults() {
        let c: Config = toml::from_str("[bar]\nposition = \"bottom\"\n").unwrap();
        assert_eq!(c.bar.position, "bottom");
        assert_eq!(c.bar.height, 44);
        assert_eq!(c.dock.mode, "autohide");
    }
}
