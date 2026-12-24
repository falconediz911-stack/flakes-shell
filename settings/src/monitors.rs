//! Settings → Monitors: the screens Hyprland has, the rules that set them,
//! and the file the Flakes session reads them from at every login
//! (~/.config/hypr/flakes/monitors.lua).

use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Mon {
    pub name: String,
    /// "ASUSTek PG32UCDMR"
    pub model: String,
    pub on: bool,
    /// the mode; 0 x 0 is the monitor's preferred one
    pub w: u32,
    pub h: u32,
    pub hz: f64,
    /// where, in logical pixels (as Hyprland counts them)
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    /// 0 normal, 1 90°, 2 180°, 3 270° (4 to 7 the same, flipped)
    pub transform: u8,
    /// variable refresh: 0 off, 1 on, 2 only for fullscreen
    pub vrr: u8,
    /// colour management: "auto", "wide", "hdr" ...
    pub cm: String,
    /// bits per colour: 8 or 10
    pub bits: u8,
    /// shows what this other monitor shows ("" when it has its own picture)
    pub mirror: String,
    /// width, height, refresh rate; the biggest first
    pub modes: Vec<(u32, u32, f64)>,
    pub can_vrr: bool,
    pub can_hdr: bool,
}

/// What Hyprland's `cm` takes.
const CM: &[&str] = &["auto", "srgb", "wide", "edid", "hdr", "hdredid", "dcip3", "dp3", "adobe"];

impl Mon {
    pub fn hdr(&self) -> bool { self.cm.starts_with("hdr") }

    /// HDR needs 10 bits; without it, colours as Hyprland picks them.
    pub fn set_hdr(&mut self, on: bool) {
        if on { self.cm = "hdr".into(); self.bits = 10; } else { self.cm = "auto".into(); self.bits = 8; }
    }

    /// Its size on the desktop, in logical pixels.
    pub fn size(&self) -> (i32, i32) {
        let (w, h) = if self.w == 0 { (1920, 1080) } else { (self.w, self.h) };
        let (w, h) = if self.transform % 2 == 1 { (h, w) } else { (w, h) };
        let s = if self.scale > 0.0 { self.scale } else { 1.0 };
        ((w as f64 / s).round() as i32, (h as f64 / s).round() as i32)
    }

    /// Where it is and how big: nothing when it is off or shows another one.
    fn area(&self) -> Option<(i32, i32, i32, i32)> {
        (self.on && self.mirror.is_empty()).then(|| { let (w, h) = self.size(); (self.x, self.y, w, h) })
    }

    /// The Hyprland rule for it. Everything is said: Hyprland adds a new rule
    /// to the one it had, so what is left out would stay as it was (a monitor
    /// would stay off, HDR on).
    pub fn rule(&self) -> String {
        let out = crate::hypr::lua_str(&self.name);
        if !self.on { return format!("hl.monitor({{ output = {out}, disabled = true }})"); }
        let mode = if self.w == 0 { "preferred".to_string() } else { format!("{}x{}@{:.2}", self.w, self.h, self.hz) };
        let cm = if CM.contains(&self.cm.as_str()) { self.cm.as_str() } else { "auto" };
        let mut r = format!("hl.monitor({{ output = {out}, disabled = false, mode = \"{mode}\", position = \"{}x{}\", scale = {}, transform = {}, vrr = {}, cm = \"{cm}\", bitdepth = {}",
            self.x, self.y, num(self.scale), self.transform, self.vrr, self.bits);
        if !self.mirror.is_empty() { r += &format!(", mirror = {}", crate::hypr::lua_str(&self.mirror)); }
        r + " })"
    }
}

/// 1.333333, 1.25, 2
pub fn num(v: f64) -> String {
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// "240 Hz", "119.88 Hz"
pub fn hz_name(hz: f64) -> String {
    if (hz - hz.round()).abs() < 0.02 { format!("{:.0} Hz", hz.round()) } else { format!("{hz:.2} Hz") }
}

fn parse_mode(m: &str) -> Option<(u32, u32, f64)> {
    let (size, hz) = m.trim().trim_end_matches("Hz").split_once('@')?;
    let (w, h) = size.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?, hz.parse().ok()?))
}

/// What a saved rule says for this monitor: `vrr = 2` -> "2".
fn saved(text: &str, name: &str, key: &str) -> Option<String> {
    let line = text.lines().map(str::trim).filter(|l| l.starts_with("hl.monitor(")).find(|l| output_of(l).as_deref() == Some(name))?;
    let rest = line.split(&format!(" {key} = ")).nth(1)?;
    Some(rest.split([',', ' ', '}']).next()?.trim_matches('"').to_string())
}

fn output_of(line: &str) -> Option<String> {
    let rest = line.split("output").nth(1)?.trim_start().strip_prefix('=')?;
    rest.split('"').nth(1).map(String::from)
}

/// The monitors in Hyprland's answer to `j/monitors all`, and what the saved
/// file says for the settings Hyprland does not report.
pub fn from_json(json: &str, file: &str) -> Vec<Mon> {
    let list: Vec<Value> = serde_json::from_str(json).unwrap_or_default();
    list.iter().filter_map(|m| {
        let name = m["name"].as_str()?.to_string();
        let mut modes: Vec<(u32, u32, f64)> = m["availableModes"].as_array().map(|a| a.iter().filter_map(|x| parse_mode(x.as_str()?)).collect()).unwrap_or_default();
        modes.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)).then(b.0.cmp(&a.0)).then(b.2.total_cmp(&a.2)));
        modes.dedup_by(|a, b| (a.0, a.1) == (b.0, b.1) && (a.2 - b.2).abs() < 0.005);
        let text = |k: &str| m[k].as_str().unwrap_or("").trim().to_string();
        let make = text("make").split_whitespace().next().unwrap_or("").to_string();
        let model = [make, text("model")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        let hw = &m["hardwareDetails"];
        let int = |k: &str| m[k].as_i64().unwrap_or(0);
        let mirror = text("mirrorOf");
        Some(Mon {
            model: if model.is_empty() { text("description") } else { model },
            on: !m["disabled"].as_bool().unwrap_or(false),
            w: int("width").max(0) as u32,
            h: int("height").max(0) as u32,
            hz: m["refreshRate"].as_f64().unwrap_or(60.0),
            x: int("x") as i32,
            y: int("y") as i32,
            // Hyprland counts in 120ths: 1.3333334 is 160/120
            scale: m["scale"].as_f64().map(|s| (s * 120.0).round() / 120.0).filter(|s| *s > 0.0).unwrap_or(1.0),
            transform: int("transform").clamp(0, 7) as u8,
            vrr: saved(file, &name, "vrr").and_then(|v| v.parse().ok()).unwrap_or(if m["vrr"].as_bool() == Some(true) { 1 } else { 0 }),
            cm: Some(text("colorManagementPreset")).filter(|c| CM.contains(&c.as_str())).unwrap_or_else(|| "auto".into()),
            bits: if text("currentFormat").contains("101010") { 10 } else { 8 },
            mirror: if mirror == "none" { String::new() } else { mirror },
            // older Hyprlands do not say: then it is offered
            can_vrr: hw["vrrCapable"].as_bool().unwrap_or(true),
            can_hdr: hw["hdr"].as_bool().unwrap_or(false),
            modes,
            name,
        })
    }).collect()
}

/// The monitors now. None: there is no Hyprland to ask.
pub fn read() -> Option<Vec<Mon>> {
    let json = crate::hypr::request("j/monitors all")?;
    Some(from_json(&json, &std::fs::read_to_string(file()).unwrap_or_default()))
}

fn gcd(a: u64, b: u64) -> u64 { if b == 0 { a } else { gcd(b, a % b) } }

/// The scales that split this mode into whole logical pixels, which is what
/// Hyprland takes (others it changes itself, with a warning): from 100% to
/// 300%, in quarters, thirds and fifths.
pub fn scales(w: u32, h: u32) -> Vec<f64> {
    if w == 0 || h == 0 { return vec![1.0, 1.25, 1.5, 2.0]; }
    let g = gcd(w as u64 * 120, h as u64 * 120);
    (120..=360u64).filter(|n| g % n == 0 && (n % 30 == 0 || n % 40 == 0 || n % 24 == 0)).map(|n| n as f64 / 120.0).collect()
}

/// The one of those closest to `s`.
pub fn nearest_scale(w: u32, h: u32, s: f64) -> f64 {
    scales(w, h).into_iter().min_by(|a, b| (a - s).abs().total_cmp(&(b - s).abs())).unwrap_or(1.0)
}

/// Top left at 0 x 0.
fn tidy(list: &mut [Mon]) {
    let areas: Vec<_> = list.iter().filter_map(Mon::area).collect();
    let (Some(x0), Some(y0)) = (areas.iter().map(|a| a.0).min(), areas.iter().map(|a| a.1).min()) else { return };
    for m in list.iter_mut().filter(|m| m.area().is_some()) { m.x -= x0; m.y -= y0; }
}

/// Monitor `i` was `old` (x, y, w, h) before it changed size, or turned off:
/// the ones that touched its right or bottom edge stay next to it.
pub fn resized(list: &mut [Mon], i: usize, old: (i32, i32, i32, i32)) {
    let (ox, oy, ow, oh) = old;
    let (nw, nh) = list[i].area().map(|a| (a.2, a.3)).unwrap_or((0, 0));
    for (j, m) in list.iter_mut().enumerate() {
        if j == i || m.area().is_none() { continue; }
        if (m.x - (ox + ow)).abs() <= 2 { m.x += nw - ow; }
        if (m.y - (oy + oh)).abs() <= 2 { m.y += nh - oh; }
    }
    tidy(list);
}

fn snap(v: i32, to: &[i32], within: i32) -> i32 {
    to.iter().copied().filter(|t| (t - v).abs() <= within).min_by_key(|t| (t - v).abs()).unwrap_or(v)
}

/// Monitor `i` was dropped at `x`, `y`: it goes next to the closest edge of
/// another one (touching, so the mouse can go across), lined up with it when
/// that is close.
pub fn place(list: &mut [Mon], i: usize, x: i32, y: i32) {
    let Some((_, _, w, h)) = list[i].area() else { return };
    let others: Vec<_> = list.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, m)| m.area()).collect();
    let mut best: Option<(i64, i32, i32)> = None;
    for &(ox, oy, ow, oh) in &others {
        let within = (h.min(oh) / 6).max(60);
        let sy = snap(y, &[oy, oy + oh - h], within).clamp(oy - h + 1, oy + oh - 1);
        let sx = snap(x, &[ox, ox + ow - w], within).clamp(ox - w + 1, ox + ow - 1);
        for (cx, cy) in [(ox + ow, sy), (ox - w, sy), (sx, oy - h), (sx, oy + oh)] {
            if others.iter().any(|&(px, py, pw, ph)| cx < px + pw && px < cx + w && cy < py + ph && py < cy + h) { continue; }
            let d = (cx - x) as i64 * (cx - x) as i64 + (cy - y) as i64 * (cy - y) as i64;
            if best.is_none_or(|b| d < b.0) { best = Some((d, cx, cy)); }
        }
    }
    let (x, y) = best.map(|b| (b.1, b.2)).unwrap_or((0, 0));
    list[i].x = x;
    list[i].y = y;
    tidy(list);
}

/// To the right of the others (a monitor that was just turned on).
pub fn at_the_end(list: &mut [Mon], i: usize) {
    list[i].x = list.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, m)| m.area()).map(|a| a.0 + a.2).max().unwrap_or(0);
    list[i].y = 0;
    tidy(list);
}

/// Makes Hyprland use them now. False if it said no.
pub fn apply(list: &[Mon]) -> bool {
    let lua: Vec<String> = list.iter().map(Mon::rule).collect();
    crate::hypr::request(&format!("eval {}", lua.join("; "))).is_some_and(|r| r.trim() == "ok")
}

pub fn file() -> PathBuf {
    crate::config::config_dir().parent().map(|p| p.to_path_buf()).unwrap_or_else(crate::config::home).join("hypr/flakes/monitors.lua")
}

/// The file with these rules; rules of monitors that are not plugged in now stay.
pub fn text(list: &[Mon], old: &str) -> String {
    let mut out = String::from("-- Your monitors, set in Flakes Settings → Monitors (which writes this file).\n");
    for l in old.lines().map(str::trim).filter(|l| l.starts_with("hl.monitor(")) {
        if !output_of(l).is_some_and(|o| list.iter().any(|m| m.name == o)) { out += l; out += "\n"; }
    }
    for m in list { out += &m.rule(); out += "\n"; }
    out
}

pub fn save(list: &[Mon]) -> std::io::Result<()> {
    let path = file();
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
    // a linked dotfile stays a link; one into the Nix store becomes a file
    let to = crate::config::real(&path);
    if to == path { let _ = std::fs::remove_file(&path); }
    std::fs::write(to, text(list, &old))
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"[{"name":"DP-1","description":"ASUSTek COMPUTER INC PG32UCDMR","make":"ASUSTek COMPUTER INC","model":"PG32UCDMR","width":3840,"height":2160,
        "refreshRate":240.0,"x":0,"y":0,"scale":1.3333334,"transform":0,"vrr":false,"disabled":false,"mirrorOf":"none","colorManagementPreset":"srgb",
        "availableModes":["3840x2160@60.00Hz","3840x2160@240.00Hz","2560x1440@144.00Hz","3840x2160@119.88Hz","3840x2160@240.00Hz"],
        "hardwareDetails":{"hdr":true,"vrrCapable":true}},
        {"name":"HDMI-A-1","description":"","make":"","model":"","width":1920,"height":1080,"refreshRate":60.0,"x":2880,"y":0,"scale":1.0,"transform":1,"vrr":false,"disabled":true,"availableModes":[]}]"#;

    fn two() -> Vec<Mon> { from_json(JSON, "hl.monitor({ output = \"DP-1\", mode = \"3840x2160@240.00\", vrr = 2 })\n") }

    #[test]
    fn what_hyprland_says() {
        let v = two();
        let m = &v[0];
        assert_eq!((m.model.as_str(), m.on, m.w, m.h, m.vrr, m.hdr(), m.can_hdr, m.cm.as_str(), m.bits), ("ASUSTek PG32UCDMR", true, 3840, 2160, 2, false, true, "srgb", 8));
        assert_eq!((m.scale * 3.0).round(), 4.0);
        assert_eq!(m.size(), (2880, 1620));
        assert_eq!(m.modes, [(3840, 2160, 240.0), (3840, 2160, 119.88), (3840, 2160, 60.0), (2560, 1440, 144.0)]);
        // off, turned, and without a make: its description
        assert_eq!((v[1].on, v[1].model.as_str(), v[1].size(), v[1].can_vrr), (false, "", (1080, 1920), true));
        assert_eq!(hz_name(239.99), "240 Hz");
        assert_eq!(hz_name(119.88), "119.88 Hz");
        assert!(from_json("oops", "").is_empty());
    }

    #[test]
    fn scales_that_hyprland_takes() {
        let p = |v: Vec<f64>| v.iter().map(|s| format!("{:.0}", s * 100.0)).collect::<Vec<_>>().join(" ");
        assert_eq!(p(scales(3840, 2160)), "100 120 125 133 150 160 167 200 240 250 267 300");
        // 2560 / 1.5 is not whole
        assert_eq!(p(scales(2560, 1440)), "100 125 133 160 167 200 250 267");
        assert_eq!(nearest_scale(2560, 1440, 1.5), 1.6);
        assert_eq!((num(160.0 / 120.0), num(1.25), num(2.0)), ("1.333333".into(), "1.25".into(), "2".into()));
    }

    #[test]
    fn rules() {
        let mut v = two();
        assert_eq!(v[0].rule(), r#"hl.monitor({ output = "DP-1", disabled = false, mode = "3840x2160@240.00", position = "0x0", scale = 1.333333, transform = 0, vrr = 2, cm = "srgb", bitdepth = 8 })"#);
        v[0].set_hdr(true);
        assert!(v[0].hdr() && v[0].rule().ends_with(r#"vrr = 2, cm = "hdr", bitdepth = 10 })"#));
        // and off again, said out loud
        v[0].set_hdr(false);
        assert!(v[0].rule().ends_with(r#"cm = "auto", bitdepth = 8 })"#));
        assert_eq!(v[1].rule(), r#"hl.monitor({ output = "HDMI-A-1", disabled = true })"#);
        v[1].on = true;
        v[1].w = 0;
        assert!(v[1].rule().contains(r#"mode = "preferred""#));
    }

    #[test]
    fn arranging() {
        let mut v = two();
        v[1].on = true;
        v[1].transform = 0;
        // dropped a bit above and left of the right side of DP-1: next to it, lined up at the top
        place(&mut v, 1, 2800, -40);
        assert_eq!((v[1].x, v[1].y), (2880, 0));
        // dropped on the left: DP-1 moves over
        place(&mut v, 1, -2000, 300);
        assert_eq!((v[1].x, v[1].y, v[0].x, v[0].y), (0, 300, 1920, 0));
        // below, at the left edges
        place(&mut v, 1, 1940, 1700);
        assert_eq!((v[1].x, v[1].y, v[0].x), (0, 1620, 0));
        // DP-1 at 200%: the one under it comes up
        place(&mut v, 1, 0, 1700);
        let old = { let (w, h) = v[0].size(); (v[0].x, v[0].y, w, h) };
        v[0].scale = 2.0;
        resized(&mut v, 0, old);
        assert_eq!((v[1].x, v[1].y), (0, 1080));
        // turned off: nothing else moves away from 0 x 0
        let old = { let (w, h) = v[0].size(); (v[0].x, v[0].y, w, h) };
        v[0].on = false;
        resized(&mut v, 0, old);
        assert_eq!((v[1].x, v[1].y), (0, 0));
        at_the_end(&mut v, 1);
        assert_eq!((v[1].x, v[1].y), (0, 0));
    }

    #[test]
    fn the_file() {
        let v = two();
        let old = "-- Copied from Monolith by flakes-install.\nhl.monitor({ output = \"DP-1\", mode = \"3840x2160@60\", position = \"0x0\", scale = 1 })\nhl.monitor({ output = \"Unknown-1\", mode = \"1920x1080@60\", position = \"0x0\", scale = 1 })\nhl.monitor({ output = \"\", mode = \"preferred\", position = \"auto\", scale = \"auto\" })\n";
        let t = text(&v, old);
        // the others stay, ours are new
        assert_eq!(t.lines().filter(|l| l.contains("\"DP-1\"")).count(), 1);
        assert!(t.contains("\"Unknown-1\"") && t.contains("output = \"\"") && t.contains("vrr = 2") && t.contains("\"HDMI-A-1\", disabled = true"));
        assert_eq!(saved(&t, "DP-1", "vrr").as_deref(), Some("2"));
        assert_eq!(saved(&t, "nope", "vrr"), None);
    }
}
