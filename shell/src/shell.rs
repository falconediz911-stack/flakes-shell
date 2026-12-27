//! The running shell: every window, their data, and the commands.

use crate::config::{self, Config};
use crate::theme::{self, Fader, Palette};
use crate::sys::strftime;
use crate::{apps, clip, desk, fetch, hypr, ipc, logo, notify, shot, sys, tray, viz, wall, weather};
use crate::{
    AppItem, Bar, BarData, BtDevice, Carousel, ClipItem, Clipboard, ControlCenter, ControlData, Desk, DeskData, Dock, DockData,
    DockItem, Launcher, MenuEntry, Net, Notif, NotifAction, NotifData, Osd, OvWindow, OvWorkspace, Overview, Popups, PowerMenu,
    Shot, Theme, TrayItem, TrayMenu, WallItem, WallTab, WidgetItem, WinRect, Workspace,
};
use flakes_wayland::{self as fw, Anchor, KeyboardInteractivity, Layer, Spec};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

thread_local! { static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) }; }

fn app() -> Option<Rc<App>> { APP.with(|a| a.borrow().clone()) }

/// Runs `f` on a worker thread and `then` with its result on the UI thread.
fn bg<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&App, T) + Send + 'static) {
    std::thread::spawn(move || {
        let r = f();
        let _ = slint::invoke_from_event_loop(move || if let Some(a) = app() { then(&a, r) });
    });
}

fn ui(f: impl FnOnce(&App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || if let Some(a) = app() { f(&a) });
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(v)) }

fn s(x: impl AsRef<str>) -> SharedString { SharedString::from(x.as_ref()) }


// ------------------------------------------------------------ theme plumbing

type Themer = Box<dyn Fn(&dyn Fn(Theme<'_>))>;

fn themer<C: ComponentHandle + 'static>(c: &C) -> Themer
where
    for<'a> Theme<'a>: slint::Global<'a, C>,
{
    let w = c.as_weak();
    Box::new(move |f| if let Some(c) = w.upgrade() { f(c.global::<Theme>()) })
}

fn set_palette(t: &Theme<'_>, p: &Palette) {
    t.set_base(p.base.color());
    t.set_surface(p.surface.color());
    t.set_surface2(p.surface2.color());
    t.set_text(p.text.color());
    t.set_subtext(p.subtext.color());
    t.set_accent(p.accent.color());
    t.set_accent2(p.accent2.color());
    t.set_on_accent(p.on_accent.color());
}

fn set_look(t: &Theme<'_>, c: &Config, rice: bool) {
    t.set_glass(c.look.glass.clamp(0.2, 1.0));
    t.set_radius(c.look.radius.clamp(0.0, 40.0));
    t.set_slow(c.look.slow.clamp(0.2, 3.0));
    if !c.look.font.is_empty() { t.set_font(s(&c.look.font)); }
    t.set_rice_mode(rice);
    let (logo, tint) = logo::image(&c.logo);
    t.set_logo(logo);
    t.set_logo_tint(tint);
}

// ------------------------------------------------------------ state

#[derive(Clone)]
struct NotifState {
    n: notify::Notification,
    at: Instant,
    expires: Option<Instant>,
    popup: bool,
    icon: Image,
    image: Option<Image>,
}

enum LaunchAction { App(usize), Calc(String), Run(String) }

pub struct App {
    cfg: RefCell<Config>,
    fader: Rc<Fader>,
    themers: RefCell<Vec<Themer>>,
    apps: RefCell<Vec<apps::App>>,
    icons: RefCell<apps::Icons>,
    bars: RefCell<Vec<Bar>>,
    desks: RefCell<Vec<Desk>>,
    dock: Dock,
    launcher: Launcher,
    clipboard: Clipboard,
    power: PowerMenu,
    osd: Osd,
    popups: Popups,
    control: ControlCenter,
    overview: Overview,
    carousel: Carousel,
    traymenu: TrayMenu,
    shot: RefCell<Option<(Shot, std::path::PathBuf, f64, String)>>,
    launch_actions: RefCell<Vec<LaunchAction>>,
    clips: RefCell<Vec<clip::Entry>>,
    notifs: RefCell<Vec<NotifState>>,
    dnd: Cell<bool>,
    rice: Cell<bool>,
    editing: Cell<bool>,
    game_mode: RefCell<Option<String>>,
    clients: RefCell<Vec<hypr::Client>>,
    urgent: RefCell<HashSet<i64>>,
    tray_items: RefCell<Vec<tray::Item>>,
    tray_open: RefCell<Option<tray::Item>>,
    tray_entries: RefCell<Vec<tray::MenuEntry>>,
    walls: RefCell<Vec<wall::Wall>>,
    wall_gen: Cell<u64>,
    preview_frames: RefCell<Vec<Image>>,
    preview_i: Cell<usize>,
    viz: RefCell<viz::Viz>,
    media: RefCell<sys::Media>,
    media_art: RefCell<Option<std::path::PathBuf>>,
    networks: RefCell<Vec<sys::Wifi>>,
    bt_devs: RefCell<Vec<sys::BtDev>>,
    stats: std::sync::Arc<std::sync::Mutex<sys::Stats>>,
    /// the widgets, the same on every monitor
    widgets: Rc<VecModel<WidgetItem>>,
    weather: RefCell<Option<weather::Weather>>,
    /// windows hide every desktop: the widgets can rest
    covered: Cell<bool>,
    viz_timer: Timer,
    notif_timer: Timer,
    preview_timer: Timer,
    /// monitor changes come several at once: the last one counts
    outputs_timer: Timer,
    /// the monitors the bars and desks are on
    output_names: RefCell<Vec<String>>,
    cpu_hist: RefCell<Vec<f32>>,
    colors_mtime: Cell<u64>,
    children: RefCell<Vec<std::process::Child>>,
    timers: RefCell<Vec<Timer>>,
    osd_timer: Timer,
    hypr_timer: Timer,
    dock_timer: Timer,
    dock_hovered: Cell<bool>,
    /// The gap around the bar: the same as around the windows.
    margin: Cell<i32>,
}

fn overlay_spec(ns: &str, kb: KeyboardInteractivity) -> Spec {
    Spec::new(ns).layer(Layer::Overlay).fullscreen().keyboard(kb)
}

/// Hides an overlay after its closing animation.
fn close_later<C: ComponentHandle + 'static>(c: &C) {
    let w = c.as_weak();
    Timer::single_shot(Duration::from_millis(300), move || if let Some(c) = w.upgrade() { let _ = c.hide(); });
}

/// How far a big dynamic island reaches out of the bar.
const ISLAND_REACH: i32 = 130;
const ISLAND_REACH_SIDE: i32 = 400;

fn bar_margin(cfg: &Config) -> i32 {
    if cfg.bar.style == "full" { return 0; }
    if cfg.windows.manage { cfg.windows.gaps_out } else { hypr::gaps_out().unwrap_or(10) }.clamp(0, 60)
}

fn focused_output() -> Option<String> { hypr::focused_monitor().map(|m| m.name) }

impl App {
    fn new() -> Result<Rc<App>, slint::PlatformError> {
        let cfg = Config::load();
        let dock = fw::layer(Spec::new("flakes-dock").anchor(Anchor::BOTTOM).size(600, 150), Dock::new)?;
        let launcher = fw::layer(overlay_spec("flakes-launcher", KeyboardInteractivity::Exclusive), Launcher::new)?;
        let clipboard = fw::layer(overlay_spec("flakes-clipboard", KeyboardInteractivity::Exclusive), Clipboard::new)?;
        let power = fw::layer(overlay_spec("flakes-power", KeyboardInteractivity::Exclusive), PowerMenu::new)?;
        let overview = fw::layer(overlay_spec("flakes-overview", KeyboardInteractivity::Exclusive), Overview::new)?;
        let carousel = fw::layer(overlay_spec("flakes-carousel", KeyboardInteractivity::Exclusive), Carousel::new)?;
        let control = fw::layer(overlay_spec("flakes-control", KeyboardInteractivity::OnDemand), ControlCenter::new)?;
        let traymenu = fw::layer(overlay_spec("flakes-traymenu", KeyboardInteractivity::OnDemand), TrayMenu::new)?;
        let osd = fw::layer(Spec::new("flakes-osd").layer(Layer::Overlay).anchor(Anchor::BOTTOM).size(380, 90).margin([0, 0, 70, 0]), Osd::new)?;
        let popups = fw::layer(Spec::new("flakes-popups").layer(Layer::Overlay).anchor(Anchor::TOP | Anchor::RIGHT).size(420, 200).margin([cfg.bar.height as i32 + 14, 0, 0, 0]), Popups::new)?;

        let a = Rc::new(App {
            fader: Fader::new(),
            themers: RefCell::new(vec![]),
            apps: RefCell::new(apps::all()),
            icons: RefCell::new(apps::Icons::new()),
            bars: RefCell::new(vec![]),
            desks: RefCell::new(vec![]),
            dock, launcher, clipboard, power, osd, popups, control, overview, carousel, traymenu,
            shot: RefCell::new(None),
            launch_actions: RefCell::new(vec![]),
            clips: RefCell::new(vec![]),
            notifs: RefCell::new(vec![]),
            dnd: Cell::new(false),
            rice: Cell::new(false),
            editing: Cell::new(false),
            game_mode: RefCell::new(None),
            clients: RefCell::new(vec![]),
            urgent: RefCell::new(HashSet::new()),
            tray_items: RefCell::new(vec![]),
            tray_open: RefCell::new(None),
            tray_entries: RefCell::new(vec![]),
            walls: RefCell::new(vec![]),
            wall_gen: Cell::new(0),
            preview_frames: RefCell::new(vec![]),
            preview_i: Cell::new(0),
            viz: RefCell::new(viz::Viz::new()),
            media: RefCell::new(sys::Media::default()),
            media_art: RefCell::new(None),
            networks: RefCell::new(vec![]),
            bt_devs: RefCell::new(vec![]),
            stats: std::sync::Arc::new(std::sync::Mutex::new(sys::Stats::new())),
            widgets: Rc::new(VecModel::from(desk::items(&cfg.widgets))),
            weather: RefCell::new(weather::cached(&cfg.weather)),
            covered: Cell::new(false),
            viz_timer: Timer::default(),
            notif_timer: Timer::default(),
            preview_timer: Timer::default(),
            outputs_timer: Timer::default(),
            output_names: RefCell::new(vec![]),
            cpu_hist: RefCell::new(vec![0.0; 40]),
            colors_mtime: Cell::new(0),
            children: RefCell::new(vec![]),
            timers: RefCell::new(vec![]),
            osd_timer: Timer::default(),
            hypr_timer: Timer::default(),
            dock_timer: Timer::default(),
            dock_hovered: Cell::new(false),
            margin: Cell::new(bar_margin(&cfg)),
            cfg: RefCell::new(cfg),
        });
        Ok(a)
    }

    fn add_themed<C: ComponentHandle + 'static>(&self, c: &C)
    where
        for<'a> Theme<'a>: slint::Global<'a, C>,
    {
        let t = themer(c);
        let p = self.fader.current();
        let cfg = self.cfg.borrow().clone();
        let rice = self.rice.get();
        t(&|th| { set_palette(&th, &p); set_look(&th, &cfg, rice); });
        self.themers.borrow_mut().push(t);
    }

    fn each_theme(&self, f: &dyn Fn(Theme<'_>)) {
        for t in self.themers.borrow().iter() { t(f); }
    }

    fn apply_look(&self) {
        let cfg = self.cfg.borrow().clone();
        let rice = self.rice.get();
        self.each_theme(&|t| set_look(&t, &cfg, rice));
    }

    // -------------------------------------------------------- windows per monitor

    fn build_outputs(self: &Rc<Self>) {
        // old bars and desks go away with their windows
        for b in self.bars.borrow_mut().drain(..) { let _ = b.hide(); }
        for d in self.desks.borrow_mut().drain(..) { let _ = d.hide(); }
        self.themers.borrow_mut().clear();
        // new desks are not in arrange mode
        if self.editing.replace(false) { self.cfg.borrow().save(); }
        let cfg = self.cfg.borrow().clone();
        self.margin.set(bar_margin(&cfg));
        let (w, h, zone) = self.bar_size(&cfg);
        *self.output_names.borrow_mut() = fw::outputs().into_iter().map(|o| o.name).collect();
        for o in fw::outputs() {
            let anchor = match cfg.bar.position.as_str() {
                "bottom" => Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                "left" => Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM,
                "right" => Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM,
                _ => Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            };
            if let Ok(bar) = fw::layer(Spec::new("flakes-bar").anchor(anchor).size(w, h).exclusive(zone).output(Some(o.name.clone())), Bar::new) {
                self.look_bar(&bar);
                self.bar_input(&bar, false);
                let bw = bar.as_weak();
                bar.on_island_big(move |big| if let (Some(a), Some(b)) = (app(), bw.upgrade()) { a.bar_input(&b, big) });
                self.wire_bar(&bar);
                self.add_themed(&bar);
                let _ = bar.show();
                self.bars.borrow_mut().push(bar);
            }
            if let Ok(desk) = fw::layer(Spec::new("flakes-desk").layer(Layer::Bottom).anchor(Anchor::all()).exclusive(-1).output(Some(o.name.clone())), Desk::new) {
                self.wire_desk(&desk);
                self.add_themed(&desk);
                let _ = desk.show();
                self.desks.borrow_mut().push(desk);
            }
        }
        for c in [themer(&self.dock), themer(&self.launcher), themer(&self.clipboard), themer(&self.power), themer(&self.osd),
                  themer(&self.popups), themer(&self.control), themer(&self.overview), themer(&self.carousel), themer(&self.traymenu)] {
            self.themers.borrow_mut().push(c);
        }
        let p = self.fader.current();
        self.each_theme(&|t| set_palette(&t, &p));
        self.apply_look();
        self.apply_widget_cfg();
        self.place_dock();
        let [top, right, ..] = self.insets();
        fw::set_margin(self.popups.window(), [(top + self.margin.get() - 6).max(0), (right + self.margin.get() - 10).max(0), 0, 0]);
        self.refresh_hypr();
        // the new windows get everything the old ones had
        self.fill_sysinfo();
        self.refresh_status();
        self.tray_items.borrow_mut().clear();
        self.refresh_tray();
        let (m, art) = (self.media.borrow().clone(), self.media_art.borrow().clone());
        self.apply_media(m, art);
        self.tick_clock();
        // slide in
        let me = Rc::downgrade(self);
        Timer::single_shot(Duration::from_millis(120), move || {
            let Some(a) = me.upgrade() else { return };
            for b in a.bars.borrow().iter() { b.set_shown(true); }
            for d in a.desks.borrow().iter() { d.set_shown(true); }
            a.dock.set_shown(true);
        });
    }

    /// The bar surface (0 = the whole edge) and the space it keeps free.
    fn bar_size(&self, cfg: &Config) -> (u32, u32, i32) {
        let zone = cfg.bar.thick() + self.margin.get();
        let dynamic = cfg.bar.style == "dynamic";
        if cfg.bar.vertical() { ((zone + if dynamic { ISLAND_REACH_SIDE } else { 0 }) as u32, 0, zone) }
        else { (0, (zone + if dynamic { ISLAND_REACH } else { 0 }) as u32, zone) }
    }

    fn look_bar(&self, bar: &Bar) {
        let cfg = self.cfg.borrow();
        let l = bar.global::<crate::BarLook>();
        l.set_style(s(&cfg.bar.style));
        l.set_edge(s(&cfg.bar.position));
        l.set_thickness(cfg.bar.thick() as f32);
        l.set_margin(self.margin.get() as f32);
        l.set_show_title(cfg.bar.title);
        l.set_show_date(cfg.bar.date);
        l.set_show_media(cfg.bar.media);
        l.set_show_tray(cfg.bar.tray);
        l.set_numbers(cfg.bar.numbers);
        l.set_search(cfg.bar.search);
        l.set_show_weather(cfg.bar.weather);
    }

    /// Only the bar takes the mouse, plus the island while it is big: its
    /// surface reaches over the windows.
    fn bar_input(&self, bar: &Bar, big: bool) {
        let cfg = self.cfg.borrow();
        if cfg.bar.style != "dynamic" { fw::set_input_region(bar.window(), None); return; }
        let (sw, sh, zone) = self.bar_size(&cfg);
        const LONG: i32 = 32000;
        let strip = match cfg.bar.position.as_str() {
            "bottom" => (0, sh as i32 - zone, LONG, zone),
            "left" => (0, 0, zone, LONG),
            "right" => (sw as i32 - zone, 0, zone, LONG),
            _ => (0, 0, LONG, zone),
        };
        let mut rects = vec![strip];
        if big {
            let size = bar.window().size().to_logical(bar.window().scale_factor());
            let (w, h) = (size.width as i32, size.height as i32);
            rects.push(if cfg.bar.vertical() { (0, h / 2 - 60, w, 120) } else { (w / 2 - 195, 0, 390, h) });
        }
        fw::set_input_region(bar.window(), Some(rects));
    }

    /// What the bar keeps free at the top, right, bottom and left.
    fn insets(&self) -> [i32; 4] {
        let cfg = self.cfg.borrow();
        let z = cfg.bar.thick() + self.margin.get();
        match cfg.bar.position.as_str() { "right" => [0, z, 0, 0], "bottom" => [0, 0, z, 0], "left" => [0, 0, 0, z], _ => [z, 0, 0, 0] }
    }

    /// The changed bar settings on the bars that are already there (another
    /// edge needs new ones).
    /// Monitors changed. New windows only when one came or went: the others
    /// follow a new size, scale or place by themselves.
    fn outputs_changed(self: &Rc<Self>) {
        self.outputs_timer.start(TimerMode::SingleShot, Duration::from_millis(250), || if let Some(a) = app() {
            let now: Vec<String> = fw::outputs().into_iter().map(|o| o.name).collect();
            if now == *a.output_names.borrow() { a.update_bars(); a.apply_widget_cfg(); } else { a.build_outputs(); }
        });
    }

    fn update_bars(&self) {
        let cfg = self.cfg.borrow().clone();
        self.margin.set(bar_margin(&cfg));
        let (w, h, zone) = self.bar_size(&cfg);
        for b in self.bars.borrow().iter() {
            self.look_bar(b);
            fw::set_layer_size(b.window(), w, h);
            fw::set_exclusive_zone(b.window(), zone);
            self.bar_input(b, false);
        }
        let [top, right, ..] = self.insets();
        fw::set_margin(self.popups.window(), [(top + self.margin.get() - 6).max(0), (right + self.margin.get() - 10).max(0), 0, 0]);
        self.place_dock();
        self.refresh_hypr();
        self.tick_clock();
    }

    /// Gaps, borders and corners of the windows, if Flakes looks after them.
    fn apply_windows(&self) {
        let cfg = self.cfg.borrow();
        let w = &cfg.windows;
        // game mode turned the effects off: leave them off
        if !w.manage || self.game_mode.borrow().is_some() { return; }
        let p = theme::target(&cfg);
        let col = if w.accent_border {
            let c = |x: theme::Rgb| format!("\"rgba({}ee)\"", x.to_hex().trim_start_matches('#'));
            format!(", col = {{ active_border = {{ colors = {{ {}, {} }}, angle = 45 }}, inactive_border = \"rgba({}aa)\" }}", c(p.accent), c(p.accent2), p.surface2.to_hex().trim_start_matches('#'))
        } else { String::new() };
        let round = if w.round { cfg.look.radius.round() as i32 } else { w.rounding }.clamp(0, 60);
        let layout = if ["master", "scrolling"].contains(&w.layout.as_str()) { &w.layout } else { "dwindle" };
        hypr::eval(&format!("hl.config({{ general = {{ gaps_out = {}, gaps_in = {}, border_size = {}, layout = \"{layout}\"{col} }}, decoration = {{ rounding = {round}, rounding_power = {:.2}, inactive_opacity = {:.2}, blur = {{ enabled = {}, size = {} }}, shadow = {{ enabled = {} }} }}, animations = {{ enabled = {} }} }})",
            w.gaps_out.clamp(0, 60), w.gaps_in.clamp(0, 40), w.border.clamp(0, 12), w.smooth.clamp(1.0, 10.0), w.opacity.clamp(0.3, 1.0), w.blur > 0, w.blur.clamp(1, 20), w.shadow, w.anim != "off"));
        // name, curve, speed, how windows and workspaces come in
        let (curve, speed, win, ws) = match w.anim.as_str() {
            "smooth" => ("{ 0.22, 1 }, { 0.36, 1 }", 4.5, "popin 88%", "slidefade 20%"),
            "bouncy" => ("{ 0.34, 1.45 }, { 0.5, 1 }", 5.5, "popin 70%", "slide"),
            "snappy" => ("{ 0.16, 1 }, { 0.3, 1 }", 2.2, "popin 95%", "slide"),
            _ => return,
        };
        hypr::eval(&format!("hl.curve(\"flakes\", {{ type = \"bezier\", points = {{ {curve} }} }}); for _, l in ipairs({{ \"windowsIn\", \"windowsOut\", \"windowsMove\", \"windows\" }}) do hl.animation({{ leaf = l, enabled = true, speed = {speed}, bezier = \"flakes\", style = l ~= \"windowsMove\" and \"{win}\" or nil }}) end; hl.animation({{ leaf = \"workspaces\", enabled = true, speed = {speed}, bezier = \"flakes\", style = \"{ws}\" }})"));
    }

    fn apply_widget_cfg(&self) {
        desk::sync(&self.widgets, desk::items(&self.cfg.borrow().widgets));
        self.tick_clock();
        self.show_weather();
        self.tick_stats();
    }

    // -------------------------------------------------------- weather

    fn show_weather(&self) {
        let cfg = self.cfg.borrow();
        let w = self.weather.borrow();
        self.each_desk(|d| desk::set_weather(d, &cfg, w.as_ref()));
        self.each_bar(|d| {
            d.set_has_weather(w.is_some());
            if let Some(w) = w.as_ref() { d.set_temp(w.temp); d.set_sky_icon(weather::icon(w.code, w.day)); }
        });
    }

    /// A new forecast when the last one is old (only if you picked a place and
    /// something shows it).
    fn tick_weather(&self) {
        let cfg = self.cfg.borrow();
        let used = cfg.bar.weather || cfg.widgets.items.iter().any(|w| w.on && (w.kind == "weather" || w.kind == "location"));
        if cfg.weather.place.is_empty() || !used { return; }
        let key = weather::key(&cfg.weather);
        if self.weather.borrow().as_ref().is_some_and(|w| w.key == key && weather::fresh(w)) { self.show_weather(); return; }
        let c = cfg.weather.clone();
        bg(move || weather::fetch(&c), move |a, w| if let Some(w) = w {
            // the place may have changed meanwhile
            if w.key == weather::key(&a.cfg.borrow().weather) { *a.weather.borrow_mut() = Some(w); a.show_weather(); }
        });
    }

    /// The fastfetch config of the chosen look, in the colours of now.
    fn write_fetch(&self) {
        let c = self.cfg.borrow();
        if c.fastfetch.preset.is_empty() { return; }
        if let Err(e) = fetch::write(&c.fastfetch, &theme::target(&c)) { eprintln!("flakes: fastfetch config: {e}"); }
    }

    /// The mouse cursor, for Hyprland and the GTK apps.
    fn apply_cursor(&self) {
        let c = self.cfg.borrow().cursor.clone();
        if c.theme.is_empty() { return; }
        let size = c.size.clamp(12, 128);
        hypr::request(&format!("setcursor {} {size}", c.theme));
        // apps started from now on
        hypr::eval(&format!("hl.env(\"XCURSOR_THEME\", {}); hl.env(\"XCURSOR_SIZE\", \"{size}\"); hl.env(\"HYPRCURSOR_THEME\", {}); hl.env(\"HYPRCURSOR_SIZE\", \"{size}\")", hypr::lua_str(&c.theme), hypr::lua_str(&c.theme)));
        std::thread::spawn(move || if sys::have("gsettings") {
            sys::run("gsettings", &["set", "org.gnome.desktop.interface", "cursor-theme", &c.theme]);
            sys::run("gsettings", &["set", "org.gnome.desktop.interface", "cursor-size", &size.to_string()]);
        });
    }

    // -------------------------------------------------------- arranging the widgets

    fn set_editing(&self, on: bool) {
        self.editing.set(on);
        for d in self.desks.borrow().iter() {
            d.set_dim(self.covered.get());
            d.set_edit(on);
            // over the windows, with the keyboard, until it is done
            fw::set_keyboard(d.window(), if on { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None });
            fw::set_layer(d.window(), if on { Layer::Top } else { Layer::Bottom });
            if on { d.invoke_focus_keys(); }
        }
        if !on { self.cfg.borrow().save(); }
        self.tick_clock();
    }

    fn each_bar(&self, f: impl Fn(&BarData<'_>)) {
        for b in self.bars.borrow().iter() { f(&b.global::<BarData>()); }
    }
    fn each_desk(&self, f: impl Fn(&DeskData<'_>)) {
        for d in self.desks.borrow().iter() { f(&d.global::<DeskData>()); }
    }

    fn wire_bar(self: &Rc<Self>, bar: &Bar) {
        let d = bar.global::<BarData>();
        d.on_workspace(|id| hypr::focus_workspace(id as i64));
        d.on_workspace_scroll(|dir| hypr::dispatch(&format!("hl.dsp.focus({{ workspace = \"{}\" }})", if dir > 0 { "e+1" } else { "e-1" })));
        d.on_launcher(|| command("launcher"));
        d.on_overview(|| command("overview"));
        d.on_clock_clicked(|| command("control"));
        d.on_control(|| command("control"));
        d.on_power(|| command("power"));
        d.on_wallpapers(|| command("wallpapers"));
        d.on_media(|c| { let c = c.to_string(); std::thread::spawn(move || sys::media(&c)); });
        d.on_volume_scroll(|dir| command(if dir > 0 { "volume up" } else { "volume down" }));
        d.on_volume_clicked(|| command("volume mute"));
        let w = bar.as_weak();
        d.on_tray_activate(move |id, x, y| if let Some(a) = app() { a.tray_click(&id, x, y, false, w.upgrade().and_then(|b| fw::window_output(b.window()))) });
        let w = bar.as_weak();
        d.on_tray_menu(move |id, x, y| if let Some(a) = app() { a.tray_click(&id, x, y, true, w.upgrade().and_then(|b| fw::window_output(b.window()))) });
    }

    fn wire_desk(self: &Rc<Self>, desk: &Desk) {
        let d = desk.global::<DeskData>();
        d.on_media(|c| { let c = c.to_string(); std::thread::spawn(move || sys::media(&c)); });
        d.on_launcher(|| command("launcher"));
        d.on_settings(|| sys::spawn("flakes-settings", &["--page", "Widgets"]));
        desk.set_items(ModelRc::from(self.widgets.clone()));
        desk.on_done(|| if let Some(a) = app() { a.set_editing(false) });
        desk.on_moved(|i, x, y, size| {
            let Some(a) = app() else { return };
            let Some(it) = a.widgets.row_data(i as usize) else { return };
            // saved when you are done
            a.cfg.borrow_mut().widgets.edit(&it.kind, |w| (w.x, w.y, w.size) = (x, y, size));
        });
    }

    // -------------------------------------------------------- Hyprland

    fn hypr_dirty(self: &Rc<Self>) {
        let me = Rc::downgrade(self);
        self.hypr_timer.start(TimerMode::SingleShot, Duration::from_millis(40), move || if let Some(a) = me.upgrade() { a.refresh_hypr() });
    }

    fn refresh_hypr(&self) {
        let wss = hypr::workspaces();
        let mons = hypr::monitors();
        let clients = hypr::clients();
        let active = hypr::active_window();
        let max_id = wss.iter().filter(|w| w.id > 0).map(|w| w.id).max().unwrap_or(1).max(5);
        let actives: Vec<i64> = mons.iter().map(|m| m.active_workspace.id).collect();
        let urgent = self.urgent.borrow().clone();
        for (bi, b) in self.bars.borrow().iter().enumerate() {
            let out = fw::window_output(b.window());
            let mon_active = mons.iter().find(|m| Some(&m.name) == out.as_ref()).map(|m| m.active_workspace.id)
                .or_else(|| mons.get(bi).map(|m| m.active_workspace.id)).unwrap_or(1);
            let list: Vec<Workspace> = (1..=max_id).map(|id| Workspace {
                id: id as i32,
                active: id == mon_active,
                occupied: wss.iter().any(|w| w.id == id && w.windows > 0),
                urgent: urgent.contains(&id) && !actives.contains(&id),
            }).collect();
            b.global::<BarData>().set_workspaces(model(list));
        }
        let (title, icon) = match &active {
            Some(c) => {
                let icon_name = apps::for_class(&self.apps.borrow(), &c.class).map(|a| a.icon.clone()).unwrap_or_else(|| c.class.to_lowercase());
                (c.title.clone(), self.icons.borrow_mut().image(&icon_name))
            }
            None => (String::new(), Image::default()),
        };
        self.each_bar(|d| { d.set_title(s(&title)); d.set_title_icon(icon.clone()); });
        // a desktop is out of sight when its workspace has a tiled window
        let covered = !mons.is_empty() && mons.iter().all(|m| clients.iter().any(|c| c.mapped && c.workspace.id == m.active_workspace.id && !c.floating));
        let seen = self.covered.replace(covered) && !covered;
        // the widgets make room on the monitors that show a window
        let hide = self.cfg.borrow().widgets.hide_with_windows;
        for (i, d) in self.desks.borrow().iter().enumerate() {
            let out = fw::window_output(d.window());
            let mon = mons.iter().find(|m| Some(&m.name) == out.as_ref()).or_else(|| mons.get(i));
            d.set_away(hide && mon.is_some_and(|m| clients.iter().any(|c| c.mapped && c.workspace.id == m.active_workspace.id)));
        }
        *self.clients.borrow_mut() = clients;
        if seen { self.tick_clock(); self.tick_stats(); }
        self.refresh_dock(active.as_ref().map(|c| c.class.clone()));
        if self.overview.get_open() { self.fill_overview(); }
    }

    // -------------------------------------------------------- dock

    fn dock_items(&self, active_class: Option<String>) -> Vec<(DockItem, Option<String>)> {
        let apps = self.apps.borrow();
        let clients = self.clients.borrow();
        let cfg = self.cfg.borrow();
        let mut out: Vec<(DockItem, Option<String>)> = vec![];
        let mut used: HashSet<String> = HashSet::new();
        let class_of = |a: &apps::App, c: &hypr::Client| apps::for_class(&apps, &c.class).is_some_and(|x| x.id == a.id);
        for id in &cfg.dock.pinned {
            let Some(a) = apps::by_id(&apps, id) else { continue };
            let wins: Vec<&hypr::Client> = clients.iter().filter(|c| c.mapped && class_of(a, c)).collect();
            for w in &wins { used.insert(w.class.clone()); }
            let focused = wins.iter().any(|w| Some(&w.class) == active_class.as_ref());
            let icon = self.icons.borrow_mut().image(&a.icon);
            out.push((DockItem { id: s(&a.id), name: s(&a.name), icon, running: !wins.is_empty(), focused, pinned: true }, wins.first().map(|w| w.class.clone())));
        }
        let mut extra: Vec<&hypr::Client> = clients.iter().filter(|c| c.mapped && !c.class.is_empty() && c.workspace.id > 0 && !used.contains(&c.class)).collect();
        extra.sort_by_key(|c| c.class.to_lowercase());
        extra.dedup_by(|a, b| a.class == b.class);
        for c in extra {
            let a = apps::for_class(&apps, &c.class);
            let icon = self.icons.borrow_mut().image(&a.map(|a| a.icon.clone()).unwrap_or_else(|| c.class.to_lowercase()));
            out.push((DockItem {
                id: s(a.map(|a| a.id.as_str()).unwrap_or(&c.class)),
                name: s(a.map(|a| a.name.as_str()).unwrap_or(&c.class)),
                icon, running: true, focused: Some(&c.class) == active_class.as_ref(), pinned: false,
            }, Some(c.class.clone())));
        }
        out
    }

    fn refresh_dock(&self, active_class: Option<String>) {
        let items: Vec<DockItem> = self.dock_items(active_class).into_iter().map(|x| x.0).collect();
        let n = items.len();
        self.dock.global::<DockData>().set_items(model(items));
        self.size_dock(n);
        // intellihide: show the dock on an empty workspace
        if self.cfg.borrow().dock.mode == "autohide" && !self.dock_hovered.get() {
            let empty = hypr::json::<hypr::Workspace>("activeworkspace").is_some_and(|w| w.windows == 0);
            self.set_dock_hidden(!empty);
        }
    }

    fn size_dock(&self, n: usize) {
        let size = self.cfg.borrow().dock.icon_size.clamp(32, 96);
        let w = ((n as u32 + 1) * (size + 10) + 18 + size).max(360);
        let h = (size as f32 * 1.45) as u32 + 86;
        fw::set_layer_size(self.dock.window(), w, h);
        self.dock.set_icon_size(size as f32);
    }

    fn place_dock(&self) {
        let cfg = self.cfg.borrow().clone();
        if cfg.dock.mode == "off" { let _ = self.dock.hide(); return; }
        fw::set_margin(self.dock.window(), [0, 0, self.insets()[2], 0]);
        let size = cfg.dock.icon_size.clamp(32, 96) as i32;
        fw::set_exclusive_zone(self.dock.window(), if cfg.dock.mode == "always" { size + 32 } else { 0 });
        let _ = self.dock.show();
        self.set_dock_hidden(cfg.dock.mode == "autohide");
    }

    fn set_dock_hidden(&self, hidden: bool) {
        let d = self.dock.global::<DockData>();
        let hidden = hidden && self.cfg.borrow().dock.mode == "autohide";
        if d.get_hidden() == hidden { return; }
        d.set_hidden(hidden);
        let size = self.dock.window().size().to_logical(self.dock.window().scale_factor());
        if hidden {
            // only a thin strip at the bottom edge wakes it up
            fw::set_input_region(self.dock.window(), Some(vec![(0, size.height as i32 - 3, size.width as i32, 3)]));
        } else {
            fw::set_input_region(self.dock.window(), None);
        }
    }

    fn wire_dock(self: &Rc<Self>) {
        let d = self.dock.global::<DockData>();
        d.on_hover_changed(|h| if let Some(a) = app() {
            a.dock_hovered.set(h);
            if h { a.set_dock_hidden(false); a.dock_timer.stop(); }
            else {
                let me = Rc::downgrade(&a);
                a.dock_timer.start(TimerMode::SingleShot, Duration::from_millis(900), move || if let Some(a) = me.upgrade() {
                    if !a.dock_hovered.get() {
                        let empty = hypr::json::<hypr::Workspace>("activeworkspace").is_some_and(|w| w.windows == 0);
                        a.set_dock_hidden(!empty);
                    }
                });
            }
        });
        d.on_activate(|i| if let Some(a) = app() { a.dock_activate(i as usize, false) });
        d.on_launch_new(|i| if let Some(a) = app() { a.dock_activate(i as usize, true) });
        d.on_close_window(|i| if let Some(a) = app() {
            let items = a.dock_items(None);
            if let Some((_, Some(class))) = items.get(i as usize) {
                let c = a.clients.borrow().iter().filter(|c| &c.class == class).min_by_key(|c| c.focus_history_id).map(|c| c.address.clone());
                if let Some(addr) = c { hypr::close_window(&addr); }
            }
        });
        d.on_apps(|| command("launcher"));
    }

    fn dock_activate(&self, i: usize, new: bool) {
        let items = self.dock_items(None);
        let Some((item, class)) = items.get(i) else { return };
        if !new {
            if let Some(class) = class {
                let c = self.clients.borrow().iter().filter(|c| &c.class == class).min_by_key(|c| c.focus_history_id).map(|c| c.address.clone());
                if let Some(addr) = c { hypr::focus_window(&addr); return; }
            }
        }
        let id = item.id.to_string();
        let found = self.apps.borrow().iter().find(|a| a.id == id).cloned();
        if let Some(a) = found { self.launch(&a); }
    }

    fn launch(&self, a: &apps::App) {
        let term = sys::terminal(&self.cfg.borrow().apps.terminal);
        hypr::exec(&apps::command(a, &term));
        let id = a.id.clone();
        std::thread::spawn(move || apps::count_launch(&id));
    }

    // -------------------------------------------------------- launcher

    /// Reads the apps again. New or changed ones may bring icons the index
    /// doesn't have yet, so it is built again too.
    fn refresh_apps(&self) {
        let new = apps::all();
        let changed = apps::icons_changed(&self.apps.borrow(), &new);
        *self.apps.borrow_mut() = new;
        if changed {
            *self.icons.borrow_mut() = apps::Icons::new();
            self.refresh_hypr();
        }
    }

    fn open_launcher(&self) {
        if self.launcher.get_open() { return self.close_launcher(); }
        self.refresh_apps();
        fw::set_output(self.launcher.window(), focused_output());
        self.launcher_query("");
        let _ = self.launcher.show();
        self.launcher.invoke_start();
    }

    fn close_launcher(&self) {
        self.launcher.set_open(false);
        close_later(&self.launcher);
    }

    fn launcher_query(&self, q: &str) {
        let mut items = vec![];
        let mut acts = vec![];
        if let Some(expr) = q.strip_prefix('=') {
            let res = calc(expr).map(|v| { let s = format!("{v:.10}"); s.trim_end_matches('0').trim_end_matches('.').to_string() }).unwrap_or_else(|| "…".into());
            items.push(AppItem { name: s(format!("= {res}")), comment: s("Enter copies the result"), icon: Image::default() });
            acts.push(LaunchAction::Calc(res));
        } else if let Some(cmd) = q.strip_prefix('>') {
            items.push(AppItem { name: s(format!("Run: {}", cmd.trim())), comment: s("in the background"), icon: self.icons.borrow_mut().image("utilities-terminal") });
            acts.push(LaunchAction::Run(cmd.trim().to_string()));
        } else {
            let all = self.apps.borrow();
            let counts = apps::counts();
            for a in apps::search(&all, q, &counts).into_iter().take(60) {
                let idx = all.iter().position(|x| x.id == a.id).unwrap_or(0);
                items.push(AppItem { name: s(&a.name), comment: s(if a.comment.is_empty() { &a.generic } else { &a.comment }), icon: self.icons.borrow_mut().image(&a.icon) });
                acts.push(LaunchAction::App(idx));
            }
        }
        *self.launch_actions.borrow_mut() = acts;
        self.launcher.set_results(model(items));
    }

    fn launcher_activate(&self, i: usize) {
        let act = self.launch_actions.borrow_mut().drain(..).nth(i);
        match act {
            Some(LaunchAction::App(idx)) => { let a = self.apps.borrow().get(idx).cloned(); if let Some(a) = a { self.launch(&a); } }
            Some(LaunchAction::Calc(v)) => {
                if let Ok(mut c) = std::process::Command::new("wl-copy").arg(v).spawn() { let _ = c.wait(); }
            }
            Some(LaunchAction::Run(cmd)) => if !cmd.is_empty() { hypr::exec(&cmd) },
            None => {}
        }
        self.close_launcher();
    }

    // -------------------------------------------------------- clipboard

    fn open_clipboard(&self) {
        if self.clipboard.get_open() { self.clipboard.set_open(false); close_later(&self.clipboard); return; }
        fw::set_output(self.clipboard.window(), focused_output());
        self.clip_query("");
        let _ = self.clipboard.show();
        self.clipboard.invoke_start();
    }

    fn clip_query(&self, q: &str) {
        let q = q.to_lowercase();
        let all: Vec<clip::Entry> = clip::list().into_iter().filter(|e| q.is_empty() || (!e.is_image && e.text.to_lowercase().contains(&q))).take(40).collect();
        let items: Vec<ClipItem> = all.iter().map(|e| ClipItem {
            id: s(&e.id),
            text: s(&e.text),
            is_image: e.is_image,
            image: if e.is_image { Image::load_from_path(&e.path).unwrap_or_default() } else { Image::default() },
            when: s(clip::ago(e.when)),
        }).collect();
        *self.clips.borrow_mut() = all;
        self.clipboard.set_items(model(items));
    }

    // -------------------------------------------------------- notifications

    fn notif_image(&self, n: &notify::Notification) -> (Image, Option<Image>) {
        let mut icons = self.icons.borrow_mut();
        let icon_name = if !n.icon.is_empty() { n.icon.clone() } else if !n.desktop_entry.is_empty() {
            self.apps.borrow().iter().find(|a| a.id == n.desktop_entry).map(|a| a.icon.clone()).unwrap_or_default()
        } else { String::new() };
        let icon = if icon_name.is_empty() { Image::default() } else { icons.image(&icon_name) };
        let image = if let Some((w, h, stride, alpha, data)) = &n.image {
            let (w, h, stride) = (*w as usize, *h as usize, *stride as usize);
            let ch = if *alpha { 4 } else { 3 };
            if w > 0 && h > 0 && data.len() >= stride * (h - 1) + w * ch {
                let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w as u32, h as u32);
                let px = buf.make_mut_slice();
                for y in 0..h {
                    for x in 0..w {
                        let o = y * stride + x * ch;
                        px[y * w + x] = slint::Rgba8Pixel { r: data[o], g: data[o + 1], b: data[o + 2], a: if *alpha { data[o + 3] } else { 255 } };
                    }
                }
                Some(Image::from_rgba8(buf))
            } else { None }
        } else if !n.image_path.is_empty() { Image::load_from_path(std::path::Path::new(&n.image_path)).ok() } else { None };
        // an icon given as a file path is shown big
        let image = image.or_else(|| (n.icon.starts_with('/') && !icon.size().width.eq(&0)).then(|| icon.clone()));
        (icon, image)
    }

    fn on_notification(self: &Rc<Self>, n: notify::Notification) {
        let (icon, image) = self.notif_image(&n);
        let critical = n.urgency >= 2;
        let timeout = match n.timeout_ms { t if t > 0 => Some(Duration::from_millis(t as u64)), 0 => None, _ => if critical { None } else { Some(Duration::from_secs(6)) } };
        let mut popup = !self.dnd.get() || critical;
        // short ones fit in the dynamic island; ones with buttons need the popup
        if popup && !critical && !n.actions.iter().any(|(k, _)| k != "default") {
            let has_icon = icon.size().width > 0;
            let ic = if has_icon { icon.clone() } else { self.osd.global::<crate::Icons>().get_bell() };
            let body = n.body.replace('\n', " ");
            popup = !self.flash_island("note", 4000, |d| { d.set_flash_icon(ic.clone()); d.set_flash_tinted(!has_icon); d.set_flash_text(s(&n.summary)); d.set_flash_body(s(&body)); });
        }
        let st = NotifState { at: Instant::now(), expires: timeout.map(|t| Instant::now() + t), popup, icon, image, n };
        {
            let mut v = self.notifs.borrow_mut();
            if let Some(old) = v.iter_mut().find(|x| x.n.id == st.n.id) { *old = st; } else { v.insert(0, st); }
            v.truncate(80);
        }
        self.refresh_notifs();
    }

    fn notif_model(&self, n: &NotifState, life: f32) -> Notif {
        Notif {
            id: n.n.id as i32,
            app: s(&n.n.app),
            summary: s(&n.n.summary),
            body: s(&n.n.body),
            icon: n.icon.clone(),
            has_icon: n.icon.size().width > 0,
            image: n.image.clone().unwrap_or_default(),
            has_image: n.image.is_some(),
            actions: model(n.n.actions.iter().filter(|(k, _)| k != "default").map(|(k, l)| NotifAction { key: s(k), label: s(l) }).collect()),
            urgent: n.n.urgency >= 2,
            when: s(clip::ago(std::time::SystemTime::now() - n.at.elapsed())),
            life,
        }
    }

    fn refresh_notifs(&self) {
        let now = Instant::now();
        let v = self.notifs.borrow();
        let popups: Vec<Notif> = v.iter().filter(|n| n.popup).take(5).map(|n| {
            let life = match n.expires { Some(e) => (e.saturating_duration_since(now).as_secs_f32() / e.duration_since(n.at).as_secs_f32().max(0.1)).clamp(0.0, 1.0), None => 1.0 };
            self.notif_model(n, life)
        }).collect();
        let history: Vec<Notif> = v.iter().filter(|n| !n.n.transient).take(50).map(|n| self.notif_model(n, 1.0)).collect();
        let count = popups.len();
        let hist_n = history.len();
        self.popups.global::<NotifData>().set_popups(model(popups));
        self.control.global::<NotifData>().set_history(model(history));
        self.each_bar(|d| d.set_notif_count(hist_n as i32));
        if count > 0 {
            if !self.notif_timer.running() { self.notif_timer.start(TimerMode::Repeated, Duration::from_millis(250), || if let Some(a) = app() { a.tick_notifs() }); }
            fw::set_layer_size(self.popups.window(), 420, (count as u32 * 160 + 20).min(900));
            if !self.popups.window().is_visible() {
                fw::set_output(self.popups.window(), focused_output());
                let _ = self.popups.show();
            }
        } else if self.popups.window().is_visible() {
            let _ = self.popups.hide();
        }
    }

    fn tick_notifs(&self) {
        let now = Instant::now();
        let mut changed = false;
        {
            let mut v = self.notifs.borrow_mut();
            for n in v.iter_mut() {
                if n.popup { changed = true; }
                if n.popup && n.expires.is_some_and(|e| e <= now) {
                    n.popup = false;
                    notify::closed(n.n.id, 1);
                }
            }
            v.retain(|n| n.popup || !n.n.transient);
        }
        if changed { self.refresh_notifs(); } else { self.notif_timer.stop(); }
    }

    fn dismiss(&self, id: u32) {
        self.notifs.borrow_mut().retain(|n| n.n.id != id);
        notify::closed(id, 2);
        self.refresh_notifs();
    }

    fn wire_notifs(self: &Rc<Self>) {
        for d in [self.popups.global::<NotifData>(), self.control.global::<NotifData>()] {
            d.on_dismiss(|id| if let Some(a) = app() { a.dismiss(id as u32) });
            d.on_action(|id, key| if let Some(a) = app() {
                let id = id as u32;
                let has_default = a.notifs.borrow().iter().any(|n| n.n.id == id && n.n.actions.iter().any(|(k, _)| k == "default"));
                if key != "default" || has_default { notify::action(id, &key); }
                a.dismiss(id);
            });
            d.on_clear(|| if let Some(a) = app() {
                let ids: Vec<u32> = a.notifs.borrow().iter().map(|n| n.n.id).collect();
                a.notifs.borrow_mut().clear();
                for id in ids { notify::closed(id, 2); }
                a.refresh_notifs();
            });
        }
    }

    // -------------------------------------------------------- control center

    fn open_control(&self) {
        if self.control.get_open() { self.close_control(); return; }
        fw::set_output(self.control.window(), focused_output());
        let h = hypr::focused_monitor().map(|m| m.logical().1).unwrap_or(1080.0);
        // the panel is 10 px from its surface's edges: line it up with the bar
        let [top, right, bottom, _] = self.insets();
        let gap = (self.margin.get().max(6) - 10).max(-6);
        self.control.set_panel_height((h - (top + bottom) as f64 - 20.0) as f32);
        fw::set_margin(self.control.window(), [if top > 0 { top + gap } else { 0 }, if right > 0 { right + gap } else { gap }, bottom, 0]);
        self.control.set_page(s("main"));
        let _ = self.control.show();
        self.control.set_open(true);
        self.refresh_status();
    }

    fn close_control(&self) {
        self.control.set_open(false);
        close_later(&self.control);
    }

    fn wire_control(self: &Rc<Self>) {
        self.control.on_leave(|| if let Some(a) = app() { a.close_control() });
        let d = self.control.global::<ControlData>();
        let info = sys::info();
        d.set_user(s(info.user.split_whitespace().next().unwrap_or(&info.user)));
        d.on_toggle(|what| if let Some(a) = app() { a.toggle(&what) });
        d.on_volume_set(|v| { std::thread::spawn(move || sys::set_volume(v)); });
        d.on_mic_set(|v| { std::thread::spawn(move || sys::set_mic(v)); });
        d.on_brightness_set(|v| { std::thread::spawn(move || sys::set_brightness(v)); });
        d.on_mute(|| command("volume mute"));
        d.on_mic_mute(|| command("mic mute"));
        d.on_media(|c| { let c = c.to_string(); std::thread::spawn(move || sys::media(&c)); });
        d.on_cycle_profile(|| bg(|| { let n = sys::next_profile(&sys::profile()); sys::set_profile(n); }, |a, _| a.refresh_status()));
        d.on_open(|what| {
            if let Some(a) = app() { a.close_control(); }
            let w = what.to_string();
            Timer::single_shot(Duration::from_millis(200), move || command(match w.as_str() { "screenshot" => "screenshot area", other => other }));
        });
        d.on_scan_wifi(|| if let Some(a) = app() {
            a.control.global::<ControlData>().set_scanning(true);
            bg(|| sys::wifi_list(true), |a, list| { *a.networks.borrow_mut() = list; a.fill_networks(); a.control.global::<ControlData>().set_scanning(false); });
        });
        d.on_connect_wifi(|ssid, pw| {
            let (ssid, pw) = (ssid.to_string(), pw.to_string());
            bg(move || (sys::wifi_connect(&ssid, &pw), ssid), |a, (ok, ssid)| {
                if !ok { std::thread::spawn(move || notify::send("Wi-Fi", "network-wireless", "Could not connect", &format!("to {ssid}. Check the password."))); }
                a.refresh_status();
                bg(|| sys::wifi_list(false), |a, l| { *a.networks.borrow_mut() = l; a.fill_networks(); });
            });
        });
        d.on_scan_bt(|| if let Some(a) = app() {
            a.control.global::<ControlData>().set_scanning(true);
            bg(sys::bt_devices, |a, l| { *a.bt_devs.borrow_mut() = l; a.fill_bt(); });
            bg(|| { sys::bt_scan(); sys::bt_devices() }, |a, l| { *a.bt_devs.borrow_mut() = l; a.fill_bt(); a.control.global::<ControlData>().set_scanning(false); });
        });
        d.on_bt_connect(|mac| if let Some(a) = app() {
            let dev = a.bt_devs.borrow().iter().find(|d| d.mac == mac.as_str()).cloned();
            if let Some(dev) = dev { bg(move || { sys::bt_toggle_device(&dev); sys::bt_devices() }, |a, l| { *a.bt_devs.borrow_mut() = l; a.fill_bt(); a.refresh_status(); }); }
        });
    }

    fn fill_networks(&self) {
        let v: Vec<Net> = self.networks.borrow().iter().map(|n| Net { ssid: s(&n.ssid), strength: n.strength, secure: n.secure, active: n.active, known: n.known }).collect();
        self.control.global::<ControlData>().set_networks(model(v));
    }

    fn fill_bt(&self) {
        let v: Vec<BtDevice> = self.bt_devs.borrow().iter().map(|d| BtDevice { mac: s(&d.mac), name: s(&d.name), connected: d.connected, paired: d.paired }).collect();
        self.control.global::<ControlData>().set_bt_devices(model(v));
    }

    fn toggle(self: &Rc<Self>, what: &str) {
        match what {
            "wifi" => { let on = !self.control.global::<ControlData>().get_wifi_on(); bg(move || sys::set_wifi(on), |a, _| a.refresh_status()); }
            "bluetooth" => { let on = !self.control.global::<ControlData>().get_bt_on(); bg(move || sys::set_bluetooth(on), |a, _| a.refresh_status()); }
            "dnd" => { self.dnd.set(!self.dnd.get()); self.control.global::<ControlData>().set_dnd(self.dnd.get()); self.each_bar(|d| d.set_dnd(self.dnd.get())); }
            "gamemode" => self.toggle_game_mode(),
            "nightlight" => {
                let on = !self.control.global::<ControlData>().get_night_light();
                if on { sys::spawn("hyprsunset", &["-t", "4500"]); } else { sys::run("pkill", &["-x", "hyprsunset"]); }
                self.control.global::<ControlData>().set_night_light(on);
            }
            "rice" => self.toggle_rice(),
            _ => {}
        }
    }

    /// Flakes game mode: performance profile, no notifications, no Hyprland
    /// animations or blur, wallpaper paused. Off puts everything back.
    fn toggle_game_mode(self: &Rc<Self>) {
        let on = self.game_mode.borrow().is_none();
        if on {
            let prev = sys::profile();
            *self.game_mode.borrow_mut() = Some(prev);
            sys::set_profile("performance");
            hypr::eval("hl.config({ animations = { enabled = false }, decoration = { blur = { enabled = false }, shadow = { enabled = false } } })");
            wall::send("gamemode on");
            self.dnd.set(true);
        } else {
            let prev = self.game_mode.borrow_mut().take().unwrap_or_else(|| "balanced".into());
            sys::set_profile(&prev);
            hypr::request("reload config-only");
            wall::send("gamemode off");
            self.dnd.set(false);
        }
        let d = self.control.global::<ControlData>();
        d.set_game_mode(on);
        d.set_dnd(self.dnd.get());
        self.each_bar(|b| b.set_dnd(self.dnd.get()));
        self.refresh_status();
    }

    fn toggle_rice(self: &Rc<Self>) {
        if self.editing.get() { self.set_editing(false); return; }
        self.rice.set(!self.rice.get());
        self.control.global::<ControlData>().set_rice(self.rice.get());
        self.apply_look();
    }

    // -------------------------------------------------------- status polling

    fn refresh_status(&self) {
        bg(|| (sys::audio(), sys::network(), sys::bluetooth(), sys::battery(), sys::profile(), sys::brightness()), |a, st| a.apply_status(st));
    }

    fn apply_status(&self, (audio, net, bt, battery, profile, bright): (sys::Audio, sys::NetState, sys::Bt, Option<sys::Battery>, String, Option<f32>)) {
        self.each_bar(|d| {
            d.set_volume((audio.volume * 100.0).round() as i32);
            d.set_muted(audio.muted);
            d.set_net_kind(s(&net.kind));
            d.set_net_name(s(&net.name));
            d.set_net_strength(net.strength);
            d.set_bt_on(bt.on);
            d.set_battery(battery.as_ref().map_or(-1, |b| b.percent));
            d.set_charging(battery.as_ref().is_some_and(|b| b.charging));
            d.set_profile(s(&profile));
            d.set_dnd(self.dnd.get());
        });
        // every time: a wallpaper that started later does not know it yet
        wall::send(&format!("profile {profile}"));
        let c = self.control.global::<ControlData>();
        c.set_volume(audio.volume);
        c.set_muted(audio.muted);
        c.set_mic(audio.mic);
        c.set_mic_muted(audio.mic_muted);
        c.set_wifi_on(net.wifi_on);
        c.set_wifi_name(s(if net.kind == "wifi" { &net.name } else { "" }));
        c.set_bt_on(bt.on);
        c.set_bt_name(s(&bt.connected));
        c.set_profile(s(&profile));
        c.set_wired(net.kind == "ethernet");
        // without Wi-Fi: how the cable is
        let mut tiles = vec![if net.has_wifi { "wifi" } else { "wired" }];
        if bt.has { tiles.push("bluetooth"); }
        tiles.extend(["dnd", "gamemode"]);
        if sys::have("hyprsunset") { tiles.push("nightlight"); }
        if !profile.is_empty() { tiles.push("profile"); }
        tiles.extend(["rice", "overview"]);
        if c.get_tiles().iter().map(|t| t.to_string()).ne(tiles.iter().map(|t| t.to_string())) { c.set_tiles(model(tiles.into_iter().map(s).collect())); }
        c.set_has_brightness(bright.is_some());
        if let Some(b) = bright { c.set_brightness(b); }
        c.set_uptime(s(format!("Up {}", sys::uptime())));
        c.set_dnd(self.dnd.get());
    }

    fn apply_media(&self, m: sys::Media, art: Option<std::path::PathBuf>) {
        *self.media_art.borrow_mut() = art.clone();
        let art_img = art.and_then(|p| Image::load_from_path(&p).ok());
        let title = if m.artist.is_empty() { m.title.clone() } else { format!("{} · {}", m.title, m.artist) };
        self.each_bar(|d| {
            d.set_playing(m.playing);
            d.set_has_media(m.has);
            d.set_media_title(s(&title));
            d.set_media_name(s(&m.title));
            d.set_media_artist(s(&m.artist));
            d.set_has_art(art_img.is_some());
            if let Some(i) = &art_img { d.set_media_art(i.clone()); }
        });
        let c = self.control.global::<ControlData>();
        c.set_has_media(m.has);
        c.set_playing(m.playing);
        c.set_media_title(s(&m.title));
        c.set_media_artist(s(&m.artist));
        c.set_has_art(art_img.is_some());
        if let Some(i) = &art_img { c.set_media_art(i.clone()); }
        self.each_desk(|d| {
            d.set_has_media(m.has);
            d.set_playing(m.playing);
            d.set_media_title(s(&m.title));
            d.set_media_artist(s(&m.artist));
            d.set_has_art(art_img.is_some());
            if let Some(i) = &art_img { d.set_media_art(i.clone()); }
        });
        let mut v = self.viz.borrow_mut();
        if m.playing && !v.running() {
            v.start();
            self.viz_timer.start(TimerMode::Repeated, Duration::from_millis(33), || if let Some(a) = app() { a.tick_viz() });
        } else if !m.playing && v.running() { v.stop(); }
        *self.media.borrow_mut() = m;
    }

    fn tick_viz(&self) {
        if !self.viz.borrow().running() { self.viz_timer.stop(); return; }
        let levels = self.viz.borrow().levels.lock().map(|l| l.clone()).unwrap_or_default();
        let m = model(levels);
        if self.cfg.borrow().bar.media { self.each_bar(|d| d.set_viz(m.clone())); }
        if !self.covered.get() { self.each_desk(|d| d.set_viz(m.clone())); }
    }

    fn tick_clock(&self) {
        let cfg = self.cfg.borrow();
        let h24 = cfg.bar.clock24;
        let (time, date, minute) = (strftime(if h24 { "%H:%M" } else { "%-I:%M %p" }), strftime("%a %-d %b"), strftime("%M"));
        let hh = strftime(if h24 { "%H" } else { "%I" });
        self.each_bar(|d| { d.set_clock(s(&time)); d.set_hour(s(&hh)); d.set_minute(s(&minute)); d.set_date(s(&date)); });
        if self.covered.get() && !self.editing.get() { return; }
        let name = self.control.global::<ControlData>().get_user();
        self.each_desk(|d| desk::set_time(d, &cfg, &name));
        if let Some(w) = self.weather.borrow().as_ref() { let t = weather::local_time(w, h24); self.each_desk(|d| d.set_place_time(s(&t))); }
    }

    fn tick_stats(&self) {
        // nobody sees the card: nothing to measure
        if self.covered.get() || !self.cfg.borrow().widgets.get("card").on { return; }
        let st = self.stats.clone();
        // on a worker: nvidia-smi alone takes a few frames
        bg(move || st.lock().map(|mut s| s.sample()).ok(), |a, r| {
            let Some((cpu, ram, ram_text, gpu, temp)) = r else { return };
            let hist = {
                let mut h = a.cpu_hist.borrow_mut();
                h.push(cpu);
                if h.len() > 40 { h.remove(0); }
                h.clone()
            };
            let hm = model(hist);
            let up = sys::uptime();
            a.each_desk(|d| {
                d.set_cpu(cpu);
                d.set_ram(ram);
                d.set_gpu(gpu);
                d.set_cpu_temp(temp);
                d.set_memory(s(&ram_text));
                d.set_cpu_history(hm.clone());
                d.set_uptime(s(&up));
            });
        });
    }

    fn fill_sysinfo(&self) {
        bg(|| (sys::info(), sys::packages()), |a, (info, pk)| a.each_desk(|d| {
            d.set_os(s(&info.os));
            d.set_kernel(s(&info.kernel));
            d.set_cpu_name(s(&info.cpu));
            d.set_gpu_name(s(&info.gpu));
            d.set_packages(s(&pk));
        }));
    }

    // -------------------------------------------------------- OSD

    /// Shows something in the dynamic island for a moment; false if the bar
    /// has none.
    fn flash_island(&self, kind: &str, ms: u64, set: impl Fn(&BarData<'_>)) -> bool {
        if self.cfg.borrow().bar.style != "dynamic" || self.rice.get() { return false; }
        let out = focused_output();
        let mut done = false;
        for b in self.bars.borrow().iter() {
            let d = b.global::<BarData>();
            if out.is_none() || fw::window_output(b.window()) == out { set(&d); d.set_flash(s(kind)); done = true; } else { d.set_flash(s("")); }
        }
        if done {
            self.osd_timer.start(TimerMode::SingleShot, Duration::from_millis(ms), || if let Some(a) = app() { a.each_bar(|d| d.set_flash(s(""))) });
        }
        done
    }

    fn show_osd(&self, icon: Image, value: f32, label: String) {
        if self.flash_island("level", 1500, |d| { d.set_flash_icon(icon.clone()); d.set_flash_value(value); d.set_flash_text(s(&label)); }) { return; }
        fw::set_output(self.osd.window(), focused_output());
        self.osd.set_osd_icon(icon);
        self.osd.set_value(value);
        self.osd.set_label(s(label));
        if !self.osd.window().is_visible() { let _ = self.osd.show(); }
        self.osd.set_open(true);
        self.osd_timer.start(TimerMode::SingleShot, Duration::from_millis(1400), || if let Some(a) = app() {
            a.osd.set_open(false);
            close_later(&a.osd);
        });
    }

    fn volume_osd(&self, a: &sys::Audio) {
        let icons = self.osd.global::<crate::Icons>();
        let icon = if a.muted { icons.get_volume_mute() } else if a.volume < 0.45 { icons.get_volume_low() } else { icons.get_volume() };
        self.show_osd(icon, if a.muted { 0.0 } else { a.volume }, if a.muted { "Muted".into() } else { format!("{}%", (a.volume * 100.0).round()) });
    }

    // -------------------------------------------------------- power, overview

    fn open_power(&self) {
        if self.power.get_open() { self.power.set_open(false); close_later(&self.power); return; }
        fw::set_output(self.power.window(), focused_output());
        let _ = self.power.show();
        self.power.invoke_start();
    }

    fn power_act(&self, what: &str) {
        self.power.set_open(false);
        close_later(&self.power);
        match what {
            "lock" => sys::spawn("flakes-lock", &[]),
            "logout" => hypr::exit(),
            "suspend" => { sys::spawn("flakes-lock", &[]); Timer::single_shot(Duration::from_millis(700), || { sys::power("suspend"); }); }
            "reboot" | "poweroff" => sys::power(what),
            _ => {}
        }
    }

    fn fill_overview(&self) {
        let Some(mon) = hypr::focused_monitor() else { return };
        let (lw, lh) = mon.logical();
        self.overview.set_aspect((lw / lh) as f32);
        let wss = hypr::workspaces();
        let mut ids: Vec<i64> = wss.iter().filter(|w| w.id > 0).map(|w| w.id).collect();
        ids.sort();
        let next = ids.last().copied().unwrap_or(0) + 1;
        ids.push(next);
        let list: Vec<OvWorkspace> = ids.iter().map(|&id| OvWorkspace { id: id as i32, active: id == mon.active_workspace.id }).collect();
        let active = hypr::active_window().map(|c| c.address);
        let mons = hypr::monitors();
        let wins: Vec<OvWindow> = self.clients.borrow().iter().filter(|c| c.mapped && c.workspace.id > 0).filter_map(|c| {
            let m = mons.iter().find(|m| m.id == c.monitor).unwrap_or(&mon);
            let (mw, mh) = m.logical();
            let icon_name = apps::for_class(&self.apps.borrow(), &c.class).map(|a| a.icon.clone()).unwrap_or_else(|| c.class.to_lowercase());
            Some(OvWindow {
                ws: c.workspace.id as i32,
                x: ((c.at[0] as f64 - m.x as f64) / mw) as f32,
                y: ((c.at[1] as f64 - m.y as f64) / mh) as f32,
                w: (c.size[0] as f64 / mw) as f32,
                h: (c.size[1] as f64 / mh) as f32,
                title: s(&c.title),
                icon: self.icons.borrow_mut().image(&icon_name),
                address: s(&c.address),
                focused: Some(&c.address) == active.as_ref(),
            })
        }).collect();
        self.overview.set_workspaces(model(list));
        self.overview.set_windows(model(wins));
    }

    fn open_overview(&self) {
        if self.overview.get_open() { self.overview.set_open(false); close_later(&self.overview); return; }
        fw::set_output(self.overview.window(), focused_output());
        *self.clients.borrow_mut() = hypr::clients();
        self.fill_overview();
        let _ = self.overview.show();
        self.overview.invoke_start();
    }

    // -------------------------------------------------------- tray

    fn refresh_tray(&self) {
        bg(tray::items, |a, items| {
            let shown: Vec<tray::Item> = items.into_iter().filter(|i| !i.passive).collect();
            if *a.tray_items.borrow() == shown { return; }
            let mut icons = a.icons.borrow_mut();
            let list: Vec<TrayItem> = shown.iter().map(|i| TrayItem { id: s(&i.key), icon: tray::icon(i, &mut icons), title: s(&i.title) }).collect();
            drop(icons);
            let m = model(list);
            a.each_bar(|d| d.set_tray(m.clone()));
            *a.tray_items.borrow_mut() = shown;
        });
    }

    fn tray_click(&self, key: &str, x: f32, y: f32, menu: bool, output: Option<String>) {
        let Some(it) = self.tray_items.borrow().iter().find(|i| i.key == key).cloned() else { return };
        let [top, right, bottom, left] = self.insets().map(|v| if v > 0 { v as f32 + 6.0 } else { 0.0 });
        bg(move || {
            let activated = !menu && tray::activate(&it, x as i32, y as i32);
            let entries = if activated { vec![] } else { tray::menu(&it) };
            (it, entries)
        }, move |a, (it, entries)| {
            if entries.is_empty() { return; }
            let list: Vec<MenuEntry> = entries.iter().map(|e| MenuEntry { id: e.id, label: s(&e.label), enabled: e.enabled, separator: e.separator, checkable: e.checkable, checked: e.checked, depth: e.depth }).collect();
            a.traymenu.set_entries(model(list));
            a.traymenu.set_menu_title(s(&it.title));
            fw::set_output(a.traymenu.window(), output.clone());
            let h = hypr::monitors().into_iter().find(|m| Some(&m.name) == output.as_ref()).map(|m| m.logical()).unwrap_or((1920.0, 1080.0));
            let (w, h) = (h.0 as f32, h.1 as f32);
            // the menu is 280 px wide and px is its middle
            a.traymenu.set_px(if left > 0.0 { left + 140.0 } else if right > 0.0 { w - right - 140.0 } else { x + 16.0 });
            a.traymenu.set_py(if bottom > 0.0 { (h - bottom - 46.0 - entries.len() as f32 * 34.0).max(10.0) } else if top > 0.0 { top } else { y });
            *a.tray_open.borrow_mut() = Some(it);
            *a.tray_entries.borrow_mut() = entries;
            let _ = a.traymenu.show();
            a.traymenu.invoke_start();
        });
    }

    // -------------------------------------------------------- wallpapers

    fn open_carousel(self: &Rc<Self>) {
        if self.carousel.get_open() { self.carousel.set_open(false); close_later(&self.carousel); return; }
        fw::set_output(self.carousel.window(), focused_output());
        let tab = wall::tab_of(&wall::current(&self.cfg.borrow()));
        let tabs = wall::tabs();
        let at = tabs.iter().position(|t| t.0 == tab).unwrap_or(0);
        let id = tabs[at].0;
        self.carousel.set_tabs(model(tabs.into_iter().map(|(id, name)| WallTab { id, name: s(name) }).collect()));
        self.carousel.set_tab(at as i32);
        self.load_tab(id);
        self.preview_timer.start(TimerMode::Repeated, Duration::from_millis(125), || if let Some(a) = app() { a.tick_preview() });
        let _ = self.carousel.show();
        self.carousel.invoke_start();
    }

    fn load_tab(self: &Rc<Self>, tab: i32) {
        let cfg = self.cfg.borrow().clone();
        let walls = wall::list(&cfg, tab);
        let cur = wall::current(&cfg);
        let index = walls.iter().position(|w| w.path == cur).unwrap_or(0);
        let items: Vec<WallItem> = walls.iter().map(|w| WallItem {
            name: s(&w.name), thumb: Image::default(), loaded: false,
            kind: s(match w.kind { wall::Kind::Image => "image", wall::Kind::Video => "video", wall::Kind::Live => "live" }),
            path: s(&w.path), current: w.path == cur,
        }).collect();
        self.carousel.set_items(model(items));
        self.carousel.set_index(index as i32);
        self.carousel.set_has_preview(false);
        *self.walls.borrow_mut() = walls;
        self.thumbs_around(index);
    }

    /// Thumbnails for the items near the centre; far ones are let go.
    fn thumbs_around(self: &Rc<Self>, center: usize) {
        let gen = self.wall_gen.get() + 1;
        self.wall_gen.set(gen);
        let walls = self.walls.borrow().clone();
        let items = self.carousel.get_items();
        for i in 0..items.row_count() {
            let far = (i as i64 - center as i64).abs() > 8;
            if let Some(mut row) = items.row_data(i) {
                if far && row.loaded { row.loaded = false; row.thumb = Image::default(); items.set_row_data(i, row); }
            }
        }
        let mut order: Vec<usize> = (0..walls.len()).filter(|&i| (i as i64 - center as i64).abs() <= 8).collect();
        order.sort_by_key(|&i| (i as i64 - center as i64).abs());
        let todo: Vec<(usize, wall::Wall)> = order.into_iter().filter(|&i| items.row_data(i).is_some_and(|r| !r.loaded)).map(|i| (i, walls[i].clone())).collect();
        std::thread::spawn(move || {
            for (i, w) in todo {
                let Some(t) = wall::thumbnail(&w) else { continue };
                let path = w.path.clone();
                ui(move |a| {
                    if a.wall_gen.get() != gen { return; }
                    let items = a.carousel.get_items();
                    if let Some(mut row) = items.row_data(i) {
                        if row.path.as_str() == path {
                            if let Ok(img) = Image::load_from_path(&t) { row.thumb = img; row.loaded = true; items.set_row_data(i, row); }
                        }
                    }
                });
            }
        });
        // the hover preview of a video
        self.carousel.set_has_preview(false);
        self.preview_frames.borrow_mut().clear();
        if let Some(w) = walls.get(center).filter(|w| w.kind == wall::Kind::Video).cloned() {
            bg(move || (wall::preview_frames(&w), gen), |a, (frames, g)| {
                if a.wall_gen.get() != g { return; }
                *a.preview_frames.borrow_mut() = frames.iter().filter_map(|p| Image::load_from_path(p).ok()).collect();
                a.preview_i.set(0);
            });
        }
    }

    fn tick_preview(&self) {
        if !self.carousel.get_open() { self.preview_timer.stop(); return; }
        let frames = self.preview_frames.borrow();
        if frames.is_empty() { return; }
        let i = (self.preview_i.get() + 1) % frames.len();
        self.preview_i.set(i);
        self.carousel.set_preview(frames[i].clone());
        self.carousel.set_has_preview(true);
    }

    fn apply_wallpaper(self: &Rc<Self>, i: usize) {
        let Some(w) = self.walls.borrow().get(i).cloned() else { return };
        wall::set(&w.path);
        {
            let mut cfg = self.cfg.borrow_mut();
            cfg.wallpaper.current = w.path.clone();
            cfg.save();
        }
        let items = self.carousel.get_items();
        for r in 0..items.row_count() {
            if let Some(mut row) = items.row_data(r) {
                let cur = row.path.as_str() == w.path;
                if row.current != cur { row.current = cur; items.set_row_data(r, row); }
            }
        }
        self.carousel.set_open(false);
        close_later(&self.carousel);
    }

    fn watch_colors(&self) {
        let m = std::fs::metadata(theme::colors_file()).and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
        if m != self.colors_mtime.get() {
            self.colors_mtime.set(m);
            let target = theme::target(&self.cfg.borrow());
            self.fader.fade_to(target);
            self.apply_windows();
            self.write_fetch();
        }
    }

    // -------------------------------------------------------- screenshots

    fn screenshot(self: &Rc<Self>, mode: &str) {
        if self.shot.borrow().is_some() { return; }
        let Some(mon) = hypr::focused_monitor() else { return };
        let mode = mode.to_string();
        let tmp = config::cache_dir().join("shot-full.png");
        let name = mon.name.clone();
        let t2 = tmp.clone();
        // the frame is grabbed before any overlay shows
        bg(move || shot::grab(&name, &t2), move |a, ok| {
            if !ok { std::thread::spawn(|| notify::send("Screenshot", "camera-photo", "Screenshot failed", "grim could not capture the screen.")); return; }
            if mode == "full" {
                let dest = shot::new_name();
                let _ = std::fs::copy(&tmp, &dest);
                shot::to_clipboard(&dest);
                shot::announce(&dest, true);
                return;
            }
            let Ok(shot_ui) = fw::layer(Spec::new("flakes-shot").layer(Layer::Overlay).fullscreen().keyboard(KeyboardInteractivity::Exclusive).output(Some(mon.name.clone())), Shot::new) else { return };
            a.add_themed(&shot_ui);
            if let Ok(img) = Image::load_from_path(&tmp) { shot_ui.set_frozen(img); }
            let rects: Vec<WinRect> = a.clients.borrow().iter()
                .filter(|c| c.mapped && c.workspace.id == mon.active_workspace.id)
                .map(|c| WinRect { x: (c.at[0] - mon.x as i32) as f32, y: (c.at[1] - mon.y as i32) as f32, w: c.size[0] as f32, h: c.size[1] as f32 })
                .collect();
            // floating/frontmost first: Hyprland lists focus order via focusHistoryID
            let mut rects_sorted: Vec<(i64, WinRect)> = a.clients.borrow().iter()
                .filter(|c| c.mapped && c.workspace.id == mon.active_workspace.id)
                .zip(rects)
                .map(|(c, r)| (c.focus_history_id, r)).collect();
            rects_sorted.sort_by_key(|x| x.0);
            let rects: Vec<WinRect> = rects_sorted.into_iter().map(|x| x.1).collect();
            let rr = rects.clone();
            shot_ui.on_window_at(move |x, y| rr.iter().position(|r| x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h).map_or(-1, |i| i as i32));
            shot_ui.set_windows(model(rects));
            let clip_only = mode == "clip";
            let scale = if mon.scale > 0.0 { mon.scale } else { 1.0 };
            shot_ui.on_done(move |x, y, w, h| if let Some(a) = app() {
                if let Some((ui, full, scale, _)) = a.shot.borrow_mut().take() {
                    let _ = ui.hide();
                    bg(move || {
                        let dest = if clip_only { config::cache_dir().join("shot-clip.png") } else { shot::new_name() };
                        let ok = shot::crop(&full, scale, x as f64, y as f64, w as f64, h as f64, &dest);
                        (ok, dest)
                    }, move |_, (ok, dest)| if ok { shot::to_clipboard(&dest); shot::announce(&dest, !clip_only); });
                }
            });
            shot_ui.on_cancel(|| if let Some(a) = app() { if let Some((ui, ..)) = a.shot.borrow_mut().take() { let _ = ui.hide(); } });
            let _ = shot_ui.show();
            shot_ui.invoke_start();
            *a.shot.borrow_mut() = Some((shot_ui, tmp, scale, mode));
        });
    }

    // -------------------------------------------------------- config

    fn reload(self: &Rc<Self>) {
        let old = self.cfg.borrow().clone();
        // a mistake in the file: stay as we are
        let new = match Config::try_load() { Ok(c) => c, Err(e) => { eprintln!("flakes: config.toml: {e}"); self.config_mistake(&e); return; } };
        *self.cfg.borrow_mut() = new.clone();
        self.apply_look();
        self.apply_widget_cfg();
        if old.widgets.hide_with_windows != new.widgets.hide_with_windows { self.hypr_dirty(); }
        if old.windows != new.windows || old.look != new.look {
            // back to your own Hyprland settings
            let (o, n) = (&old.windows, &new.windows);
            if o.manage && (!n.manage || (o.accent_border && !n.accent_border) || (o.anim != n.anim && n.anim.is_empty())) { hypr::request("reload"); }
            self.apply_windows();
        }
        if old.bar.position != new.bar.position { self.build_outputs(); }
        else if old.bar != new.bar || old.windows != new.windows { self.update_bars(); }
        if old.dock != new.dock { self.place_dock(); self.refresh_hypr(); }
        if old.cursor != new.cursor { self.apply_cursor(); }
        self.write_fetch();
        if old.weather != new.weather {
            *self.weather.borrow_mut() = weather::cached(&new.weather);
            self.show_weather();
        }
        self.tick_weather();
        self.fader.fade_to(theme::target(&new));
        if old.wallpaper.current != new.wallpaper.current && !new.wallpaper.current.is_empty() { wall::set(&new.wallpaper.current); }
        // the wallpaper with the logo shows the new one
        if old.logo != new.logo { wall::send("logo"); }
        if old.wallpaper != new.wallpaper { wall::send("recheck"); }
    }

    fn config_mistake(self: &Rc<Self>, e: &str) {
        self.on_notification(notify::Notification { id: u32::MAX, app: "Flakes".into(), summary: "Mistake in config.toml".into(), body: format!("Nothing was changed. {e}"), timeout_ms: 8000, ..Default::default() });
    }

    fn apply_preset(self: &Rc<Self>, name: &str) {
        let Some(p) = config::find_preset(name) else { return };
        // through the file: reload() compares it with how things are now
        let mut cfg = self.cfg.borrow().clone();
        cfg.apply_preset(&p);
        cfg.save();
        self.reload();
        let cur = self.cfg.borrow().wallpaper.current.clone();
        if !cur.is_empty() { wall::set(&cur); }
    }
}

// ------------------------------------------------------------ commands

/// The command for your browser. One that is not installed (Firefox, on a
/// system that comes with another): the system's default, or the first there is.
fn browser(wanted: &str) -> String {
    if sys::runs(wanted) { return wanted.into(); }
    let apps = apps::all();
    let default = sys::out("xdg-settings", &["get", "default-web-browser"]).unwrap_or_default();
    apps::by_id(&apps, default.trim().trim_end_matches(".desktop")).or_else(|| apps::first(&apps, config::BROWSERS)).map(|a| apps::command(a, "")).unwrap_or_else(|| sys::or_first(wanted, sys::BROWSERS))
}

/// The same for files. xdg-open knows the default, if there is one.
fn files(wanted: &str) -> String {
    let asks = wanted.starts_with("xdg-open");
    if sys::runs(wanted) && (!asks || sys::out("xdg-mime", &["query", "default", "inode/directory"]).is_some_and(|d| !d.trim().is_empty())) { return wanted.into(); }
    apps::first(&apps::all(), config::FILES).map(|a| apps::command(a, "")).unwrap_or_else(|| sys::or_first(if asks { "" } else { wanted }, sys::FILES))
}

/// One command from a keybind (`flakes msg ...`) or a button.
pub fn command(cmd: &str) {
    let Some(a) = app() else { return };
    let mut words = cmd.split_whitespace();
    let first = words.next().unwrap_or("");
    let rest: Vec<&str> = words.collect();
    let arg = rest.first().copied().unwrap_or("");
    match first {
        "launcher" | "apps" => a.open_launcher(),
        "clipboard" => a.open_clipboard(),
        "power" => a.open_power(),
        "overview" => a.open_overview(),
        "wallpapers" | "wallpaper" => a.open_carousel(),
        "control" | "notifications" => a.open_control(),
        "rice" => a.toggle_rice(),
        "widgets" => {
            a.set_editing(!a.editing.get());
        }
        "terminal" | "files" | "browser" => {
            let apps = a.cfg.borrow().apps.clone();
            match first {
                "terminal" => hypr::exec(&sys::terminal(&apps.terminal)),
                "files" => bg(move || files(&apps.files), |_, cmd| hypr::exec(&cmd)),
                _ => bg(move || browser(&apps.browser), |_, cmd| hypr::exec(&cmd)),
            }
        }
        "tasks" => {
            let term = sys::terminal(&a.cfg.borrow().apps.terminal);
            let cmd = ["missioncenter", "plasma-systemmonitor", "gnome-system-monitor", "resources", "mate-system-monitor", "xfce4-taskmanager"].into_iter().find(|c| sys::have(c)).map(String::from)
                .unwrap_or_else(|| sys::in_terminal(&term, ["btop", "htop"].into_iter().find(|c| sys::have(c)).unwrap_or("top")));
            hypr::exec(&cmd);
        }
        "keys" => sys::spawn("flakes-settings", &["--page", "Keys"]),
        "restart" => {
            // a fresh Flakes, started by Hyprland, once this one is gone; the
            // wallpaper too (an update brings a new one)
            wall::send("quit");
            hypr::exec("sh -c 'sleep 0.8; exec flakes'");
            let _ = slint::quit_event_loop();
        }
        "lock" => sys::spawn("flakes-lock", &[]),
        "settings" => sys::spawn("flakes-settings", &[]),
        "screenshot" => a.screenshot(if arg.is_empty() { "area" } else { arg }),
        "gamemode" => a.toggle_game_mode(),
        "dnd" => a.toggle("dnd"),
        "volume" => {
            let arg = arg.to_string();
            bg(move || { match arg.as_str() { "up" => sys::step_volume(true), "down" => sys::step_volume(false), "mute" => sys::toggle_mute(), _ => {} } sys::audio() },
               |a, au| { a.volume_osd(&au); a.refresh_status(); });
        }
        "mic" => bg(|| { sys::toggle_mic(); sys::audio() }, |a, au| {
            let icons = a.osd.global::<crate::Icons>();
            a.show_osd(icons.get_mic(), if au.mic_muted { 0.0 } else { au.mic }, if au.mic_muted { "Mic off".into() } else { "Mic on".into() });
            a.refresh_status();
        }),
        "brightness" => {
            let up = arg == "up";
            bg(move || { sys::step_brightness(up); sys::brightness() }, |a, b| if let Some(b) = b {
                let icons = a.osd.global::<crate::Icons>();
                a.show_osd(icons.get_sun(), b, format!("{}%", (b * 100.0).round()));
            });
        }
        "media" => { let c = arg.to_string(); std::thread::spawn(move || sys::media(&c)); }
        "reload" => a.reload(),
        "preset" => a.apply_preset(&rest.join(" ")),
        "quit" => { let _ = slint::quit_event_loop(); }
        _ => eprintln!("flakes: unknown command: {cmd}"),
    }
}

fn handle_ipc(cmd: String) { command(&cmd); }

// ------------------------------------------------------------ calculator

/// + - * / ^ % and parentheses.
pub fn calc(s: &str) -> Option<f64> {
    struct P<'a> { b: &'a [u8], i: usize }
    impl P<'_> {
        fn ws(&mut self) { while self.i < self.b.len() && self.b[self.i] == b' ' { self.i += 1; } }
        fn expr(&mut self) -> Option<f64> {
            let mut v = self.term()?;
            loop {
                self.ws();
                match self.b.get(self.i) {
                    Some(b'+') => { self.i += 1; v += self.term()?; }
                    Some(b'-') => { self.i += 1; v -= self.term()?; }
                    _ => return Some(v),
                }
            }
        }
        fn term(&mut self) -> Option<f64> {
            let mut v = self.pow()?;
            loop {
                self.ws();
                match self.b.get(self.i) {
                    Some(b'*') | Some(b'x') => { self.i += 1; v *= self.pow()?; }
                    Some(b'/') => { self.i += 1; let d = self.pow()?; if d == 0.0 { return None; } v /= d; }
                    Some(b'%') => { self.i += 1; v %= self.pow()?; }
                    _ => return Some(v),
                }
            }
        }
        fn pow(&mut self) -> Option<f64> {
            let base = self.atom()?;
            self.ws();
            if self.b.get(self.i) == Some(&b'^') { self.i += 1; return Some(base.powf(self.pow()?)); }
            Some(base)
        }
        fn atom(&mut self) -> Option<f64> {
            self.ws();
            match self.b.get(self.i)? {
                b'(' => { self.i += 1; let v = self.expr()?; self.ws(); if self.b.get(self.i) != Some(&b')') { return None; } self.i += 1; Some(v) }
                b'-' => { self.i += 1; Some(-self.atom()?) }
                _ => {
                    let st = self.i;
                    while self.i < self.b.len() && (self.b[self.i].is_ascii_digit() || self.b[self.i] == b'.' || self.b[self.i] == b',') { self.i += 1; }
                    std::str::from_utf8(&self.b[st..self.i]).ok()?.replace(',', ".").parse().ok()
                }
            }
        }
    }
    let mut p = P { b: s.as_bytes(), i: 0 };
    let v = p.expr()?;
    p.ws();
    (p.i == p.b.len() && v.is_finite()).then_some(v)
}

// ------------------------------------------------------------ start

pub fn run() -> Result<(), String> {
    fw::init().map_err(|e| e.to_string())?;
    ipc::listen(handle_ipc)?;
    let a = App::new().map_err(|e| e.to_string())?;
    APP.with(|x| *x.borrow_mut() = Some(a.clone()));

    // theme: wallpaper colours or the preset
    let p = theme::target(&a.cfg.borrow());
    a.fader.set_now(p);
    let wa = Rc::downgrade(&a);
    a.fader.add(move |p| if let Some(a) = wa.upgrade() { a.each_theme(&|t| set_palette(&t, p)) });

    a.apply_windows();
    a.build_outputs();
    a.wire_dock();
    a.wire_notifs();
    a.wire_control();
    a.fill_sysinfo();
    fw::on_outputs_changed(|| if let Some(a) = app() { a.outputs_changed() });

    // launcher, clipboard, power, overview, carousel, tray menu
    a.launcher.on_query(|q| if let Some(a) = app() { a.launcher_query(&q) });
    a.launcher.on_activate(|i| if let Some(a) = app() { a.launcher_activate(i as usize) });
    a.launcher.on_leave(|| if let Some(a) = app() { a.close_launcher() });
    a.clipboard.on_query(|q| if let Some(a) = app() { a.clip_query(&q) });
    a.clipboard.on_activate(|i| if let Some(a) = app() {
        if let Some(e) = a.clips.borrow().get(i as usize) { clip::copy(e); }
        a.clipboard.set_open(false);
        close_later(&a.clipboard);
    });
    a.clipboard.on_remove(|i| if let Some(a) = app() {
        if let Some(e) = a.clips.borrow().get(i as usize) { clip::remove(e); }
        a.clip_query("");
    });
    a.clipboard.on_clear(|| if let Some(a) = app() { clip::clear(); a.clip_query(""); });
    a.clipboard.on_leave(|| if let Some(a) = app() { a.clipboard.set_open(false); close_later(&a.clipboard); });
    a.power.on_act(|w| if let Some(a) = app() { a.power_act(&w) });
    a.power.on_leave(|| if let Some(a) = app() { a.power.set_open(false); close_later(&a.power); });
    a.overview.on_go(|id| if let Some(a) = app() { hypr::focus_workspace(id as i64); a.overview.set_open(false); close_later(&a.overview); });
    a.overview.on_focus_window(|addr| if let Some(a) = app() { hypr::focus_window(&addr); a.overview.set_open(false); close_later(&a.overview); });
    a.overview.on_leave(|| if let Some(a) = app() { a.overview.set_open(false); close_later(&a.overview); });
    a.carousel.on_tab_changed(|t| if let Some(a) = app() { a.load_tab(t) });
    a.carousel.on_index_changed(|i| if let Some(a) = app() { a.thumbs_around(i.max(0) as usize) });
    a.carousel.on_apply(|i| if let Some(a) = app() { a.apply_wallpaper(i.max(0) as usize) });
    a.carousel.on_leave(|| if let Some(a) = app() { a.carousel.set_open(false); close_later(&a.carousel); });
    a.traymenu.on_picked(|id| if let Some(a) = app() {
        let it = a.tray_open.borrow().clone();
        if let Some(it) = it { std::thread::spawn(move || tray::menu_click(&it, id)); }
        a.traymenu.set_open(false);
        close_later(&a.traymenu);
    });
    a.traymenu.on_leave(|| if let Some(a) = app() { a.traymenu.set_open(false); close_later(&a.traymenu); });

    // notifications and tray (the Flakes session has no other daemon)
    notify::serve(|ev| ui(move |a| match ev {
        notify::Event::Show(n) => { if let Some(a) = app() { a.on_notification(n) } let _ = a; }
        notify::Event::Close(id) => { a.notifs.borrow_mut().retain(|n| n.n.id != id); notify::closed(id, 3); a.refresh_notifs(); }
    }));
    tray::start(|| ui(|a| a.refresh_tray()));

    // Hyprland events
    hypr::events(|ev, data| {
        let ev = ev.to_string();
        let data = data.to_string();
        ui(move |a| {
            if ev == "urgent" {
                let addr = format!("0x{}", data.trim_start_matches("0x"));
                if let Some(c) = a.clients.borrow().iter().find(|c| c.address == addr) { a.urgent.borrow_mut().insert(c.workspace.id); }
            }
            if ev == "workspace" || ev == "workspacev2" {
                if let Ok(id) = data.split(',').next().unwrap_or("").parse::<i64>() { a.urgent.borrow_mut().remove(&id); }
            }
            if ev == "configreloaded" {
                // a reload brings Hyprland's own settings back
                a.apply_windows();
                a.apply_cursor();
                if bar_margin(&a.cfg.borrow()) != a.margin.get() { a.update_bars(); }
            }
            if let Some(a) = app() { a.hypr_dirty(); }
        });
    });

    // status: now and then, and at once when the sound changes
    std::thread::spawn(|| {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || if sys::have("pactl") { loop {
            if let Ok(mut child) = std::process::Command::new("pactl").arg("subscribe").env("LC_ALL", "C")
                .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn() {
                if let Some(out) = child.stdout.take() {
                    use std::io::BufRead;
                    for l in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                        if l.contains(" on sink #") || l.contains(" on source #") || l.contains(" on server") { let _ = tx.send(()); }
                    }
                }
                let _ = child.wait();
            }
            std::thread::sleep(Duration::from_secs(5));
        } });
        let every = Duration::from_secs(8);
        let mut st = (sys::audio(), sys::network(), sys::bluetooth(), sys::battery(), sys::profile(), sys::brightness());
        loop {
            let now = st.clone();
            ui(move |a| a.apply_status(now));
            let next = Instant::now() + every;
            loop {
                match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                    Ok(()) => {
                        // one press sends several
                        std::thread::sleep(Duration::from_millis(60));
                        while rx.try_recv().is_ok() {}
                        let au = sys::audio();
                        if au != st.0 { st.0 = au; let now = st.clone(); ui(move |a| a.apply_status(now)); }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                    Err(_) => { std::thread::sleep(Duration::from_secs(3)); break; }
                }
            }
            st = (sys::audio(), sys::network(), sys::bluetooth(), sys::battery(), sys::profile(), sys::brightness());
        }
    });
    std::thread::spawn(|| {
        let m = sys::media_now();
        let art = sys::art_file(&m.art);
        ui(move |a| a.apply_media(m, art));
        loop {
            if let Ok(mut child) = std::process::Command::new("playerctl").args(["-F", "metadata", "--format", sys::MEDIA_FORMAT])
                .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn() {
                if let Some(out) = child.stdout.take() {
                    use std::io::BufRead;
                    for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                        let m = sys::parse_media(&line);
                        let art = sys::art_file(&m.art);
                        ui(move |a| a.apply_media(m, art));
                    }
                }
                let _ = child.wait();
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });

    // timers on the UI thread
    let mk = |ms: u64, f: fn(&App)| {
        let t = Timer::default();
        t.start(TimerMode::Repeated, Duration::from_millis(ms), move || if let Some(a) = app() { f(&a) });
        t
    };
    {
        let mut ts = a.timers.borrow_mut();
        ts.push(mk(1000, |a| a.tick_clock()));
        ts.push(mk(2000, |a| a.tick_stats()));
        ts.push(mk(1000, |a| a.watch_colors()));
        ts.push(mk(60_000, |a| a.tick_weather()));
        ts.push(mk(4000, |a| a.refresh_tray()));
    }
    a.tick_clock();
    a.tick_stats();
    a.refresh_status();
    a.refresh_tray();
    a.show_weather();
    a.tick_weather();
    a.write_fetch();
    // after the cursor Hyprland's own config sets at login
    Timer::single_shot(Duration::from_millis(1500), || if let Some(a) = app() { a.apply_cursor() });

    // the wallpaper daemon and the clipboard watchers
    if !wall::send("ping") {
        let cur = a.cfg.borrow().wallpaper.current.clone();
        let cur = if cur.is_empty() { "live:snow".to_string() } else { wall::present(&cur) };
        sys::spawn("flakes-wall", &["--set", &cur]);
    }
    if sys::have("wl-paste") {
        let me = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "flakes".into());
        for kind in ["text", "image"] {
            if let Ok(c) = std::process::Command::new("wl-paste").args(["--type", kind, "--watch", &me, "clip-store", kind])
                .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
                a.children.borrow_mut().push(c);
            }
        }
    }

    // systemd or your own config may still be starting one
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(5)); sys::start_password_agent(); });

    let r = slint::run_event_loop().map_err(|e| e.to_string());
    for mut c in a.children.borrow_mut().drain(..) { let _ = c.kill(); }
    a.viz.borrow_mut().stop();
    let _ = std::fs::remove_file(ipc::socket());
    r
}

#[cfg(test)]
mod tests {
    use super::calc;
    #[test]
    fn calculator() {
        assert_eq!(calc("2+2*3"), Some(8.0));
        assert_eq!(calc("(2+2)*3"), Some(12.0));
        assert_eq!(calc("2^10"), Some(1024.0));
        assert_eq!(calc("1,5 * 2"), Some(3.0));
        assert_eq!(calc("1/0"), None);
        assert_eq!(calc("2+"), None);
    }
}
