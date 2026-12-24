//! The wallpaper library for the carousel: live ones, Flakes' own, the ones
//! of your distribution, yours and videos, with cached thumbnails and video
//! hover previews. Setting one goes to flakes-wall.

use crate::config::{cache_dir, expand, Config};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Image, Video, Live }

#[derive(Clone, Debug)]
pub struct Wall { pub name: String, pub path: String, pub kind: Kind }

pub const LIVE: &[(&str, &str)] = &[
    ("logo", "Your logo, glowing in the snow"),
    ("snow", "Snowfall over the mountains"),
    ("aurora", "Aurora"),
    ("sunset", "Mountain sunset (follows the time of day)"),
    ("glacier", "Glacier lights"),
];

const IMAGE_EXT: &[&str] = &["jpg", "jpeg", "png", "webp"];
const VIDEO_EXT: &[&str] = &["mp4", "webm", "mkv", "mov", "gif"];

fn ext(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }

fn pretty(p: &Path) -> String {
    let s = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let s = s.replace(['-', '_'], " ").replace(".3840x2160", "").replace(" moewalls com", "");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The tabs: number for `list`, and name. Your distribution has one if it
/// comes with wallpapers.
pub fn tabs() -> Vec<(i32, String)> {
    let mut v = vec![(3, "Live".to_string()), (0, "Flakes".into())];
    if !distribution().is_empty() { v.push((4, crate::distro::this().short().into())); }
    v.extend([(1, "Yours".into()), (2, "Videos".into())]);
    v
}

/// The tab this wallpaper is in.
pub fn tab_of(path: &str) -> i32 {
    if path.starts_with("live:") || path.is_empty() { return 3; }
    let under = |d: &Path| Path::new(path).starts_with(d);
    if crate::config::data_dirs().iter().any(|d| under(d)) { return 0; }
    if crate::config::app_dirs().iter().skip(1).any(|d| under(d)) { return 4; }
    if VIDEO_EXT.contains(&ext(Path::new(path)).as_str()) { 2 } else { 1 }
}

/// The wallpapers this distribution comes with: Plasma's kind (a folder with
/// every size) and plain pictures.
fn distribution() -> Vec<Wall> {
    let dirs: Vec<PathBuf> = crate::config::app_dirs().into_iter().skip(1).collect();
    let mut v = vec![];
    // the same picture often has several names
    let mut seen = std::collections::HashSet::new();
    let mut add = |name: String, p: &Path| if seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.into())) { v.push(Wall { name, path: p.to_string_lossy().into(), kind: Kind::Image }) };
    let picture = |p: &Path| IMAGE_EXT.contains(&ext(p).as_str());
    for d in &dirs {
        let mut sets: Vec<PathBuf> = std::fs::read_dir(d.join("wallpapers")).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        sets.sort();
        for s in sets {
            if picture(&s) { add(pretty(&s), &s); continue; }
            let images = s.join("contents/images");
            // the biggest: 3840x2160.jpg
            let size = |p: &Path| p.file_stem().and_then(|n| n.to_string_lossy().split_once('x').and_then(|(w, h)| Some(w.parse::<u64>().ok()? * h.parse::<u64>().ok()?))).unwrap_or(0);
            let mut best: Vec<PathBuf> = std::fs::read_dir(&images).map(|r| r.flatten().map(|e| e.path()).filter(|p| picture(p)).collect()).unwrap_or_default();
            best.sort_by_key(|p| std::cmp::Reverse(size(p)));
            if let Some(b) = best.first() { add(pretty(&s), b); }
        }
        files(&d.join("backgrounds"), 3, &mut |p| if picture(p) { add(pretty(p), p) });
    }
    v
}

/// The wallpapers of a tab.
pub fn list(cfg: &Config, tab: i32) -> Vec<Wall> {
    let mut v = vec![];
    match tab {
        0 => {
            // the same picture may be in two of them (NixOS: the system's and the store's)
            let mut names = std::collections::HashSet::new();
            for d in crate::config::data_dirs() {
                files(&d.join("wallpapers"), 1, &mut |p| if IMAGE_EXT.contains(&ext(p).as_str()) && names.insert(p.file_name().map(|n| n.to_owned())) { v.push(Wall { name: pretty(p), path: p.to_string_lossy().into(), kind: Kind::Image }) });
            }
        }
        4 => return distribution(),
        1 | 2 => {
            let want: &[&str] = if tab == 1 { IMAGE_EXT } else { VIDEO_EXT };
            for d in &cfg.wallpaper.dirs {
                files(&expand(d), 3, &mut |p| if want.contains(&ext(p).as_str()) {
                    v.push(Wall { name: pretty(p), path: p.to_string_lossy().into(), kind: if tab == 1 { Kind::Image } else { Kind::Video } })
                });
            }
            v.sort_by_key(|w| w.name.to_lowercase());
            v.dedup_by(|a, b| a.path == b.path);
        }
        _ => {
            for (id, name) in LIVE { v.push(Wall { name: (*name).into(), path: format!("live:{id}"), kind: Kind::Live }); }
        }
    }
    v
}

/// This wallpaper, if it is still there. One of Flakes' own may have moved
/// with an update: then the one with the same name. Otherwise the snow.
pub fn present(path: &str) -> String {
    if path.starts_with("live:") || Path::new(path).exists() { return path.into(); }
    Path::new(path).file_name().and_then(|n| crate::config::data_dirs().into_iter().map(|d| d.join("wallpapers").join(n)).find(|p| p.exists()))
        .map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "live:snow".into())
}

fn files(dir: &Path, depth: u32, f: &mut impl FnMut(&Path)) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut ps: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    ps.sort();
    for p in ps {
        if p.is_dir() { if depth > 0 { files(&p, depth - 1, f); } } else { f(&p); }
    }
}

pub fn thumb_path(path: &str) -> PathBuf {
    let d = cache_dir().join("thumbs");
    let _ = std::fs::create_dir_all(&d);
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    d.join(format!("{:x}.jpg", crate::sys::fnv(&format!("{path}{mtime}"))))
}

/// Makes (if needed) and returns a 480 px thumbnail. Runs on a worker thread.
pub fn thumbnail(w: &Wall) -> Option<PathBuf> {
    if w.kind == Kind::Live {
        let id = w.path.trim_start_matches("live:");
        // flakes-wall draws the logo's: every distribution has another one
        let dest = if id == "logo" {
            let logo = Config::load().logo;
            let key = crate::sys::fnv(&format!("{logo} {} {} {}", crate::distro::this().id, env!("CARGO_PKG_VERSION"), std::fs::metadata(crate::config::expand(&logo)).map(|m| m.len()).unwrap_or(0)));
            cache_dir().join(format!("live-logo-{key:x}.jpg"))
        } else { cache_dir().join(format!("live-{id}.jpg")) };
        let shipped = crate::config::data_dirs().into_iter().map(|d| d.join(format!("live/{id}.jpg")));
        if let Some(p) = shipped.chain([dest.clone()]).find(|p| p.exists()) { return Some(p); }
        crate::sys::run("flakes-wall", &["snapshot", id, &dest.to_string_lossy()]);
        return dest.exists().then_some(dest);
    }
    let t = thumb_path(&w.path);
    if t.exists() { return Some(t); }
    if w.kind == Kind::Video {
        crate::sys::run("nice", &["-n", "15", "ffmpeg", "-loglevel", "error", "-y", "-ss", "2", "-i", &w.path, "-frames:v", "1", "-vf", "scale=480:-2", &t.to_string_lossy()]);
        if !t.exists() {
            crate::sys::run("nice", &["-n", "15", "ffmpeg", "-loglevel", "error", "-y", "-i", &w.path, "-frames:v", "1", "-vf", "scale=480:-2", &t.to_string_lossy()]);
        }
    } else {
        let img = image::ImageReader::open(&w.path).ok()?.with_guessed_format().ok()?.decode().ok()?;
        img.thumbnail(480, 480).to_rgb8().save(&t).ok()?;
    }
    t.exists().then_some(t)
}

/// 24 small frames of a video, for the hover preview.
pub fn preview_frames(w: &Wall) -> Vec<PathBuf> {
    let base = thumb_path(&w.path).with_extension("frames");
    if !base.join("24.jpg").exists() {
        let _ = std::fs::create_dir_all(&base);
        crate::sys::run("nice", &["-n", "15", "ffmpeg", "-loglevel", "error", "-y", "-ss", "1", "-t", "3", "-i", &w.path, "-vf", "fps=8,scale=480:-2", "-frames:v", "24", &base.join("%02d.jpg").to_string_lossy()]);
    }
    (1..=24).map(|i| base.join(format!("{i:02}.jpg"))).filter(|p| p.exists()).collect()
}

pub fn socket() -> PathBuf {
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let disp = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    PathBuf::from(rt).join(format!("flakes-wall-{disp}.sock"))
}

/// Tells flakes-wall: "set PATH" | "logo" | "pause" | "resume" | "gamemode on|off"
pub fn send(cmd: &str) -> bool {
    use std::io::Write;
    match std::os::unix::net::UnixStream::connect(socket()) {
        Ok(mut s) => s.write_all(format!("{cmd}\n").as_bytes()).is_ok(),
        Err(_) => false,
    }
}

pub fn set(path: &str) {
    if !send(&format!("set {path}")) {
        // not running yet: start it with this wallpaper
        crate::sys::spawn("flakes-wall", &["--set", path]);
    }
}

/// What flakes-wall shows now (its own saved state), else the config's.
pub fn current(cfg: &Config) -> String {
    let p = crate::config::config_dir().join("wall.json");
    std::fs::read_to_string(p).ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["current"].as_str().map(String::from))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| cfg.wallpaper.current.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tabs_of_wallpapers() {
        assert_eq!((tab_of("live:logo"), tab_of(""), tab_of("/home/me/a.JPG"), tab_of("/home/me/a.webm")), (3, 3, 1, 2));
        assert_eq!((tab_of("/usr/share/flakes/wallpapers/Glacier.jpg"), tab_of("/usr/share/backgrounds/f45/f45.webp"), tab_of("/usr/share/wallpapers/Next/contents/images/1920x1080.png")), (0, 4, 4));
        // every tab has a name and works
        for (i, name) in tabs() { assert!(!name.is_empty()); list(&Config::default(), i); }
    }
    #[test]
    fn a_wallpaper_that_moved() {
        assert_eq!(present("live:aurora"), "live:aurora");
        assert_eq!(present("/nowhere/at all.jpg"), "live:snow");
        let d = std::env::temp_dir().join(format!("flakes-wall-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.jpg");
        std::fs::write(&p, "x").unwrap();
        assert_eq!(present(&p.to_string_lossy()), p.to_string_lossy());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
