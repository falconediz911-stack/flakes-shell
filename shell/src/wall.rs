//! The wallpaper library for the carousel: NanoOS wallpapers, yours, videos
//! and live ones, with cached thumbnails and video hover previews. Setting
//! one goes to flakes-wall.

use crate::config::{cache_dir, expand, Config};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Image, Video, Live }

#[derive(Clone, Debug)]
pub struct Wall { pub name: String, pub path: String, pub kind: Kind }

pub const LIVE: &[(&str, &str)] = &[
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

/// tab 0: NanoOS, 1: yours, 2: videos, 3: live
pub fn list(cfg: &Config, tab: i32) -> Vec<Wall> {
    let mut v = vec![];
    match tab {
        0 => {
            let mut dirs: Vec<String> = crate::config::data_dirs().iter().map(|d| d.join("wallpapers").to_string_lossy().into_owned()).collect();
            dirs.push("/usr/share/backgrounds/nanoos".into());
            // the same picture may be in two of them (NixOS: the system's and the store's)
            let mut names = std::collections::HashSet::new();
            for d in dirs {
                files(Path::new(&d), 1, &mut |p| if IMAGE_EXT.contains(&ext(p).as_str()) && names.insert(p.file_name().map(|n| n.to_owned())) { v.push(Wall { name: pretty(p), path: p.to_string_lossy().into(), kind: Kind::Image }) });
            }
            if let Ok(rd) = std::fs::read_dir("/usr/share/wallpapers") {
                let mut sets: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("NanoOS"))).collect();
                sets.sort();
                for s in sets {
                    let imgs = s.join("contents/images");
                    let best = ["3840x2160.jpg", "3840x2160.png", "2560x1440.jpg", "1920x1080.jpg"].iter().map(|f| imgs.join(f)).find(|p| p.exists());
                    if let Some(b) = best {
                        let name = s.file_name().map(|n| n.to_string_lossy().replace("NanoOS-", "NanoOS ")).unwrap_or_default();
                        v.push(Wall { name, path: b.to_string_lossy().into(), kind: Kind::Image });
                    }
                }
            }
        }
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
        let mut found: Vec<String> = crate::config::data_dirs().iter().map(|d| d.join(format!("live/{id}.jpg")).to_string_lossy().into_owned()).collect();
        found.push(cache_dir().join(format!("live-{id}.jpg")).to_string_lossy().into_owned());
        for p in found {
            if Path::new(&p).exists() { return Some(PathBuf::from(p)); }
        }
        // flakes-wall can draw one
        let dest = cache_dir().join(format!("live-{id}.jpg"));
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

/// Tells flakes-wall: "set PATH" | "pause" | "resume" | "gamemode on|off"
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
