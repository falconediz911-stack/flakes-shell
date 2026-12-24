//! flakes-install: sets Flakes up for Hyprland, in a terminal GUI.
//!
//!   flakes-install               the guided setup
//!   flakes-install --setup-user  this user's Flakes config only, no questions
//!                                (the first login into "Hyprland (Flakes)")
//!   flakes-install --update-user the keybinds of an updated Flakes (every
//!                                later login)
//!   flakes-install --system      the system part only: login entry and lock
//!                                screen password check (asks for root)
//!   flakes-install --uninstall   takes the Flakes setup away again

mod carry;
#[path = "../../shell/src/config.rs"]
#[allow(dead_code)]
mod config;
#[path = "../../shell/src/distro.rs"]
#[allow(dead_code)]
mod distro;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Gauge, Paragraph, Wrap};
use ratatui::Frame;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const ICE: Color = Color::Rgb(124, 196, 255);
const VIOLET: Color = Color::Rgb(179, 156, 255);
const DIM: Color = Color::Rgb(140, 160, 185);
const GOOD: Color = Color::Rgb(126, 224, 168);
const BAD: Color = Color::Rgb(255, 107, 129);

const FLAKE: &[&str] = &[
    "        ❄        ",
    "    \\   |   /    ",
    "  ──  ❄ ❄ ❄  ──  ",
    "    /   |   \\    ",
    "        ❄        ",
];

fn home() -> PathBuf { config::home() }
/// ~/.config, or $XDG_CONFIG_HOME
fn dotconfig() -> PathBuf { config::config_dir().parent().map(Path::to_path_buf).unwrap_or_else(home) }
fn hypr() -> PathBuf { dotconfig().join("hypr") }

/// Where Flakes keeps its files: the package, or the source tree when testing.
fn data() -> PathBuf {
    if let Some(d) = config::data_dirs().into_iter().find(|d| d.join("hypr/init.lua").exists()) { return d; }
    // target/release/flakes-install → the source tree
    std::env::current_exe().ok().and_then(|e| e.ancestors().nth(3).map(|p| p.join("data"))).filter(|p| p.join("hypr/init.lua").exists())
        .unwrap_or_else(|| PathBuf::from("/usr/share/flakes"))
}

fn have(cmd: &str) -> bool {
    std::env::var("PATH").unwrap_or_default().split(':').any(|d| Path::new(d).join(cmd).is_file())
}

fn out(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

// ------------------------------------------------------------ what we find

/// The first Hyprland with the Lua config, which Flakes is made of.
const HYPRLAND: (u32, u32) = (0, 55);

struct Found {
    distro: distro::Distro,
    hyprland: Option<String>,
    flakes: bool,
    monolith: bool,
    hypr_lua: bool,
    pictures: usize,
    videos: usize,
    configured: bool,
}

fn look() -> Found {
    // some versions do not even say it without XDG_RUNTIME_DIR
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let hyprland = out("env", &[&format!("XDG_RUNTIME_DIR={rt}"), "Hyprland", "--version"]).and_then(|s| s.lines().next().map(|l| l.split(" built").next().unwrap_or(l).to_string()));
    let (mut pictures, mut videos) = (0, 0);
    let dir = home().join("Pictures/Wallpapers");
    fn walk(d: &Path, depth: u32, p: &mut usize, v: &mut usize) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() { if depth > 0 { walk(&path, depth - 1, p, v); } continue; }
            let ext = path.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ["jpg", "jpeg", "png", "webp"].contains(&ext.as_str()) { *p += 1; }
            if ["mp4", "webm", "mkv", "mov", "gif"].contains(&ext.as_str()) { *v += 1; }
        }
    }
    walk(&dir, 2, &mut pictures, &mut videos);
    Found {
        distro: distro::this(),
        hyprland,
        flakes: have("flakes") && have("flakes-wall"),
        monolith: hypr().join("monolith/init.lua").exists() || home().join(".local/share/monolith").exists(),
        hypr_lua: hypr().join("hyprland.lua").exists(),
        pictures,
        videos,
        configured: hypr().join("flakes.lua").exists(),
    }
}

/// The preset to start with: the logo and colours of this distribution.
fn first_preset(d: &distro::Distro) -> usize {
    let wanted = if d.id == "nanoos" { "Frost" } else { "Home" };
    config::all_presets().iter().position(|p| p.name == wanted).unwrap_or(0)
}

// ------------------------------------------------------------ choices and steps

struct Opts {
    use_mine: bool,
    copy_monolith: bool,
    hide_plain: bool,
    login_theme: bool,
    monolith_entry: bool,
    preset: usize,
}

#[derive(Clone)]
enum Step { Backup, InitLua, CopyMonolith, Carry, FlakesLua, Config, System, HidePlain, LoginTheme, MonolithEntry }

impl Step {
    fn title(&self) -> &'static str {
        match self {
            Step::Backup => "Back up ~/.config/hypr",
            Step::InitLua => "Flakes keybinds and autostart",
            Step::CopyMonolith => "Your monitors, keyboard and cursor",
            Step::Carry => "Your keyboard and monitors",
            Step::FlakesLua => "The Flakes Hyprland config",
            Step::Config => "Your look",
            Step::System => "Login entry and the lock screen's password check",
            Step::HidePlain => "Hide the plain Hyprland login entries",
            Step::LoginTheme => "NanoOS login screen",
            Step::MonolithEntry => "\"Hyprland (Monolith)\" login entry",
        }
    }
    fn root(&self) -> bool { matches!(self, Step::System | Step::HidePlain | Step::LoginTheme | Step::MonolithEntry) }
}

fn steps(o: &Opts, f: &Found) -> Vec<Step> {
    let mut v = vec![Step::Backup, Step::InitLua];
    if o.copy_monolith && f.monolith { v.push(Step::CopyMonolith); }
    // a hyprland.lua of yours has them
    else if !(o.use_mine && f.hypr_lua) { v.push(Step::Carry); }
    v.extend([Step::FlakesLua, Step::Config]);
    // without a package, flakes-install puts the system files in place itself
    if needs_system() { v.push(Step::System); }
    // on NixOS, /usr and the login screen are the system configuration's
    if !config::nixos() {
        if o.hide_plain && pacman() { v.push(Step::HidePlain); }
        if o.login_theme && f.distro.id == "nanoos" { v.push(Step::LoginTheme); }
        if o.monolith_entry && f.monolith { v.push(Step::MonolithEntry); }
    }
    v
}

/// flakes-session next to this program (~/.local/bin), else on the PATH.
fn session_exec() -> String {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("flakes-session"))).filter(|p| p.exists())
        .map(|p| p.display().to_string()).unwrap_or_else(|| "flakes-session".into())
}

fn session_text() -> String {
    format!("[Desktop Entry]\nName=Hyprland (Flakes)\nComment=Hyprland with Flakes (installed by flakes-install)\nExec={}\nType=Application\nDesktopNames=Hyprland\nKeywords=tiling;wayland;compositor;flakes;\n", session_exec())
}

/// Login screens look here; /usr is read-only on Fedora Atomic, Bazzite,
/// SteamOS and openSUSE's immutable ones, /usr/local is not.
const SESSIONS: [&str; 2] = ["/usr/share/wayland-sessions", "/usr/local/share/wayland-sessions"];

fn needs_system() -> bool {
    // NixOS: programs.flakes.enable in the NixOS module does this part
    if config::nixos() { return false; }
    let entry = |d: &str| std::fs::read_to_string(Path::new(d).join("hyprland-flakes.desktop")).unwrap_or_default();
    // a package ships them; else they must match this install
    !SESSIONS.iter().map(|d| entry(d)).any(|e| e.contains("Exec=flakes-session") || e == session_text())
        || !Path::new("/etc/pam.d/flakes-lock").exists()
}

fn pacman() -> bool { Path::new("/usr/share/libalpm/hooks").is_dir() && have("pacman") }

/// The lock screen asks what the login on a console asks, or what this
/// distribution calls its shared password check.
fn pam_text(there: impl Fn(&str) -> bool) -> String {
    let base = ["login", "system-auth", "common-auth", "base-auth"].into_iter().find(|s| there(s)).unwrap_or("login");
    // Debian and openSUSE split it in two
    let account = if base == "common-auth" { "common-account" } else if base == "base-auth" { "base-account" } else { base };
    format!("#%PAM-1.0\n# Flakes lock screen: the same password check as logging in.\nauth include {base}\naccount include {account}\n")
}

fn pam_has(service: &str) -> bool { ["/etc/pam.d", "/usr/lib/pam.d", "/usr/etc/pam.d"].iter().any(|d| Path::new(d).join(service).exists()) }

/// What becomes root here: nothing (it is), sudo, doas or systemd's run0.
fn root_with() -> Option<Vec<&'static str>> {
    if out("id", &["-u"]).is_some_and(|u| u.trim() == "0") { return Some(vec![]); }
    ["sudo", "doas", "run0"].into_iter().find(|c| have(c)).map(|c| vec![c])
}

fn sudo(script: &str) -> Result<(), String> {
    let Some(mut cmd) = root_with() else { return Err("there is no sudo, doas or run0".into()) };
    let with = cmd.first().copied().unwrap_or("sh");
    cmd.extend(["sh", "-c", script]);
    let ok = Command::new(cmd[0]).args(&cmd[1..]).stdin(if with == "sudo" { Stdio::null() } else { Stdio::inherit() }).status().map_err(|e| e.to_string())?.success();
    if ok { Ok(()) } else { Err(format!("{with} failed")) }
}

/// What Flakes does itself: another bar, notification service or wallpaper
/// program from your config would run next to it.
const OTHERS: &[&str] = &["waybar", "hyprpanel", "ags", "quickshell", "qs", "eww", "nwg-panel", "nwg-dock-hyprland", "ironbar", "ashell", "caelestia",
    "swaync", "mako", "dunst", "fnott", "hyprpaper", "swww", "swww-daemon", "awww", "awww-daemon", "swaybg", "wpaperd", "mpvpaper"];

/// The one of them that this line starts, if that is all the line does.
fn starts_another(line: &str) -> Option<&str> {
    let t = line.trim().trim_end_matches(';');
    let alone = t.starts_with("hl.exec_cmd(") && t.ends_with(')') || t.starts_with("hl.on(") && t.contains("hyprland.start") && t.ends_with("end)");
    if !alone || t.matches("exec_cmd(").count() != 1 { return None; }
    let cmd = t.split("exec_cmd(").nth(1)?.split(['"', '\'']).nth(1)?;
    // "uwsm app -- waybar", "/usr/bin/waybar -c ..."
    let bin = cmd.split_whitespace().find(|w| !["uwsm", "app", "uwsm-app", "--", "exec"].contains(w))?.rsplit('/').next()?;
    OTHERS.iter().any(|o| *o == bin).then_some(bin)
}

/// Your hyprland.lua with Flakes instead of another shell, and what it no
/// longer starts.
fn flakes_from_mine(text: &str) -> (String, Vec<String>) {
    let mut outl = vec!["-- The Flakes session: your hyprland.lua, with Flakes.".to_string(),
                        "-- Written by flakes-install (run it again to refresh it from hyprland.lua).".to_string()];
    let mut left_out: Vec<String> = vec![];
    let mut placed = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with("require(\"monolith") || t.starts_with("require('monolith") || t.starts_with("pcall(require, \"monolith") {
            if !placed { outl.push("require(\"flakes/init\")".into()); placed = true; }
            continue;
        }
        if let Some(o) = starts_another(l) {
            if !left_out.iter().any(|x| x == o) { left_out.push(o.into()); }
            outl.push(format!("{}-- Flakes does this: {t}", &l[..l.len() - l.trim_start().len()]));
            continue;
        }
        outl.push(l.to_string());
    }
    if !placed { outl.push("require(\"flakes/init\")".into()); }
    (outl.join("\n") + "\n", left_out)
}

/// Writes `text` as a normal file of yours. (Copying a file from the Nix
/// store would keep its read-only mode, and the next update would fail.)
fn put(to: &Path, text: &str) -> Result<(), String> {
    let _ = std::fs::remove_file(to);
    std::fs::write(to, text).map_err(|e| format!("{}: {e}", to.display()))
}

fn run_step(s: &Step, o: &Opts) -> Result<String, String> {
    let d = data();
    match s {
        Step::Backup => {
            let src = hypr();
            if !src.exists() { return Ok("nothing to back up".into()); }
            let mut dst = dotconfig().join("hypr.before-flakes");
            if dst.exists() {
                let stamp = out("date", &["+%Y%m%d-%H%M%S"]).unwrap_or_default();
                dst = dotconfig().join(format!("hypr.before-flakes-{}", stamp.trim()));
            }
            let ok = Command::new("cp").arg("-a").arg(&src).arg(&dst).status().is_ok_and(|s| s.success());
            if ok { Ok(format!("{}", dst.display())) } else { Err("could not copy".into()) }
        }
        Step::InitLua => {
            let dir = hypr().join("flakes");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let text = std::fs::read_to_string(d.join("hypr/init.lua")).map_err(|e| format!("{}: {e}", d.join("hypr/init.lua").display()))?;
            put(&dir.join("init.lua"), &text)?;
            let mine = dir.join("my-keys.lua");
            if !mine.exists() {
                let _ = std::fs::write(&mine, "-- Your own Flakes keys and settings (Flakes never changes this file), e.g.\n-- hl.bind(\"SUPER + G\", hl.dsp.exec_cmd(\"steam\"))\n");
            }
            Ok("~/.config/hypr/flakes/init.lua".into())
        }
        Step::CopyMonolith => {
            let mut n = 0;
            for f in ["monitors", "input", "cursor", "borders"] {
                let src = hypr().join(format!("monolith/{f}.lua"));
                if let Ok(t) = std::fs::read_to_string(&src) {
                    let t: String = t.lines().filter(|l| !l.starts_with("-- monolith") && !l.contains("Changes here are replaced")).collect::<Vec<_>>().join("\n");
                    let _ = std::fs::write(hypr().join(format!("flakes/{f}.lua")), format!("-- Copied from Monolith by flakes-install.\n{t}\n"));
                    n += 1;
                }
            }
            Ok(format!("{n} files"))
        }
        Step::Carry => {
            let mut said = vec![];
            let mut write = |name: &str, text: Option<String>, what: String| if let Some(t) = text {
                let file = hypr().join("flakes").join(name);
                // yours by now
                if !file.exists() && put(&file, &t).is_ok() { said.push(what); }
            };
            let k = carry::keyboard(&home(), &dotconfig());
            write("input.lua", k.as_ref().map(carry::keyboard_lua), k.map(|k| k.layout).unwrap_or_default());
            write("monitors.lua", carry::monitors(&home(), &dotconfig()), "monitors".into());
            Ok(if said.is_empty() { "as they are".into() } else { said.join(", ") })
        }
        Step::FlakesLua => {
            let mine = if o.use_mine { std::fs::read_to_string(hypr().join("hyprland.lua")).ok().map(|t| flakes_from_mine(&t)) } else { None };
            let (text, left_out) = match mine { Some(m) => m, None => (std::fs::read_to_string(d.join("hypr/base.lua")).map_err(|e| e.to_string())?, vec![]) };
            put(&hypr().join("flakes.lua"), &text)?;
            Ok(if left_out.is_empty() { "~/.config/hypr/flakes.lua".into() } else { format!("your hyprland.lua, without {}", left_out.join(", ")) })
        }
        Step::Config => {
            let presets = config::all_presets();
            // nothing of yours to respect: the windows get the look too
            let fresh = !config::config_path().exists() && !(o.use_mine && hypr().join("hyprland.lua").exists());
            let mut cfg = config::Config::load();
            cfg.windows.manage |= fresh;
            if let Some(p) = presets.get(o.preset) { cfg.apply_preset(p); }
            if cfg.wallpaper.current.is_empty() { cfg.wallpaper.current = "live:snow".into(); }
            cfg.save();
            Ok(cfg.preset.clone())
        }
        Step::System => {
            let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
            let f = |p: &str| q(&d.join(p).display().to_string());
            let mut script = format!(
                "set -e; D={}; [ -w /usr/share ] || D={}; mkdir -p \"$D\" /etc/pam.d /etc/flakes; \
                 printf %s {} > \"$D/hyprland-flakes.desktop\"; printf %s {} > /etc/pam.d/flakes-lock; \
                 chmod 644 \"$D/hyprland-flakes.desktop\" /etc/pam.d/flakes-lock; touch /etc/flakes/installed-by-flakes-install",
                SESSIONS[0], SESSIONS[1], q(&session_text()), q(&pam_text(pam_has)));
            // keeps the plain Hyprland entries hidden after updates, if you want that
            if pacman() {
                script += &format!("; install -Dm755 {} /usr/lib/flakes/hide-sessions; install -Dm644 {} /usr/share/libalpm/hooks/90-flakes-hide-hyprland.hook",
                    f("bin/hide-sessions"), f("hooks/90-flakes-hide-hyprland.hook"));
            }
            sudo(&script).map(|_| "\"Hyprland (Flakes)\" on the login screen".into())
        }
        Step::HidePlain => sudo("mkdir -p /etc/flakes && touch /etc/flakes/hide-hyprland && /usr/lib/flakes/hide-sessions").map(|_| "done".into()),
        Step::LoginTheme => sudo("mkdir -p /etc/sddm.conf.d && printf '# Flakes: the NanoOS login screen (flakes-install)\\n[Theme]\\nCurrent=breeze\\nCursorTheme=breeze_cursors\\n' > /etc/sddm.conf.d/20-flakes.conf \
              && if [ -f /usr/share/wallpapers/NanoOS-Frost/contents/images/3840x2160.jpg ] && ! grep -q NanoOS /usr/share/sddm/themes/breeze/theme.conf.user 2>/dev/null; then printf '[General]\\ntype=image\\nbackground=/usr/share/wallpapers/NanoOS-Frost/contents/images/3840x2160.jpg\\n' > /usr/share/sddm/themes/breeze/theme.conf.user; fi")
            .map(|_| "Breeze with the NanoOS look".into()),
        Step::MonolithEntry => sudo("printf '[Desktop Entry]\\nName=Hyprland (Monolith)\\nComment=Hyprland with Monolith (written by flakes-install)\\nExec=start-hyprland\\nType=Application\\nDesktopNames=Hyprland\\n' > /usr/share/wayland-sessions/hyprland-monolith.desktop")
            .map(|_| "added".into()),
    }
}

// ------------------------------------------------------------ the GUI

#[derive(PartialEq)]
enum Screen { Welcome, Options, Summary, Work, Done }

struct App {
    screen: Screen,
    found: Found,
    opts: Opts,
    cursor: usize,
    plan: Vec<Step>,
    results: Vec<Option<Result<String, String>>>,
    current: usize,
    started: Instant,
    quit: bool,
}

fn header(f: &mut Frame, area: Rect, t: f32) {
    let colors = [ICE, VIOLET, ICE, VIOLET, ICE];
    let lines: Vec<Line> = FLAKE.iter().enumerate().map(|(i, l)| {
        // a slow shimmer down the snowflake
        let on = ((t * 2.0) as usize + i) % 5 == 0;
        Line::from(Span::styled(*l, Style::default().fg(if on { Color::White } else { colors[i] }).add_modifier(Modifier::BOLD)))
    }).chain([
        Line::from(""),
        Line::from(vec![Span::styled("Flakes", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)), Span::styled("  a shell for Hyprland", Style::default().fg(DIM))]),
    ]).collect();
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), area);
}

fn panel(title: &str) -> Block<'_> {
    Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::default().fg(Color::Rgb(60, 80, 110)))
        .title(Span::styled(format!(" {title} "), Style::default().fg(ICE).add_modifier(Modifier::BOLD)))
}

fn check(ok: bool, text: String, note: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(if ok { "  ✔ " } else { "  ✖ " }, Style::default().fg(if ok { GOOD } else { BAD }).add_modifier(Modifier::BOLD)),
        Span::raw(text),
        Span::styled(format!("  {note}"), Style::default().fg(DIM)),
    ])
}

fn keys(f: &mut Frame, area: Rect, text: &str) {
    f.render_widget(Paragraph::new(Line::from(Span::styled(text.to_string(), Style::default().fg(DIM)))).alignment(Alignment::Center), area);
}

#[derive(Clone, Copy, PartialEq)]
enum Opt { Preset, Mine, CopyMonolith, HidePlain, LoginTheme, MonolithEntry }

impl App {
    /// What there is to choose on this computer: which, label, on.
    fn options(&self) -> Vec<(Opt, String, bool)> {
        let f = &self.found;
        let presets = config::all_presets();
        let pname = presets.get(self.opts.preset).map(|p| format!("{}: {}", p.name, p.description)).unwrap_or_else(|| "Keep mine as it is".into());
        let mut v = vec![(Opt::Preset, format!("Preset  ◀ {pname} ▶"), true)];
        if f.hypr_lua { v.push((Opt::Mine, "Use my Hyprland settings (hyprland.lua)".into(), self.opts.use_mine)); }
        if f.monolith { v.push((Opt::CopyMonolith, "Copy my monitors, keyboard and cursor from Monolith".into(), self.opts.copy_monolith)); }
        // a pacman hook keeps them hidden; elsewhere an update would bring them back
        if pacman() { v.push((Opt::HidePlain, "Hide the plain \"Hyprland\" entries on the login screen".into(), self.opts.hide_plain)); }
        if f.distro.id == "nanoos" { v.push((Opt::LoginTheme, "NanoOS login screen theme".into(), self.opts.login_theme)); }
        if f.monolith && !config::nixos() { v.push((Opt::MonolithEntry, "Keep a \"Hyprland (Monolith)\" login entry".into(), self.opts.monolith_entry)); }
        v
    }

    fn toggle(&mut self, dir: i32) {
        // one more, after the last: yours
        let n = config::all_presets().len() + config::config_path().exists() as usize;
        let what = self.options().get(self.cursor).map(|x| x.0);
        let o = &mut self.opts;
        match what {
            Some(Opt::Preset) => o.preset = (o.preset as i32 + if dir == 0 { 1 } else { dir }).rem_euclid(n as i32) as usize,
            Some(Opt::Mine) => o.use_mine = !o.use_mine,
            Some(Opt::CopyMonolith) => o.copy_monolith = !o.copy_monolith,
            Some(Opt::HidePlain) => o.hide_plain = !o.hide_plain,
            Some(Opt::LoginTheme) => o.login_theme = !o.login_theme,
            Some(Opt::MonolithEntry) => o.monolith_entry = !o.monolith_entry,
            None => {}
        }
    }

    fn draw(&self, f: &mut Frame) {
        let t = self.started.elapsed().as_secs_f32();
        let outer = f.area();
        let area = Rect { x: outer.x + outer.width.saturating_sub(84) / 2, y: outer.y, width: outer.width.min(84), height: outer.height };
        let [top, body, foot] = Layout::vertical([Constraint::Length(8), Constraint::Min(8), Constraint::Length(2)]).areas(area);
        header(f, top, t);
        match self.screen {
            Screen::Welcome => {
                let fd = &self.found;
                let mut lines = vec![
                    Line::from(""),
                    check(true, fd.distro.name.clone(), &if fd.distro.like.is_empty() { String::new() } else { format!("based on {}", fd.distro.like.join(", ")) }),
                    check(new_enough(fd.hyprland.as_deref()), fd.hyprland.clone().unwrap_or_else(|| "Hyprland".into()),
                        if new_enough(fd.hyprland.as_deref()) { "" } else if fd.hyprland.is_some() { "Flakes needs 0.55 or newer: see the README for this system" } else { "install Hyprland 0.55 or newer first" }),
                    check(fd.flakes, "Flakes is installed".into(), if fd.flakes { "flakes, flakes-wall, flakes-lock" } else if config::nixos() { "programs.flakes.enable = true;" } else { "run ./install.sh" }),
                    check(true, format!("Your wallpapers: {} pictures, {} videos", fd.pictures, fd.videos), if fd.pictures + fd.videos > 0 { "next to the ones of Flakes" } else { "put some in ~/Pictures/Wallpapers" }),
                ];
                if fd.monolith { lines.push(check(true, "Monolith".into(), "it stays, with its own login entry")); }
                if fd.configured { lines.push(check(true, "Flakes is already set up".into(), "running this again refreshes it")); }
                if config::nixos() {
                    // what the module makes
                    let module = Path::new("/etc/pam.d/flakes-lock").exists();
                    lines.push(check(module, "NixOS".into(), if module { "the login entry and lock screen come from programs.flakes" } else { "add programs.flakes.enable = true; to your configuration" }));
                }
                lines.extend([Line::from(""), Line::from("  Flakes gets its own login entry, \"Hyprland (Flakes)\". Nothing of yours is"), Line::from("  removed, and ~/.config/hypr is backed up first.")]);
                f.render_widget(Paragraph::new(lines).block(panel("Welcome")).wrap(Wrap { trim: false }), body);
                keys(f, foot, "Enter  next      u  uninstall      q  quit");
            }
            Screen::Options => {
                let lines: Vec<Line> = self.options().into_iter().enumerate().map(|(i, (what, label, on))| {
                    let sel = i == self.cursor;
                    let mark = if what == Opt::Preset { "  ❄ " } else if on { "  ◉ " } else { "  ○ " };
                    let style = if sel { Style::default().fg(Color::White).add_modifier(Modifier::BOLD) } else { Style::default() };
                    Line::from(vec![Span::styled(if sel { "▌" } else { " " }, Style::default().fg(ICE)), Span::styled(mark, Style::default().fg(if on { ICE } else { DIM })), Span::styled(label, style)])
                }).collect();
                let mut all = vec![Line::from("")];
                for l in lines { all.push(l); all.push(Line::from("")); }
                f.render_widget(Paragraph::new(all).block(panel("Your setup")), body);
                keys(f, foot, "↑ ↓  choose      Space  on / off      ← →  preset      Enter  next      Esc  back");
            }
            Screen::Summary => {
                let plan = steps(&self.opts, &self.found);
                let mut lines = vec![Line::from(""), Line::from(Span::styled("  Flakes will:", Style::default().add_modifier(Modifier::BOLD)))];
                for s in &plan {
                    lines.push(Line::from(vec![Span::styled("    • ", Style::default().fg(ICE)), Span::raw(s.title()), Span::styled(if s.root() { "  (asks for your password)" } else { "" }, Style::default().fg(DIM))]));
                }
                lines.extend([Line::from(""), Line::from(Span::styled("  Your own Hyprland config and your wallpapers are not changed.", Style::default().fg(DIM)))]);
                f.render_widget(Paragraph::new(lines).block(panel("Ready")), body);
                keys(f, foot, "Enter  set it up      Esc  back");
            }
            Screen::Work | Screen::Done => {
                let [list, bar] = Layout::vertical([Constraint::Min(4), Constraint::Length(3)]).areas(body);
                let spin = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][(t * 12.0) as usize % 10];
                let lines: Vec<Line> = self.plan.iter().enumerate().map(|(i, s)| {
                    let (mark, color, note) = match &self.results[i] {
                        Some(Ok(n)) => ("✔", GOOD, n.clone()),
                        Some(Err(e)) => ("✖", BAD, e.clone()),
                        None if i == self.current && self.screen == Screen::Work => (spin, ICE, String::new()),
                        None => ("·", DIM, String::new()),
                    };
                    Line::from(vec![Span::styled(format!("  {mark} "), Style::default().fg(color).add_modifier(Modifier::BOLD)), Span::raw(s.title()), Span::styled(format!("  {note}"), Style::default().fg(DIM))])
                }).collect();
                let mut all = vec![Line::from("")];
                all.extend(lines);
                if self.screen == Screen::Done {
                    let failed = self.results.iter().any(|r| matches!(r, Some(Err(_))));
                    all.extend([Line::from(""), Line::from(Span::styled(if failed { "  Some steps failed; the rest is set up." } else { "  All set! ❄" }, Style::default().fg(if failed { BAD } else { GOOD }).add_modifier(Modifier::BOLD))),
                        Line::from("  Log out and pick \"Hyprland (Flakes)\" at the login screen."),
                        Line::from(Span::styled("  SUPER + Space opens apps, SUPER + U the settings, SUPER + W wallpapers.", Style::default().fg(DIM)))]);
                }
                f.render_widget(Paragraph::new(all).block(panel(if self.screen == Screen::Done { "Done" } else { "Setting up" })), list);
                let done = self.results.iter().filter(|r| r.is_some()).count();
                let ratio = if self.plan.is_empty() { 1.0 } else { done as f64 / self.plan.len() as f64 };
                f.render_widget(Gauge::default().block(Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::default().fg(Color::Rgb(60, 80, 110))))
                    .gauge_style(Style::default().fg(ICE).bg(Color::Rgb(20, 30, 48))).ratio(ratio).label(format!("{}%", (ratio * 100.0) as u32)), bar);
                keys(f, foot, if self.screen == Screen::Done { "q  quit" } else { "" });
            }
        }
    }
}

fn new_app() -> App {
    let found = look();
    let nix = config::nixos();
    let opts = Opts { use_mine: found.hypr_lua, copy_monolith: found.monolith, hide_plain: found.distro.id == "nanoos", login_theme: !nix, monolith_entry: found.monolith && !nix,
        preset: if config::config_path().exists() { config::all_presets().len() } else { first_preset(&found.distro) } };
    App { screen: Screen::Welcome, found, opts, cursor: 0, plan: vec![], results: vec![], current: 0, started: Instant::now(), quit: false }
}

fn interactive() -> std::io::Result<()> {
    let mut app = new_app();
    let mut term = ratatui::init();
    while !app.quit {
        term.draw(|f| app.draw(f))?;
        if app.screen == Screen::Work {
            if app.current >= app.plan.len() { app.screen = Screen::Done; continue; }
            let step = app.plan[app.current].clone();
            if step.root() && !app.plan[..app.current].iter().any(Step::root) {
                // sudo asks for the password in the plain terminal
                ratatui::restore();
                let with = root_with();
                let ok = match with.as_deref() {
                    Some([]) => true,
                    Some(["sudo"]) => {
                        println!("\n  Flakes needs your password for the login screen parts:");
                        Command::new("sudo").arg("-v").status().is_ok_and(|s| s.success())
                    }
                    // they ask each time: out here, where you can see it
                    Some(_) => {
                        for i in app.current..app.plan.len() {
                            let s = app.plan[i].clone();
                            if s.root() { println!("\n  {}:", s.title()); app.results[i] = Some(run_step(&s, &app.opts)); }
                        }
                        true
                    }
                    None => false,
                };
                term = ratatui::init();
                if !ok {
                    for i in app.current..app.plan.len() { if app.plan[i].root() { app.results[i] = Some(Err("needs your password".into())); } }
                }
            }
            if app.results[app.current].is_none() {
                std::thread::sleep(Duration::from_millis(180));
                app.results[app.current] = Some(run_step(&step, &app.opts));
            }
            app.current += 1;
            continue;
        }
        if !event::poll(Duration::from_millis(80))? { continue; }
        let Event::Key(k) = event::read()? else { continue };
        if k.kind != KeyEventKind::Press { continue; }
        match (&app.screen, k.code) {
            (_, KeyCode::Char('q')) if app.screen != Screen::Work => app.quit = true,
            (Screen::Welcome, KeyCode::Enter) => app.screen = Screen::Options,
            (Screen::Welcome, KeyCode::Char('u')) => { ratatui::restore(); return uninstall(); }
            (Screen::Options, KeyCode::Up) => app.cursor = app.cursor.saturating_sub(1),
            (Screen::Options, KeyCode::Down) => app.cursor = (app.cursor + 1).min(app.options().len() - 1),
            (Screen::Options, KeyCode::Char(' ')) => app.toggle(0),
            (Screen::Options, KeyCode::Left) if app.cursor == 0 => app.toggle(-1),
            (Screen::Options, KeyCode::Right) if app.cursor == 0 => app.toggle(1),
            (Screen::Options, KeyCode::Enter) => app.screen = Screen::Summary,
            (Screen::Options, KeyCode::Esc) => app.screen = Screen::Welcome,
            (Screen::Summary, KeyCode::Esc) => app.screen = Screen::Options,
            (Screen::Summary, KeyCode::Enter) => {
                app.plan = steps(&app.opts, &app.found);
                app.results = vec![None; app.plan.len()];
                app.current = 0;
                app.screen = Screen::Work;
            }
            (Screen::Done, KeyCode::Enter) | (Screen::Done, KeyCode::Esc) => app.quit = true,
            _ => {}
        }
    }
    ratatui::restore();
    Ok(())
}

fn setup_user() -> std::io::Result<()> {
    let f = look();
    let o = Opts { use_mine: f.hypr_lua, copy_monolith: f.monolith, hide_plain: false, login_theme: false, monolith_entry: false, preset: first_preset(&f.distro) };
    for s in steps(&o, &f).into_iter().filter(|s| !s.root()) {
        if matches!(s, Step::Config) && config::config_path().exists() { continue; }
        match run_step(&s, &o) { Ok(n) => println!("✔ {} {n}", s.title()), Err(e) => eprintln!("✖ {}: {e}", s.title()) }
    }
    Ok(())
}

fn system() -> std::io::Result<()> {
    if config::nixos() { println!("On NixOS this part is programs.flakes.enable = true; in your configuration."); return Ok(()); }
    match run_step(&Step::System, &new_app().opts) {
        Ok(n) => { println!("✔ {}: {n}", Step::System.title()); Ok(()) }
        Err(e) => Err(std::io::Error::other(e)),
    }
}

/// Is this Hyprland ("Hyprland 0.57.2") one that Flakes can run on?
fn new_enough(version: Option<&str>) -> bool {
    let Some(v) = version.and_then(|v| v.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit()))) else { return false };
    let mut n = v.split(|c: char| !c.is_ascii_digit()).map(|x| x.parse::<u32>().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0)) >= HYPRLAND
}

/// Every later login: the keybinds of the Flakes that is installed now, if
/// they changed (my-keys.lua is yours and stays).
fn update_user() -> std::io::Result<()> {
    let to = hypr().join("flakes/init.lua");
    if !hypr().join("flakes.lua").exists() { return Ok(()); }
    let Ok(new) = std::fs::read_to_string(data().join("hypr/init.lua")) else { return Ok(()) };
    if std::fs::read_to_string(&to).is_ok_and(|old| old == new) { return Ok(()); }
    match put(&to, &new) { Ok(()) => println!("✔ new keybinds: {}", to.display()), Err(e) => eprintln!("✖ {e}") }
    Ok(())
}

fn uninstall() -> std::io::Result<()> {
    println!("Taking the Flakes setup away (your settings in ~/.config/flakes stay).");
    let _ = std::fs::remove_file(hypr().join("flakes.lua"));
    let _ = std::fs::remove_file(hypr().join("flakes/init.lua"));
    println!("✔ removed ~/.config/hypr/flakes.lua and flakes/init.lua (flakes/my-keys.lua stays)");
    match sudo("rm -f /etc/flakes/hide-hyprland /etc/sddm.conf.d/20-flakes.conf; [ -x /usr/lib/flakes/hide-sessions ] && /usr/lib/flakes/hide-sessions --undo; \
                if grep -q flakes-install /usr/share/wayland-sessions/hyprland-monolith.desktop 2>/dev/null; then rm -f /usr/share/wayland-sessions/hyprland-monolith.desktop; fi; \
                if [ -e /etc/flakes/installed-by-flakes-install ]; then rm -f /usr/share/wayland-sessions/hyprland-flakes.desktop /usr/local/share/wayland-sessions/hyprland-flakes.desktop /etc/pam.d/flakes-lock /usr/lib/flakes/hide-sessions /usr/share/libalpm/hooks/90-flakes-hide-hyprland.hook /etc/flakes/installed-by-flakes-install; rmdir /usr/lib/flakes /etc/flakes 2>/dev/null; fi; true") {
        Ok(()) => println!("✔ the login screen is back as it was"),
        Err(e) => eprintln!("✖ login screen: {e}"),
    }
    Ok(())
}

/// Prints one screen as text (for checking the layout without a terminal).
fn preview(which: &str) {
    use ratatui::backend::TestBackend;
    let mut app = new_app();
    app.screen = match which { "options" => Screen::Options, "summary" => Screen::Summary, "done" => Screen::Done, _ => Screen::Welcome };
    if app.screen == Screen::Done {
        app.plan = steps(&app.opts, &app.found);
        app.results = app.plan.iter().map(|s| Some(Ok(if s.root() { "done".to_string() } else { "ok".to_string() }))).collect();
    }
    let mut t = ratatui::Terminal::new(TestBackend::new(96, 32)).expect("terminal");
    let _ = t.draw(|f| app.draw(f));
    let buf = t.backend().buffer().clone();
    for y in 0..buf.area.height {
        let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect();
        println!("{}", line.trim_end());
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.first().map(String::as_str) {
        Some("--setup-user") => setup_user(),
        Some("--system") => system(),
        Some("--update-user") => update_user(),
        Some("--uninstall") => uninstall(),
        Some("--preview") => { preview(a.get(1).map(String::as_str).unwrap_or("welcome")); Ok(()) }
        Some("-h") | Some("--help") => { println!("flakes-install [--setup-user | --update-user | --system | --uninstall]"); Ok(()) }
        _ => interactive(),
    };
    if let Err(e) = r { eprintln!("flakes-install: {e}"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn swaps_monolith_for_flakes() {
        let t = "hl.config({})\nrequire(\"hyprland-gui\")\nrequire(\"monolith/init\")\n";
        let (o, left_out) = super::flakes_from_mine(t);
        assert!(o.contains("require(\"flakes/init\")") && !o.contains("monolith/init") && o.contains("hyprland-gui"));
        assert!(left_out.is_empty());
        assert!(super::flakes_from_mine("hl.config({})\n").0.ends_with("require(\"flakes/init\")\n"));
    }
    #[test]
    fn no_second_bar() {
        let t = "hl.on(\"hyprland.start\", function()\n  hl.exec_cmd(\"waybar -c ~/bar.json\")\n  hl.exec_cmd('uwsm app -- /usr/bin/mako')\n  hl.exec_cmd(\"steam -silent\")\nend)\nhl.on(\"hyprland.start\", function() hl.exec_cmd(\"hyprpaper\") end)\nhl.bind(\"SUPER + B\", hl.dsp.exec_cmd(\"waybar\"))\n";
        let (o, left_out) = super::flakes_from_mine(t);
        assert_eq!(left_out, ["waybar", "mako", "hyprpaper"]);
        assert!(o.contains("\n  -- Flakes does this: hl.exec_cmd(\"waybar -c ~/bar.json\")\n") && o.contains("\n  hl.exec_cmd(\"steam -silent\")\nend)\n"));
        assert!(o.contains("\n-- Flakes does this: hl.on(") && o.contains("\nhl.bind(\"SUPER + B\""));
    }
    #[test]
    fn every_distribution_starts_with_its_own_look() {
        let name = |os: &str| super::config::all_presets()[super::first_preset(&super::distro::parse(os))].name.clone();
        assert_eq!((name("ID=cachyos\nID_LIKE=arch").as_str(), name("ID=nanoos").as_str()), ("Home", "Frost"));
    }
    #[test]
    fn hyprland_versions() {
        for (v, ok) in [("Hyprland 0.57.2", true), ("Hyprland 0.55.0", true), ("Hyprland v1.0", false), ("Hyprland 1.2.0", true), ("Hyprland 0.54.3", false), ("0.9", false), ("Hyprland", false)] {
            assert_eq!(super::new_enough(Some(v)), ok, "{v}");
        }
        assert!(!super::new_enough(None));
    }
    #[test]
    fn password_services() {
        assert!(super::pam_text(|_| true).contains("auth include login\naccount include login\n"));
        // a Debian without the login service, Alpine, and nothing at all
        assert!(super::pam_text(|s| s == "common-auth").contains("auth include common-auth\naccount include common-account\n"));
        assert!(super::pam_text(|s| s == "base-auth").contains("account include base-account\n"));
        assert!(super::pam_text(|_| false).contains("auth include login\n"));
    }
}
