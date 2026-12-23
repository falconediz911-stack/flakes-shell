//! Flakes Settings: one place for the look of the Flakes shell.

#[path = "../../shell/src/config.rs"]
#[allow(dead_code)]
mod config;

use config::{Config, Preset};
use nanoos_ui::{Card, PageBuilder, Shell};
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;

struct App { shell: Shell, cfg: RefCell<Config> }

fn flakes(args: &[&str]) { let _ = Command::new("flakes").args(args).spawn(); }

impl App {
    fn save(self: &Rc<Self>) {
        self.cfg.borrow().save();
        flakes(&["msg", "reload"]);
        self.build();
    }

    fn pick<T: Clone + PartialEq + 'static>(self: &Rc<Self>, title: &str, label: &str, opts: Vec<(&str, T)>, cur: T, set: impl Fn(&mut Config, T) + 'static) {
        let names: Vec<String> = opts.iter().map(|o| o.0.to_string()).collect();
        let idx = opts.iter().position(|o| o.1 == cur).unwrap_or(0);
        let me = self.clone();
        let vals: Vec<T> = opts.into_iter().map(|o| o.1).collect();
        self.shell.choose(title, label, &names, idx, move |i| if let Some(i) = i {
            set(&mut me.cfg.borrow_mut(), vals[i].clone());
            me.save();
        });
    }

    fn build(self: &Rc<Self>) {
        let c = self.cfg.borrow().clone();
        let me = self.clone();

        // ---------------------------------------------------------- Look
        let mut look = PageBuilder::new("Look", "Look", "Presets change everything at once. Then fine-tune it below.");
        look.hero("Flakes", "Your rice, your rules", "Glass panels, animations everywhere, colours from your wallpaper.", &format!("Preset: {}", c.preset));
        look.group("Presets");
        for p in config::all_presets() {
            let m = me.clone();
            let name = p.name.clone();
            let on = c.preset == p.name;
            look.card(Card::new(p.name.clone(), p.description.clone())
                .badge(if on { "In use" } else { "" }, "ok")
                .action(if on { "Using it" } else { "Use" }, !on, move || {
                    if let Some(p) = config::find_preset(&name) {
                        m.cfg.borrow_mut().apply_preset(&p);
                        let wp = m.cfg.borrow().wallpaper.current.clone();
                        if wp.starts_with("live:") { let _ = Command::new("flakes-wall").args(["set", &wp]).spawn(); }
                        m.save();
                    }
                }));
        }
        look.group("Colours and glass");
        let m = me.clone();
        look.card(Card::new("Colours", if c.look.colors == "wallpaper" { "Follow the wallpaper" } else { "The preset's own colours" })
            .action("Change", true, move || m.pick("Colours", "Where the colours come from", vec![("Follow the wallpaper", "wallpaper".to_string()), ("The preset's own colours", "preset".to_string())], m.cfg.borrow().look.colors.clone(), |c, v| c.look.colors = v)));
        let accents = vec![("From the wallpaper or preset", String::new()), ("Ice blue", "#7cc4ff".into()), ("Aurora green", "#5eead4".into()), ("Violet", "#a78bfa".into()),
                           ("Pink", "#f472b6".into()), ("Sunset orange", "#ffb26b".into()), ("Lime", "#a3e635".into()), ("Red", "#f87171".into()), ("Gold", "#fcd34d".into())];
        let cur_acc = c.look.accent.clone();
        let acc_name = accents.iter().find(|a| a.1 == cur_acc).map(|a| a.0).unwrap_or("Custom");
        let m = me.clone();
        let acc2 = accents.clone();
        look.card(Card::new("Accent colour", acc_name.to_string())
            .action("Change", true, move || m.pick("Accent colour", "The highlight colour", acc2.clone(), m.cfg.borrow().look.accent.clone(), |c, v| c.look.accent = v)));
        let m = me.clone();
        look.card(Card::new("Glass", format!("{:.0}% solid", c.look.glass * 100.0))
            .action("Change", true, move || m.pick("Glass", "How see-through the panels are", vec![("Crystal (45%)", 45), ("Clear (55%)", 55), ("Frosted (70%)", 70), ("Milky (80%)", 80), ("Solid (90%)", 90)], (m.cfg.borrow().look.glass * 100.0).round() as i32, |c, v| c.look.glass = v as f32 / 100.0)));
        let m = me.clone();
        look.card(Card::new("Corners", format!("{:.0} px", c.look.radius))
            .action("Change", true, move || m.pick("Corners", "How round the panels are", vec![("Sharp (6 px)", 6), ("Soft (12 px)", 12), ("Round (16 px)", 16), ("Bubbly (22 px)", 22)], m.cfg.borrow().look.radius.round() as i32, |c, v| c.look.radius = v as f32)));
        let m = me.clone();
        look.card(Card::new("Animations", match c.look.slow { s if s < 0.85 => "Snappy", s if s > 1.2 => "Slow and dreamy", _ => "Normal" }.to_string())
            .action("Change", true, move || m.pick("Animations", "How long the animations take", vec![("Snappy", 7), ("Normal", 10), ("Slow and dreamy", 14)], (m.cfg.borrow().look.slow * 10.0).round() as i32, |c, v| c.look.slow = v as f32 / 10.0)));
        self.shell.add_page(look);

        // ---------------------------------------------------------- Bar and dock
        let mut bar = PageBuilder::new("Bar and dock", "Bar and dock", "Where the bar sits and how the dock behaves.");
        bar.group("Bar");
        let m = me.clone();
        bar.card(Card::new("Position", if c.bar.position == "bottom" { "Bottom" } else { "Top" })
            .action("Change", true, move || m.pick("Bar position", "Where the bar sits", vec![("Top", "top".to_string()), ("Bottom", "bottom".to_string())], m.cfg.borrow().bar.position.clone(), |c, v| c.bar.position = v)));
        let m = me.clone();
        bar.card(Card::new("Style", if c.bar.style == "full" { "Full width" } else { "Floating island" })
            .action("Change", true, move || m.pick("Bar style", "How the bar looks", vec![("Floating island", "floating".to_string()), ("Full width", "full".to_string())], m.cfg.borrow().bar.style.clone(), |c, v| c.bar.style = v)));
        let m = me.clone();
        bar.card(Card::new("Height", format!("{} px", c.bar.height))
            .action("Change", true, move || m.pick("Bar height", "How tall the bar is", vec![("Slim (36 px)", 36u32), ("Normal (44 px)", 44), ("Big (52 px)", 52)], m.cfg.borrow().bar.height, |c, v| c.bar.height = v)));
        bar.group("Dock");
        let m = me.clone();
        bar.card(Card::new("Dock", match c.dock.mode.as_str() { "always" => "Always shown", "off" => "Off", _ => "Hides when a window needs the space" })
            .action("Change", true, move || m.pick("Dock", "When the dock shows", vec![("Hide when a window needs the space", "autohide".to_string()), ("Always shown", "always".to_string()), ("Off", "off".to_string())], m.cfg.borrow().dock.mode.clone(), |c, v| c.dock.mode = v)));
        let m = me.clone();
        bar.card(Card::new("Icon size", format!("{} px", c.dock.icon_size))
            .action("Change", true, move || m.pick("Dock icons", "How big the dock icons are", vec![("Small (40 px)", 40u32), ("Normal (50 px)", 50), ("Big (64 px)", 64)], m.cfg.borrow().dock.icon_size, |c, v| c.dock.icon_size = v)));
        bar.group("Pinned apps");
        for (i, id) in c.dock.pinned.iter().enumerate() {
            let m = me.clone();
            bar.card(Card::new(id.clone(), "Pinned to the dock").action("Unpin", true, move || { m.cfg.borrow_mut().dock.pinned.remove(i); m.save(); }));
        }
        let m = me.clone();
        bar.card(Card::new("Pin an app", "Add an app to the dock").action("Choose", true, move || {
            let apps = desktop_apps();
            let names: Vec<String> = apps.iter().map(|a| a.1.clone()).collect();
            let m2 = m.clone();
            m.shell.choose("Pin an app", "App", &names, 0, move |i| if let Some(i) = i {
                let id = apps[i].0.clone();
                if !m2.cfg.borrow().dock.pinned.contains(&id) { m2.cfg.borrow_mut().dock.pinned.push(id); }
                m2.save();
            });
        }));
        self.shell.add_page(bar);

        // ---------------------------------------------------------- Wallpapers
        let mut wp = PageBuilder::new("Wallpapers", "Wallpapers", "Pictures, videos and live wallpapers. Press SUPER + W any time.");
        wp.card(Card::new("Pick a wallpaper", "Opens the wallpaper carousel").action("Open", true, || flakes(&["msg", "wallpapers"])));
        let m = me.clone();
        wp.card(Card::new("Pause when covered", if c.wallpaper.pause_when_covered { "Videos and live wallpapers stop while windows cover them" } else { "Always playing" })
            .action(if c.wallpaper.pause_when_covered { "Turn off" } else { "Turn on" }, true, move || { let v = !m.cfg.borrow().wallpaper.pause_when_covered; m.cfg.borrow_mut().wallpaper.pause_when_covered = v; m.save(); }));
        wp.group("Your folders");
        for (i, d) in c.wallpaper.dirs.iter().enumerate() {
            let m = me.clone();
            wp.card(Card::new(d.clone(), "Pictures and videos in here show up under Yours and Videos").action("Remove", c.wallpaper.dirs.len() > 1, move || { m.cfg.borrow_mut().wallpaper.dirs.remove(i); m.save(); }));
        }
        let m = me.clone();
        wp.card(Card::new("Add a folder", "From your Pictures and Videos").action("Choose", true, move || {
            let opts = folders();
            let m2 = m.clone();
            let shown: Vec<String> = opts.clone();
            m.shell.choose("Add a folder", "Folder", &shown, 0, move |i| if let Some(i) = i {
                let d = opts[i].clone();
                if !m2.cfg.borrow().wallpaper.dirs.contains(&d) { m2.cfg.borrow_mut().wallpaper.dirs.push(d); }
                m2.save();
            });
        }));
        self.shell.add_page(wp);

        // ---------------------------------------------------------- Widgets
        let mut wd = PageBuilder::new("Widgets", "Widgets", "Your desktop: clock, system card and now playing. SUPER + R shows off.");
        for (key, title, desc, on) in [("clock", "Clock", "Big time, date and a greeting", c.widgets.clock), ("card", "System card", "OS, kernel, CPU, GPU, memory, live rings", c.widgets.card), ("media", "Now playing", "Cover, title and the music visualizer", c.widgets.media)] {
            let m = me.clone();
            wd.card(Card::new(title, desc).badge(if on { "On" } else { "Off" }, if on { "ok" } else { "info" }).action(if on { "Hide" } else { "Show" }, true, move || {
                let mut c = m.cfg.borrow_mut();
                match key { "clock" => c.widgets.clock = !on, "card" => c.widgets.card = !on, _ => c.widgets.media = !on }
                drop(c);
                m.save();
            }));
        }
        wd.card(Card::new("Arrange", "Drag the widgets where you want them").action("Arrange", true, || flakes(&["msg", "widgets"])));
        self.shell.add_page(wd);

        // ---------------------------------------------------------- Share
        let mut sh = PageBuilder::new("Share your rice", "Share your rice", "Your whole look in one small file: send it to a friend or keep it as a backup.");
        let m = me.clone();
        sh.card(Card::new("Save my rice", "As ~/flakes-rice.toml").action("Save", true, move || {
            let p = config::home().join("flakes-rice.toml");
            let user = std::env::var("USER").unwrap_or_else(|_| "My".into());
            let preset = m.cfg.borrow().as_preset(&format!("{user}'s rice"));
            match std::fs::write(&p, toml::to_string_pretty(&preset).unwrap_or_default()) {
                Ok(()) => m.shell.message("Saved", &format!("Your rice is in {}. Share it, and import it with Flakes Settings.", p.display())),
                Err(e) => m.shell.message("Could not save", &e.to_string()),
            }
        }));
        let m = me.clone();
        sh.card(Card::new("Import a rice", "A .toml file from Downloads, Desktop or your home folder").action("Choose", true, move || {
            let files = rice_files();
            if files.is_empty() { m.shell.message("No rice files", "Put a Flakes .toml file in Downloads, Desktop or your home folder."); return; }
            let names: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
            let m2 = m.clone();
            m.shell.choose("Import a rice", "File", &names, 0, move |i| if let Some(i) = i {
                let p: Option<Preset> = std::fs::read_to_string(&files[i]).ok().and_then(|s| toml::from_str(&s).ok());
                match p {
                    Some(p) if !p.name.is_empty() => { let _ = config::save_preset(&p); m2.shell.message("Imported", &format!("{} is now one of your presets (on the Look page).", p.name)); m2.build(); }
                    _ => m2.shell.message("Not a rice file", "That file is not a Flakes preset."),
                }
            });
        }));
        for p in config::user_presets() {
            let m = me.clone();
            let name = p.name.clone();
            sh.card(Card::new(p.name.clone(), p.description.clone()).action("Delete", true, move || {
                let dir = config::config_dir().join("presets");
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let ok = std::fs::read_to_string(e.path()).ok().and_then(|s| toml::from_str::<Preset>(&s).ok()).is_some_and(|x| x.name == name);
                        if ok { let _ = std::fs::remove_file(e.path()); }
                    }
                }
                m.build();
            }));
        }
        self.shell.add_page(sh);

        // ---------------------------------------------------------- Keys
        let mut keys = PageBuilder::new("Keys", "Keys", "The Flakes keybinds (SUPER is the Windows key).");
        for (k, what) in KEYS { keys.card(Card::new(*k, *what).hide_action()); }
        self.shell.add_page(keys);
    }
}

const KEYS: &[(&str, &str)] = &[
    ("SUPER + Q  or  SUPER + Enter", "Terminal"), ("SUPER + C", "Close the window"), ("SUPER + R, Space or Z", "Launcher"),
    ("SUPER + E", "Files"), ("SUPER + B", "Browser"), ("SUPER + U", "Flakes Settings"), ("SUPER + P", "This list of keys"),
    ("SUPER + Escape", "Task manager"), ("SUPER + V, N or D", "Quick settings and notifications"), ("SUPER + ALT + V", "Clipboard history"),
    ("SUPER + W", "Wallpaper carousel"), ("SUPER + TAB or O", "Workspace overview"), ("SUPER + A", "Rice mode (just the widgets, for screenshots)"),
    ("SUPER + SHIFT + A", "Arrange the widgets"), ("SUPER + H", "Restart Flakes"), ("SUPER + L", "Lock"), ("SUPER + M  or  CTRL + ALT + Delete", "Power menu"),
    ("SUPER + SHIFT + E", "Log out right away"), ("SUPER + F", "Fullscreen"), ("SUPER + T  or  SUPER + SHIFT + F", "Maximize"),
    ("SUPER + SHIFT + T", "Float the window"), ("ALT + TAB", "Next window"), ("SUPER + arrows, J, K", "Move the focus"),
    ("SUPER + CTRL + arrows or H J K L", "Move the window"), ("SUPER + SHIFT + arrows", "Focus the next monitor"),
    ("SUPER + 1-0", "Go to a workspace"), ("SUPER + SHIFT or CTRL + 1-0", "Move the window there"), ("SUPER + mouse wheel", "Next or previous workspace"),
    ("SUPER + minus / equal", "Narrower or wider"), ("Print  or  SUPER + SHIFT + S", "Screenshot an area or a window"), ("SUPER + S", "Area to the clipboard"),
    ("CTRL + Print  or  SUPER + Print", "Screenshot the whole screen"), ("Media keys", "Volume, brightness, music, with popups"),
];

fn desktop_apps() -> Vec<(String, String)> {
    let mut v = vec![];
    for d in ["/usr/share/applications", &format!("{}/.local/share/applications", config::home().display()), "/var/lib/flatpak/exports/share/applications"] {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "desktop") { continue; }
            let text = std::fs::read_to_string(&p).unwrap_or_default();
            if text.contains("NoDisplay=true") { continue; }
            let name = text.lines().find_map(|l| l.strip_prefix("Name=")).unwrap_or("").to_string();
            if name.is_empty() { continue; }
            v.push((p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), name));
        }
    }
    v.sort_by_key(|a| a.1.to_lowercase());
    v.dedup_by(|a, b| a.0 == b.0);
    v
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
    v
}

fn rice_files() -> Vec<std::path::PathBuf> {
    let mut v = vec![];
    for d in ["Downloads", "Desktop", ""] {
        let dir = config::home().join(d);
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "toml") && std::fs::read_to_string(&p).is_ok_and(|s| s.contains("[look]")) { v.push(p); }
            }
        }
    }
    v
}

fn main() -> Result<(), slint::PlatformError> {
    let shell = Shell::new("Flakes Settings", "org.nanoos.FlakesSettings", "preferences-desktop-theme")?;
    shell.set_footer(&format!("Flakes {}", env!("CARGO_PKG_VERSION")));
    let app = Rc::new(App { shell, cfg: RefCell::new(Config::load()) });
    app.build();
    let args: Vec<String> = std::env::args().collect();
    let page = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| "Look".into());
    app.shell.show_page(&page);
    app.shell.run()
}
