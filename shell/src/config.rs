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

/// Where Flakes' own files are (wallpapers, live wallpaper pictures, the
/// Hyprland config): $FLAKES_DATA, ~/.local/share/flakes, then flakes/ in the
/// system's data folders ($XDG_DATA_DIRS: /usr/share, or on NixOS
/// /run/current-system/sw/share and the profiles), then next to this program.
/// The Nix store comes late on purpose: its paths change with every update,
/// and these end up in your config (the wallpaper).
pub fn data_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![];
    if let Ok(d) = std::env::var("FLAKES_DATA") { if !d.is_empty() { v.push(d.into()); } }
    v.push(std::env::var("XDG_DATA_HOME").ok().filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("flakes"));
    let sys = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    v.extend(sys.split(':').filter(|s| !s.is_empty()).map(|d| PathBuf::from(d).join("flakes")));
    // PREFIX/bin/flakes -> PREFIX/share/flakes
    if let Some(p) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("share/flakes"))) { v.push(p); }
    v.push("/usr/share/flakes".into());
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| seen.insert(p.clone()));
    v
}

/// Where .desktop files and icons are: yours, the system's, Flatpak's, Snap's.
pub fn app_dirs() -> Vec<PathBuf> {
    let mut v = vec![std::env::var("XDG_DATA_HOME").ok().filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"))];
    let sys = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    v.extend(sys.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    v.extend(["/var/lib/flatpak/exports/share", "/usr/share", "/var/lib/snapd/desktop"].map(PathBuf::from));
    v.push(home().join(".local/share/flatpak/exports/share"));
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| seen.insert(p.clone()));
    v
}

/// NixOS: the system part (login entry, lock screen password check) comes
/// from its module, not from flakes-install.
pub fn nixos() -> bool { std::path::Path::new("/etc/NIXOS").exists() }

/// The file to write for `p`, which may be a link: a linked dotfile stays a
/// link, but one into the Nix store (read-only) is replaced by a file.
pub fn real(p: &std::path::Path) -> PathBuf {
    match std::fs::canonicalize(p) { Ok(r) if !in_nix_store(&r) => r, _ => p.to_path_buf() }
}

pub fn in_nix_store(p: &std::path::Path) -> bool { p.starts_with("/nix/store") }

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
impl WindowsCfg {
    /// Flakes takes over the windows: the first time from the settings they
    /// have now, so nothing jumps.
    pub fn take_over(&mut self, now: impl Fn(&str) -> Option<String>) {
        if !self.manage && *self == WindowsCfg::default() {
            let num = |k: &str| now(k).and_then(|v| v.split_whitespace().next()?.parse::<f32>().ok());
            let on = |k: &str| now(k).map(|v| v == "true" || v == "1");
            if let Some(v) = num("general:gaps_out") { self.gaps_out = v as i32; }
            if let Some(v) = num("general:gaps_in") { self.gaps_in = v as i32; }
            if let Some(v) = num("general:border_size") { self.border = v as i32; }
            if let Some(v) = num("decoration:rounding") { self.round = false; self.rounding = v as i32; }
            if let Some(v) = num("decoration:rounding_power") { self.smooth = v; }
            if let Some(v) = num("decoration:inactive_opacity") { self.opacity = v; }
            if let Some(v) = num("decoration:blur:size") { self.blur = if on("decoration:blur:enabled") == Some(false) { 0 } else { v as i32 }; }
            if let Some(v) = on("decoration:shadow:enabled") { self.shadow = v; }
            if let Some(v) = now("general:layout") { self.layout = v; }
            self.accent_border = false;
            self.anim = String::new();
        }
        self.manage = true;
    }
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
        // looked up once: a preset makes many of these
        static PINS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        let pinned = PINS.get_or_init(|| {
            let dirs: Vec<PathBuf> = app_dirs().iter().map(|d| d.join("applications")).collect();
            first_pins(|id| dirs.iter().any(|d| d.join(format!("{id}.desktop")).exists()))
        }).clone();
        DockCfg { mode: "autohide".into(), icon_size: 50, pinned }
    }
}

// The apps of each kind, by the names of their .desktop files (every
// distribution, Flatpak and Snap has its own), the usual ones first.
pub const BROWSERS: &[&str] = &["firefox", "firefox-esr", "firefox_firefox", "org.mozilla.firefox", "zen", "zen-browser", "app.zen_browser.zen", "librewolf",
    "io.gitlab.librewolf-community", "brave-browser", "brave", "com.brave.Browser", "google-chrome", "com.google.Chrome", "chromium", "chromium-browser", "chromium_chromium",
    "org.chromium.Chromium", "vivaldi-stable", "com.vivaldi.Vivaldi", "microsoft-edge", "opera", "helium", "org.gnome.Epiphany", "org.kde.falkon"];
pub const FILES: &[&str] = &["org.kde.dolphin", "org.gnome.Nautilus", "thunar", "nemo", "pcmanfm-qt", "pcmanfm", "com.system76.CosmicFiles", "io.elementary.files", "caja-browser"];
pub const TERMINALS: &[&str] = &["kitty", "com.mitchellh.ghostty", "foot", "Alacritty", "org.wezfurlong.wezterm", "org.kde.konsole", "org.gnome.Ptyxis", "org.gnome.Console",
    "org.gnome.Terminal", "com.system76.CosmicTerm", "xfce4-terminal"];
const STORES: &[&str] = &["steam", "com.valvesoftware.Steam", "steam_steam"];
const EDITORS: &[&str] = &["code", "visual-studio-code", "code-oss", "codium", "vscodium", "com.visualstudio.code", "code_code", "dev.zed.Zed", "org.kde.kate", "org.gnome.TextEditor"];
const CONTROL: &[&str] = &["org.nanoos.ControlCenter", "flakes-settings"];

/// The dock you start with: one app of each kind, the first that is there. A
/// kind with none keeps the usual one, which shows up when you install it.
fn first_pins(there: impl Fn(&str) -> bool) -> Vec<String> {
    let mut v: Vec<String> = [BROWSERS, FILES, TERMINALS, STORES, EDITORS].iter().map(|kind| kind.iter().find(|id| there(id)).unwrap_or(&kind[0]).to_string()).collect();
    v.push(CONTROL.iter().find(|id| there(id)).unwrap_or(&"flakes-settings").to_string());
    v
}

/// One widget on the desktop.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Widget {
    /// "clock", "date", "weather", "location", "card", "media" or "search"
    pub kind: String,
    pub on: bool,
    /// where, as a share of the free space: 0 = left or top, 0.5 = exactly in
    /// the middle, 1 = right or bottom (whatever the monitor and the size)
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
            "clock" => w(true, 0.045, 0.09, "none"),
            "card" => w(true, 0.955, 0.1, "glass"),
            "media" => w(true, 0.045, 0.8, "glass"),
            "date" => w(false, 0.045, 0.48, "none"),
            "weather" => w(false, 0.955, 0.85, "glass"),
            "location" => w(false, 0.35, 0.8, "glass"),
            _ => w(false, 0.5, 0.075, "glass"),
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
    /// out of sight on a monitor while a window is open there
    pub hide_with_windows: bool,
    pub items: Vec<Widget>,
}
impl Default for WidgetsCfg {
    fn default() -> Self { WidgetsCfg { arranged: false, hide_with_windows: false, items: STYLES.iter().map(|s| Widget::new(s.0)).collect() } }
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
    hide_with_windows: bool,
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
        WidgetsFile { arranged: false, hide_with_windows: false, items: None, clock: true, card: true, media: true, clock_pos: [0.04, 0.08], card_pos: [0.74, 0.08], media_pos: [0.04, 0.72] }
    }
}
impl From<WidgetsFile> for WidgetsCfg {
    fn from(f: WidgetsFile) -> Self {
        let mut c = WidgetsCfg { arranged: f.arranged, hide_with_windows: f.hide_with_windows, ..Default::default() };
        match f.items {
            Some(items) => {
                // the ones the file does not mention stay off
                for w in &mut c.items { w.on = false; }
                for i in items { if STYLES.iter().any(|s| s.0 == i.kind) { let k = i.kind.clone(); c.edit(&k, |w| *w = i); } }
            }
            // those were the top left corners: the free space is what the
            // widget (its usual size on a 2880 x 1620 screen) leaves
            None => for (kind, on, pos, w0, h0) in [("clock", f.clock, f.clock_pos, 430.0, 230.0), ("card", f.card, f.card_pos, 380.0, 330.0), ("media", f.media, f.media_pos, 424.0, 136.0)] {
                c.edit(kind, |w| { w.on = on; (w.x, w.y) = ((pos[0] / (1.0 - w0 / 2880.0)).clamp(0.0, 1.0), (pos[1] / (1.0 - h0 / 1620.0)).clamp(0.0, 1.0)); });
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

/// Fastfetch (see fetch.rs). An empty preset leaves your config alone.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct FetchCfg {
    pub preset: String,
    /// "" = the preset's own
    pub logo: String,
    /// in the Flakes colours, which follow the wallpaper
    pub colors: bool,
    /// a Nerd Font icon before every line
    pub icons: bool,
}
impl Default for FetchCfg { fn default() -> Self { FetchCfg { preset: String::new(), logo: String::new(), colors: true, icons: true } } }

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
    /// but not in the performance profile
    pub live_in_performance: bool,
}
impl Default for WallCfg {
    fn default() -> Self { WallCfg { dirs: vec!["~/Pictures/Wallpapers".into()], current: String::new(), pause_when_covered: true, live_in_performance: false } }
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
    /// In the bar, on the system card and the lock screen: "" is your
    /// distribution's logo, "flakes" the snowflake, "arch", "linux" ... that
    /// one's, or the path of a picture. (Presets leave it alone.)
    pub logo: String,
    pub look: Look,
    pub bar: BarCfg,
    pub dock: DockCfg,
    pub windows: WindowsCfg,
    pub widgets: WidgetsCfg,
    pub weather: WeatherCfg,
    pub cursor: CursorCfg,
    pub fastfetch: FetchCfg,
    pub wallpaper: WallCfg,
    pub apps: AppsCfg,
}

pub fn config_path() -> PathBuf { config_dir().join("config.toml") }

impl Config {
    pub fn load() -> Config {
        Config::try_load().unwrap_or_else(|e| {
            // saving would write over your file: keep a copy
            eprintln!("flakes: config.toml has a mistake, using the defaults (your file is kept as config.toml.broken): {e}");
            let _ = std::fs::copy(config_path(), config_path().with_extension("toml.broken"));
            Config { preset: "Frost".into(), ..Default::default() }
        })
    }
    /// The config, or what is wrong with the file. No file = the defaults.
    pub fn try_load() -> Result<Config, String> {
        match std::fs::read_to_string(config_path()) {
            Ok(s) => toml::from_str(&s).map_err(|e| e.message().to_string()),
            Err(_) => Ok(Config { preset: "Frost".into(), ..Default::default() }),
        }
    }
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        if let Ok(s) = toml::to_string_pretty(self) {
            // whole or not at all: the shell may read it at the same moment
            let tmp = config_path().with_extension(format!("toml.{}", std::process::id()));
            if std::fs::write(&tmp, format!("# Flakes settings (also in Flakes Settings). Saved by Flakes.\n{s}")).is_ok() {
                // a linked file (dotfiles) stays a link
                let to = real(&config_path());
                if std::fs::rename(&tmp, &to).is_err() { let _ = std::fs::copy(&tmp, &to); let _ = std::fs::remove_file(&tmp); }
            }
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
    /// a wallpaper to go with it, best a live one (optional)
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
        widgets: WidgetsCfg::only(&[("clock", &|w| { w.style = "thin".into(); w.seconds = false; w.greeting = false; })]),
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
            ("clock", &|w| { w.style = "stretched".into(); w.stretch = 2.4; w.seconds = false; w.greeting = false; w.x = 0.5; w.y = 0.15; }),
            ("weather", &|w| { w.x = 0.045; w.y = 0.13; }),
            ("media", &|w| { w.x = 0.5; w.y = 0.8; }),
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
    let home = Preset {
        name: "Home".into(),
        description: "The logo and the colours of your distribution".into(),
        look: Look { glass: 0.64, radius: 18.0, ..Default::default() },
        // the middle is the logo's
        widgets: WidgetsCfg::only(&[("clock", &|_| {}), ("card", &|_| {}), ("media", &|_| {})]),
        wallpaper: "live:logo".into(),
        ..Default::default()
    };
    vec![frost, home, midnight, minimal, aurora, sunset, island, glacier]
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
        // when they hide is a habit too
        if p.widgets.arranged { self.widgets = WidgetsCfg { arranged: false, hide_with_windows: self.widgets.hide_with_windows, ..p.widgets.clone() }; }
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
    fn a_dock_for_every_distribution() {
        // Debian with GNOME, Ubuntu's snaps, and nothing installed yet
        let has = |list: &'static [&'static str]| move |id: &str| list.contains(&id);
        assert_eq!(first_pins(has(&["firefox-esr", "org.gnome.Nautilus", "org.gnome.Terminal", "flakes-settings"])),
            ["firefox-esr", "org.gnome.Nautilus", "org.gnome.Terminal", "steam", "code", "flakes-settings"]);
        assert_eq!(first_pins(has(&["firefox_firefox", "kitty", "code_code"]))[..3], ["firefox_firefox", "org.kde.dolphin", "kitty"]);
        let none = first_pins(|_| false);
        assert_eq!((none[0].as_str(), none[5].as_str()), ("firefox", "flakes-settings"));
    }
    #[test]
    fn data_dirs_in_order() {
        std::env::set_var("FLAKES_DATA", "/nix/store/x-flakes/share/flakes");
        std::env::set_var("XDG_DATA_DIRS", "/run/current-system/sw/share:/usr/share");
        let d = data_dirs();
        assert_eq!(d[0], PathBuf::from("/nix/store/x-flakes/share/flakes"));
        assert!(d.contains(&PathBuf::from("/run/current-system/sw/share/flakes")));
        // /usr/share/flakes once
        assert_eq!(d.iter().filter(|p| **p == PathBuf::from("/usr/share/flakes")).count(), 1);
        std::env::remove_var("FLAKES_DATA");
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
    fn windows_start_from_what_is_there() {
        let mut w = WindowsCfg::default();
        w.take_over(|k| match k { "general:gaps_out" => Some("5 5 5 5".into()), "decoration:rounding" => Some("9".into()), "decoration:shadow:enabled" => Some("false".into()), _ => None });
        assert_eq!((w.manage, w.gaps_out, w.rounding, w.round, w.shadow, w.border), (true, 5, 9, false, false, 2));
        // later: as you left them
        w.manage = false; w.gaps_out = 20;
        w.take_over(|_| Some("1".into()));
        assert_eq!((w.manage, w.gaps_out), (true, 20));
    }
    #[test]
    fn widgets_of_flakes_1_0_and_now() {
        let c: Config = toml::from_str("[widgets]\nclock = true\ncard = false\nmedia = true\nclock_pos = [0.2, 0.3]\n").unwrap();
        assert!(c.widgets.get("clock").on && !c.widgets.get("card").on && !c.widgets.get("weather").on);
        let (x, y) = (c.widgets.get("clock").x, c.widgets.get("clock").y);
        assert!((x - 0.235).abs() < 0.001 && (y - 0.35).abs() < 0.001, "{x} {y}");
        // saved and read again: the same
        let mut c2 = c.clone();
        c2.widgets.edit("clock", |w| { w.style = "stretched".into(); w.stretch = 3.0; });
        assert!(!c2.widgets.hide_with_windows);
        c2.widgets.hide_with_windows = true;
        let back: Config = toml::from_str(&toml::to_string_pretty(&c2).unwrap()).unwrap();
        assert_eq!(back, c2);
        // the presets without their own arrangement leave yours
        let mut c3 = c2.clone();
        c3.apply_preset(&find_preset("Aurora").unwrap());
        assert_eq!(c3.widgets, c2.widgets);
        c3.apply_preset(&find_preset("Island").unwrap());
        assert!(c3.widgets.get("weather").on && !c3.widgets.get("card").on);
        assert!(c3.widgets.hide_with_windows);
        assert_eq!(Widget { style: "nope".into(), ..Widget::new("clock") }.style(), "big");
    }
}
