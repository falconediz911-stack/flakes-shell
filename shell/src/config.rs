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
    /// "top", "bottom", "left" or "right"
    pub position: String,
    /// "full", "floating", "islands", "pills" or "dynamic"
    pub style: String,
    /// how thick the bar is (its width on the left and right)
    pub height: u32,
    pub title: bool,
    pub date: bool,
    pub media: bool,
    pub tray: bool,
    /// workspace numbers instead of dots
    pub numbers: bool,
    pub clock24: bool,
    /// a search field that opens the launcher
    pub search: bool,
    /// the temperature next to the date
    pub weather: bool,
}
impl Default for BarCfg {
    fn default() -> Self { BarCfg { position: "top".into(), style: "floating".into(), height: 44, title: true, date: true, media: true, tray: true, numbers: false, clock24: true, search: false, weather: true } }
}

impl BarCfg {
    pub fn vertical(&self) -> bool { self.position == "left" || self.position == "right" }
    /// The bar's thickness, within what its contents need.
    pub fn thick(&self) -> i32 { self.height.clamp(34, 72) as i32 }
}

/// How Flakes styles Hyprland's windows (only when `manage` is on; otherwise
/// your own Hyprland settings stay as they are).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WindowsCfg {
    pub manage: bool,
    pub gaps_out: i32,
    pub gaps_in: i32,
    pub border: i32,
    /// the active window's border in the accent colours
    pub accent_border: bool,
    /// window corners as round as the panels
    pub round: bool,
    /// otherwise this round
    pub rounding: i32,
    /// 2 = a circle, up to 6 = a soft squircle (Hyprland's rounding_power)
    pub smooth: f32,
    /// how solid the windows in the background are
    pub opacity: f32,
    /// 0 = no blur
    pub blur: i32,
    pub shadow: bool,
    /// "smooth", "bouncy", "snappy", "off", or "" for Hyprland's own
    pub anim: String,
    /// "dwindle", "master" or "scrolling"
    pub layout: String,
}
impl Default for WindowsCfg {
    fn default() -> Self { WindowsCfg { manage: false, gaps_out: 10, gaps_in: 5, border: 2, accent_border: true, round: true, rounding: 14, smooth: 2.0, opacity: 1.0, blur: 8, shadow: true, anim: "smooth".into(), layout: "dwindle".into() } }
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

/// One widget on the desktop.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Widget {
    /// "clock", "date", "weather", "location", "card", "media" or "search"
    pub kind: String,
    pub on: bool,
    /// the top left corner, in fractions of the screen
    pub x: f32,
    pub y: f32,
    /// 1 = normal
    pub size: f32,
    /// depends on the kind (see STYLES); "" = the first one
    pub style: String,
    /// "" (automatic), "text", "accent", "accent2" or "#rrggbb"
    pub color: String,
    /// "none", "glass" or "solid"
    pub back: String,
    /// how tall the stretched clock is
    pub stretch: f32,
    pub seconds: bool,
    pub date: bool,
    pub greeting: bool,
}
impl Default for Widget {
    fn default() -> Self {
        Widget { kind: String::new(), on: false, x: 0.4, y: 0.4, size: 1.0, style: String::new(), color: String::new(), back: "none".into(), stretch: 2.0, seconds: true, date: true, greeting: true }
    }
}
impl Widget {
    pub fn new(kind: &str) -> Widget {
        let w = |on, x, y, back: &str| Widget { kind: kind.into(), on, x, y, back: back.into(), ..Default::default() };
        match kind {
            "clock" => w(true, 0.04, 0.08, "none"),
            "card" => w(true, 0.74, 0.08, "glass"),
            "media" => w(true, 0.04, 0.72, "glass"),
            "date" => w(false, 0.04, 0.42, "none"),
            "weather" => w(false, 0.74, 0.62, "glass"),
            "location" => w(false, 0.32, 0.72, "glass"),
            _ => w(false, 0.36, 0.06, "glass"),
        }
    }
    pub fn style(&self) -> &str {
        let all = STYLES.iter().find(|s| s.0 == self.kind).map(|s| s.1).unwrap_or(&[]);
        all.iter().map(|s| s.0).find(|s| *s == self.style).or(all.first().map(|s| s.0)).unwrap_or("")
    }
}

/// Every kind of widget and its styles (id, name).
pub const STYLES: &[(&str, &[(&str, &str)])] = &[
    ("clock", &[("big", "Big"), ("stretched", "Stretched"), ("stacked", "Stacked"), ("thin", "Thin"), ("analog", "Analog")]),
    ("date", &[("text", "Text"), ("tile", "Tile"), ("calendar", "Calendar")]),
    ("weather", &[("card", "Forecast"), ("simple", "Now"), ("line", "One line")]),
    ("location", &[("card", "Card"), ("pill", "Pill")]),
    ("card", &[("full", "Everything"), ("rings", "Rings")]),
    ("media", &[("wide", "Wide"), ("cover", "Big cover")]),
    ("search", &[("pill", "Pill")]),
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(from = "WidgetsFile")]
pub struct WidgetsCfg {
    /// a preset that brings its own arrangement (others keep yours)
    pub arranged: bool,
    pub items: Vec<Widget>,
}
impl Default for WidgetsCfg {
    fn default() -> Self { WidgetsCfg { arranged: false, items: STYLES.iter().map(|s| Widget::new(s.0)).collect() } }
}
impl WidgetsCfg {
    pub fn get(&self, kind: &str) -> Widget { self.items.iter().find(|w| w.kind == kind).cloned().unwrap_or_else(|| Widget::new(kind)) }
    pub fn edit(&mut self, kind: &str, f: impl FnOnce(&mut Widget)) {
        if !self.items.iter().any(|w| w.kind == kind) { self.items.push(Widget { on: false, ..Widget::new(kind) }); }
        if let Some(w) = self.items.iter_mut().find(|w| w.kind == kind) { f(w); }
    }
    /// For the presets: these widgets changed, the rest off.
    fn only(list: &[(&str, &dyn Fn(&mut Widget))]) -> WidgetsCfg {
        let mut c = WidgetsCfg { arranged: true, ..Default::default() };
        for w in &mut c.items { w.on = false; }
        for (kind, f) in list { c.edit(kind, |w| { w.on = true; f(w); }); }
        c
    }
}

/// What a config file may hold: the list, or the three switches of Flakes 1.0.
#[derive(Deserialize)]
#[serde(default)]
struct WidgetsFile {
    arranged: bool,
    items: Option<Vec<Widget>>,
    clock: bool,
    card: bool,
    media: bool,
    clock_pos: [f32; 2],
    card_pos: [f32; 2],
    media_pos: [f32; 2],
}
impl Default for WidgetsFile {
    fn default() -> Self {
        WidgetsFile { arranged: false, items: None, clock: true, card: true, media: true, clock_pos: [0.04, 0.08], card_pos: [0.74, 0.08], media_pos: [0.04, 0.72] }
    }
}
impl From<WidgetsFile> for WidgetsCfg {
    fn from(f: WidgetsFile) -> Self {
        let mut c = WidgetsCfg { arranged: f.arranged, ..Default::default() };
        match f.items {
            Some(items) => {
                // the ones the file does not mention stay off
                for w in &mut c.items { w.on = false; }
                for i in items { if STYLES.iter().any(|s| s.0 == i.kind) { let k = i.kind.clone(); c.edit(&k, |w| *w = i); } }
            }
            None => for (kind, on, pos) in [("clock", f.clock, f.clock_pos), ("card", f.card, f.card_pos), ("media", f.media, f.media_pos)] {
                c.edit(kind, |w| { w.on = on; (w.x, w.y) = (pos[0], pos[1]); });
            },
        }
        c
    }
}

/// The place for the weather and location widgets. Empty = none: nothing is
/// looked up or sent anywhere until you pick one.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct WeatherCfg {
    pub place: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
    pub fahrenheit: bool,
}

/// The mouse cursor. An empty theme leaves it alone.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct CursorCfg { pub theme: String, pub size: u32 }
impl Default for CursorCfg { fn default() -> Self { CursorCfg { theme: String::new(), size: 24 } } }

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
    pub windows: WindowsCfg,
    pub widgets: WidgetsCfg,
    pub weather: WeatherCfg,
    pub cursor: CursorCfg,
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
        widgets: WidgetsCfg::only(&[("clock", &|w| { w.style = "thin".into(); w.seconds = false; w.greeting = false; w.x = 0.04; w.y = 0.08; })]),
        ..Default::default()
    };
    let aurora = Preset {
        name: "Aurora".into(),
        description: "Islands at the bottom, green and violet lights".into(),
        look: Look { colors: "preset".into(), base: "#061317".into(), accent: "#5eead4".into(), accent2: "#c084fc".into(), glass: 0.62, radius: 22.0, slow: 1.4, ..Default::default() },
        bar: BarCfg { position: "bottom".into(), style: "islands".into(), ..Default::default() },
        dock: DockCfg { mode: "autohide".into(), ..Default::default() },
        wallpaper: "live:aurora".into(),
        ..Default::default()
    };
    let sunset = Preset {
        name: "Sunset".into(),
        description: "Warm mountain evening".into(),
        look: Look { colors: "preset".into(), base: "#170c12".into(), accent: "#ffb26b".into(), accent2: "#ff6b9a".into(), glass: 0.66, radius: 18.0, ..Default::default() },
        bar: BarCfg { style: "pills".into(), ..Default::default() },
        wallpaper: "live:sunset".into(),
        ..Default::default()
    };
    let island = Preset {
        name: "Island".into(),
        description: "Dynamic island, a stretched clock and the weather".into(),
        look: Look { glass: 0.6, radius: 20.0, ..Default::default() },
        bar: BarCfg { style: "dynamic".into(), height: 42, title: false, ..Default::default() },
        widgets: WidgetsCfg::only(&[
            ("clock", &|w| { w.style = "stretched".into(); w.stretch = 2.4; w.seconds = false; w.greeting = false; w.x = 0.395; w.y = 0.11; }),
            ("weather", &|w| { w.x = 0.04; w.y = 0.1; }),
            ("media", &|w| { w.x = 0.427; w.y = 0.72; }),
        ]),
        ..Default::default()
    };
    let glacier = Preset {
        name: "Glacier".into(),
        description: "A slim bar on the left, cold blue ice".into(),
        look: Look { colors: "preset".into(), base: "#081420".into(), accent: "#67e8f9".into(), accent2: "#60a5fa".into(), glass: 0.6, radius: 14.0, ..Default::default() },
        bar: BarCfg { position: "left".into(), height: 48, ..Default::default() },
        wallpaper: "live:glacier".into(),
        ..Default::default()
    };
    vec![frost, midnight, minimal, aurora, sunset, island, glacier]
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
        // the clock format is a habit, not a look
        self.bar = BarCfg { clock24: self.bar.clock24, search: self.bar.search, weather: self.bar.weather, ..p.bar.clone() };
        let pinned = self.dock.pinned.clone();
        self.dock = p.dock.clone();
        self.dock.pinned = pinned;
        if p.widgets.arranged { self.widgets = WidgetsCfg { arranged: false, ..p.widgets.clone() }; }
        if !p.wallpaper.is_empty() { self.wallpaper.current = p.wallpaper.clone(); }
    }
    pub fn as_preset(&self, name: &str) -> Preset {
        Preset {
            name: name.into(),
            description: format!("Shared from Flakes ({})", self.preset),
            look: self.look.clone(),
            bar: self.bar.clone(),
            dock: self.dock.clone(),
            widgets: WidgetsCfg { arranged: true, ..self.widgets.clone() },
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
        assert!(c.bar.title && c.bar.clock24 && !c.windows.manage);
    }
    #[test]
    fn widgets_of_flakes_1_0_and_now() {
        let c: Config = toml::from_str("[widgets]\nclock = true\ncard = false\nmedia = true\nclock_pos = [0.2, 0.3]\n").unwrap();
        assert!(c.widgets.get("clock").on && !c.widgets.get("card").on && !c.widgets.get("weather").on);
        assert_eq!((c.widgets.get("clock").x, c.widgets.get("clock").y), (0.2, 0.3));
        // saved and read again: the same
        let mut c2 = c.clone();
        c2.widgets.edit("clock", |w| { w.style = "stretched".into(); w.stretch = 3.0; });
        let back: Config = toml::from_str(&toml::to_string_pretty(&c2).unwrap()).unwrap();
        assert_eq!(back, c2);
        // the presets without their own arrangement leave yours
        let mut c3 = c2.clone();
        c3.apply_preset(&find_preset("Aurora").unwrap());
        assert_eq!(c3.widgets, c2.widgets);
        c3.apply_preset(&find_preset("Island").unwrap());
        assert!(c3.widgets.get("weather").on && !c3.widgets.get("card").on);
        assert_eq!(Widget { style: "nope".into(), ..Widget::new("clock") }.style(), "big");
    }
}
