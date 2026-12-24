//! System state for the bar, control center and widgets, read from the
//! usual tools (wpctl, nmcli, bluetoothctl, powerprofilesctl, playerctl,
//! brightnessctl) and /proc, /sys.

use std::path::Path;
use std::process::{Command, Stdio};

/// What a program prints. In English, whatever your language is: nmcli and
/// others translate even the output that is made for programs.
pub fn out(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).env("LC_ALL", "C.UTF-8").env_remove("LANGUAGE").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn run(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Starts a program detached from Flakes.
pub fn spawn(cmd: &str, args: &[&str]) {
    if let Ok(mut c) = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        // reaped when it ends (no <defunct> leftovers)
        std::thread::spawn(move || { let _ = c.wait(); });
    }
}

pub fn have(cmd: &str) -> bool {
    std::env::var("PATH").unwrap_or_default().split(':').any(|d| std::path::Path::new(d).join(cmd).is_file())
}

/// Local time with strftime.
pub fn strftime(fmt: &str) -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let mut buf = [0u8; 128];
        let f = std::ffi::CString::new(fmt).unwrap_or_default();
        let n = libc::strftime(buf.as_mut_ptr() as *mut libc::c_char, buf.len(), f.as_ptr(), &tm);
        String::from_utf8_lossy(&buf[..n]).into_owned()
    }
}

/// Can this command line be run (its first word)?
pub fn runs(line: &str) -> bool {
    let bin = line.split_whitespace().next().unwrap_or("");
    if bin.starts_with('/') { Path::new(bin).exists() } else { !bin.is_empty() && have(bin) }
}

pub const TERMINALS: &[&str] = &["kitty", "ghostty", "foot", "alacritty", "wezterm", "konsole", "ptyxis", "gnome-terminal", "kgx", "cosmic-term", "xfce4-terminal", "x-terminal-emulator", "xterm"];
pub const FILES: &[&str] = &["dolphin", "nautilus", "thunar", "nemo", "pcmanfm-qt", "pcmanfm", "cosmic-files", "io.elementary.files", "caja"];
pub const BROWSERS: &[&str] = &["firefox", "firefox-esr", "zen-browser", "zen", "librewolf", "brave", "brave-browser", "google-chrome-stable", "google-chrome", "chromium", "chromium-browser",
    "vivaldi-stable", "vivaldi", "microsoft-edge-stable", "opera", "helium-browser", "epiphany", "falkon"];

/// Your choice, or if that is not installed the first one of `others` that is.
pub fn or_first(wanted: &str, others: &[&str]) -> String {
    if runs(wanted) { return wanted.into(); }
    others.iter().find(|t| have(t)).map(|t| t.to_string()).unwrap_or_else(|| wanted.into())
}

pub fn terminal(wanted: &str) -> String { or_first(wanted, TERMINALS) }

/// `cmd` in a window of that terminal. Most know xterm's -e.
pub fn in_terminal(term: &str, cmd: &str) -> String {
    let bin = term.split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("");
    let flag = match bin { "gnome-terminal" | "ptyxis" | "kgx" | "cosmic-term" => "--", "xfce4-terminal" => "-x", _ => "-e" };
    format!("{term} {flag} {cmd}")
}

// ------------------------------------------------------------ sound

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio { pub volume: f32, pub muted: bool, pub mic: f32, pub mic_muted: bool }

// PipeWire's wpctl; pactl where PulseAudio still is the sound server
const SINK: &str = "@DEFAULT_AUDIO_SINK@";
const SOURCE: &str = "@DEFAULT_AUDIO_SOURCE@";

fn sound(dev: &str) -> (f32, bool) {
    if have("wpctl") {
        // "Volume: 0.45 [MUTED]"
        let s = out("wpctl", &["get-volume", dev]).unwrap_or_default();
        return (s.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0.0), s.contains("MUTED"));
    }
    let (kind, dev) = if dev == SINK { ("sink", "@DEFAULT_SINK@") } else { ("source", "@DEFAULT_SOURCE@") };
    let get = |what: &str| out("pactl", &[&format!("get-{kind}-{what}"), dev]).unwrap_or_default();
    (percent(&get("volume")) / 100.0, get("mute").contains("yes"))
}

/// The first "45%" in a text.
fn percent(s: &str) -> f32 { s.split_whitespace().find_map(|w| w.strip_suffix('%')?.parse().ok()).unwrap_or(0.0) }

fn sound_set(dev: &str, volume: f32) {
    let v = volume.clamp(0.0, 1.0);
    if have("wpctl") { run("wpctl", &["set-volume", "-l", "1.0", dev, &format!("{v:.2}")]); return; }
    let (kind, dev) = if dev == SINK { ("sink", "@DEFAULT_SINK@") } else { ("source", "@DEFAULT_SOURCE@") };
    run("pactl", &[&format!("set-{kind}-volume"), dev, &format!("{:.0}%", v * 100.0)]);
}

fn sound_mute(dev: &str, how: &str) {
    if have("wpctl") { run("wpctl", &["set-mute", dev, how]); return; }
    let (kind, dev) = if dev == SINK { ("sink", "@DEFAULT_SINK@") } else { ("source", "@DEFAULT_SOURCE@") };
    run("pactl", &[&format!("set-{kind}-mute"), dev, how]);
}

pub fn audio() -> Audio {
    let (volume, muted) = sound(SINK);
    let (mic, mic_muted) = sound(SOURCE);
    Audio { volume, muted, mic, mic_muted }
}

pub fn set_volume(v: f32) { sound_set(SINK, v); }
pub fn step_volume(up: bool) {
    sound_mute(SINK, "0");
    if have("wpctl") { run("wpctl", &["set-volume", "-l", "1.0", SINK, if up { "5%+" } else { "5%-" }]); return; }
    sound_set(SINK, sound(SINK).0 + if up { 0.05 } else { -0.05 });
}
pub fn toggle_mute() { sound_mute(SINK, "toggle"); }
pub fn set_mic(v: f32) { sound_set(SOURCE, v); }
pub fn toggle_mic() { sound_mute(SOURCE, "toggle"); }

// ------------------------------------------------------------ brightness

/// (0..1, true) for a laptop backlight.
pub fn brightness() -> Option<f32> {
    let dir = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().next()?.path();
    let num = |f: &str| std::fs::read_to_string(dir.join(f)).ok()?.trim().parse::<f32>().ok();
    let max = num("max_brightness")?;
    (max > 0.0).then_some(num("brightness")? / max)
}
pub fn set_brightness(v: f32) { run("brightnessctl", &["-c", "backlight", "set", &format!("{}%", (v.clamp(0.01, 1.0) * 100.0).round())]); }
pub fn step_brightness(up: bool) { run("brightnessctl", &["-c", "backlight", "set", if up { "5%+" } else { "5%-" }]); }

// ------------------------------------------------------------ network

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetState {
    /// "ethernet", "wifi" or ""
    pub kind: String,
    pub name: String,
    pub strength: i32,
    pub wifi_on: bool,
    /// this computer has Wi-Fi, and NetworkManager to switch it
    pub has_wifi: bool,
}

pub fn network() -> NetState {
    let Some(devices) = out("nmcli", &["-t", "-f", "TYPE,STATE,CONNECTION", "device"]) else { return links(Path::new("/sys/class/net")) };
    let mut n = NetState { wifi_on: out("nmcli", &["radio", "wifi"]).is_some_and(|s| s.trim() == "enabled"), ..Default::default() };
    // TYPE:STATE:CONNECTION
    for l in devices.lines() {
        let f: Vec<&str> = l.split(':').collect();
        n.has_wifi |= f[0] == "wifi";
        if f.len() < 3 || f[1] != "connected" { continue; }
        if f[0] == "ethernet" && n.kind.is_empty() { n.kind = "ethernet".into(); n.name = f[2].into(); }
        if f[0] == "wifi" && n.kind != "ethernet" { n.kind = "wifi".into(); n.name = f[2].into(); }
    }
    if n.kind == "wifi" {
        for l in out("nmcli", &["-t", "-f", "ACTIVE,SIGNAL", "device", "wifi", "list", "--rescan", "no"]).unwrap_or_default().lines() {
            if let Some(s) = l.strip_prefix("yes:") { n.strength = s.parse().unwrap_or(0); }
        }
    }
    n
}

/// Without NetworkManager (iwd, systemd-networkd, dhcpcd ...): what is
/// connected, from the kernel. Then only to look at.
fn links(net: &Path) -> NetState {
    let mut n = NetState::default();
    let mut devices: Vec<_> = std::fs::read_dir(net).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    devices.sort();
    for d in devices {
        // real ones, not bridges, tunnels and containers
        if !d.join("device").exists() || std::fs::read_to_string(d.join("operstate")).unwrap_or_default().trim() != "up" { continue; }
        let name = d.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        if !d.join("wireless").exists() { n.kind = "ethernet".into(); n.name = name; break; }
        if n.kind.is_empty() {
            let link = out("iw", &["dev", &name, "link"]).unwrap_or_default();
            let get = |k: &str| link.lines().find_map(|l| l.trim().strip_prefix(k)).map(|v| v.trim().to_string());
            // -90 dBm is hardly there, -40 is next to it
            n.strength = get("signal:").and_then(|s| s.split_whitespace().next()?.parse::<i32>().ok()).map(|dbm| ((dbm + 90) * 2).clamp(5, 100)).unwrap_or(75);
            n.name = get("SSID:").unwrap_or(name);
            n.kind = "wifi".into();
        }
    }
    n
}

#[derive(Clone, Debug, Default)]
pub struct Wifi { pub ssid: String, pub strength: i32, pub secure: bool, pub active: bool, pub known: bool }

pub fn wifi_list(rescan: bool) -> Vec<Wifi> {
    let known: Vec<String> = out("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"]).unwrap_or_default()
        .lines().filter(|l| l.ends_with(":802-11-wireless")).map(|l| l.trim_end_matches(":802-11-wireless").replace("\\:", ":")).collect();
    let mut v: Vec<Wifi> = vec![];
    let list = out("nmcli", &["-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list", "--rescan", if rescan { "yes" } else { "no" }]).unwrap_or_default();
    for l in list.lines() {
        // IN-USE:SIGNAL:SECURITY:SSID (SSID may contain escaped colons)
        let mut parts = l.splitn(4, ':');
        let (Some(inuse), Some(sig), Some(sec), Some(ssid)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { continue };
        let ssid = ssid.replace("\\:", ":");
        if ssid.is_empty() || v.iter().any(|w| w.ssid == ssid) { continue; }
        v.push(Wifi { known: known.contains(&ssid), ssid, strength: sig.parse().unwrap_or(0), secure: !sec.is_empty() && sec != "--", active: inuse == "*" });
    }
    v.sort_by(|a, b| b.active.cmp(&a.active).then(b.strength.cmp(&a.strength)));
    v
}

pub fn wifi_connect(ssid: &str, password: &str) -> bool {
    if password.is_empty() {
        run("nmcli", &["connection", "up", "id", ssid]) || run("nmcli", &["device", "wifi", "connect", ssid])
    } else {
        run("nmcli", &["device", "wifi", "connect", ssid, "password", password])
    }
}

pub fn set_wifi(on: bool) { run("nmcli", &["radio", "wifi", if on { "on" } else { "off" }]); }

// ------------------------------------------------------------ bluetooth

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bt { pub has: bool, pub on: bool, pub connected: String }

#[derive(Clone, Debug, Default)]
pub struct BtDev { pub mac: String, pub name: String, pub connected: bool, pub paired: bool }

pub fn bluetooth() -> Bt {
    if !have("bluetoothctl") { return Bt::default(); }
    // without an adapter: "No default controller available"
    let show = out("bluetoothctl", &["show"]).unwrap_or_default();
    let (has, on) = (show.contains("Powered:"), show.contains("Powered: yes"));
    let connected = if on {
        out("bluetoothctl", &["devices", "Connected"]).unwrap_or_default().lines().next()
            .and_then(|l| l.splitn(3, ' ').nth(2)).unwrap_or_default().to_string()
    } else { String::new() };
    Bt { has, on, connected }
}

pub fn bt_devices() -> Vec<BtDev> {
    let list = |which: &str| -> Vec<(String, String)> {
        out("bluetoothctl", &["devices", which]).unwrap_or_default().lines()
            .filter_map(|l| { let mut p = l.splitn(3, ' '); p.next()?; Some((p.next()?.to_string(), p.next().unwrap_or("").to_string())) })
            .collect()
    };
    let connected: Vec<String> = list("Connected").into_iter().map(|d| d.0).collect();
    let paired: Vec<String> = list("Paired").into_iter().map(|d| d.0).collect();
    let mut v: Vec<BtDev> = out("bluetoothctl", &["devices"]).unwrap_or_default().lines()
        .filter_map(|l| { let mut p = l.splitn(3, ' '); p.next()?; Some((p.next()?.to_string(), p.next().unwrap_or("").to_string())) })
        .filter(|(mac, name)| !name.is_empty() && name.replace('-', ":") != *mac)
        .map(|(mac, name)| BtDev { connected: connected.contains(&mac), paired: paired.contains(&mac), mac, name })
        .collect();
    v.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.paired.cmp(&a.paired)).then(a.name.cmp(&b.name)));
    v
}

pub fn set_bluetooth(on: bool) {
    if on { run("rfkill", &["unblock", "bluetooth"]); }
    run("bluetoothctl", &["power", if on { "on" } else { "off" }]);
}

pub fn bt_scan() { run("bluetoothctl", &["--timeout", "8", "scan", "on"]); }

pub fn bt_toggle_device(d: &BtDev) {
    if d.connected { run("bluetoothctl", &["disconnect", &d.mac]); return; }
    if !d.paired { run("bluetoothctl", &["--timeout", "20", "pair", &d.mac]); run("bluetoothctl", &["trust", &d.mac]); }
    run("bluetoothctl", &["--timeout", "15", "connect", &d.mac]);
}

// ------------------------------------------------------------ power

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Battery { pub percent: i32, pub charging: bool }

pub fn battery() -> Option<Battery> {
    let rd = std::fs::read_dir("/sys/class/power_supply").ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if std::fs::read_to_string(p.join("type")).ok()?.trim() != "Battery" { continue; }
        if std::fs::read_to_string(p.join("scope")).is_ok_and(|s| s.trim() == "Device") { continue; }
        let percent = std::fs::read_to_string(p.join("capacity")).ok()?.trim().parse().ok()?;
        let st = std::fs::read_to_string(p.join("status")).unwrap_or_default();
        return Some(Battery { percent, charging: st.trim() == "Charging" || st.trim() == "Full" });
    }
    None
}

// power-profiles-daemon, or tuned (Fedora) under the same name. busctl is
// quick and there with systemd; powerprofilesctl is a Python program.
const PROFILES: [&str; 3] = ["net.hadess.PowerProfiles", "/net/hadess/PowerProfiles", "net.hadess.PowerProfiles"];

fn profiles_get(what: &str) -> Option<String> {
    let [a, b, c] = PROFILES;
    out("busctl", &["--system", "get-property", a, b, c, what])
}

/// "power-saver", "balanced", "performance", or "" where nothing manages it.
pub fn profile() -> String {
    profiles_get("ActiveProfile").and_then(|s| s.split('"').nth(1).map(String::from))
        .or_else(|| out("powerprofilesctl", &["get"]).map(|s| s.trim().to_string())).unwrap_or_default()
}

pub fn set_profile(p: &str) {
    if p.is_empty() { return; }
    let [a, b, c] = PROFILES;
    if !run("busctl", &["--system", "set-property", a, b, c, "ActiveProfile", "s", p]) { run("powerprofilesctl", &["set", p]); }
}

pub fn next_profile(cur: &str) -> &'static str {
    let have_perf = profiles_get("Profiles").or_else(|| out("powerprofilesctl", &["list"])).is_some_and(|s| s.contains("performance"));
    match cur {
        "power-saver" => "balanced",
        "balanced" if have_perf => "performance",
        "balanced" => "power-saver",
        _ => "power-saver",
    }
}

// ------------------------------------------------------------ media

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Media { pub has: bool, pub playing: bool, pub title: String, pub artist: String, pub art: String }

pub fn parse_media(line: &str) -> Media {
    // status \t title \t artist \t artUrl
    let f: Vec<&str> = line.split('\t').collect();
    if f.len() < 2 || f[0].is_empty() { return Media::default(); }
    Media {
        has: true,
        playing: f[0] == "Playing",
        title: f.get(1).unwrap_or(&"").to_string(),
        artist: f.get(2).unwrap_or(&"").to_string(),
        art: f.get(3).unwrap_or(&"").to_string(),
    }
}

pub const MEDIA_FORMAT: &str = "{{status}}\t{{title}}\t{{artist}}\t{{mpris:artUrl}}";

pub fn media_now() -> Media {
    out("playerctl", &["metadata", "--format", MEDIA_FORMAT]).map(|s| parse_media(s.trim_end())).unwrap_or_default()
}

pub fn media(cmd: &str) { run("playerctl", &[cmd]); }

/// A local file for the cover art (downloads http covers once).
pub fn art_file(url: &str) -> Option<std::path::PathBuf> {
    if let Some(p) = url.strip_prefix("file://") {
        let p = std::path::PathBuf::from(percent_decode(p));
        return p.exists().then_some(p);
    }
    if url.starts_with("http") {
        let name = format!("{:x}.img", fnv(url));
        let dest = crate::config::cache_dir().join("art").join(name);
        if dest.exists() { return Some(dest); }
        let _ = std::fs::create_dir_all(dest.parent()?);
        if run("curl", &["-fsSL", "--max-time", "6", "-o", &dest.to_string_lossy(), url]) { return Some(dest); }
    }
    None
}

pub fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) { out.push(v); i += 3; continue; }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ------------------------------------------------------------ system info

#[derive(Clone, Debug, Default)]
pub struct Info { pub os: String, pub kernel: String, pub cpu: String, pub gpu: String, pub user: String }

pub fn info() -> Info {
    let os = crate::distro::os_release().lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string()).unwrap_or_else(|| "Linux".into());
    let kernel = out("uname", &["-r"]).unwrap_or_default().trim().to_string();
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default().lines()
        .find_map(|l| l.strip_prefix("model name")).and_then(|l| l.split_once(':')).map(|(_, v)| processor(v))
        // ARM boards say what they are: "Raspberry Pi 5 Model B Rev 1.0"
        .or_else(|| std::fs::read_to_string("/proc/device-tree/model").ok().map(|s| s.trim_end_matches('\0').to_string())).unwrap_or_default();
    let gpu = out("fastfetch", &["-c", "none", "-s", "gpu", "--format", "json"]).and_then(|s| fetched(&s))
        .or_else(|| out("lspci", &[]).and_then(|s| {
            let cards: Vec<&str> = s.lines().filter(|l| l.contains("VGA") || l.contains("3D") || l.contains("Display controller")).collect();
            cards.iter().find(|l| l.contains("NVIDIA")).or(cards.first()).map(|l| card(l))
        }))
        // without either: at least whose it is
        .or_else(|| std::fs::read_dir("/sys/class/drm").ok()?.flatten().find_map(|e| match std::fs::read_to_string(e.path().join("device/vendor")).ok()?.trim() {
            "0x10de" => Some("NVIDIA graphics".into()), "0x1002" => Some("AMD graphics".into()), "0x8086" => Some("Intel graphics".into()), _ => None
        })).unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_default();
    let full = out("getent", &["passwd", &user]).and_then(|s| s.split(':').nth(4).map(|g| g.split(',').next().unwrap_or("").to_string())).filter(|s| !s.is_empty());
    Info { os, kernel, cpu, gpu, user: full.unwrap_or(user) }
}

/// "13th Gen Intel(R) Core(TM) i7-13700K CPU @ 3.40GHz" without the noise.
fn processor(name: &str) -> String {
    let n = name.replace("(R)", "").replace("(TM)", "").replace("(tm)", "").replace("-Core Processor", "-Core");
    let n = [" with Radeon", " w/ Radeon", " CPU @", " @ "].iter().fold(n.as_str(), |n, end| n.split(end).next().unwrap_or(n)).to_string();
    n.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// fastfetch knows the cards by the names in the shops; with two, the big one.
fn fetched(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let cards = v[0]["result"].as_array()?;
    let c = cards.iter().find(|c| c["type"] == "Discrete").or(cards.first())?;
    let (vendor, name) = (c["vendor"].as_str().unwrap_or(""), c["name"].as_str()?);
    if name.is_empty() { None } else if name.starts_with(vendor) { Some(name.into()) } else { Some(format!("{vendor} {name}")) }
}

/// A card from lspci: "... Advanced Micro Devices, Inc. [AMD/ATI] Navi 33
/// [Radeon RX 7600/7600 XT] (rev cf)" is an "AMD Radeon RX 7600".
fn card(line: &str) -> String {
    let t = line.split_once(": ").map_or(line, |x| x.1).split(" (rev").next().unwrap_or("").trim();
    let vendor = [("NVIDIA", "NVIDIA"), ("Advanced Micro Devices", "AMD"), ("Intel", "Intel")].iter().find(|v| t.contains(v.0)).map(|v| v.1);
    match (vendor, t.rfind('[')) {
        (Some(v), Some(i)) if t.ends_with(']') => format!("{v} {}", t[i + 1..t.len() - 1].split(['/', ',']).next().unwrap_or("").trim()),
        _ => t.replace(" Corporation", ""),
    }
}

pub fn uptime() -> String {
    let secs = std::fs::read_to_string("/proc/uptime").ok().and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0) as u64;
    let (d, h, m) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60);
    if d > 0 { format!("{d}d {h}h {m}m") } else if h > 0 { format!("{h}h {m}m") } else { format!("{m} min") }
}

/// Installed packages, whatever installs them here: "1662 (pacman), 20 (flatpak)".
pub fn packages() -> String {
    let entries = |dir: &str| std::fs::read_dir(dir).map(|r| r.flatten().filter(|e| e.path().is_dir()).count()).unwrap_or(0);
    let lines = |cmd: &str, args: &[&str]| if have(cmd) { out(cmd, args).map(|s| s.lines().filter(|l| !l.trim().is_empty()).count()).unwrap_or(0) } else { 0 };
    let text = |file: &str| std::fs::read_to_string(file).unwrap_or_default();
    // from their own files where that is quick, else by asking
    let counts = [
        (entries("/var/lib/pacman/local"), "pacman"),
        (dpkg(&text("/var/lib/dpkg/status")), "dpkg"),
        (if std::path::Path::new("/var/lib/dpkg/status").exists() { 0 } else { lines("rpm", &["-qa"]) }, "rpm"),
        (lines("xbps-query", &["-l"]), "xbps"),
        (["/lib/apk/db/installed", "/usr/lib/apk/db/installed"].iter().map(|f| text(f).lines().filter(|l| l.starts_with("P:")).count()).max().unwrap_or(0), "apk"),
        (std::fs::read_dir("/var/db/pkg").map(|r| r.flatten().map(|c| entries(&c.path().to_string_lossy())).sum()).unwrap_or(0), "portage"),
        (entries("/var/lib/eopkg/package"), "eopkg"),
        (if crate::config::nixos() { lines("nix-store", &["--query", "--requisites", "/run/current-system/sw"]) } else { 0 }, "nix"),
        (entries("/var/lib/snapd/snap").max(entries("/snap")).saturating_sub(1), "snap"),
        (lines("flatpak", &["list", "--app", "--columns=application"]), "flatpak"),
    ];
    counts.iter().filter(|c| c.0 > 0).map(|(n, from)| format!("{n} ({from})")).collect::<Vec<_>>().join(", ")
}

/// Debian's package list: the ones that are really installed.
fn dpkg(status: &str) -> usize { status.lines().filter(|l| l.starts_with("Status:") && l.ends_with(" installed")).count() }

/// "suspend", "reboot" or "poweroff": systemd, or elogind's loginctl where
/// there is no systemd (Void, Alpine, Artix, Gentoo with OpenRC).
pub fn power(what: &str) {
    let systemd = std::path::Path::new("/run/systemd/system").exists();
    if !systemd && have("loginctl") { spawn("loginctl", &[what]); } else { spawn("systemctl", &[what]); }
}

/// The windows that ask for your password when an app needs it (polkit
/// agents), where distributions put them.
const AGENTS: &[&str] = &[
    "/usr/lib/hyprpolkitagent/hyprpolkitagent", "/usr/libexec/hyprpolkitagent", "/run/current-system/sw/libexec/hyprpolkitagent",
    "/usr/lib/polkit-kde-authentication-agent-1", "/usr/libexec/polkit-kde-authentication-agent-1", "/usr/libexec/kf6/polkit-kde-authentication-agent-1",
    "/usr/lib/x86_64-linux-gnu/libexec/polkit-kde-authentication-agent-1", "/usr/lib/aarch64-linux-gnu/libexec/polkit-kde-authentication-agent-1",
    "/usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1", "/usr/libexec/polkit-gnome-authentication-agent-1", "/usr/lib/policykit-1-gnome/polkit-gnome-authentication-agent-1",
    "/usr/lib/mate-polkit/polkit-mate-authentication-agent-1", "/usr/libexec/polkit-mate-authentication-agent-1", "/usr/bin/lxqt-policykit-agent", "/usr/bin/lxpolkit", "/usr/bin/soteria",
];

pub fn password_agent() -> Option<&'static str> { AGENTS.iter().find(|a| Path::new(a).exists()).copied() }

/// Starts one, unless your config or systemd already did.
pub fn start_password_agent() {
    // /proc/PID/comm holds 15 letters
    let ours = |comm: &str| AGENTS.iter().any(|a| a.rsplit('/').next().unwrap_or("").chars().take(15).collect::<String>() == comm);
    let running = std::fs::read_dir("/proc").is_ok_and(|r| r.flatten().any(|e| std::fs::read_to_string(e.path().join("comm")).is_ok_and(|c| ours(c.trim_end()))));
    if !running { if let Some(a) = password_agent() { spawn(a, &[]); } }
}

pub struct Stats { prev: (u64, u64) }

impl Stats {
    pub fn new() -> Self { Stats { prev: (0, 0) } }
    /// (cpu 0..1, ram 0..1, ram text, gpu 0..1, cpu °C)
    pub fn sample(&mut self) -> (f32, f32, String, f32, i32) {
        let stat = std::fs::read_to_string("/proc/stat").unwrap_or_default();
        let nums: Vec<u64> = stat.lines().next().unwrap_or("").split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
        let idle = nums.get(3).copied().unwrap_or(0) + nums.get(4).copied().unwrap_or(0);
        let total: u64 = nums.iter().sum();
        let (pi, pt) = self.prev;
        self.prev = (idle, total);
        let cpu = if pt > 0 && total > pt { 1.0 - (idle - pi) as f32 / (total - pt) as f32 } else { 0.0 };
        let mem = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let kb = |k: &str| mem.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()).unwrap_or(0.0);
        let (tot, avail) = (kb("MemTotal:"), kb("MemAvailable:"));
        let ram = if tot > 0.0 { ((tot - avail) / tot) as f32 } else { 0.0 };
        let ram_text = format!("{:.1} / {:.0} GiB", (tot - avail) / 1048576.0, tot / 1048576.0);
        // asking would wake a sleeping card (laptops with two), and keep it awake
        let gpu = nvidia_awake(Path::new("/sys/bus/pci/devices")).then(|| out("nvidia-smi", &["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"])).flatten()
            .and_then(|s| s.trim().lines().next()?.trim().parse::<f32>().ok()).map(|v| v / 100.0)
            .or_else(|| {
                std::fs::read_dir("/sys/class/drm").ok()?.flatten()
                    .find_map(|e| std::fs::read_to_string(e.path().join("device/gpu_busy_percent")).ok()?.trim().parse::<f32>().ok())
                    .map(|v| v / 100.0)
            })
            .unwrap_or(0.0);
        (cpu.clamp(0.0, 1.0), ram, ram_text, gpu, cpu_temp())
    }
}

/// Is there an NVIDIA card, and is one awake?
fn nvidia_awake(pci: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(pci) else { return false };
    rd.flatten().map(|e| e.path()).any(|d| {
        let get = |f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_default().trim().to_string();
        get("vendor") == "0x10de" && get("class").starts_with("0x03") && get("power/runtime_status") != "suspended"
    })
}

fn cpu_temp() -> i32 {
    let Ok(rd) = std::fs::read_dir("/sys/class/hwmon") else { return 0 };
    for e in rd.flatten() {
        let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
        if ["k10temp", "coretemp", "zenpower", "cpu_thermal", "soc_thermal"].contains(&name.trim()) {
            if let Some(t) = std::fs::read_to_string(e.path().join("temp1_input")).ok().and_then(|s| s.trim().parse::<i32>().ok()) { return t / 1000; }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_line() {
        let m = parse_media("Playing\tSong\tBand\tfile:///tmp/a%20b.png");
        assert!(m.playing && m.has);
        assert_eq!(m.artist, "Band");
        assert_eq!(percent_decode("/tmp/a%20b.png"), "/tmp/a b.png");
        assert!(!parse_media("").has);
    }
    #[test]
    fn terminals_and_their_flags() {
        assert_eq!(in_terminal("kitty", "btop"), "kitty -e btop");
        assert_eq!(in_terminal("/usr/bin/kgx --tab", "btop"), "/usr/bin/kgx --tab -- btop");
        assert_eq!(in_terminal("xfce4-terminal", "btop"), "xfce4-terminal -x btop");
        assert!(runs("sh -c true") && !runs("") && !runs("/nowhere/at-all") && !runs("no-such-program-1"));
        assert_eq!(or_first("no-such-program-1 --x", &["no-such-program-2", "sh"]), "sh");
        assert_eq!(or_first("no-such-program-1 --x", &[]), "no-such-program-1 --x");
    }
    #[test]
    fn names_of_the_hardware() {
        assert_eq!(processor(" 13th Gen Intel(R) Core(TM) i7-13700K"), "13th Gen Intel Core i7-13700K");
        assert_eq!(processor("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz"), "Intel Core i7-8700K");
        assert_eq!(processor("AMD Ryzen 7 7840U w/ Radeon  780M Graphics"), "AMD Ryzen 7 7840U");
        assert_eq!(processor("AMD Ryzen 9 9950X3D 16-Core Processor"), "AMD Ryzen 9 9950X3D 16-Core");
        assert_eq!(card("03:00.0 VGA compatible controller: Advanced Micro Devices, Inc. [AMD/ATI] Navi 33 [Radeon RX 7600/7600 XT/7600M XT] (rev cf)"), "AMD Radeon RX 7600");
        assert_eq!(card("00:02.0 VGA compatible controller: Intel Corporation Raptor Lake-S GT1 [UHD Graphics 770] (rev 04)"), "Intel UHD Graphics 770");
        assert_eq!(card("01:00.0 VGA compatible controller: NVIDIA Corporation GB203 [GeForce RTX 5070 Ti] (rev a1)"), "NVIDIA GeForce RTX 5070 Ti");
        assert_eq!(card("00:01.0 VGA compatible controller: Red Hat, Inc. Virtio 1.0 GPU (rev 01)"), "Red Hat, Inc. Virtio 1.0 GPU");
        let two = r#"[{"type":"GPU","result":[{"name":"Radeon 610M","type":"Integrated","vendor":"AMD"},{"name":"GeForce RTX 5070 Ti","type":"Discrete","vendor":"NVIDIA"}]}]"#;
        assert_eq!(fetched(two).as_deref(), Some("NVIDIA GeForce RTX 5070 Ti"));
        assert_eq!(fetched(r#"[{"type":"GPU","result":[]}]"#).or(fetched("oops")), None);
    }
    #[test]
    fn volumes() {
        assert_eq!(percent("Volume: front-left: 29491 /  45% / -20,81 dB,   front-right: 65536 / 100% / 0,00 dB"), 45.0);
        assert_eq!(percent(""), 0.0);
    }
    #[test]
    fn without_networkmanager() {
        let d = std::env::temp_dir().join(format!("flakes-net-test-{}", std::process::id()));
        let dev = |name: &str, state: &str, dirs: &[&str]| {
            for x in dirs { std::fs::create_dir_all(d.join(name).join(x)).unwrap(); }
            std::fs::create_dir_all(d.join(name)).unwrap();
            std::fs::write(d.join(name).join("operstate"), format!("{state}\n")).unwrap();
        };
        dev("docker0", "up", &[]);
        dev("lo", "unknown", &[]);
        assert_eq!(links(&d), NetState::default());
        dev("wlan-test", "up", &["device", "wireless"]);
        let n = links(&d);
        assert_eq!((n.kind.as_str(), n.name.as_str(), n.strength, n.has_wifi), ("wifi", "wlan-test", 75, false));
        // the cable is what is used
        dev("enp3s0", "down", &["device"]);
        assert_eq!(links(&d).kind, "wifi");
        dev("enp3s0", "up", &["device"]);
        assert_eq!((links(&d).kind.as_str(), links(&d).name.as_str()), ("ethernet", "enp3s0"));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_sleeping_nvidia_card() {
        let d = std::env::temp_dir().join(format!("flakes-pci-test-{}", std::process::id()));
        let dev = |id: &str, vendor: &str, class: &str, state: &str| {
            std::fs::create_dir_all(d.join(id).join("power")).unwrap();
            for (f, v) in [("vendor", vendor), ("class", class), ("power/runtime_status", state)] { std::fs::write(d.join(id).join(f), format!("{v}\n")).unwrap(); }
        };
        dev("0000:00:02.0", "0x8086", "0x030000", "active");
        dev("0000:01:00.1", "0x10de", "0x040300", "active"); // its sound part
        assert!(!nvidia_awake(&d));
        dev("0000:01:00.0", "0x10de", "0x030000", "suspended");
        assert!(!nvidia_awake(&d));
        dev("0000:01:00.0", "0x10de", "0x030000", "active");
        assert!(nvidia_awake(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn debian_packages() {
        let s = "Package: a\nStatus: install ok installed\n\nPackage: b\nStatus: deinstall ok config-files\n\nPackage: c\nStatus: hold ok installed\n";
        assert_eq!(dpkg(s), 2);
        assert_eq!(dpkg(""), 0);
    }
    #[test]
    fn profiles_cycle() {
        assert_eq!(next_profile("performance"), "power-saver");
        assert_eq!(next_profile("power-saver"), "balanced");
    }
}
