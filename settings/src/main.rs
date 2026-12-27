//! Flakes Settings: every part of the look, with live previews. Changes go to
//! ~/.config/flakes/config.toml and the running shell takes them right away.

#[path = "../../shell/src/config.rs"]
#[allow(dead_code)]
mod config;
#[path = "../../shell/src/theme.rs"]
#[allow(dead_code)]
mod theme;
#[path = "../../shell/src/sys.rs"]
#[allow(dead_code)]
mod sys;
#[path = "../../shell/src/apps.rs"]
#[allow(dead_code)]
mod apps;
#[path = "../../shell/src/wall.rs"]
#[allow(dead_code)]
mod wall;
#[path = "../../shell/src/hypr.rs"]
#[allow(dead_code)]
mod hypr;
#[path = "../../shell/src/digits.rs"]
#[allow(dead_code)]
mod digits;
#[path = "../../shell/src/weather.rs"]
#[allow(dead_code)]
mod weather;
#[path = "../../shell/src/desk.rs"]
#[allow(dead_code)]
mod desk;
mod cursor;
#[path = "../../shell/src/doctor.rs"]
#[allow(dead_code)]
mod doctor;
#[path = "../../shell/src/distro.rs"]
#[allow(dead_code)]
mod distro;
#[path = "../../shell/src/logo.rs"]
#[allow(dead_code)]
mod logo;
#[path = "../../shell/src/fetch.rs"]
#[allow(dead_code)]
mod fetch;
mod monitors;
mod term;

use config::{Config, Preset};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;
use theme::{Palette, Rgb};

slint::include_modules!();

const SCHEMES: &[(&str, &str, &str, &str)] = &[
    ("Ice", "#0c1424", "#7cc4ff", "#b39cff"),
    ("Aurora", "#061317", "#5eead4", "#c084fc"),
    ("Midnight", "#07070f", "#a78bfa", "#f472b6"),
    ("Sunset", "#170c12", "#ffb26b", "#ff6b9a"),
    ("Forest", "#0b140e", "#86efac", "#fde68a"),
    ("Ember", "#140a08", "#fb7185", "#fbbf24"),
    ("Ocean", "#06121f", "#38bdf8", "#34d399"),
    ("Mono", "#0e0e10", "#e5e7eb", "#9ca3af"),
];
const SWATCHES: &[&str] = &[
    "#7cc4ff", "#38bdf8", "#22d3ee", "#5eead4", "#34d399", "#86efac", "#a3e635", "#fcd34d",
    "#fbbf24", "#ffb26b", "#fb923c", "#f87171", "#fb7185", "#f472b6", "#e879f9", "#c084fc",
    "#a78bfa", "#818cf8", "#60a5fa", "#e5e7eb", "#9ca3af", "#d6b48c", "#ff3b6b", "#00ffa3",
];
const BASES: &[&str] = &[
    "#0c1424", "#07070f", "#000000", "#0e0e10", "#11111b", "#1a1b26", "#161616", "#1e1e2e",
    "#061317", "#081420", "#06121f", "#0b140e", "#170c12", "#140a08", "#1b1224", "#20242c",
];
const FONTS: &[&str] = &[
    "Inter", "Adwaita Sans", "Noto Sans", "Roboto", "Ubuntu", "Cantarell", "Open Sans", "Fira Sans", "Rubik", "Poppins", "Montserrat", "Nunito",
    "Quicksand", "Outfit", "Lexend", "Comfortaa", "Geist", "Space Grotesk", "JetBrains Mono", "Fira Code", "Maple Mono", "Cascadia Code",
];

const WIDGETS: &[(&str, &str, &str)] = &[
    ("clock", "Clock", "Big, stretched, stacked, thin, analog"), ("date", "Date", "Text, tile or calendar"),
    ("weather", "Weather", "Now and the next days"), ("location", "Location", "Your place, its time and sun"),
    ("card", "System card", "OS, CPU, GPU and memory"), ("media", "Now playing", "Cover and visualizer"), ("search", "Search bar", "Opens the launcher"),
];

/// Everything the search field finds: title, page, more words.
const INDEX: &[(&str, &str, &str)] = &[
    ("Presets", "Look", "theme rice frost midnight minimal aurora sunset island glacier"), ("Glass", "Look", "transparent opacity blur panels"), ("Panel corners", "Look", "round radius"),
    ("Animation speed", "Look", "slow fast dreamy snappy"), ("Font", "Look", "text typeface letters"), ("Save this look", "Look", "preset own"),
    ("Accent colour", "Colours", "color picker hex highlight"), ("Second accent", "Colours", "color gradient"), ("Panel colour", "Colours", "color background base dark"),
    ("Follow the wallpaper", "Colours", "color automatic"), ("Colour schemes", "Colours", "color ice ocean forest ember mono"),
    ("Bar style", "Bar", "full floating islands pills dynamic island"), ("Bar position", "Bar", "top bottom left right side vertical"), ("Bar thickness", "Bar", "height width size"), ("Logo", "Bar", "distro distribution icon arch cachyos fedora debian picture own launcher"),
    ("Window title", "Bar", "app name"), ("24-hour clock", "Bar", "time am pm 12"), ("Workspace numbers", "Bar", "dots"), ("Tray icons", "Bar", "background apps"), ("Music in the bar", "Bar", "visualizer media"),
    ("Weather in the bar", "Bar", "temperature"), ("Search field in the bar", "Bar", "launcher"),
    ("Dock behaviour", "Dock", "hide autohide always off"), ("Dock icon size", "Dock", "big small"), ("Pinned apps", "Dock", "pin unpin favourites order"),
    ("Window corners", "Windows", "round roundness radius"), ("Corner smoothness", "Windows", "squircle rounding power"), ("Window gaps", "Windows", "space margin"),
    ("Window border", "Windows", "outline accent"), ("Blur", "Windows", "effects glass"), ("Shadows", "Windows", "effects"), ("Window animations", "Windows", "bouncy smooth snappy off"),
    ("Background windows", "Windows", "inactive opacity transparent dim"), ("Layout", "Windows", "tiling dwindle master scrolling"),
    ("Cursor theme", "Cursor", "mouse pointer arrow"), ("Cursor size", "Cursor", "mouse pointer big small"),
    ("Wallpaper", "Wallpapers", "background picture video live"), ("Pause when covered", "Wallpapers", "battery video performance"), ("Except in performance", "Wallpapers", "live video moving profile windows"), ("Wallpaper folders", "Wallpapers", "directory pictures"),
    ("Clock widget", "Widgets", "stretched tall analog stacked time seconds greeting"), ("Date and calendar", "Widgets", "month day"), ("Weather widget", "Widgets", "forecast rain temperature"),
    ("Location", "Widgets", "place town city sunrise sunset fahrenheit celsius"), ("System card", "Widgets", "cpu gpu memory"), ("Now playing", "Widgets", "music media"), ("Desktop search bar", "Widgets", "launcher"),
    ("Arrange widgets", "Widgets", "move drag resize"), ("Hide when a window is open", "Widgets", "widgets disable app empty desktop"),
    ("Terminal", "Apps", "kitty ghostty default"), ("File manager", "Apps", "dolphin files default"), ("Browser", "Apps", "firefox chrome default"),
    ("Monitors", "Monitors", "display screens"), ("Scale", "Monitors", "zoom size bigger smaller hidpi fractional dpi text 125 150"),
    ("Resolution", "Monitors", "mode pixels 4k 1440p 1080p"), ("Refresh rate", "Monitors", "hz fps 60 120 144 165 240"), ("Rotation", "Monitors", "rotate portrait turn transform"),
    ("Variable refresh", "Monitors", "vrr freesync gsync adaptive sync"), ("HDR", "Monitors", "high dynamic range 10-bit colour color"), ("Arrange monitors", "Monitors", "position left right above below second screen"),
    ("Share your rice", "Share", "export backup file"), ("Import a rice", "Share", "friend file"), ("Keybinds", "Keys", "shortcuts keyboard super"),
    ("Fastfetch", "Fastfetch", "neofetch pfetch system info terminal"), ("Fastfetch logo", "Fastfetch", "arch nanoos snowflake banner distro small"), ("Fastfetch icons", "Fastfetch", "nerd font symbols"),
    ("Fastfetch box", "Fastfetch", "frame boxed"),
    ("Fastfetch when a terminal opens", "Fastfetch", "zshrc bashrc fish start"),
    ("About this computer", "About", "version distro distribution hyprland system info"), ("What is missing", "About", "doctor check install packages problem"),
    ("Source code", "About", "github report bug help"),
];

/// Titles first, then the other words; every typed word has to be there.
fn search(q: &str) -> Vec<(&'static str, &'static str)> {
    let q = q.to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.is_empty() { return vec![]; }
    let mut v: Vec<(usize, &(&str, &str, &str))> = INDEX.iter().filter_map(|e| {
        let (title, all) = (e.0.to_lowercase(), format!("{} {} {}", e.0, e.1, e.2).to_lowercase());
        if !words.iter().all(|w| all.contains(w)) { return None; }
        Some((if title.starts_with(words[0]) { 0 } else if words.iter().all(|w| title.contains(w)) { 1 } else { 2 }, e))
    }).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().take(9).map(|x| (x.1.0, x.1.1)).collect()
}

/// Groups of keys; a space splits the caps.
const KEYS: &[(&str, &[(&str, &str)])] = &[
    ("Apps", &[
        ("SUPER + Q", "Terminal"), ("SUPER + R or Space", "Launcher"), ("SUPER + E", "Files"), ("SUPER + B", "Browser"),
        ("SUPER + U", "Flakes Settings"), ("SUPER + P", "This list"), ("SUPER + Esc", "Task manager"), ("SUPER + ALT + V", "Clipboard history"),
    ]),
    ("Flakes", &[
        ("SUPER + V or N", "Quick settings"), ("SUPER + W", "Wallpapers"), ("SUPER + TAB", "All workspaces"), ("SUPER + A", "Rice mode"),
        ("SUPER + SHIFT + A", "Arrange widgets"), ("SUPER + H", "Restart Flakes"), ("SUPER + L", "Lock"), ("SUPER + M", "Power menu"),
    ]),
    ("Windows", &[
        ("SUPER + C", "Close"), ("SUPER + F", "Fullscreen"), ("SUPER + T", "Maximize"), ("SUPER + SHIFT + T", "Float"),
        ("ALT + TAB", "Next window"), ("SUPER + arrows", "Move the focus"), ("SUPER + CTRL + arrows", "Move the window"), ("SUPER + SHIFT + arrows", "Other monitor"),
        ("SUPER + - or =", "Narrower, wider"), ("SUPER + drag", "Move (right: resize)"),
    ]),
    ("Workspaces", &[("SUPER + 1-0", "Go there"), ("SUPER + SHIFT + 1-0", "Take the window there"), ("SUPER + wheel", "Next, previous")]),
    ("Screenshots", &[("SUPER + SHIFT + S", "Area or window"), ("SUPER + S", "Area to the clipboard"), ("SUPER + Print", "Whole screen")]),
];

fn s(x: impl AsRef<str>) -> SharedString { SharedString::from(x.as_ref()) }
fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(v)) }
fn hex(h: &str) -> slint::Color { Rgb::hex(h).unwrap_or(Rgb(0.0, 0.0, 0.0)).color() }
fn flakes(args: &[&str]) { sys::spawn("flakes", args); }

struct App {
    ui: Settings,
    cfg: RefCell<Config>,
    /// the config as it was last read or written
    disk: RefCell<Config>,
    save_timer: Timer,
    note_timer: Timer,
    wall: RefCell<String>,
    thumbs: RefCell<HashMap<String, Image>>,
    walls: Rc<VecModel<WallItem>>,
    wall_gen: Cell<u64>,
    colors: Cell<Option<Palette>>,
    /// Hyprland's own window settings, while Flakes leaves them alone
    own: RefCell<config::WindowsCfg>,
    apps: RefCell<Vec<apps::App>>,
    icons: RefCell<Option<apps::Icons>>,
    query: RefCell<String>,
    fonts: RefCell<Vec<String>>,
    items: Rc<VecModel<WidgetItem>>,
    weather: RefCell<Option<weather::Weather>>,
    places: RefCell<Vec<weather::Place>>,
    place_gen: Cell<u64>,
    place_timer: Timer,
    cursors: RefCell<Vec<(String, Vec<Image>)>>,
    user: RefCell<String>,
    term: RefCell<term::Colors>,
    logo_main: Rc<VecModel<LogoItem>>,
    logos: Rc<VecModel<LogoItem>>,
    fetch_gen: Cell<u64>,
    fetch_timer: Timer,
    /// the monitors as set now, as they were last kept, the one being set
    mons: RefCell<Vec<monitors::Mon>>,
    mons_kept: RefCell<Vec<monitors::Mon>>,
    mon_pick: RefCell<String>,
    /// runs while a change waits to be kept
    mon_timer: Timer,
    mon_left: Cell<i32>,
}

thread_local! { static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) }; }
fn app() -> Option<Rc<App>> { APP.with(|a| a.borrow().clone()) }

impl App {
    /// Shows a change now and saves it a moment later (sliders send many).
    fn changed(self: &Rc<Self>) {
        self.refresh();
        self.save_timer.start(TimerMode::SingleShot, Duration::from_millis(160), || if let Some(a) = app() { a.save_now() });
    }

    fn save_now(&self) {
        self.save_timer.stop();
        let mut c = self.cfg.borrow_mut();
        if *c == *self.disk.borrow() { return; }
        // the shell saves where the widgets are: keep that
        let now = Config::try_load().unwrap_or_else(|_| self.disk.borrow().clone());
        for w in &now.widgets.items {
            let old = self.disk.borrow().widgets.get(&w.kind);
            if (old.x, old.y, old.size) != (w.x, w.y, w.size) { c.widgets.edit(&w.kind, |x| (x.x, x.y, x.size) = (w.x, w.y, w.size)); }
        }
        c.save();
        *self.disk.borrow_mut() = c.clone();
        flakes(&["msg", "reload"]);
    }

    /// Changes made elsewhere (the carousel, `flakes preset`, an editor).
    fn poll(self: &Rc<Self>) {
        if self.save_timer.running() { return; }
        let Ok(now) = Config::try_load() else { return };
        let w = wall::current(&now);
        let p = theme::wallpaper_palette();
        let own = if now.windows.manage { self.own.borrow().clone() } else { own_windows() };
        if now == *self.disk.borrow() && w == *self.wall.borrow() && p == self.colors.get() && own == *self.own.borrow() { return; }
        self.colors.set(p);
        *self.own.borrow_mut() = own;
        *self.disk.borrow_mut() = now.clone();
        *self.cfg.borrow_mut() = now;
        self.show_wall(w);
        self.refresh();
        if self.ui.get_page() == "Fastfetch" { self.fetch_soon(); }
    }

    fn note(&self, text: &str) {
        self.ui.global::<S>().set_note(s(text));
        self.note_timer.start(TimerMode::SingleShot, Duration::from_millis(2600), || if let Some(a) = app() { a.ui.global::<S>().set_note(s("")) });
    }

    /// How the windows look now, whoever decides it.
    fn windows(&self, c: &Config) -> config::WindowsCfg { if c.windows.manage { c.windows.clone() } else { self.own.borrow().clone() } }

    fn look(&self, c: &Config) -> Look {
        let p = theme::target(c);
        let w = self.windows(c);
        Look {
            base: p.base.color(), surface: p.surface.color(), text: p.text.color(), accent: p.accent.color(), accent2: p.accent2.color(),
            glass: c.look.glass, radius: c.look.radius,
            style: s(&c.bar.style), edge: s(&c.bar.position), thickness: c.bar.thick() as f32,
            title: c.bar.title, date: c.bar.date, media: c.bar.media, tray: c.bar.tray, numbers: c.bar.numbers,
            dock: s(&c.dock.mode), dock_size: c.dock.icon_size as f32,
            gaps_out: w.gaps_out as f32, gaps_in: w.gaps_in as f32, border: w.border as f32,
            round: if w.round { c.look.radius } else { w.rounding as f32 },
            border_from: if !w.accent_border { hex("#33ccff") } else { p.accent.color() },
            border_to: if !w.accent_border { hex("#00ff99") } else { p.accent2.color() },
        }
    }

    fn thumb(&self, path: &str) -> Option<Image> { self.thumbs.borrow().get(path).cloned() }

    /// Everything on screen, from the config.
    fn refresh(&self) {
        let c = self.cfg.borrow().clone();
        let p = theme::target(&c);
        let t = self.ui.global::<Theme>();
        t.set_base(p.base.color());
        t.set_surface(p.surface.color());
        t.set_surface2(p.surface2.color());
        t.set_text(p.text.color());
        t.set_subtext(p.subtext.color());
        t.set_accent(p.accent.color());
        t.set_accent2(p.accent2.color());
        t.set_on_accent(p.on_accent.color());
        if !c.look.font.is_empty() { t.set_font(s(&c.look.font)); }
        let (logo, tint) = logo::image(&c.logo);
        t.set_logo(logo);
        t.set_logo_tint(tint);

        let g = self.ui.global::<S>();
        g.set_look(self.look(&c));
        g.set_glass(c.look.glass);
        g.set_radius(c.look.radius);
        g.set_slow(c.look.slow);
        g.set_from_wall(c.look.colors == "wallpaper");
        g.set_own_accent(!c.look.accent.is_empty());
        g.set_own_accent2(!c.look.accent2.is_empty());
        g.set_own_base(!c.look.base.is_empty());
        g.set_hex(s(match g.get_which() { 0 => p.accent, 1 => p.accent2, _ => p.base }.to_hex()));
        g.set_clock24(c.bar.clock24);
        g.set_manage(c.windows.manage);
        g.set_pause(c.wallpaper.pause_when_covered);
        g.set_live_perf(c.wallpaper.live_in_performance);
        g.set_hide_widgets(c.widgets.hide_with_windows);
        g.set_terminal(s(&c.apps.terminal));
        g.set_files(s(&c.apps.files));
        g.set_browser(s(&c.apps.browser));
        let pick = |list: &[&str], cur: &str| model(list.iter().filter(|x| sys::runs(x)).take(7).map(|x| FontItem { name: s(x), on: *x == cur }).collect());
        g.set_terminals(pick(sys::TERMINALS, &c.apps.terminal));
        g.set_file_apps(pick(&[&["xdg-open ~"], sys::FILES].concat(), &c.apps.files));
        g.set_browsers(pick(sys::BROWSERS, &c.apps.browser));
        g.set_fonts(model(self.fonts.borrow().iter().map(|f| FontItem { name: s(f), on: *f == c.look.font }).collect()));
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        g.set_schemes(model(SCHEMES.iter().map(|(n, b, a, a2)| Scheme {
            name: s(n), base: hex(b), accent: hex(a), accent2: hex(a2),
            on: same(&c.look.base, b) && same(&c.look.accent, a) && same(&c.look.accent2, a2),
        }).collect()));
        g.set_dirs(model(c.wallpaper.dirs.iter().map(s).collect()));
        g.set_more_dirs(model(folders().into_iter().filter(|d| !c.wallpaper.dirs.contains(d)).map(s).collect()));

        self.refresh_widgets(&c);
        self.refresh_logos(&c);
        let opts = |list: &[(&str, &str)], cur: &str| model(list.iter().map(|(i, n)| Choice { id: s(i), name: s(n), on: *i == cur }).collect());
        g.set_bar_search(c.bar.search);
        g.set_bar_weather(c.bar.weather);
        let w = self.windows(&c);
        let round = if w.round { c.look.radius } else { w.rounding as f32 };
        g.set_rounding(round);
        g.set_smooth(w.smooth);
        g.set_corner(s(digits::corner(round * 2.0, w.smooth)));
        g.set_opacity(w.opacity);
        g.set_accent_border(w.accent_border);
        g.set_round_windows(w.round);
        g.set_blur(w.blur as f32);
        g.set_shadow(w.shadow);
        g.set_anims(opts(&[("smooth", "Smooth"), ("bouncy", "Bouncy"), ("snappy", "Snappy"), ("off", "Off"), ("", "Your own")], &w.anim));
        g.set_layouts(opts(&[("dwindle", "Spiral"), ("master", "One big"), ("scrolling", "Scrolling")], &w.layout));
        g.set_cursor_own(!c.cursor.theme.is_empty());
        g.set_cursor_size(c.cursor.size as f32);
        let mut cur: Vec<CursorItem> = vec![];
        for (id, img) in self.cursors.borrow().iter() {
            if cur.is_empty() { cur.push(CursorItem { id: s(""), name: s("Leave it alone"), on: c.cursor.theme.is_empty(), ..Default::default() }); }
            let get = |i: usize| img.get(i).cloned().unwrap_or_default();
            cur.push(CursorItem { id: s(id), name: s(id.replace(['-', '_'], " ")), on: *id == c.cursor.theme, seen: img.iter().any(|i| i.size().width > 0), arrow: get(0), hand: get(1), beam: get(2), busy: get(3) });
        }
        g.set_cursors(model(cur));

        // presets: each drawn in its own look
        let builtin = config::builtin_presets();
        let presets: Vec<PresetItem> = config::all_presets().iter().map(|p| {
            let mut pc = c.clone();
            pc.apply_preset(p);
            let img = if p.wallpaper.is_empty() { self.thumb(&self.wall.borrow()) } else { self.thumb(&p.wallpaper) };
            PresetItem {
                name: s(&p.name), desc: s(&p.description), look: self.look(&pc), has_wall: img.is_some(), wall: img.unwrap_or_default(),
                on: c.preset == p.name, mine: !builtin.iter().any(|b| b.name == p.name),
            }
        }).collect();
        g.set_presets(model(presets));

        // the dock's apps
        if let Some(icons) = self.icons.borrow_mut().as_mut() {
            let apps = self.apps.borrow();
            let find = |id: &str| apps::by_id(&apps, id);
            let pinned: Vec<AppItem> = c.dock.pinned.iter().filter_map(|id| find(id).map(|a| AppItem { id: s(id), name: s(&a.name), icon: icons.image(&a.icon), on: true })).collect();
            let q = self.query.borrow().clone();
            let found = if q.trim().is_empty() { vec![] } else {
                apps::search(&apps, &q, &HashMap::new()).into_iter().take(6).map(|a| {
                    let pin = c.dock.pinned.iter().find(|id| find(id).is_some_and(|x| x.id == a.id));
                    AppItem { id: s(pin.unwrap_or(&a.id)), name: s(&a.name), icon: icons.image(&a.icon), on: pin.is_some() }
                }).collect()
            };
            g.set_pinned(model(pinned));
            g.set_found(model(found));
        }
    }

    /// Writes the fastfetch config for the chosen look, and shows it.
    fn write_fetch(self: &Rc<Self>) {
        let c = self.cfg.borrow().clone();
        if let Err(e) = fetch::write(&c.fastfetch, &theme::target(&c)) { self.note(&format!("Could not write the fastfetch config: {e}")); }
        self.load_fetch();
    }

    /// The About page: this computer, what works and what is missing.
    fn load_about(self: &Rc<Self>) {
        std::thread::spawn(|| {
            let d = distro::this();
            let (needs, uses) = doctor::parts();
            let command = doctor::command(&d, &needs.iter().chain(&uses).cloned().collect::<Vec<_>>());
            let name = sys::info().os;
            let kernel = sys::out("uname", &["-r"]).map(|k| k.split('-').next().unwrap_or("").trim().to_string()).unwrap_or_default();
            let mut line = vec![format!("Flakes {}", env!("CARGO_PKG_VERSION"))];
            if let Some(v) = doctor::hyprland() { line.push(format!("Hyprland {v}")); }
            line.push(format!("Linux {kernel}"));
            if !d.like.is_empty() { line.push(format!("based on {}", d.like.join(", "))); }
            let _ = slint::invoke_from_event_loop(move || {
                let Some(a) = app() else { return };
                let g = a.ui.global::<S>();
                let list = |v: Vec<doctor::Part>| model(v.into_iter().map(|p| PartItem { name: s(p.name), what: s(p.what), ok: p.ok }).collect());
                g.set_about_name(s(name));
                g.set_about_line(s(line.join("  ·  ")));
                g.set_about_needs(list(needs));
                g.set_about_uses(list(uses));
                g.set_about_command(s(command));
            });
        });
    }

    fn fetch_soon(self: &Rc<Self>) {
        self.fetch_timer.start(TimerMode::SingleShot, Duration::from_millis(250), || if let Some(a) = app() { a.load_fetch() });
    }

    // -------------------------------------------------------- monitors

    /// A change of the monitors waits to be kept.
    fn waiting(&self) -> bool { self.mon_timer.running() }

    fn load_monitors(self: &Rc<Self>) {
        let list = monitors::read().unwrap_or_default();
        self.ui.global::<S>().set_mon_none(list.is_empty());
        if !self.waiting() { *self.mons_kept.borrow_mut() = list.clone(); }
        {
            let mut pick = self.mon_pick.borrow_mut();
            if !list.iter().any(|m| m.name == *pick) {
                // the one this window is on
                let here = hypr::focused_monitor().map(|m| m.name).filter(|n| list.iter().any(|m| &m.name == n));
                *pick = here.or_else(|| list.first().map(|m| m.name.clone())).unwrap_or_default();
            }
        }
        *self.mons.borrow_mut() = list;
        self.fill_monitors();
    }

    fn fill_monitors(&self) {
        let g = self.ui.global::<S>();
        let list = self.mons.borrow();
        let pick = self.mon_pick.borrow().clone();
        g.set_mon_wait(self.waiting());
        g.set_mon_left(self.mon_left.get());
        // the desktop: the ones that are on and have a picture of their own
        let shown: Vec<&monitors::Mon> = list.iter().filter(|m| m.on && m.mirror.is_empty()).collect();
        let edge = |f: fn(&monitors::Mon) -> i32| shown.iter().map(move |m| f(m));
        let (x0, y0) = (edge(|m| m.x).min().unwrap_or(0), edge(|m| m.y).min().unwrap_or(0));
        let (x1, y1) = (edge(|m| m.x + m.size().0).max().unwrap_or(1), edge(|m| m.y + m.size().1).max().unwrap_or(1));
        g.set_mon_x0(x0 as f32);
        g.set_mon_y0(y0 as f32);
        g.set_mon_bw((x1 - x0).max(1) as f32);
        g.set_mon_bh((y1 - y0).max(1) as f32);
        g.set_mons(model(shown.iter().map(|m| {
            let (w, h) = m.size();
            MonItem { name: s(&m.name), model: s(&m.model), x: m.x as f32, y: m.y as f32, w: w as f32, h: h as f32, picked: m.name == pick }
        }).collect()));
        g.set_mon_list(model(list.iter().map(|m| Choice { id: s(&m.name), name: s(if m.on { m.name.clone() } else { format!("{} (off)", m.name) }), on: m.name == pick }).collect()));
        let Some(m) = list.iter().find(|m| m.name == pick) else { return };
        g.set_mon_name(s(&m.name));
        g.set_mon_model(s(&m.model));
        g.set_mon_on(m.on);
        // the last one stays on
        g.set_mon_can_off(!m.on || list.iter().filter(|x| x.on).count() > 1);
        let mut sizes: Vec<(u32, u32)> = vec![];
        for &(w, h, _) in &m.modes { if !sizes.contains(&(w, h)) { sizes.push((w, h)); } }
        if sizes.is_empty() && m.w > 0 { sizes.push((m.w, m.h)); }
        g.set_mon_res(model(sizes.iter().map(|&(w, h)| Choice { id: s(format!("{w}x{h}")), name: s(format!("{w} × {h}")), on: (w, h) == (m.w, m.h) }).collect()));
        let mut rates: Vec<f64> = m.modes.iter().filter(|x| (x.0, x.1) == (m.w, m.h)).map(|x| x.2).collect();
        if rates.is_empty() { rates.push(m.hz); }
        g.set_mon_hz(model(rates.iter().map(|&hz| Choice { id: s(format!("{hz:.2}")), name: s(monitors::hz_name(hz)), on: (hz - m.hz).abs() < 0.01 }).collect()));
        let mut scales = monitors::scales(m.w, m.h);
        if !scales.iter().any(|x| (x - m.scale).abs() < 0.004) { scales.push(m.scale); scales.sort_by(f64::total_cmp); }
        g.set_mon_scales(model(scales.iter().map(|&x| Choice { id: s(monitors::num(x)), name: s(format!("{:.0}%", x * 100.0)), on: (x - m.scale).abs() < 0.004 }).collect()));
        let (lw, lh) = m.size();
        g.set_mon_looks(s(format!("Looks like {lw} × {lh}")));
        g.set_mon_rots(model([("0", "Normal"), ("1", "90°"), ("2", "180°"), ("3", "270°")].iter()
            .map(|(id, n)| Choice { id: s(id), name: s(n), on: id.parse::<u8>().ok() == Some(m.transform % 4) }).collect()));
        g.set_mon_vrr_ok(m.can_vrr);
        g.set_mon_vrrs(model([("0", "Off"), ("1", "On"), ("2", "Fullscreen only")].iter()
            .map(|(id, n)| Choice { id: s(id), name: s(n), on: id.parse::<u8>().ok() == Some(m.vrr) }).collect()));
        g.set_mon_hdr_ok(m.can_hdr);
        g.set_mon_hdr(m.hdr());
    }

    /// Changes the picked monitor, shows it at once, and waits for "Keep".
    fn mon_change(self: &Rc<Self>, f: impl FnOnce(&mut Vec<monitors::Mon>, usize)) {
        let pick = self.mon_pick.borrow().clone();
        let Some(i) = self.mons.borrow().iter().position(|m| m.name == pick) else { return };
        if !self.waiting() { *self.mons_kept.borrow_mut() = self.mons.borrow().clone(); }
        let before = self.mons.borrow().clone();
        {
            let mut list = self.mons.borrow_mut();
            let (was_on, old) = { let m = &list[i]; let (w, h) = m.size(); (m.on && m.mirror.is_empty(), (m.x, m.y, w, h)) };
            f(&mut list, i);
            // the others stay next to it
            if was_on { monitors::resized(&mut list, i, old); }
        }
        if *self.mons.borrow() == before { return; }
        self.mon_apply();
    }

    fn mon_apply(self: &Rc<Self>) {
        if !monitors::apply(&self.mons.borrow()) { self.note("Hyprland did not take that"); }
        self.mon_left.set(15);
        self.mon_timer.start(TimerMode::Repeated, Duration::from_secs(1), || if let Some(a) = app() {
            let left = a.mon_left.get() - 1;
            a.mon_left.set(left);
            if left <= 0 { a.mon_undo(); } else { a.ui.global::<S>().set_mon_left(left); }
        });
        self.fill_monitors();
        Timer::single_shot(Duration::from_millis(900), || if let Some(a) = app() { a.mon_reread() });
    }

    /// What Hyprland made of it (a mode or scale it cannot do, it changes).
    fn mon_reread(self: &Rc<Self>) {
        let Some(mut now) = monitors::read() else { return };
        // it does not say how variable refresh is set: as we set it
        for m in &mut now {
            if let Some(o) = self.mons.borrow().iter().find(|o| o.name == m.name) { m.vrr = o.vrr; }
        }
        *self.mons.borrow_mut() = now;
        self.fill_monitors();
        self.fit_window();
    }

    /// After a change of the monitors: this window back in the middle of its
    /// monitor and no bigger than it, so that "Keep" is where you can see it.
    fn fit_window(&self) {
        let me = std::process::id() as i64;
        let Some(c) = hypr::clients().into_iter().find(|c| c.pid == me) else { return };
        let Some(m) = hypr::monitors().into_iter().find(|m| m.id == c.monitor) else { return };
        let (lw, lh) = m.logical();
        let (w, h) = ((lw - 40.0).min(1180.0) as i32, (lh - 40.0).min(780.0) as i32);
        let win = hypr::lua_str(&format!("address:{}", c.address));
        if (c.size[0], c.size[1]) != (w, h) { hypr::dispatch(&format!("hl.dsp.window.resize({{ window = {win}, x = {w}, y = {h} }})")); }
        hypr::dispatch(&format!("hl.dsp.window.center({{ window = {win} }})"));
    }

    fn mon_keep(self: &Rc<Self>) {
        self.mon_timer.stop();
        match monitors::save(&self.mons.borrow()) {
            Ok(()) => self.note("Kept, also for your next login"),
            Err(e) => self.note(&format!("Could not save them: {e}")),
        }
        *self.mons_kept.borrow_mut() = self.mons.borrow().clone();
        self.fill_monitors();
    }

    fn mon_undo(self: &Rc<Self>) {
        self.mon_timer.stop();
        *self.mons.borrow_mut() = self.mons_kept.borrow().clone();
        monitors::apply(&self.mons.borrow());
        self.fill_monitors();
        Timer::single_shot(Duration::from_millis(900), || if let Some(a) = app() { a.mon_reread() });
    }

    fn mon_set(self: &Rc<Self>, what: &str, arg: &str) {
        match what {
            "mon-pick" => { *self.mon_pick.borrow_mut() = arg.into(); self.fill_monitors(); }
            "mon-res" => if let Some((w, h)) = arg.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))) {
                self.mon_change(|l, i| {
                    let m = &mut l[i];
                    (m.w, m.h) = (w, h);
                    // the same refresh rate if it has it, else its fastest
                    let rates: Vec<f64> = m.modes.iter().filter(|x| (x.0, x.1) == (w, h)).map(|x| x.2).collect();
                    if !rates.iter().any(|r| (r - m.hz).abs() < 0.01) { m.hz = rates.iter().copied().reduce(f64::max).unwrap_or(m.hz); }
                    m.scale = monitors::nearest_scale(w, h, m.scale);
                });
            },
            "mon-hz" => if let Ok(hz) = arg.parse::<f64>() { self.mon_change(|l, i| l[i].hz = hz) },
            "mon-scale" => if let Ok(x) = arg.parse::<f64>() { self.mon_change(|l, i| l[i].scale = x) },
            "mon-rot" => if let Ok(t) = arg.parse::<u8>() { self.mon_change(|l, i| l[i].transform = t) },
            "mon-vrr" => if let Ok(v) = arg.parse::<u8>() { self.mon_change(|l, i| l[i].vrr = v) },
            "mon-keep" => self.mon_keep(),
            "mon-undo" => self.mon_undo(),
            _ => {}
        }
    }

    fn mon_flag(self: &Rc<Self>, what: &str, on: bool) {
        match what {
            "mon-hdr" => self.mon_change(|l, i| l[i].set_hdr(on)),
            "mon-on" => self.mon_change(|l, i| {
                if on { l[i].on = true; monitors::at_the_end(l, i); }
                // the last one stays on
                else if l.iter().filter(|m| m.on).count() > 1 { l[i].on = false; }
            }),
            _ => {}
        }
    }

    fn mon_drop(self: &Rc<Self>, name: &str, x: f32, y: f32) {
        *self.mon_pick.borrow_mut() = name.into();
        self.mon_change(|l, i| monitors::place(l, i, x.round() as i32, y.round() as i32));
        // dropped where it was: only picked
        self.fill_monitors();
    }

    /// The Fastfetch page: its switches now, the previews when fastfetch has
    /// run (on a worker: nine times, a few ms each).
    fn load_fetch(self: &Rc<Self>) {
        let c = self.cfg.borrow().clone();
        let g = self.ui.global::<S>();
        let have = sys::have("fastfetch");
        g.set_fetch_have(have);
        g.set_fetch_own(c.fastfetch.preset.is_empty());
        g.set_fetch_backup(fetch::backup().is_file());
        g.set_fetch_colors(c.fastfetch.colors);
        g.set_fetch_icons(c.fastfetch.icons);
        let nanoos = fetch::nanoos_logo().is_some();
        g.set_fetch_logos(model(fetch::LOGOS.iter().filter(|l| l.0 != "nanoos" || nanoos)
            .map(|(i, n)| Choice { id: s(i), name: s(n), on: *i == c.fastfetch.logo }).collect()));
        g.set_fetch_start(s(match fetch::on_start() { fetch::OnStart::NoShell => "", fetch::OnStart::Off => "off", fetch::OnStart::Ours => "ours", fetch::OnStart::Yours => "yours" }));
        let sh = std::env::var("SHELL").unwrap_or_default();
        g.set_fetch_rc(s(match sh.rsplit('/').next().unwrap_or("") { "zsh" => ".zshrc", "bash" => ".bashrc", "fish" => "config.fish", _ => "" }));
        let tc = self.term.borrow().clone();
        let ink = |x: term::Rgb| slint::Color::from_rgb_u8(x[0], x[1], x[2]);
        g.set_term_ink(ink(tc.fg));
        g.set_term_paper(slint::Color::from_argb_u8((tc.opacity.max(0.82) * 255.0) as u8, tc.bg[0], tc.bg[1], tc.bg[2]));
        let name = c.apps.terminal.split_whitespace().next().unwrap_or("terminal").rsplit('/').next().unwrap_or("terminal").to_string();
        g.set_term_name(s(&name));
        if !have { return; }
        let gen = self.fetch_gen.get() + 1;
        self.fetch_gen.set(gen);
        let pal = theme::target(&c);
        std::thread::spawn(move || {
            let dir = config::cache_dir().join("fastfetch");
            let _ = std::fs::create_dir_all(&dir);
            let logo = fetch::nanoos_logo();
            let mut shown: Vec<(String, String)> = vec![];
            for (id, _, _) in fetch::PRESETS {
                let f = config::FetchCfg { preset: id.to_string(), ..c.fastfetch.clone() };
                let file = dir.join(format!("{id}.jsonc"));
                let _ = std::fs::write(&file, fetch::config(&f, &pal, logo.as_ref()));
                shown.push((id.to_string(), run_fetch(&file, &name)));
            }
            // what fastfetch shows now
            let now = if !c.fastfetch.preset.is_empty() {
                shown.iter().find(|x| x.0 == c.fastfetch.preset).map(|x| x.1.clone()).unwrap_or_default()
            } else {
                let own = if fetch::ours() { fetch::backup() } else { fetch::path() };
                // without one: fastfetch as it comes
                let file = if own.is_file() { own } else { PathBuf::from("none") };
                run_fetch(&file, &name)
            };
            let _ = slint::invoke_from_event_loop(move || {
                let Some(a) = app() else { return };
                if a.fetch_gen.get() != gen { return; }
                let tc = a.term.borrow().clone();
                let g = a.ui.global::<S>();
                let cur = a.cfg.borrow().fastfetch.preset.clone();
                g.set_fetch_lines(lines(&now, &tc));
                g.set_fetch_presets(model(fetch::PRESETS.iter().zip(&shown).map(|((id, n, d), (_, out))| FetchItem {
                    id: s(id), name: s(n), desc: s(d), on: cur == *id, lines: lines(out, &tc),
                }).collect()));
            });
        });
    }

    /// The logos to pick from: drawn once, then only the ring moves.
    fn refresh_logos(&self, c: &Config) {
        let g = self.ui.global::<S>();
        let item = |id: &str, name: String| { let (picture, tint) = logo::image(id); LogoItem { id: s(id), name: s(name), picture, tint, on: c.logo == id } };
        let own = c.logo.starts_with('/') || c.logo.starts_with('~');
        let mut main = vec![item("", format!("Your distro ({})", distro::this().short())), item("flakes", "Flakes".into()), item("linux", "Tux".into())];
        if own { main.push(item(&c.logo, "Your picture".into())); }
        desk::sync(&self.logo_main, main);
        if self.logos.row_count() == 0 { self.logos.set_vec(logo::all().into_iter().map(|(id, n)| item(&id, n)).collect::<Vec<_>>()); }
        for i in 0..self.logos.row_count() {
            if let Some(mut l) = self.logos.row_data(i) { let on = l.id == c.logo.as_str(); if l.on != on { l.on = on; self.logos.set_row_data(i, l); } }
        }
        g.set_logo_name(s(logo::name_of(&c.logo)));
        if own || g.get_logo_file().is_empty() { g.set_logo_file(s(if own { &c.logo } else { "" })); }
    }

    /// The widgets page: the list, and the options of the picked one.
    fn refresh_widgets(&self, c: &Config) {
        let g = self.ui.global::<S>();
        desk::sync(&self.items, desk::items(&c.widgets));
        g.set_widgets(model(WIDGETS.iter().map(|(k, n, d)| WidgetRow { kind: s(k), name: s(n), desc: s(d), on: c.widgets.get(k).on }).collect()));
        let kind = g.get_pick().to_string();
        let w = c.widgets.get(&kind);
        let opts = |list: &[(&str, &str)], cur: &str| model(list.iter().map(|(i, n)| Choice { id: s(i), name: s(n), on: *i == cur }).collect());
        g.set_pick_name(s(WIDGETS.iter().find(|x| x.0 == kind).map(|x| x.1).unwrap_or("")));
        g.set_pick_on(w.on);
        g.set_style(s(w.style()));
        g.set_styles(opts(config::STYLES.iter().find(|x| x.0 == kind).map(|x| x.1).unwrap_or(&[]), w.style()));
        g.set_backs(opts(&[("none", "None"), ("glass", "Glass"), ("solid", "Solid")], &w.back));
        g.set_inks(opts(&[("", "Automatic"), ("accent", "Accent"), ("accent2", "Second accent")], &w.color));
        g.set_size(w.size);
        g.set_stretch(w.stretch);
        g.set_seconds(w.seconds);
        g.set_date(w.date);
        g.set_greeting(w.greeting);
        g.set_place(s(&c.weather.place));
        g.set_region(s(&c.weather.region));
        g.set_fahrenheit(c.weather.fahrenheit);
        let d = self.ui.global::<DeskData>();
        desk::set_time(&d, c, &self.user.borrow());
        desk::set_weather(&d, c, self.weather.borrow().as_ref());
    }

    /// The forecast for the preview: the shell's last one, or a new one.
    fn load_weather(self: &Rc<Self>) {
        let c = self.cfg.borrow().weather.clone();
        *self.weather.borrow_mut() = weather::cached(&c);
        if c.place.is_empty() || self.weather.borrow().as_ref().is_some_and(weather::fresh) { return; }
        std::thread::spawn(move || {
            let w = weather::fetch(&c);
            let _ = slint::invoke_from_event_loop(move || if let (Some(a), Some(w)) = (app(), w) {
                if w.key == weather::key(&a.cfg.borrow().weather) { *a.weather.borrow_mut() = Some(w); }
                a.refresh();
            });
        });
    }

    fn find_place(self: &Rc<Self>, q: String) {
        let g = self.ui.global::<S>();
        let gen = self.place_gen.get() + 1;
        self.place_gen.set(gen);
        if q.trim().len() < 2 { self.place_timer.stop(); g.set_places(model(vec![])); g.set_place_note(s("")); return; }
        g.set_place_note(s("Searching..."));
        // once the typing stops
        self.place_timer.start(TimerMode::SingleShot, Duration::from_millis(450), move || {
            let q = q.clone();
            std::thread::spawn(move || {
                let v = weather::search(&q);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(a) = app() else { return };
                    if a.place_gen.get() != gen { return; }
                    let g = a.ui.global::<S>();
                    g.set_place_note(s(if v.is_empty() { "No place with that name (or no internet)." } else { "" }));
                    g.set_places(model(v.iter().map(|p| PlaceItem { name: s(&p.name), region: s(&p.region) }).collect()));
                    *a.places.borrow_mut() = v;
                });
            });
        });
    }

    /// The current wallpaper, for the previews.
    fn show_wall(self: &Rc<Self>, path: String) {
        *self.wall.borrow_mut() = path.clone();
        for i in 0..self.walls.row_count() {
            if let Some(mut w) = self.walls.row_data(i) {
                let on = w.path == path;
                if w.on != on { w.on = on; self.walls.set_row_data(i, w); }
            }
        }
        let g = self.ui.global::<S>();
        g.set_wall_name(s(wall_name(&path)));
        if let Some(i) = self.thumb(&path) { g.set_wall(i); g.set_has_wall(true); return; }
        let kind = kind_of(&path);
        load_thumbs(vec![wall::Wall { name: String::new(), path: path.clone(), kind }], move |a, p| {
            if *a.wall.borrow() != p { return true; }
            if let Some(i) = a.thumb(p) { a.ui.global::<S>().set_wall(i); a.ui.global::<S>().set_has_wall(true); a.refresh(); }
            true
        });
    }

    /// Another logo: the wallpaper with it changes too.
    fn logo_changed(self: &Rc<Self>) {
        self.thumbs.borrow_mut().remove("live:logo");
        if *self.wall.borrow() == "live:logo" { self.save_now(); self.show_wall("live:logo".into()); }
    }

    fn load_walls(self: &Rc<Self>) {
        let g = self.ui.global::<S>();
        if g.get_wall_tabs().row_count() == 0 { g.set_wall_tabs(model(wall::tabs().into_iter().map(|(id, name)| WallTab { id, name: s(name) }).collect())); }
        let tab = g.get_wall_tab();
        let list: Vec<wall::Wall> = wall::list(&self.cfg.borrow(), tab);
        let cur = self.wall.borrow().clone();
        self.walls.set_vec(list.iter().map(|w| {
            let img = self.thumb(&w.path);
            WallItem { name: s(&w.name), path: s(&w.path), ready: img.is_some(), thumb: img.unwrap_or_default(), on: w.path == cur, video: w.kind == wall::Kind::Video }
        }).collect::<Vec<_>>());
        let gen = self.wall_gen.get() + 1;
        self.wall_gen.set(gen);
        let missing: Vec<wall::Wall> = list.into_iter().filter(|w| !self.thumbs.borrow().contains_key(&w.path)).collect();
        load_thumbs(missing, move |a, path| {
            if a.wall_gen.get() != gen { return false; }
            for i in 0..a.walls.row_count() {
                if let Some(mut w) = a.walls.row_data(i) {
                    if w.path == path && !w.ready {
                        if let Some(img) = a.thumb(path) { w.thumb = img; w.ready = true; a.walls.set_row_data(i, w); }
                        break;
                    }
                }
            }
            true
        });
    }

    fn set(self: &Rc<Self>, f: impl FnOnce(&mut Config)) { f(&mut self.cfg.borrow_mut()); self.changed(); }

    /// The colour being edited: accent, second accent or panels.
    fn set_shade(self: &Rc<Self>, h: String) {
        let which = self.ui.global::<S>().get_which();
        self.set(|c| match which { 0 => c.look.accent = h, 1 => c.look.accent2 = h, _ => c.look.base = h });
    }

    fn act(self: &Rc<Self>, what: &str, arg: &str) {
        match what {
            "pick-widget" => self.refresh_widgets(&self.cfg.borrow().clone()),
            "search" => self.ui.global::<S>().set_results(model(search(arg).into_iter().map(|(t, p)| FoundItem { title: s(t), page: s(p) }).collect())),
            "find-place" => self.find_place(arg.into()),
            "place" => {
                let p = arg.parse::<usize>().ok().and_then(|i| self.places.borrow().get(i).cloned());
                if let Some(p) = p {
                    self.set(|c| { c.weather.place = p.name; c.weather.region = p.region; c.weather.lat = p.lat; c.weather.lon = p.lon; });
                    self.ui.global::<S>().set_places(model(vec![]));
                    self.load_weather();
                    self.refresh();
                }
            }
            "no-place" => {
                self.set(|c| c.weather = config::WeatherCfg { fahrenheit: c.weather.fahrenheit, ..Default::default() });
                let _ = std::fs::remove_file(config::cache_dir().join("weather.json"));
                self.load_weather();
                self.refresh();
            }
            "w-swatch" => if let Some(h) = arg.parse::<usize>().ok().and_then(|i| SWATCHES.get(i)) {
                let k = self.ui.global::<S>().get_pick().to_string();
                self.set(|c| c.widgets.edit(&k, |w| w.color = h.to_string()));
            },
            w if w.starts_with("mon-") => self.mon_set(w, arg),
            "page" => match arg { "Monitors" => self.load_monitors(), "Wallpapers" => self.load_walls(), "Share" => self.fill_rices(), "Fastfetch" => self.load_fetch(), "About" => self.load_about(), _ => {} },
            "about" => self.load_about(),
            "copy" => {
                let text = arg.to_string();
                std::thread::spawn(move || if let Ok(mut c) = Command::new("wl-copy").arg(text).spawn() { let _ = c.wait(); });
                self.note("Copied");
            }
            "link" => sys::spawn("xdg-open", &[&format!("{}{arg}", env!("CARGO_PKG_REPOSITORY"))]),
            "fetch-preset" => { self.set(|c| c.fastfetch.preset = arg.into()); self.write_fetch(); }
            "fetch-own" => {
                self.set(|c| c.fastfetch.preset = String::new());
                if let Err(e) = fetch::restore() { self.note(&format!("Could not put your config back: {e}")); }
                self.load_fetch();
            }
            "fetch-try" => {
                let term = sys::terminal(&self.cfg.borrow().apps.terminal);
                let bin = term.split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
                let run = if bin == "kitty" { format!("{term} --hold fastfetch") } else { sys::in_terminal(&term, "sh -c 'fastfetch; exec \"$SHELL\"'") };
                hypr::exec(&run);
            }
            "preset" => if let Some(p) = config::find_preset(arg) {
                self.set(|c| c.apply_preset(&p));
                if !p.wallpaper.is_empty() { self.show_wall(p.wallpaper.clone()); }
            },
            "save-preset" => {
                let name = arg.trim();
                if name.is_empty() { return; }
                if config::builtin_presets().iter().any(|p| p.name.eq_ignore_ascii_case(name)) { self.note("That name is taken by a Flakes preset"); return; }
                let mut p = self.cfg.borrow().as_preset(name);
                p.description = "Yours".into();
                match config::save_preset(&p) { Ok(_) => { self.set(|c| c.preset = name.into()); self.note("Saved as a preset"); } Err(e) => self.note(&format!("Could not save it: {e}")) }
            }
            "delete-preset" => {
                if let Ok(rd) = std::fs::read_dir(config::config_dir().join("presets")) {
                    for e in rd.flatten() {
                        let ok = std::fs::read_to_string(e.path()).ok().and_then(|s| toml::from_str::<Preset>(&s).ok()).is_some_and(|x| x.name == arg);
                        if ok { let _ = std::fs::remove_file(e.path()); }
                    }
                }
                self.refresh();
            }
            "font" => self.set(|c| c.look.font = arg.into()),
            "scheme" => if let Some((_, b, a, a2)) = SCHEMES.iter().find(|x| x.0 == arg) {
                self.set(|c| { c.look.colors = "preset".into(); c.look.base = (*b).into(); c.look.accent = (*a).into(); c.look.accent2 = (*a2).into(); });
            },
            "hex" => {
                let h = arg.trim().trim_start_matches('#');
                if h.len() == 6 && h.is_ascii() { if let Some(c) = Rgb::hex(h) { self.set_shade(c.to_hex()); } }
            }
            "auto-colour" => self.set_shade(String::new()),
            "pin" => self.set(|c| if !c.dock.pinned.iter().any(|x| x == arg) { c.dock.pinned.push(arg.into()) }),
            "unpin" => self.set(|c| c.dock.pinned.retain(|x| x != arg)),
            "pin-left" | "pin-right" => self.set(|c| if let Some(i) = c.dock.pinned.iter().position(|x| x == arg) {
                let j = if what == "pin-left" { i.saturating_sub(1) } else { (i + 1).min(c.dock.pinned.len() - 1) };
                c.dock.pinned.swap(i, j);
            }),
            "find-app" => { *self.query.borrow_mut() = arg.into(); self.refresh(); }
            "wall-tab" => self.load_walls(),
            "wallpaper" => {
                // flakes-wall keeps it, and the colours follow
                wall::set(arg);
                self.cfg.borrow_mut().wallpaper.current = arg.into();
                self.show_wall(arg.into());
                self.changed();
            }
            "add-dir" => { self.set(|c| c.wallpaper.dirs.push(arg.into())); self.load_walls(); }
            "remove-dir" => { self.set(|c| if c.wallpaper.dirs.len() > 1 { c.wallpaper.dirs.retain(|d| d != arg) }); self.load_walls(); }
            "carousel" => flakes(&["msg", "wallpapers"]),
            "arrange" => flakes(&["msg", "widgets"]),
            "rice" => flakes(&["msg", "rice"]),
            "export" => {
                let user = std::env::var("USER").unwrap_or_else(|_| "My".into());
                let preset = self.cfg.borrow().as_preset(&format!("{user}'s rice"));
                let p = config::home().join("flakes-rice.toml");
                match std::fs::write(&p, toml::to_string_pretty(&preset).unwrap_or_default()) {
                    Ok(()) => self.note("Saved as ~/flakes-rice.toml"),
                    Err(e) => self.note(&format!("Could not save it: {e}")),
                }
                self.fill_rices();
            }
            "import" => {
                let p: Option<Preset> = std::fs::read_to_string(config::expand(arg)).ok().and_then(|s| toml::from_str(&s).ok());
                match p {
                    Some(p) if !p.name.is_empty() => { let _ = config::save_preset(&p); self.refresh(); self.note(&format!("{} is on the Look page now", p.name)); }
                    _ => self.note("That file is not a Flakes rice"),
                }
            }
            _ => eprintln!("flakes-settings: unknown action {what}"),
        }
    }

    fn fill_rices(&self) {
        let home = config::home().display().to_string();
        self.ui.global::<S>().set_rices(model(rice_files().iter().map(|p| s(p.display().to_string().replacen(&home, "~", 1))).collect()));
    }

    fn wire(self: &Rc<Self>) {
        let g = self.ui.global::<S>();
        g.on_flag(|k, v| if let Some(a) = app() {
            let k = k.to_string();
            if k.starts_with("mon-") { a.mon_flag(&k, v); return; }
            let pick = a.ui.global::<S>().get_pick().to_string();
            if k == "fetch-colors" { a.set(|c| c.fastfetch.colors = v); a.write_fetch(); return; }
            if k == "fetch-icons" { a.set(|c| c.fastfetch.icons = v); a.write_fetch(); return; }
            if k == "fetch-start" {
                if let Err(e) = fetch::set_on_start(v) { a.note(&format!("Could not change your shell's start file: {e}")); }
                a.load_fetch();
                return;
            }
            if let Some(kind) = k.strip_prefix("widget:") { a.set(|c| c.widgets.edit(kind, |w| w.on = v)); return; }
            if k == "fahrenheit" { a.set(|c| c.weather.fahrenheit = v); a.load_weather(); a.refresh(); return; }
            const OF_WINDOWS: &[&str] = &["accent-border", "round-windows", "shadow"];
            a.set(|c| { if OF_WINDOWS.contains(&k.as_str()) { c.windows.take_over(hypr::option); } match k.as_str() {
                "bar-search" => c.bar.search = v, "bar-weather" => c.bar.weather = v, "shadow" => c.windows.shadow = v,
                "w-seconds" => c.widgets.edit(&pick, |w| w.seconds = v), "w-date" => c.widgets.edit(&pick, |w| w.date = v), "w-greeting" => c.widgets.edit(&pick, |w| w.greeting = v),
                "title" => c.bar.title = v, "date" => c.bar.date = v, "media" => c.bar.media = v, "tray" => c.bar.tray = v,
                "numbers" => c.bar.numbers = v, "clock24" => c.bar.clock24 = v,
                "manage" => if v { c.windows.take_over(hypr::option) } else { c.windows.manage = false }, "accent-border" => c.windows.accent_border = v, "round-windows" => { if !v && c.windows.round { c.windows.rounding = c.look.radius.round() as i32; } c.windows.round = v }
                "pause" => c.wallpaper.pause_when_covered = v,
                "live-perf" => c.wallpaper.live_in_performance = v,
                "hide-widgets" => c.widgets.hide_with_windows = v,
                "from-wall" => if v {
                    c.look.colors = "wallpaper".into();
                    (c.look.accent, c.look.accent2, c.look.base) = Default::default();
                } else {
                    // start from what is there now
                    let p = theme::target(c);
                    c.look.colors = "preset".into();
                    (c.look.accent, c.look.accent2, c.look.base) = (p.accent.to_hex(), p.accent2.to_hex(), p.base.to_hex());
                },
                _ => {}
            } });
        });
        g.on_number(|k, v| if let Some(a) = app() {
            let pick = a.ui.global::<S>().get_pick().to_string();
            const OF_WINDOWS: &[&str] = &["rounding", "smooth", "opacity", "blur", "gaps-out", "gaps-in", "border"];
            a.set(|c| { if OF_WINDOWS.contains(&k.as_str()) { c.windows.take_over(hypr::option); } match k.as_str() {
                // your own roundness: no longer the panels'
                "rounding" => { c.windows.round = false; c.windows.rounding = v as i32 }
                "smooth" => c.windows.smooth = (v * 10.0).round() / 10.0, "opacity" => c.windows.opacity = (v * 100.0).round() / 100.0, "blur" => c.windows.blur = v as i32,
                "cursor-size" => c.cursor.size = v as u32,
                "w-size" => c.widgets.edit(&pick, |w| w.size = (v * 20.0).round() / 20.0), "w-stretch" => c.widgets.edit(&pick, |w| w.stretch = (v * 10.0).round() / 10.0),
                "glass" => c.look.glass = (v * 100.0).round() / 100.0, "radius" => c.look.radius = v, "slow" => c.look.slow = (v * 10.0).round() / 10.0,
                "thickness" => c.bar.height = v as u32, "dock-size" => c.dock.icon_size = v as u32,
                "gaps-out" => c.windows.gaps_out = v as i32, "gaps-in" => c.windows.gaps_in = v as i32, "border" => c.windows.border = v as i32,
                _ => {}
            } });
        });
        g.on_text(|k, v| if let Some(a) = app() {
            let v = v.to_string();
            let logo = a.cfg.borrow().logo.clone();
            let pick = a.ui.global::<S>().get_pick().to_string();
            a.set(|c| match k.as_str() {
                "w-style" => c.widgets.edit(&pick, |w| w.style = v), "w-back" => c.widgets.edit(&pick, |w| w.back = v), "w-ink" => c.widgets.edit(&pick, |w| w.color = v),
                "fetch-logo" => c.fastfetch.logo = v,
                "logo" => c.logo = v,
                // once it is a picture that is there
                "logo-file" => if v.trim().is_empty() { if c.logo.starts_with(['/', '~']) { c.logo = String::new(); } } else if config::expand(v.trim()).is_file() { c.logo = v.trim().into(); },
                "cursor" => c.cursor.theme = v, "anim" => { c.windows.take_over(hypr::option); c.windows.anim = v } "layout" => { c.windows.take_over(hypr::option); c.windows.layout = v }
                "style" => c.bar.style = v, "edge" => c.bar.position = v, "dock" => c.dock.mode = v,
                // an empty command would leave the key dead
                "terminal" if !v.trim().is_empty() => c.apps.terminal = v,
                "files" if !v.trim().is_empty() => c.apps.files = v,
                "browser" if !v.trim().is_empty() => c.apps.browser = v,
                _ => {}
            });
            if a.cfg.borrow().logo != logo { a.logo_changed(); }
        });
        g.on_shade(|c| if let Some(a) = app() { a.set_shade(format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())) });
        g.on_moved(|k, x, y, size| if let Some(a) = app() { let k = k.to_string(); a.set(|c| c.widgets.edit(&k, |w| (w.x, w.y, w.size) = (x, y, size))) });
        g.on_do(|w, x| if let Some(a) = app() { a.act(&w, &x) });
        g.on_mon_drop(|n, x, y| if let Some(a) = app() { a.mon_drop(&n, x, y) });
        self.ui.on_leave(|| { if let Some(a) = app() { a.save_now(); } let _ = slint::quit_event_loop(); });
        self.ui.window().on_close_requested(|| { if let Some(a) = app() { a.save_now(); } let _ = slint::quit_event_loop(); slint::CloseRequestResponse::HideWindow });
    }
}

/// fastfetch with this config, in colour, as wide as a terminal.
fn run_fetch(file: &std::path::Path, terminal: &str) -> String {
    // from your shell (without its start files), so fastfetch sees that one
    let sh = std::env::var("SHELL").unwrap_or_default();
    let (shell, flags): (&str, &[&str]) = match sh.rsplit('/').next().unwrap_or("") {
        "zsh" => (&sh, &["-f", "-c"]), "bash" => (&sh, &["--norc", "--noprofile", "-c"]), "fish" => (&sh, &["--no-config", "-c"]), _ => ("sh", &["-c"]),
    };
    let out = Command::new(shell).args(flags).arg("fastfetch -c \"$0\" --pipe false; true").arg(file).env("COLUMNS", "110").env_remove("TERM")
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    // fastfetch sees Flakes Settings as the terminal here
    text.replace("flakes-settings", terminal)
}

/// The terminal drawing of what fastfetch printed.
fn lines(out: &str, tc: &term::Colors) -> ModelRc<TermLine> {
    let col = |x: term::Rgb| slint::Color::from_rgb_u8(x[0], x[1], x[2]);
    model(term::parse(out, &tc.palette).into_iter().take(40).map(|l| TermLine {
        runs: model(l.into_iter().map(|r| {
            let fg = col(r.fg.unwrap_or(tc.fg));
            TermRun { col: r.col as i32, cols: r.text.chars().count() as i32, text: s(&r.text), fg: if r.dim { fg.with_alpha(0.6) } else { fg }, bg: col(r.bg.unwrap_or(tc.bg)), has_bg: r.bg.is_some(), bold: r.bold }
        }).collect()),
    }).collect())
}

fn own_windows() -> config::WindowsCfg {
    let mut w = config::WindowsCfg::default();
    w.take_over(hypr::option);
    w
}

fn kind_of(path: &str) -> wall::Kind {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    if path.starts_with("live:") { wall::Kind::Live } else if ["mp4", "webm", "mkv", "mov", "gif"].contains(&ext.as_str()) { wall::Kind::Video } else { wall::Kind::Image }
}

fn wall_name(path: &str) -> String {
    if path == "live:logo" { return format!("{}, glowing in the snow", logo::name_of(&Config::load().logo)); }
    if let Some(id) = path.strip_prefix("live:") { return wall::LIVE.iter().find(|l| l.0 == id).map(|l| l.1.to_string()).unwrap_or_else(|| id.into()); }
    PathBuf::from(path).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "The Flakes default".into())
}

/// Thumbnails on a worker thread; `ready` runs on the UI thread for each and
/// returns false to stop (another tab was opened).
fn load_thumbs(list: Vec<wall::Wall>, ready: impl Fn(&Rc<App>, &str) -> bool + Send + Sync + 'static) {
    if list.is_empty() { return; }
    let ready = std::sync::Arc::new(ready);
    let go = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    std::thread::spawn(move || for w in list {
        if !go.load(std::sync::atomic::Ordering::Relaxed) { return; }
        let Some(file) = wall::thumbnail(&w) else { continue };
        let (ready, go) = (ready.clone(), go.clone());
        let _ = slint::invoke_from_event_loop(move || {
            let Some(a) = app() else { return };
            if let Ok(i) = Image::load_from_path(&file) { a.thumbs.borrow_mut().insert(w.path.clone(), i); }
            if !ready(&a, &w.path) { go.store(false, std::sync::atomic::Ordering::Relaxed); }
        });
    });
}

fn installed_fonts() -> Vec<String> {
    let out = Command::new("fc-list").args([":", "family"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let have: std::collections::HashSet<&str> = out.lines().flat_map(|l| l.split(',')).map(str::trim).collect();
    FONTS.iter().filter(|f| have.contains(**f)).map(|f| f.to_string()).collect()
}

fn folders() -> Vec<String> {
    let mut v = vec![];
    for base in ["Pictures", "Videos"] {
        let b = config::home().join(base);
        if b.is_dir() { v.push(format!("~/{base}")); }
        if let Ok(rd) = std::fs::read_dir(&b) {
            let mut subs: Vec<String> = rd.flatten().filter(|e| e.path().is_dir()).map(|e| format!("~/{base}/{}", e.file_name().to_string_lossy())).collect();
            subs.sort();
            v.extend(subs);
        }
    }
    v.truncate(24);
    v
}

fn rice_files() -> Vec<PathBuf> {
    let mut v = vec![];
    for d in ["Downloads", "Desktop", ""] {
        if let Ok(rd) = std::fs::read_dir(config::home().join(d)) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "toml") && std::fs::read_to_string(&p).is_ok_and(|s| s.contains("[look]")) { v.push(p); }
            }
        }
    }
    v
}

/// "SUPER + V or N" → its caps.
fn caps(k: &str) -> ModelRc<SharedString> { model(k.split(' ').map(s).collect()) }

fn main() -> Result<(), slint::PlatformError> {
    // the GPU draws it (the widget preview is scaled, which only that can do);
    // without one the plain renderer still shows everything else
    if std::env::var_os("SLINT_BACKEND").is_none() {
        let _ = slint::BackendSelector::new().backend_name("winit".into()).renderer_name("femtovg".into()).select();
    }
    let _ = slint::set_xdg_app_id("flakes-settings");
    let ui = Settings::new()?;
    let cfg = Config::load();
    let walls = Rc::new(VecModel::default());
    let a = Rc::new(App {
        ui, disk: RefCell::new(cfg.clone()), save_timer: Timer::default(), note_timer: Timer::default(),
        wall: RefCell::new(String::new()), thumbs: RefCell::new(HashMap::new()), walls: walls.clone(), wall_gen: Cell::new(0),
        colors: Cell::new(theme::wallpaper_palette()), own: RefCell::new(own_windows()),
        items: Rc::new(VecModel::from(desk::items(&cfg.widgets))), weather: RefCell::new(None), places: RefCell::new(vec![]), place_gen: Cell::new(0), place_timer: Timer::default(),
        cursors: RefCell::new(vec![]), user: RefCell::new(String::new()), term: RefCell::new(term::kitty()), logo_main: Rc::new(VecModel::default()), logos: Rc::new(VecModel::default()), fetch_gen: Cell::new(0), fetch_timer: Timer::default(),
        mons: RefCell::new(vec![]), mons_kept: RefCell::new(vec![]), mon_pick: RefCell::new(String::new()), mon_timer: Timer::default(), mon_left: Cell::new(0),
        apps: RefCell::new(vec![]), icons: RefCell::new(None), query: RefCell::new(String::new()), fonts: RefCell::new(vec![]),
        cfg: RefCell::new(cfg),
    });
    APP.with(|x| *x.borrow_mut() = Some(a.clone()));
    let g = a.ui.global::<S>();
    g.set_version(s(env!("CARGO_PKG_VERSION")));
    g.set_walls(ModelRc::from(walls));
    g.set_swatches(model(SWATCHES.iter().map(|h| hex(h)).collect()));
    g.set_base_swatches(model(BASES.iter().map(|h| hex(h)).collect()));
    g.set_keys(model(KEYS.iter().map(|(t, ks)| KeyGroup { title: s(t), keys: model(ks.iter().map(|(k, w)| KeyItem { keys: caps(k), what: s(w) }).collect()) }).collect()));
    g.set_items(ModelRc::from(a.items.clone()));
    g.set_logo_main(ModelRc::from(a.logo_main.clone()));
    g.set_logos(ModelRc::from(a.logos.clone()));
    if let Some(m) = hypr::focused_monitor() { g.set_real_width(m.logical().0 as f32); }
    let d = a.ui.global::<DeskData>();
    // something to look at in the music widget
    d.set_has_media(true);
    d.set_media_title(s("Your music"));
    d.set_media_artist(s("Plays here"));
    d.set_viz(model(vec![0.2, 0.45, 0.7, 0.9, 0.6, 0.35, 0.5, 0.8, 0.95, 0.7, 0.4, 0.3, 0.55, 0.65, 0.4, 0.2]));
    d.set_cpu(0.18); d.set_ram(0.42); d.set_gpu(0.27); d.set_cpu_temp(48);
    d.set_cpu_history(model((0..40).map(|i| 0.25 + 0.2 * (i as f32 * 0.55).sin().abs() + 0.15 * (i as f32 * 0.21).cos().abs()).collect()));
    a.wire();
    a.load_weather();
    let cur = wall::current(&a.cfg.borrow());
    a.show_wall(if cur.is_empty() { "live:snow".into() } else { cur });
    a.refresh();
    // the live wallpapers go with the presets
    load_thumbs(wall::list(&a.cfg.borrow(), 3), |a, _| { a.refresh(); true });
    // the slow parts once the window is there
    std::thread::spawn(|| {
        let (info, up, mem) = (sys::info(), sys::uptime(), sys::Stats::new().sample().2);
        let _ = slint::invoke_from_event_loop(move || if let Some(a) = app() {
            let d = a.ui.global::<DeskData>();
            d.set_os(s(&info.os)); d.set_kernel(s(&info.kernel)); d.set_cpu_name(s(&info.cpu)); d.set_gpu_name(s(&info.gpu)); d.set_uptime(s(up));
            d.set_memory(s(&mem));
            *a.user.borrow_mut() = info.user.split(' ').next().unwrap_or("").into();
            a.refresh();
        });
        let pk = sys::packages();
        let _ = slint::invoke_from_event_loop(move || if let Some(a) = app() { a.ui.global::<DeskData>().set_packages(s(pk)); });
    });
    std::thread::spawn(|| {
        let v = cursor::themes();
        let _ = slint::invoke_from_event_loop(move || if let Some(a) = app() {
            *a.cursors.borrow_mut() = v.into_iter().map(|t| (t.id, t.shapes.into_iter().map(|p| p.map(Image::from_rgba8_premultiplied).unwrap_or_default()).collect())).collect();
            a.refresh();
        });
    });
    std::thread::spawn(|| {
        let (fonts, apps) = (installed_fonts(), apps::all());
        let _ = slint::invoke_from_event_loop(move || if let Some(a) = app() {
            *a.fonts.borrow_mut() = fonts;
            *a.apps.borrow_mut() = apps;
            *a.icons.borrow_mut() = Some(apps::Icons::new());
            a.refresh();
        });
    });

    let args: Vec<String> = std::env::args().collect();
    if let Some(p) = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)) {
        a.ui.set_page(s(p));
        a.act("page", p);
    }
    let tick = Timer::default();
    let clock = |a: &Rc<App>| {
        let g = a.ui.global::<S>();
        g.set_time(s(sys::strftime("%H:%M")));
        g.set_day(s(sys::strftime("%a %-d %b")));
        if a.ui.get_page() == "Widgets" { desk::set_time(&a.ui.global::<DeskData>(), &a.cfg.borrow(), &a.user.borrow()); }
    };
    clock(&a);
    tick.start(TimerMode::Repeated, Duration::from_millis(1000), move || if let Some(a) = app() { clock(&a); a.poll() });
    a.ui.show()?;
    slint::run_event_loop()?;
    // closed before "Keep": as it was
    if a.waiting() { a.mon_undo(); }
    a.save_now();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schemes_and_swatches_are_colours() {
        for (n, a, b, c) in SCHEMES { for h in [a, b, c] { assert_eq!(Rgb::hex(h).unwrap().to_hex(), *h, "{n}"); } }
        for h in SWATCHES.iter().chain(BASES) { assert_eq!(Rgb::hex(h).unwrap().to_hex(), *h); }
    }
    #[test]
    fn finds_settings() {
        assert_eq!(search("cursor")[0].1, "Cursor");
        assert_eq!(search("smooth corner")[0], ("Corner smoothness", "Windows"));
        assert!(search("stretched").iter().any(|r| r.1 == "Widgets"));
        assert!(search("  ").is_empty() && search("zzzz").is_empty());
        // every entry leads to a page that is there
        let ui = include_str!("../ui/settings.slint");
        for e in INDEX { assert!(ui.contains(&format!("root.page == \"{}\"", e.1)), "{}", e.1); }
        for w in WIDGETS { assert!(config::STYLES.iter().any(|s| s.0 == w.0)); }
    }
    #[test]
    fn names() {
        assert_eq!(wall_name("live:aurora"), "Aurora");
        assert_eq!(wall_name("/a/b/My lake.jpg"), "My lake");
        assert!(kind_of("/x/y.MP4") == wall::Kind::Video && kind_of("live:snow") == wall::Kind::Live && kind_of("/x.png") == wall::Kind::Image);
    }
}
