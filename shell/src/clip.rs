//! Clipboard history: `wl-paste --watch flakes clip-store text|image` saves
//! each copy here; the picker copies an entry back with wl-copy.

use crate::config::cache_dir;
use std::io::Read;
use std::path::PathBuf;

const MAX: usize = 60;

pub fn dir() -> PathBuf {
    let d = cache_dir().join("clipboard");
    let _ = std::fs::create_dir_all(&d);
    d
}

#[derive(Clone, Debug)]
pub struct Entry { pub id: String, pub path: PathBuf, pub is_image: bool, pub text: String, pub when: std::time::SystemTime }

/// Saves what wl-paste hands us on stdin.
pub fn store(kind: &str) {
    // Password managers mark their copies: never keep those.
    if std::env::var("CLIPBOARD_STATE").is_ok_and(|s| s == "sensitive" || s == "clear") { return; }
    let mut data = Vec::new();
    if std::io::stdin().read_to_end(&mut data).is_err() || data.is_empty() || data.len() > 20 << 20 { return; }
    let image = kind == "image";
    if !image && String::from_utf8_lossy(&data).trim().is_empty() { return; }
    let hash = crate::sys::fnv(&String::from_utf8_lossy(&data[..data.len().min(1 << 16)])) ^ data.len() as u64;
    let ext = if image { "png" } else { "txt" };
    // the same content again: just make it the newest
    for e in list() {
        if e.id.ends_with(&format!("-{hash:x}")) {
            let _ = std::fs::remove_file(&e.path);
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let path = dir().join(format!("{now}-{hash:x}.{ext}"));
    if image {
        // store as PNG whatever came in
        match image::load_from_memory(&data) {
            Ok(img) => { let _ = img.save(&path); }
            Err(_) => return,
        }
    } else {
        let _ = std::fs::write(&path, &data);
    }
    let all = list();
    for old in all.iter().skip(MAX) { let _ = std::fs::remove_file(&old.path); }
}

/// Newest first.
pub fn list() -> Vec<Entry> {
    let mut v: Vec<Entry> = std::fs::read_dir(dir()).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        let is_image = p.extension().is_some_and(|x| x == "png");
        let id = p.file_stem()?.to_string_lossy().into_owned();
        let text = if is_image { String::new() } else {
            std::fs::read_to_string(&p).ok()?.trim().chars().take(300).collect::<String>().replace('\n', " ⏎ ")
        };
        let when = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
        Some(Entry { id, path: p, is_image, text, when })
    }).collect();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}

pub fn copy(e: &Entry) {
    let Ok(f) = std::fs::File::open(&e.path) else { return };
    let mut cmd = std::process::Command::new("wl-copy");
    if e.is_image { cmd.args(["--type", "image/png"]); }
    let _ = cmd.stdin(f).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}

pub fn remove(e: &Entry) { let _ = std::fs::remove_file(&e.path); }

pub fn clear() { for e in list() { remove(&e); } }

pub fn ago(t: std::time::SystemTime) -> String {
    let s = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86400),
    }
}
