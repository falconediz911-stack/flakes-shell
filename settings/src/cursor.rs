//! The installed cursor themes and pictures of their cursors.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

#[derive(Clone)]
pub struct Theme { pub id: String, pub shapes: Vec<Option<Pixels>> }

fn dirs() -> Vec<PathBuf> {
    let h = crate::config::home();
    let mut v = vec![h.join(".local/share/icons"), h.join(".icons")];
    // NixOS keeps them in the profiles; XCURSOR_PATH says where
    for var in ["XCURSOR_PATH", "XDG_DATA_DIRS"] {
        for d in std::env::var(var).unwrap_or_default().split(':').filter(|d| !d.is_empty()) {
            v.push(if var == "XDG_DATA_DIRS" { PathBuf::from(d).join("icons") } else { PathBuf::from(d) });
        }
    }
    v.extend(["/usr/local/share/icons".into(), "/usr/share/icons".into()]);
    let mut seen = HashSet::new();
    v.retain(|p| seen.insert(p.clone()));
    v
}

/// Arrow, hand, text and busy, under the names the themes use.
const SHAPES: &[&[&str]] = &[&["left_ptr", "default"], &["pointer", "hand2", "hand1"], &["text", "xterm", "ibeam"], &["wait", "watch"]];

pub fn themes() -> Vec<Theme> {
    let mut seen = HashSet::new();
    let mut v: Vec<Theme> = vec![];
    for d in dirs() {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            let c = e.path().join("cursors");
            let hypr = e.path().join("manifest.hl").exists() || e.path().join("manifest.toml").exists();
            // the theme name goes into commands: only plain names
            let plain = id.chars().all(|c| c.is_alphanumeric() || "-_.+".contains(c));
            if id == "default" || !plain || !(c.join("left_ptr").exists() || c.join("default").exists() || hypr) || !seen.insert(id.clone()) { continue; }
            let shapes = SHAPES.iter().map(|names| names.iter().find_map(|n| picture(&c.join(n), 48))).collect();
            v.push(Theme { id, shapes });
        }
    }
    v.sort_by_key(|t| t.id.to_lowercase());
    v
}

fn picture(file: &Path, want: u32) -> Option<Pixels> {
    // big enough for any cursor, small enough to read them all
    if std::fs::metadata(file).ok()?.len() > 32 << 20 { return None; }
    let (w, h, px) = xcursor(&std::fs::read(file).ok()?, want)?;
    Some(Pixels::clone_from_slice(&px, w, h))
}

/// The first frame closest to `want` pixels: width, height, premultiplied RGBA.
fn xcursor(b: &[u8], want: u32) -> Option<(u32, u32, Vec<u8>)> {
    let u = |at: usize| Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?));
    if b.get(..4)? != b"Xcur" { return None; }
    let (head, n) = (u(4)? as usize, u(12)?.min(4096) as usize);
    let mut best: Option<(u32, usize)> = None;
    for i in 0..n {
        let at = head.checked_add(i * 12)?;
        if u(at)? != 0xfffd_0002 { continue; }
        let off = u(at + 4)?.abs_diff(want);
        if best.is_none_or(|(o, _)| off < o) { best = Some((off, u(at + 8)? as usize)); }
    }
    let p = best?.1;
    let (w, h) = (u(p.checked_add(16)?)?, u(p + 20)?);
    if w == 0 || h == 0 || w > 1024 || h > 1024 { return None; }
    let px = b.get(p + 36..p + 36 + (w * h * 4) as usize)?;
    Some((w, h, px.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], c[3]]).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(sizes: &[u32]) -> Vec<u8> {
        let mut b = b"Xcur".to_vec();
        for v in [16, 0x10000, sizes.len() as u32] { b.extend(v.to_le_bytes()); }
        let mut pos = 16 + 12 * sizes.len() as u32;
        for s in sizes { for v in [0xfffd_0002u32, *s, pos] { b.extend(v.to_le_bytes()); } pos += 36 + s * s * 4; }
        for s in sizes {
            for v in [36, 0xfffd_0002, *s, 1, *s, *s, 0, 0, 0] { b.extend(v.to_le_bytes()); }
            for _ in 0..s * s { b.extend([1, 2, 3, *s as u8]); }
        }
        b
    }
    #[test]
    fn closest_size_and_broken_files() {
        let f = file(&[8, 24, 64]);
        let (w, h, px) = xcursor(&f, 30).unwrap();
        assert_eq!((w, h, &px[..4]), (24, 24, &[3u8, 2, 1, 24][..]));
        // cut off anywhere: no picture, no crash
        for n in [0, 3, 10, 20, 60, f.len() - 1] { let _ = xcursor(&f[..n], 64); }
        assert!(xcursor(&f[..f.len() - 1], 64).is_none() && xcursor(b"PNG.", 24).is_none());
    }
}
