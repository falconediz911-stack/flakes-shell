//! What Flakes can use on this computer and what is missing: `flakes doctor`,
//! and the About page of Flakes Settings.

use crate::distro::{self, Distro};
use crate::sys::{have, out};
use std::path::Path;

/// The first Hyprland with the Lua config (install.sh and flakes-install
/// check it too).
const HYPRLAND: (u32, u32) = (0, 55);

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    /// what it is for, or what is there
    pub what: String,
    pub ok: bool,
    /// the package that brings it here, if it is missing
    pub package: String,
}

/// Families that name packages alike.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Family { Arch, Debian, Fedora, Mageia, Suse, Void, Alpine, Nix, Other }

pub fn family(d: &Distro) -> Family {
    let is = |ids: &[&str]| ids.iter().any(|i| d.is(i));
    if is(&["nixos"]) { Family::Nix }
    else if is(&["debian", "ubuntu"]) { Family::Debian }
    else if is(&["arch", "archlinux", "artix"]) { Family::Arch }
    else if is(&["suse", "opensuse"]) { Family::Suse }
    else if is(&["mageia"]) { Family::Mageia }
    else if is(&["fedora", "rhel"]) { Family::Fedora }
    else if is(&["void"]) { Family::Void }
    else if is(&["alpine", "postmarketos"]) { Family::Alpine }
    else { Family::Other }
}

/// What installs packages in this family.
pub fn install(f: Family) -> &'static str {
    match f {
        Family::Arch => "sudo pacman -S --needed",
        Family::Debian => "sudo apt install",
        Family::Fedora => "sudo dnf install",
        // it calls some of them something else
        Family::Mageia => "sudo dnf install --skip-unavailable",
        Family::Suse => "sudo zypper install",
        Family::Void => "sudo xbps-install -S",
        Family::Alpine => "doas apk add",
        // they come with programs.flakes, or its extraPackages
        Family::Nix => "programs.flakes.extraPackages:",
        Family::Other => "install:",
    }
}

/// Program, what it is for, its package, and where that has another name (""
/// where there is none: one unknown name would stop the whole command).
type Tool = (&'static str, &'static str, &'static str, &'static [(Family, &'static str)]);
const TOOLS: &[Tool] = &[
    ("wpctl", "volume and microphone", "wireplumber", &[]),
    ("nmcli", "Wi-Fi and network", "NetworkManager", &[(Family::Arch, "networkmanager"), (Family::Debian, "network-manager"), (Family::Alpine, "networkmanager-cli"), (Family::Nix, "networkmanager"), (Family::Mageia, "networkmanager")]),
    ("bluetoothctl", "Bluetooth", "bluez", &[(Family::Arch, "bluez-utils")]),
    ("playerctl", "what is playing", "playerctl", &[]),
    ("cava", "music bars", "cava", &[(Family::Alpine, "")]),
    ("wl-copy", "clipboard history", "wl-clipboard", &[]),
    ("grim", "screenshots", "grim", &[]),
    ("ffmpeg", "previews of video wallpapers", "ffmpeg", &[(Family::Void, "ffmpeg6"), (Family::Fedora, "ffmpeg-free")]),
    ("curl", "weather and album covers", "curl", &[]),
    ("hyprsunset", "night light", "hyprsunset", &[(Family::Void, ""), (Family::Alpine, "")]),
    ("fastfetch", "system info in the terminal", "fastfetch", &[]),
    ("pactl", "volume changes from other apps", "pulseaudio-utils", &[(Family::Arch, "libpulse"), (Family::Nix, "pulseaudio")]),
    ("brightnessctl", "screen brightness", "brightnessctl", &[]),
];

fn package(t: &Tool, f: Family) -> String { t.3.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or(t.2).to_string() }

fn tools(f: Family, have: impl Fn(&str) -> bool, laptop: bool) -> Vec<Part> {
    TOOLS.iter().filter(|t| laptop || t.0 != "brightnessctl").map(|t| {
        let ok = have(t.0);
        Part { name: t.0.into(), what: t.1.into(), ok, package: if ok { String::new() } else { package(t, f) } }
    }).collect()
}

/// "Hyprland 0.57.2 built from ..." -> "0.57.2"
fn version(text: &str) -> Option<String> {
    let v: String = text.split_whitespace().map(|w| w.trim_start_matches('v')).find(|w| w.starts_with(|c: char| c.is_ascii_digit()))?.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    Some(v.trim_end_matches('.').to_string())
}

fn new_enough(v: &str) -> bool {
    let mut n = v.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0)) >= HYPRLAND
}

/// The Hyprland that is running, else the installed one.
pub fn hyprland() -> Option<String> {
    crate::hypr::json::<serde_json::Value>("version").and_then(|v| version(v["version"].as_str().or(v["tag"].as_str())?))
        .or_else(|| {
            // some versions do not even say it without this
            let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
            let o = std::process::Command::new("Hyprland").arg("--version").env("XDG_RUNTIME_DIR", rt).output().ok()?;
            version(&String::from_utf8_lossy(&o.stdout))
        })
}

/// The basics (Hyprland, login entry, lock screen, fonts), then the tools.
pub fn parts() -> (Vec<Part>, Vec<Part>) {
    let d = distro::this();
    let f = family(&d);
    let there = |dirs: &[&str], file: &str| dirs.iter().any(|d| Path::new(d).join(file).exists());
    let mut basics = vec![];
    let v = hyprland();
    let ok = v.as_deref().is_some_and(new_enough);
    basics.push(Part { name: "Hyprland".into(), ok, package: if v.is_none() && ![Family::Void, Family::Alpine, Family::Other].contains(&f) { "hyprland".into() } else { String::new() },
        what: match v { Some(v) if ok => v, Some(v) => format!("{v} is too old: Flakes needs {}.{} or newer", HYPRLAND.0, HYPRLAND.1), None => format!("not installed (Flakes needs {}.{} or newer)", HYPRLAND.0, HYPRLAND.1) } });
    let pam = |s: &str| there(&["/etc/pam.d", "/usr/lib/pam.d", "/usr/etc/pam.d"], s);
    // (NixOS keeps the login entries to itself: its module makes both)
    let entry = there(&["/usr/share/wayland-sessions", "/usr/local/share/wayland-sessions"], "hyprland-flakes.desktop") || f == Family::Nix && pam("flakes-lock");
    let setup = |f: Family| if f == Family::Nix { "missing: programs.flakes.enable = true;" } else { "missing: run flakes-install" };
    basics.push(Part { name: "Login entry".into(), what: if entry { "Hyprland (Flakes)".into() } else { setup(f).into() }, ok: entry, package: String::new() });
    let (what, ok) = if pam("flakes-lock") { ("knows your password", true) } else if ["login", "system-auth", "common-auth", "base-auth"].iter().any(|s| pam(s)) { ("asks like the login", true) } else { (setup(f), false) };
    basics.push(Part { name: "Lock screen".into(), what: what.into(), ok, package: String::new() });
    let agent = crate::sys::password_agent().is_some();
    basics.push(Part { name: "Password window".into(), what: "asks when an app needs more rights".into(), ok: agent,
        package: if agent || [Family::Void, Family::Alpine, Family::Mageia, Family::Other].contains(&f) { String::new() } else { "hyprpolkitagent".into() } });
    let fonts = out("fc-list", &[":", "family"]).unwrap_or_default();
    let has_font = d.id != "artix"; // not in its repositories
    let inter = fonts.lines().any(|l| l.split(',').any(|n| n == "Inter" || n.starts_with("Inter ")));
    let package = |a: &str, b: &str, c: &str, d: &str| match f { Family::Arch => a, Family::Debian => b, Family::Fedora => c, Family::Nix => "inter", Family::Suse => "inter-fonts", _ => d }.to_string();
    basics.push(Part { name: "Inter".into(), what: "the font of the shell".into(), ok: inter, package: if inter || !has_font { String::new() } else { package("inter-font", "fonts-inter", "rsms-inter-fonts", "font-inter") } });
    let nerd = fonts.contains("Nerd Font");
    basics.push(Part { name: "Nerd Font".into(), what: "the icons in fastfetch".into(), ok: nerd, package: if nerd { String::new() } else {
        match f { Family::Arch => "ttf-jetbrains-mono-nerd", Family::Void => "nerd-fonts-symbols-ttf", Family::Alpine => "font-jetbrains-mono-nerd", Family::Suse => "symbols-only-nerd-fonts", Family::Nix => "nerd-fonts.jetbrains-mono", _ => "" }.into() } });
    let laptop = std::fs::read_dir("/sys/class/backlight").is_ok_and(|mut d| d.next().is_some());
    (basics, tools(f, have, laptop))
}

/// The command that installs everything that is missing, or "".
pub fn command(d: &Distro, parts: &[Part]) -> String {
    let p: Vec<&str> = parts.iter().filter(|p| !p.ok && !p.package.is_empty()).map(|p| p.package.as_str()).collect();
    if p.is_empty() { return String::new(); }
    // Fedora has no Hyprland of its own: the repository that Hyprland's wiki names
    let copr = family(d) == Family::Fedora && p.iter().any(|n| n.starts_with("hypr"));
    format!("{}{} {}", if copr { "sudo dnf copr enable lionheartp/Hyprland && " } else { "" }, install(family(d)), p.join(" "))
}

/// `flakes doctor`: 0 when Flakes can run here.
pub fn run() -> i32 {
    use std::io::IsTerminal;
    let color = std::io::stdout().is_terminal();
    let ink = |c: &str, t: &str| if color { format!("\x1b[{c}m{t}\x1b[0m") } else { t.to_string() };
    let d = distro::this();
    let on = if d.like.is_empty() { d.name.clone() } else { format!("{} (based on {})", d.name, d.like.join(", ")) };
    println!("{} Flakes {} on {on}\n", ink("1;36", "❄"), env!("CARGO_PKG_VERSION"));
    let (basics, tools) = parts();
    let show = |v: &[Part]| for p in v {
        println!("  {} {:<16} {}", if p.ok { ink("1;32", "✔") } else { ink("1;31", "✖") }, p.name, ink("2", &p.what));
    };
    show(&basics);
    println!();
    show(&tools);
    let all: Vec<Part> = basics.iter().chain(&tools).cloned().collect();
    let cmd = command(&d, &all);
    if !cmd.is_empty() { println!("\nTo add what is missing (each is optional, except Hyprland):\n  {cmd}"); }
    if basics[0].ok && basics[2].ok { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::distro::parse;
    #[test]
    fn families() {
        for (os, f) in [("ID=cachyos\nID_LIKE=arch", Family::Arch), ("ID=nanoos\nID_LIKE=arch", Family::Arch), ("ID=artix", Family::Arch), ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"", Family::Debian), ("ID=debian", Family::Debian),
            ("ID=mageia\nID_LIKE=\"mandriva fedora\"", Family::Mageia), ("ID=nobara\nID_LIKE=\"rhel centos fedora\"", Family::Fedora), ("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"", Family::Suse), ("ID=nixos", Family::Nix), ("ID=\"void\"", Family::Void),
            ("ID=alpine", Family::Alpine), ("ID=gentoo", Family::Other), ("", Family::Other)] {
            assert_eq!(family(&parse(os)), f, "{os}");
        }
    }
    #[test]
    fn versions() {
        assert_eq!(version("Hyprland 0.57.2 built from branch v0.57.2 at commit abc").as_deref(), Some("0.57.2"));
        assert_eq!(version("v0.55.0-12-gabcdef").as_deref(), Some("0.55.0"));
        assert_eq!(version("Hyprland"), None);
        assert!(new_enough("0.55.0") && new_enough("1.0") && !new_enough("0.54.3") && !new_enough("0.9.1"));
    }
    #[test]
    fn what_is_missing() {
        let v = tools(Family::Debian, |t| t != "nmcli" && t != "cava", false);
        assert!(v.iter().all(|p| p.name != "brightnessctl"));
        assert_eq!(command(&parse("ID=debian"), &v), "sudo apt install network-manager cava");
        assert_eq!(command(&parse("ID=arch"), &tools(Family::Arch, |t| t != "bluetoothctl", true)), "sudo pacman -S --needed bluez-utils");
        let night = tools(Family::Fedora, |t| t != "hyprsunset", true);
        assert_eq!(command(&parse("ID=fedora"), &night), "sudo dnf copr enable lionheartp/Hyprland && sudo dnf install hyprsunset");
        assert_eq!(command(&parse("ID=mageia\nID_LIKE=\"mandriva fedora\""), &night), "sudo dnf install --skip-unavailable hyprsunset");
        assert_eq!(command(&parse("ID=void"), &tools(Family::Void, |t| t != "hyprsunset", true)), "");
        assert_eq!(command(&parse("ID=fedora"), &tools(Family::Fedora, |_| true, true)), "");
    }
}
