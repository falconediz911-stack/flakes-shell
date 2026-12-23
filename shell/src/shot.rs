//! Screenshots: grim captures, Flakes' own overlay picks an area or window,
//! the result goes to ~/Pictures/Screenshots and the clipboard.

use crate::config::home;
use std::path::PathBuf;

pub fn dir() -> PathBuf {
    let pics = crate::sys::out("xdg-user-dir", &["PICTURES"]).map(|s| PathBuf::from(s.trim())).filter(|p| p.is_dir()).unwrap_or_else(|| home().join("Pictures"));
    let d = pics.join("Screenshots");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn new_name() -> PathBuf {
    let stamp = crate::sys::out("date", &["+%Y-%m-%d_%H-%M-%S"]).unwrap_or_default();
    dir().join(format!("Screenshot_{}.png", stamp.trim()))
}

/// The whole output, at full resolution.
pub fn grab(output: &str, dest: &std::path::Path) -> bool {
    crate::sys::run("grim", &["-o", output, &dest.to_string_lossy()])
}

/// Crops `full` (physical pixels) to a logical rectangle and saves it.
pub fn crop(full: &std::path::Path, scale: f64, x: f64, y: f64, w: f64, h: f64, dest: &std::path::Path) -> bool {
    let Ok(img) = image::open(full) else { return false };
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let px = (x * scale).round().clamp(0.0, iw - 1.0);
    let py = (y * scale).round().clamp(0.0, ih - 1.0);
    let pw = (w * scale).round().clamp(1.0, iw - px);
    let ph = (h * scale).round().clamp(1.0, ih - py);
    img.crop_imm(px as u32, py as u32, pw as u32, ph as u32).save(dest).is_ok()
}

pub fn to_clipboard(p: &std::path::Path) {
    if let Ok(f) = std::fs::File::open(p) {
        let _ = std::process::Command::new("wl-copy").args(["--type", "image/png"]).stdin(f).spawn();
    }
}

pub fn announce(p: &std::path::Path, saved: bool) {
    let body = if saved { format!("Saved to {} and copied.", p.display()) } else { "Copied to the clipboard.".into() };
    let icon = p.to_string_lossy().into_owned();
    std::thread::spawn(move || crate::notify::send("Screenshot", &icon, "Screenshot taken", &body));
}
