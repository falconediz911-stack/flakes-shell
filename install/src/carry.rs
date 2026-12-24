//! What the Flakes session takes over when there is no hyprland.lua to start
//! from: the keyboard layout (or your password would not type right), and the
//! monitors of an older hyprland.conf.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keyboard { pub layout: String, pub variant: String, pub options: String }

impl Keyboard {
    fn some(layout: &str, variant: &str, options: &str) -> Option<Keyboard> {
        // names from xkb: nothing else belongs into the config
        let ok = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "_-,:()+. ".contains(c));
        let k = Keyboard { layout: layout.trim().into(), variant: variant.trim().into(), options: options.trim().into() };
        (!k.layout.is_empty() && ok(&k.layout) && ok(&k.variant) && ok(&k.options)).then_some(k)
    }
}

fn read(p: impl AsRef<Path>) -> String { std::fs::read_to_string(p).unwrap_or_default() }

/// Your Hyprland config, the desktop you used before, then the system's.
pub fn keyboard(home: &Path, config: &Path) -> Option<Keyboard> {
    from_hyprland(&hyprland_conf(&config.join("hypr/hyprland.conf"), home))
        .or_else(|| from_plasma(&read(config.join("kxkbrc"))))
        .or_else(|| from_gnome(&asked("gsettings", &["get", "org.gnome.desktop.input-sources", "sources"])))
        // the NixOS module's
        .or_else(|| from_shell(&read("/etc/flakes/keyboard")))
        .or_else(|| from_xorg(&read("/etc/X11/xorg.conf.d/00-keyboard.conf")))
        .or_else(|| from_shell(&read("/etc/default/keyboard")))
        .or_else(|| from_shell(&read("/etc/vconsole.conf")))
        .or_else(|| from_keymap(&read("/etc/vconsole.conf"), &read("/usr/share/systemd/kbd-model-map")))
}

fn asked(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// hyprland.conf as (key, value), with the files it sources and $variables.
fn hyprland_conf(file: &Path, home: &Path) -> Vec<(String, String)> {
    fn add(file: &Path, home: &Path, depth: u32, vars: &mut Vec<(String, String)>, out: &mut Vec<(String, String)>) {
        if depth == 0 { return; }
        for l in read(file).lines() {
            let l = l.split(" #").next().unwrap_or("").trim();
            if l.starts_with('#') { continue; }
            let Some((k, v)) = l.split_once('=') else { continue };
            let (k, mut v) = (k.trim(), v.trim().to_string());
            // the longest names first: $kb_us before $kb
            vars.sort_by_key(|x| std::cmp::Reverse(x.0.len()));
            for (n, x) in vars.iter() { v = v.replace(n.as_str(), x); }
            if k.starts_with('$') { vars.retain(|x| x.0 != k); vars.push((k.into(), v)); continue; }
            if k == "source" {
                let p = v.strip_prefix("~/").map(|r| home.join(r)).unwrap_or_else(|| PathBuf::from(&v));
                let p = if p.is_relative() { file.parent().unwrap_or(home).join(p) } else { p };
                // folder/*.conf
                let mut files = if p.file_name().is_some_and(|n| n == "*.conf" || n == "*") {
                    std::fs::read_dir(p.parent().unwrap_or(home)).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "conf")).collect()).unwrap_or_default()
                } else { vec![p] };
                files.sort();
                for f in files { add(&f, home, depth - 1, vars, out); }
                continue;
            }
            out.push((k.into(), v));
        }
    }
    let mut out = vec![];
    add(file, home, 5, &mut vec![], &mut out);
    out
}

fn from_hyprland(conf: &[(String, String)]) -> Option<Keyboard> {
    // the last one counts; "input:kb_layout" and kb_layout inside input { }
    let get = |k: &str| conf.iter().rev().find(|x| x.0 == k || x.0.ends_with(&format!(":{k}"))).map(|x| x.1.as_str()).unwrap_or("");
    Keyboard::some(get("kb_layout"), get("kb_variant"), get("kb_options"))
}

/// Plasma's kxkbrc; without Use=true it uses the system's.
fn from_plasma(text: &str) -> Option<Keyboard> {
    let get = |k: &str| text.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('=')).unwrap_or("");
    if get("Use") != "true" { return None; }
    Keyboard::some(get("LayoutList"), get("VariantList"), get("Options"))
}

/// [('xkb', 'de+nodeadkeys'), ('xkb', 'us')]
fn from_gnome(text: &str) -> Option<Keyboard> {
    let v: Vec<&str> = text.split("('xkb', '").skip(1).filter_map(|x| x.split('\'').next()).collect();
    let part = |i: usize| v.iter().map(|x| x.split('+').nth(i).unwrap_or("")).collect::<Vec<_>>().join(",");
    let variants = part(1);
    Keyboard::some(&part(0), if variants.chars().all(|c| c == ',') { "" } else { &variants }, "")
}

/// Option "XkbLayout" "de"
fn from_xorg(text: &str) -> Option<Keyboard> {
    let get = |k: &str| text.lines().map(str::trim).filter(|l| !l.starts_with('#')).find_map(|l| l.split_once(&format!("\"{k}\""))?.1.split('"').nth(1)).unwrap_or("");
    Keyboard::some(get("XkbLayout"), get("XkbVariant"), get("XkbOptions"))
}

/// XKBLAYOUT="de" (Debian's /etc/default/keyboard, systemd's vconsole.conf)
fn from_shell(text: &str) -> Option<Keyboard> {
    let get = |k: &str| text.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('=')).unwrap_or("").trim_matches(|c| c == '"' || c == '\'');
    Keyboard::some(get("XKBLAYOUT"), get("XKBVARIANT"), get("XKBOPTIONS"))
}

/// KEYMAP=uk, by systemd's table: "uk gb pc105 - terminate:ctrl_alt_bksp"
fn from_keymap(vconsole: &str, table: &str) -> Option<Keyboard> {
    let map = vconsole.lines().find_map(|l| l.trim().strip_prefix("KEYMAP="))?.trim_matches(|c| c == '"' || c == '\'');
    let row: Vec<&str> = table.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|r| r.first() == Some(&map))?;
    let get = |i: usize| row.get(i).copied().filter(|x| *x != "-").unwrap_or("");
    Keyboard::some(get(1), get(3), "")
}

pub fn keyboard_lua(k: &Keyboard) -> String {
    let mut s = format!("-- Your keyboard, found by flakes-install.\nhl.config({{\n  input = {{\n    kb_layout = \"{}\",\n", k.layout);
    if !k.variant.is_empty() { s += &format!("    kb_variant = \"{}\",\n", k.variant); }
    if !k.options.is_empty() { s += &format!("    kb_options = \"{}\",\n", k.options); }
    s + "  },\n})\n"
}

/// The monitor lines of hyprland.conf, for the Lua config.
pub fn monitors(home: &Path, config: &Path) -> Option<String> { monitors_lua(&hyprland_conf(&config.join("hypr/hyprland.conf"), home)) }

fn monitors_lua(conf: &[(String, String)]) -> Option<String> {
    let mut out = String::new();
    for (_, v) in conf.iter().filter(|x| x.0 == "monitor") {
        let f: Vec<&str> = v.split(',').map(str::trim).collect();
        // a line we do not understand is better left out
        if f.iter().any(|x| x.contains(['"', '\\', '$', '\n'])) { continue; }
        // a number as a number; "auto" and "preferred" as text
        let value = |x: &str| if x.parse::<f64>().is_ok() { x.to_string() } else { format!("\"{x}\"") };
        if f.get(1).is_some_and(|x| *x == "disable" || *x == "disabled") { out += &format!("hl.monitor({{ output = \"{}\", disabled = true }})\n", f[0]); continue; }
        if f.len() < 4 { continue; }
        let mut m = format!("hl.monitor({{ output = \"{}\", mode = \"{}\", position = \"{}\", scale = {}", f[0], f[1], f[2], value(f[3]));
        for x in f[4..].chunks(2) {
            if let [k, v] = x { if ["transform", "vrr", "bitdepth"].contains(k) && v.parse::<u32>().is_ok() { m += &format!(", {k} = {v}"); } }
        }
        out += &(m + " })\n");
    }
    (!out.is_empty()).then(|| format!("-- Your monitors, from hyprland.conf (by flakes-install).\n{out}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(l: &str, v: &str, o: &str) -> Option<Keyboard> { Some(Keyboard { layout: l.into(), variant: v.into(), options: o.into() }) }
    #[test]
    fn keyboards_from_everywhere() {
        assert_eq!(from_plasma("[Layout]\nLayoutList=de,us\nUse=true\nVariantList=nodeadkeys,\n"), k("de,us", "nodeadkeys,", ""));
        assert_eq!(from_plasma("[Layout]\nLayoutList=de\nUse=false\n"), None);
        assert_eq!(from_gnome("[('xkb', 'de+nodeadkeys'), ('xkb', 'us')]\n"), k("de,us", "nodeadkeys,", ""));
        assert_eq!(from_gnome("[('xkb', 'tr'), ('ibus', 'mozc-jp')]\n"), k("tr", "", ""));
        assert_eq!(from_gnome("@a(ss) []\n"), None);
        assert_eq!(from_xorg("Section \"InputClass\"\n  Option \"XkbLayout\" \"fr\"\n  Option \"XkbVariant\" \"oss\"\nEndSection\n"), k("fr", "oss", ""));
        assert_eq!(from_shell("XKBMODEL=\"pc105\"\nXKBLAYOUT=\"es\"\nXKBVARIANT=\"\"\nXKBOPTIONS=\"ctrl:nocaps\"\n"), k("es", "", "ctrl:nocaps"));
        let table = "# console x11 ...\nuk\tgb\tpc105\t-\tterminate:ctrl_alt_bksp\nde-latin1-nodeadkeys de pc105 nodeadkeys terminate:ctrl_alt_bksp\n";
        assert_eq!(from_keymap("KEYMAP=uk\n", table), k("gb", "", ""));
        assert_eq!(from_keymap("KEYMAP=\"de-latin1-nodeadkeys\"\n", table), k("de", "nodeadkeys", ""));
        assert_eq!(from_keymap("KEYMAP=nobody-knows\n", table), None);
        // nothing from a file gets out of its quotes
        assert_eq!(from_shell("XKBLAYOUT=de\" }) os.execute(\"x\n"), None);
    }
    #[test]
    fn an_older_hyprland_config() {
        let d = std::env::temp_dir().join(format!("flakes-carry-{}", std::process::id()));
        std::fs::create_dir_all(d.join(".config/hypr/conf.d")).unwrap();
        std::fs::write(d.join(".config/hypr/hyprland.conf"), "$layout = se\n$screen=DP-1\nsource = ~/.config/hypr/conf.d/*.conf\nmonitor = , preferred, auto, auto # any other\ninput {\n    kb_layout = $layout\n    kb_options =\n}\n# monitor = nope, x, y, 1\n").unwrap();
        std::fs::write(d.join(".config/hypr/conf.d/screens.conf"), "monitor=$screen,2560x1440@165,0x0,1.25,transform,1,cm,srgb\nmonitor=HDMI-A-1,disable\nmonitor=eDP-1,highres\n").unwrap();
        let conf = hyprland_conf(&d.join(".config/hypr/hyprland.conf"), &d);
        assert_eq!(from_hyprland(&conf), k("se", "", ""));
        assert_eq!(monitors_lua(&conf).unwrap(), "-- Your monitors, from hyprland.conf (by flakes-install).\n\
            hl.monitor({ output = \"DP-1\", mode = \"2560x1440@165\", position = \"0x0\", scale = 1.25, transform = 1 })\n\
            hl.monitor({ output = \"HDMI-A-1\", disabled = true })\n\
            hl.monitor({ output = \"\", mode = \"preferred\", position = \"auto\", scale = \"auto\" })\n");
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(monitors_lua(&[]), None);
        assert_eq!(keyboard_lua(&k("de", "nodeadkeys", "").unwrap()), "-- Your keyboard, found by flakes-install.\nhl.config({\n  input = {\n    kb_layout = \"de\",\n    kb_variant = \"nodeadkeys\",\n  },\n})\n");
    }
}
