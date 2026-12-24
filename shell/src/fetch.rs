//! Fastfetch looks. Flakes writes ~/.config/fastfetch/config.jsonc from a
//! preset (in your Flakes colours if you like: then it is written again when
//! they change). The config that was there before is kept next to it, and
//! "Your own" puts it back.

use crate::config::{config_dir, home, in_nix_store, real, FetchCfg};
use crate::theme::{Palette, Rgb};
use serde_json::{json, Value};
use std::path::PathBuf;

/// id, name, what it looks like
pub const PRESETS: &[(&str, &str, &str)] = &[
    ("flakes", "Flakes", "A list on a line, with icons"),
    ("box", "Box", "A full frame, values on the right"),
    ("pfetch", "pfetch", "Small logo, seven short lines"),
    ("arch", "Arch", "The big Arch logo and the classic list"),
    ("neofetch", "Neofetch", "Everything, like neofetch"),
    ("minimal", "Minimal", "No logo, icons and values"),
    ("tree", "Tree", "Software and hardware in branches"),
    ("bars", "Bars", "CPU, memory and disk as bars"),
    ("snow", "Snowflake", "The Flakes snowflake and a short list"),
];

/// "" is the preset's own logo
pub const LOGOS: &[(&str, &str)] = &[
    ("", "The preset's"), ("nanoos", "NanoOS"), ("distro", "Your distro"), ("small", "Small"),
    ("arch", "Arch"), ("flake", "Snowflake"), ("banner", "FLAKES"), ("none", "None"),
];

/// The first line of every file Flakes writes.
pub const MARK: &str = "// Flakes:";

fn esc(c: Rgb) -> String { let c = c.color(); format!("\u{1b}[38;2;{};{};{}m", c.red(), c.green(), c.blue()) }
fn hex(c: Rgb) -> String { c.to_hex() }
const RESET: &str = "\u{1b}[0m";

/// The NanoOS logo of the installed NanoOS theme, else your own copy.
pub fn nanoos_logo() -> Option<PathBuf> {
    let theme = std::fs::read_to_string("/etc/nanoos/theme").ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && !t.contains('/'));
    let themed = theme.map(|t| PathBuf::from(format!("/usr/share/nanoos-system/branding/{t}/fastfetch-N.txt")));
    themed.into_iter().chain([home().join(".local/share/fastfetch/logos/nanoos.txt")]).find(|p| p.is_file())
}

/// The Flakes snowflake, in Braille dots: six arms in $1, the middle in $2.
const FLAKE: &str = concat!(
    "              $1⣴⡄\n",
    "             $1⠳⣿⡷⠃\n",
    "           $1⠰⣦⣄⣿⣇⣤⡶\n",
    "   $1⢀⡀ ⢀⡀     ⠉⣿⡏⠁     ⣀  ⣀\n",
    " $1⠘⠿⣾⣇⡀⢸⡇ ⢰⡎⠛⢶⣄⣿⣇⣴⠞⠋⣶  ⣿ ⣀⣿⡾⠟\n",
    "  $1⠛⠉⠉⣻⣿⣧⣀⢸⡇  $2⠈⣿⡏   $1⣿⢀⣠⣿⣿⡋⠉⠙⠃\n",
    "   $1⠰⠟⠉ ⠈⣙$2⣿⣷⣄⡀⣠⣿⣧⡀⣀⣴⣿$1⣟⡉ ⠈⠙⠷\n",
    "      $1⠶⠟⠋  $2⠉⣿⠷⠙⠱⢿⡏⠁ ⠈$1⠛⠷⠆\n",
    "      $1⠛⠷⣦$2⣀⣀⣤⡿⣟⣴⣜⡿⣧⣄⣀⣠$1⡶⠟⠃\n",
    "   $1⠘⠷⣤⣀⣠⣴⢿$2⡟⠁ ⠈⣿⡏  ⠙⣿$1⢷⣤⣀⣠⡴⠟\n",
    "  $1⠶⣤⣤⡾⢿⡏ ⢸⡇ $2⢀⣠⣿⣧⣀  $1⣿ ⠈⣿⠿⣦⣤⡴⠆\n",
    " $1⠰⠿⢻⡇ ⢸⡇ ⠘⠣⠶⠛⠁⣿⡇⠙⠳⠦⠛  ⣿  ⣿⠻⠷\n",
    "            $1⣀⣤⣿⣧⣄⡀\n",
    "           $1⠘⠋⠁⣿⡇⠉⠛\n",
    "             $1⠞⣿⡟⠆\n",
    "              $1⠙⠁",
);

/// FLAKES in big letters (the Box look puts it on top of its frame).
const BANNER: &str = concat!(
    "$1███████╗██╗      █████╗ ██╗  ██╗███████╗███████╗\n",
    "$1██╔════╝██║     ██╔══██╗██║ ██╔╝██╔════╝██╔════╝\n",
    "$1█████╗  ██║     ███████║█████╔╝ █████╗  ███████╗\n",
    "$2██╔══╝  ██║     ██╔══██║██╔═██╗ ██╔══╝  ╚════██║\n",
    "$2██║     ███████╗██║  ██║██║  ██╗███████╗███████║\n",
    "$2╚═╝     ╚══════╝╚═╝  ╚═╝╚═╝  ╚═╝╚══════╝╚══════╝",
);

/// The Box: this many columns from one side of the frame to the other.
const BOX: usize = 67;

/// Colours a preset uses: its own, or Flakes' (from the wallpaper).
struct Ink { a: Rgb, b: Rgb, text: Rgb, dim: Rgb, ours: bool }

fn ink(preset: &str, cfg: &FetchCfg, p: &Palette) -> Ink {
    if cfg.colors {
        return Ink { a: p.accent, b: p.accent2, text: p.text, dim: p.subtext, ours: true };
    }
    let h = |s: &str| Rgb::hex(s).unwrap_or(Rgb(1.0, 1.0, 1.0));
    let (a, b) = match preset {
        "arch" => ("#1793d1", "#7fd3ff"),
        "pfetch" | "neofetch" => ("#5fafff", "#87d7ff"),
        "minimal" | "bars" => ("#a6e3a1", "#89dceb"),
        "tree" => ("#f9a8d4", "#c4b5fd"),
        // the Flakes ice
        _ => ("#7cc4ff", "#b39cff"),
    };
    Ink { a: h(a), b: h(b), text: h("#e8f1ff"), dim: h("#9fb3c8"), ours: false }
}

fn logo(kind: &str, ink: &Ink, nanoos: Option<&PathBuf>, top: bool) -> Value {
    let pad = json!({ "top": 1, "left": if top { 2 } else { 1 }, "right": 3 });
    let mut v = logo_of(kind, ink, nanoos, pad);
    // the Box is wide: its logo goes on top
    if top && kind != "none" { v["position"] = json!("top"); }
    v
}

fn logo_of(kind: &str, ink: &Ink, nanoos: Option<&PathBuf>, pad: Value) -> Value {
    match kind {
        "none" => json!({ "type": "none" }),
        "small" => match crate::logo::fastfetch_logo(&crate::distro::this(), true) {
            Some(name) => json!({ "type": "builtin", "source": name, "padding": pad }),
            None => json!({ "type": "small", "padding": pad }),
        },
        "arch" => json!({ "source": "arch", "padding": pad, "color": if ink.ours { json!({ "1": hex(ink.a), "2": hex(ink.b) }) } else { json!({}) } }),
        "flake" => json!({ "type": "data", "source": FLAKE, "padding": { "top": 1, "left": 1, "right": 4 }, "color": { "1": hex(ink.a), "2": hex(ink.b) } }),
        // in the middle of the Box's frame
        "banner" => json!({ "type": "data", "source": BANNER, "padding": { "top": 1, "left": (BOX - 48) / 2, "right": 3 }, "color": { "1": hex(ink.a), "2": hex(ink.b) } }),
        // the NanoOS N keeps its theme colours
        "nanoos" => match nanoos {
            Some(p) => json!({ "type": "file-raw", "source": p.to_string_lossy(), "padding": pad }),
            None => json!({ "type": "auto", "padding": pad }),
        },
        _ => {
            let mut v = json!({ "type": "auto", "padding": pad });
            if let Some(name) = crate::logo::fastfetch_logo(&crate::distro::this(), false) { v["type"] = json!("builtin"); v["source"] = json!(name); }
            if ink.ours { v["color"] = json!({ "1": hex(ink.a), "2": hex(ink.b) }); }
            v
        }
    }
}

fn with(mut v: Value, k: &str, x: Value) -> Value { v[k] = x; v }

/// The terminal's 8 colours as dots.
fn dots() -> String { (1..=7).chain([0]).map(|i| format!("\u{1b}[3{i}m● ")).collect::<String>() + RESET }

/// The Nerd Font icon of a line.
fn icon(kind: &str) -> &'static str {
    match kind {
        "title" | "user" => "\u{f007}",
        "os" => distro_sign(),
        "kernel" => "\u{f17c}", "host" => "\u{f108}", "uptime" => "\u{f0150}", "packages" => "\u{f03d6}",
        "shell" => "\u{f120}", "wm" => "\u{f2d0}", "de" | "desktop" => "\u{f056e}", "terminal" => "\u{e795}",
        "font" | "terminalfont" => "\u{f031}", "display" => "\u{f0379}", "theme" | "wmtheme" => "\u{f1fc}", "icons" => "\u{f03e}",
        "cursor" => "\u{f245}", "cpu" | "cpuusage" => "\u{f4bc}", "gpu" => "\u{f08ae}", "memory" => "\u{f035b}", "swap" => "\u{f04e1}",
        "disk" => "\u{f02ca}", "localip" => "\u{f0a5f}", "battery" => "\u{f240}", "locale" => "\u{f1ab}",
        "software" => "\u{f121}", "hardware" => "\u{f2db}",
        _ => "\u{f111}",
    }
}

/// How many graphics cards there are.
fn gpus() -> usize {
    std::fs::read_dir("/sys/class/drm").map(|r| r.flatten().filter(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        // card0, not its outputs (card0-DP-1)
        n.strip_prefix("card").is_some_and(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
    }).count()).unwrap_or(0)
}

/// The logo of the distribution, as a letter of the font.
fn distro_sign() -> &'static str {
    static SIGN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SIGN.get_or_init(|| crate::logo::glyph(&crate::distro::this()).to_string())
}

/// How the lines of a look are written: its colours, and icons or not.
struct Cx { a: String, b: String, t: String, d: String, icons: bool }

impl Cx {
    /// A key: the frame, the icon (if on), then the name.
    fn key(&self, kind: &str, frame: &str, name_ink: &str, name: &str) -> String {
        let ic = if self.icons { format!("{}{}  ", self.a, icon(kind)) } else { String::new() };
        format!("{frame}{ic}{name_ink}{name}")
    }
    fn m(&self, kind: &str, frame: &str, name_ink: &str, name: &str) -> Value { json!({ "type": kind, "key": self.key(kind, frame, name_ink, name) }) }
    fn title(&self, frame: &str) -> Value {
        let (a, b, d) = (&self.a, &self.b, &self.d);
        let ic = if self.icons { format!("{b}{}  ", icon("user")) } else { String::new() };
        json!({ "type": "title", "key": format!("{frame}{ic}"), "format": format!("{b}{{user-name}}{d}@{a}{{host-name}}{RESET}") })
    }
}

fn modules(preset: &str, ink: &Ink, icons: bool) -> Vec<Value> {
    let cx = Cx { a: esc(ink.a), b: esc(ink.b), t: esc(ink.text), d: esc(ink.dim), icons };
    let (a, b, t, d) = (cx.a.clone(), cx.b.clone(), cx.t.clone(), cx.d.clone());
    // the lines of the classic lists: name in the key colour
    let plain = |kind: &str, name: &str| cx.m(kind, "", &a, name);
    let title = json!({ "type": "title", "format": format!("{b}{{user-name}}{d}@{a}{{host-name}}{RESET}") });
    match preset {
        "pfetch" => {
            let k = |kind: &str, name: &str| cx.m(kind, "", &a, &format!("{name:<7}"));
            vec![
                title,
                k("os", "os"), k("host", "host"), with(k("kernel", "kernel"), "format", json!("{release}")), k("uptime", "uptime"),
                with(k("packages", "pkgs"), "format", json!("{all}")), with(k("memory", "memory"), "format", json!("{used} / {total}")),
            ]
        }
        "arch" => vec![
            title, json!("separator"), plain("os", "OS"), plain("host", "Host"), plain("kernel", "Kernel"), plain("uptime", "Uptime"), plain("packages", "Packages"),
            plain("shell", "Shell"), plain("wm", "WM"), plain("terminal", "Terminal"), plain("cpu", "CPU"), plain("gpu", "GPU"), plain("memory", "Memory"),
            with(plain("disk", "Disk"), "folders", json!("/")), json!("break"), json!({ "type": "colors", "paddingLeft": 0 }),
        ],
        "neofetch" => {
            let mut v = vec![title, json!("separator")];
            for (k, n) in [("os", "OS"), ("host", "Host"), ("kernel", "Kernel"), ("uptime", "Uptime"), ("packages", "Packages"), ("shell", "Shell"),
                ("display", "Display"), ("de", "DE"), ("wm", "WM"), ("wmtheme", "WM Theme"), ("theme", "Theme"), ("icons", "Icons"), ("font", "Font"),
                ("cursor", "Cursor"), ("terminal", "Terminal"), ("terminalfont", "Terminal Font"), ("cpu", "CPU"), ("gpu", "GPU"), ("memory", "Memory"),
                ("swap", "Swap"), ("disk", "Disk"), ("localip", "Local IP"), ("battery", "Battery"), ("locale", "Locale")] {
                v.push(plain(k, n));
            }
            v.extend([json!("break"), json!("colors")]);
            v
        }
        "minimal" => {
            // only the icons, or short names without them
            let k = |kind: &str, name: &str| if icons { json!({ "type": kind, "key": format!("{a}{}", icon(kind)) }) } else { cx.m(kind, "", &a, &format!("{name:<6}")) };
            vec![
                with(k("title", "user"), "format", json!(format!("{t}{{user-name}}{d}@{{host-name}}{RESET}"))),
                k("os", "os"), with(k("kernel", "kernel"), "format", json!("{release}")), k("uptime", "up"),
                with(k("packages", "pkgs"), "format", json!("{all}")), k("wm", "wm"), with(k("memory", "mem"), "format", json!("{used} / {total}")),
                json!({ "type": "custom", "format": dots() }),
            ]
        }
        "tree" => {
            let leaf = |kind: &str, name: &str, last: bool| cx.m(kind, &format!("{d}{} ", if last { "└─" } else { "├─" }), &a, &format!("{name:<9}"));
            let head = |kind: &str, name: &str| json!({ "type": "custom", "format": format!("{b}{}{name}{RESET}", if icons { format!("{}  ", icon(kind)) } else { String::new() }) });
            vec![
                title,
                head("software", "Software"),
                leaf("os", "os", false), leaf("kernel", "kernel", false), with(leaf("packages", "packages", false), "format", json!("{all}")),
                leaf("shell", "shell", false), leaf("wm", "wm", false), leaf("terminal", "terminal", true),
                json!("break"),
                head("hardware", "Hardware"),
                leaf("host", "host", false), leaf("cpu", "cpu", false), leaf("gpu", "gpu", false), leaf("memory", "memory", false),
                with(leaf("disk", "disk", true), "folders", json!("/")),
            ]
        }
        "bars" => {
            let bar = |kind: &str, name: &str| with(plain(kind, name), "percent", json!({ "type": ["bar", "num"] }));
            vec![
                title, json!("separator"),
                plain("os", "OS"), plain("kernel", "Kernel"), plain("uptime", "Uptime"), plain("wm", "WM"),
                json!("break"),
                bar("cpuusage", "CPU"), bar("memory", "Memory"), bar("swap", "Swap"), with(bar("disk", "Disk"), "folders", json!("/")), bar("battery", "Battery"),
                json!("break"), json!({ "type": "custom", "format": dots() }),
            ]
        }
        "snow" => {
            let k = |kind: &str, name: &str| cx.m(kind, "", if icons { &t } else { &a }, name);
            vec![
                title,
                json!({ "type": "custom", "format": format!("{d}─────────────────────{RESET}") }),
                k("os", "os"), with(k("kernel", "kernel"), "format", json!("{release}")),
                k("uptime", "uptime"), k("wm", "wm"), k("terminal", "term"),
                with(k("memory", "memory"), "format", json!("{used} / {total}")),
                json!("break"), json!({ "type": "custom", "format": dots() }),
            ]
        }
        "box" => {
            // │ icon  name      value right-aligned (cut if too long) │
            let w = BOX - 4 - 8 - 2 - if icons { 3 } else { 0 };
            let key = |kind: &str, name: &str| cx.key(kind, &format!("{a}│ "), &t, &format!("{name:<8}"));
            let end = format!(" {a}│{RESET}");
            let row = |kind: &str, name: &str, field: &str| json!({ "type": kind, "key": key(kind, name), "format": format!("{{{field}>{w}}}{end}") });
            let cmd = |kind: &str, name: &str, text: &str| json!({ "type": "command", "key": key(kind, name), "text": text, "format": format!("{{>{w}}}{end}") });
            let line = |l: &str, r: &str| json!({ "type": "custom", "format": format!("{a}{l}{}{r}{RESET}", "─".repeat(BOX - 2)) });
            vec![
                line("╭", "╮"),
                cmd("user", "user", "echo \"$USER@$(cat /etc/hostname 2>/dev/null || uname -n)\""),
                row("os", "distro", "pretty-name"), row("kernel", "kernel", "release"), row("wm", "wm", "pretty-name"), row("shell", "shell", "pretty-name"),
                // not a module of fastfetch: bold like the keys by hand
                json!({ "type": "custom", "format": format!("{}{RESET}  {:>w$}{end}", cx.key("desktop", &format!("{a}│ "), &format!("\u{1b}[1m{t}"), &format!("{:<8}", "desktop")), format!("Flakes {}", env!("CARGO_PKG_VERSION"))) }),
                row("uptime", "uptime", "formatted"),
                line("├", "┤"),
                row("cpu", "cpu", "name"),
                // with two, the graphics card and not the one in the processor
                if gpus() > 1 { with(row("gpu", "gpu", "name"), "hideType", json!("integrated")) } else { row("gpu", "gpu", "name") },
                cmd("memory", "memory", "free -b | awk 'NR==2{printf \"%.1f GiB / %.1f GiB\",$3/1073741824,$2/1073741824}'"),
                cmd("disk", "disk", "df -h / | awk 'NR==2{print $3\" / \"$2\" (\"$5\")\"}'"),
                row("packages", "pkgs", "all"),
                line("╰", "╯"),
                json!("break"), json!({ "type": "custom", "format": dots() }),
            ]
        }
        // flakes
        _ => {
            let row = |kind: &str, name: &str| cx.m(kind, &format!("{d}│ "), &t, &format!("{name:<7}"));
            vec![
                cx.title(&format!("{d}╭─ ")),
                row("os", "os"), with(row("kernel", "kernel"), "format", json!("{release}")), row("uptime", "uptime"),
                with(row("packages", "pkgs"), "format", json!("{all}")), row("wm", "wm"), row("terminal", "term"),
                row("cpu", "cpu"), row("gpu", "gpu"), with(row("memory", "memory"), "format", json!("{used} / {total}")),
                with(row("display", "display"), "format", json!("{width}x{height} @ {refresh-rate} Hz")),
                json!({ "type": "custom", "format": format!("{d}╰─ {}", dots()) }),
            ]
        }
    }
}

/// The preset's own logo.
fn own_logo(preset: &str) -> &'static str {
    match preset { "pfetch" | "tree" => "small", "arch" => "arch", "minimal" => "none", "snow" => "flake", "flakes" => "nanoos", "box" => "banner", _ => "distro" }
}

/// The whole config file.
pub fn config(cfg: &FetchCfg, p: &Palette, nanoos: Option<&PathBuf>) -> String {
    let preset = if PRESETS.iter().any(|x| x.0 == cfg.preset) { cfg.preset.as_str() } else { "flakes" };
    let ink = ink(preset, cfg, p);
    let mut kind = if cfg.logo.is_empty() { own_logo(preset) } else { cfg.logo.as_str() };
    if kind == "nanoos" && nanoos.is_none() { kind = if preset == "flakes" { "flake" } else { "distro" }; }
    let mut display = json!({
        "separator": if matches!(preset, "arch" | "neofetch" | "bars") { ": " } else { "  " },
        "color": { "keys": hex(ink.a), "title": hex(ink.b), "output": "default" },
    });
    if preset == "bars" {
        display["bar"] = json!({ "width": 14, "char": { "elapsed": "■", "total": "·" }, "border": { "left": "", "right": " " } });
        display["percent"] = json!({ "color": { "green": hex(ink.a), "yellow": "#ffc56b", "red": "#ff6b81" } });
    }
    let v = json!({
        "$schema": "https://github.com/fastfetch-cli/fastfetch/raw/master/doc/json_schema.json",
        "logo": logo(kind, &ink, nanoos, preset == "box" || kind == "banner"),
        "display": display,
        "modules": modules(preset, &ink, cfg.icons),
    });
    let name = PRESETS.iter().find(|x| x.0 == preset).map(|x| x.1).unwrap_or("");
    format!("{MARK} the \"{name}\" look from Flakes Settings (Fastfetch). Flakes writes this file,\n\
             // again when your colours change. The config from before is config.jsonc.before-flakes.\n{}\n",
            serde_json::to_string_pretty(&v).unwrap_or_default())
}

fn dir() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME").ok().filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("fastfetch")
}
pub fn path() -> PathBuf { dir().join("config.jsonc") }
pub fn backup() -> PathBuf { dir().join("config.jsonc.before-flakes") }

/// Whether the config there now is one Flakes wrote.
pub fn ours() -> bool { std::fs::read_to_string(path()).is_ok_and(|s| s.starts_with(MARK)) }

/// Writes the config for this preset (if it changed). The one that was there
/// first is kept as config.jsonc.before-flakes.
pub fn write(cfg: &FetchCfg, p: &Palette) -> std::io::Result<bool> {
    if cfg.preset.is_empty() { return Ok(false); }
    let text = config(cfg, p, nanoos_logo().as_ref());
    let to = real(&path());
    let now = std::fs::read_to_string(&to).ok();
    if now.as_deref() == Some(text.as_str()) { return Ok(false); }
    std::fs::create_dir_all(dir())?;
    // a config of someone else (you, another shell): keep it
    if let Some(s) = now.as_ref().filter(|s| !s.starts_with(MARK)) {
        // a new file: copying would keep the read-only mode of one from the Nix store
        let _ = std::fs::remove_file(backup());
        std::fs::write(backup(), s)?;
    }
    let tmp = to.with_extension(format!("jsonc.{}", std::process::id()));
    std::fs::write(&tmp, &text)?;
    std::fs::rename(&tmp, &to)?;
    Ok(true)
}

/// "Your own": the config from before Flakes, or none (fastfetch's own look).
pub fn restore() -> std::io::Result<()> {
    if !ours() { return Ok(()); }
    let to = real(&path());
    if backup().is_file() { std::fs::rename(backup(), &to) } else { std::fs::remove_file(&to) }
}

// ------------------------------------------------------------ when a terminal opens

/// The start file of your shell, and how to run fastfetch in it.
fn rc() -> Option<(PathBuf, &'static str)> {
    let sh = std::env::var("SHELL").unwrap_or_default();
    let name = sh.rsplit('/').next().unwrap_or("");
    match name {
        "zsh" => Some((std::env::var("ZDOTDIR").ok().filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(home).join(".zshrc"), "[[ $- == *i* ]] && command -v fastfetch >/dev/null && fastfetch")),
        "bash" => Some((home().join(".bashrc"), "[[ $- == *i* ]] && command -v fastfetch >/dev/null && fastfetch")),
        "fish" => Some((config_dir().parent().unwrap_or(&home()).join("fish/config.fish"), "status is-interactive; and type -q fastfetch; and fastfetch")),
        _ => None,
    }
}

const BEGIN: &str = "# >>> Flakes: fastfetch when a terminal opens (Flakes Settings > Fastfetch) >>>";
const END: &str = "# <<< Flakes <<<";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OnStart { NoShell, Off, Ours, Yours }

fn on_start_in(text: &str) -> OnStart {
    let mut inside = false;
    let mut ours = false;
    // inside a function: that only runs when called
    let mut depth = 0i32;
    for l in text.lines() {
        let l = l.trim();
        if l == BEGIN { inside = true; ours = true; continue; }
        if l == END { inside = false; continue; }
        if inside || l.starts_with('#') { continue; }
        let code = l.split(" #").next().unwrap_or(l);
        let opens = code.matches('{').count() as i32 - code.matches("${").count() as i32;
        let closes = code.matches('}').count() as i32 - code.matches("${").count() as i32;
        let was = depth;
        depth = (depth + opens - closes).max(0);
        if was > 0 || code.contains("()") || code.starts_with("function ") { continue; }
        // your own line that runs it (not a function or an alias for it)
        let w = l.trim_start_matches("command ").trim_start_matches("exec ");
        if (w == "fastfetch" || w.starts_with("fastfetch ") || w.starts_with("fastfetch;")) && !l.contains("()") { return OnStart::Yours; }
    }
    if ours { OnStart::Ours } else { OnStart::Off }
}

pub fn on_start() -> OnStart {
    match rc() { None => OnStart::NoShell, Some((p, _)) => on_start_in(&std::fs::read_to_string(p).unwrap_or_default()) }
}

fn set_on_start_in(text: &str, on: bool, line: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for l in text.lines() {
        if l.trim() == BEGIN { inside = true; continue; }
        if l.trim() == END { inside = false; continue; }
        if !inside { out.push_str(l); out.push('\n'); }
    }
    // right after your last line: taking it away gives your file back as it was
    if on { out.push_str(&format!("{BEGIN}\n{line}\n{END}\n")); }
    out
}

/// Adds (or takes away) the Flakes lines at the end of your shell's start file.
pub fn set_on_start(on: bool) -> std::io::Result<()> {
    let Some((p, line)) = rc() else { return Ok(()) };
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let new = set_on_start_in(&text, on, line);
    if new == text { return Ok(()); }
    if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    let to = std::fs::canonicalize(&p).unwrap_or(p);
    if in_nix_store(&to) { return Err(std::io::Error::other("it comes from Nix; add fastfetch to it there")); }
    let tmp = to.with_extension(format!("flakes.{}", std::process::id()));
    std::fs::write(&tmp, new)?;
    // as private as it was
    if let Ok(m) = std::fs::metadata(&to) { std::fs::set_permissions(&tmp, m.permissions())?; }
    std::fs::rename(&tmp, &to)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_preset_is_json() {
        let p = Palette::default();
        for (id, _, _) in PRESETS {
            for (logo, _) in LOGOS {
                for (colors, icons) in [(false, false), (true, true), (true, false)] {
                    let c = FetchCfg { preset: id.to_string(), logo: logo.to_string(), colors, icons };
                    let text = config(&c, &p, Some(&PathBuf::from("/x/n.txt")));
                    assert!(text.starts_with(MARK));
                    let body: String = text.lines().filter(|l| !l.starts_with("//")).collect::<Vec<_>>().join("\n");
                    let v: Value = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{id} {logo}: {e}"));
                    assert!(v["modules"].as_array().is_some_and(|m| m.len() > 4), "{id}");
                }
            }
        }
        // no NanoOS logo on this computer: another one
        let c = FetchCfg { preset: "flakes".into(), logo: "nanoos".into(), colors: true, icons: true };
        assert!(config(&c, &p, None).contains("\"type\": \"data\""));
    }
    /// What a key or line takes on screen (colours left out).
    fn cols(s: &str) -> usize {
        let mut n = 0;
        let mut esc = false;
        for c in s.chars() {
            if esc { if c.is_ascii_alphabetic() { esc = false; } continue; }
            if c == '\u{1b}' { esc = true; continue; }
            n += 1;
        }
        n
    }
    #[test]
    fn the_box_closes() {
        for icons in [true, false] {
            let ink = ink("box", &FetchCfg { icons, ..Default::default() }, &Palette::default());
            for m in modules("box", &ink, icons) {
                let (key, fmt) = (m["key"].as_str().unwrap_or(""), m["format"].as_str().unwrap_or(""));
                if fmt.is_empty() || fmt.starts_with('\u{1b}') && fmt.contains('●') { continue; }
                // a frame line, or key + separator + value + " │"
                let width = if key.is_empty() { cols(fmt) } else {
                    let w: usize = fmt.split('>').nth(1).and_then(|x| x.split('}').next()).and_then(|x| x.parse().ok()).unwrap();
                    cols(key) + 2 + w + 2
                };
                assert_eq!(width, BOX, "{icons} {m}");
            }
        }
        assert!(BANNER.lines().all(|l| cols(&l.replace("$1", "").replace("$2", "")) == 48));
    }
    #[test]
    fn start_file() {
        let mine = "export A=1\nfastfetch() { command fastfetch -l x \"$@\"; }\n";
        assert_eq!(on_start_in(mine), OnStart::Off);
        let on = set_on_start_in(mine, true, "fastfetch");
        assert_eq!(on_start_in(&on), OnStart::Ours);
        assert!(on.starts_with(mine) && on.ends_with(&format!("{END}\n")));
        // twice is once, and off gives the file back
        assert_eq!(set_on_start_in(&on, true, "fastfetch"), on);
        assert_eq!(set_on_start_in(&on, false, "fastfetch"), mine);
        for f in ["a\n\n\n", "a\n", ""] { assert_eq!(set_on_start_in(&set_on_start_in(f, true, "x"), false, "x"), f); }
        assert_eq!(on_start_in("if x; then\n    fastfetch\nfi\n"), OnStart::Yours);
        assert_eq!(on_start_in("# fastfetch\nalias ff=fastfetch\n"), OnStart::Off);
        // in a function body it only runs when called
        let f = "fastfetch() {\n    local x=${HOME}\n    if [[ -f x ]]; then\n        command fastfetch --logo x \"$@\"\n    fi\n}\n";
        assert_eq!(on_start_in(f), OnStart::Off);
        assert_eq!(on_start_in(&format!("{f}if [[ $TERM == linux ]]; then\n    fastfetch -c tty\nelse\n    fastfetch\nfi\n")), OnStart::Yours);
        // the real one
        if let Ok(z) = std::fs::read_to_string(crate::config::home().join(".zshrc")) { let _ = on_start_in(&z); }
    }
}
#[cfg(test)]
mod dump {
    /// `OUT=dir cargo test -- --ignored dump_presets`: every preset as a file
    #[test]
    #[ignore]
    fn dump_presets() {
        let out = std::path::PathBuf::from(std::env::var("OUT").unwrap());
        for (id, _, _) in super::PRESETS {
            for colors in [false, true] {
                let c = crate::config::FetchCfg { preset: id.to_string(), colors, ..Default::default() };
                std::fs::write(out.join(format!("{id}-{colors}.jsonc")), super::config(&c, &crate::theme::Palette::default(), super::nanoos_logo().as_ref())).unwrap();
            }
        }
    }
}
