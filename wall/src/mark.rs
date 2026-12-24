//! The logo for the live wallpaper "logo": your distribution's (or the one
//! you picked in Settings), as a picture and as the distance to its edge, so
//! that it is sharp and glows at any size.

use crate::logo::{self, Logo};
use image::{imageops, RgbaImage};

/// Both textures are SIZE x SIZE, with the logo in the middle half.
pub const SIZE: u32 = 1024;
const LOGO: u32 = SIZE / 2;

pub struct Mark {
    /// distance to the edge in logo sizes, more than 0 inside
    pub shape: Vec<f32>,
    pub picture: RgbaImage,
    /// one colour only: it gets the accent colours
    pub tint: bool,
}

/// The logo alone, as big as it is on the texture, and whether it is of one
/// colour only.
pub fn picture(choice: &str) -> Option<(RgbaImage, bool)> {
    let (found, tint) = match logo::find(choice) {
        Logo::Drawn(svg) => (from_svg(svg.as_bytes()), true),
        Logo::Picture(p) if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("svg")) => (std::fs::read(&p).ok().and_then(|d| from_svg(&d)), false),
        Logo::Picture(p) => (image::ImageReader::open(&p).ok()?.with_guessed_format().ok()?.decode().ok().map(|i| i.resize(LOGO, LOGO, imageops::FilterType::Triangle).to_rgba8()), false),
    };
    found.map(|f| (f, tint))
}

pub fn load(choice: &str) -> Option<Mark> {
    let (logo, tint) = picture(choice)?;
    let mut picture = RgbaImage::new(SIZE, SIZE);
    imageops::overlay(&mut picture, &logo, (SIZE - logo.width()) as i64 / 2, (SIZE - logo.height()) as i64 / 2);
    let alpha: Vec<f32> = picture.pixels().map(|p| p[3] as f32 / 255.0).collect();
    let shape = distance(&alpha, SIZE as usize).into_iter().map(|d| d / LOGO as f32).collect();
    Some(Mark { shape, picture, tint })
}

fn from_svg(data: &[u8]) -> Option<RgbaImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(data, &usvg::Options::default()).ok()?;
    let s = LOGO as f32 / tree.size().width().max(tree.size().height());
    let (w, h) = ((tree.size().width() * s).ceil() as u32, (tree.size().height() * s).ceil() as u32);
    let mut px = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut px.as_mut());
    let straight = px.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    RgbaImage::from_raw(w, h, straight)
}

/// The signed distance to the edge of a shape with soft edges, in pixels
/// (Felzenszwalb and Huttenlocher's exact transform, once for each side).
fn distance(alpha: &[f32], n: usize) -> Vec<f32> {
    const FAR: f32 = 1e12;
    let side = |f: &dyn Fn(f32) -> f32| {
        let mut g: Vec<f32> = alpha.iter().map(|a| f(*a)).collect();
        let (mut line, mut out) = (vec![0.0; n], vec![0.0; n]);
        let (mut at, mut from) = (vec![0usize; n], vec![0.0f32; n + 1]);
        for x in 0..n {
            for y in 0..n { line[y] = g[y * n + x]; }
            lowest(&line, &mut out, &mut at, &mut from);
            for y in 0..n { g[y * n + x] = out[y]; }
        }
        for row in g.chunks_mut(n) {
            line.copy_from_slice(row);
            lowest(&line, row, &mut at, &mut from);
        }
        g
    };
    let outside = side(&|a| if a >= 1.0 { 0.0 } else if a <= 0.0 { FAR } else { (0.5 - a).max(0.0).powi(2) });
    let inside = side(&|a| if a <= 0.0 { 0.0 } else if a >= 1.0 { FAR } else { (a - 0.5).max(0.0).powi(2) });
    outside.iter().zip(&inside).map(|(o, i)| (i.sqrt() - o.sqrt()).clamp(-(n as f32), n as f32)).collect()
}

/// For every place the lowest of the parabolas that stand on `f`.
fn lowest(f: &[f32], out: &mut [f32], at: &mut [usize], from: &mut [f32]) {
    let sq = |x: usize| (x * x) as f32;
    let mut k = 0;
    at[0] = 0;
    from[0] = f32::NEG_INFINITY;
    from[1] = f32::INFINITY;
    for q in 1..f.len() {
        let cross = |v: usize| ((f[q] + sq(q)) - (f[v] + sq(v))) / (2 * (q - v)) as f32;
        let mut s = cross(at[k]);
        while s <= from[k] && k > 0 { k -= 1; s = cross(at[k]); }
        if s > from[k] { k += 1; }
        at[k] = q;
        from[k] = s;
        from[k + 1] = f32::INFINITY;
    }
    k = 0;
    for (q, o) in out.iter_mut().enumerate() {
        while from[k + 1] < q as f32 { k += 1; }
        *o = sq(q.abs_diff(at[k])) + f[at[k]];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distances() {
        // a square from 8 to 23 in 32 x 32
        let n = 32;
        let a: Vec<f32> = (0..n * n).map(|i| if (8..24).contains(&(i % n)) && (8..24).contains(&(i / n)) { 1.0 } else { 0.0 }).collect();
        let d = distance(&a, n);
        assert_eq!(d[16 * n + 8], 1.0);
        assert_eq!(d[16 * n + 7], -1.0);
        assert_eq!(d[16 * n], -8.0);
        assert_eq!(d[16 * n + 15], 8.0);
        assert!((d[0] + 128f32.sqrt()).abs() < 0.01);
        // nothing there: far away everywhere
        assert!(distance(&vec![0.0; 64], 8).iter().all(|d| *d == -8.0));
    }
    #[test]
    fn logos_of_both_kinds() {
        let m = load("arch").unwrap();
        assert!(m.tint && m.picture.width() == SIZE && m.shape.len() == (SIZE * SIZE) as usize);
        // inside somewhere, and nothing at the rim
        assert!(m.shape.iter().any(|d| *d > 0.02) && m.shape[0] < -0.3);
        let p = std::env::temp_dir().join(format!("flakes-mark-{}.png", std::process::id()));
        RgbaImage::from_pixel(40, 20, image::Rgba([200, 30, 60, 255])).save(&p).unwrap();
        let m = load(&p.to_string_lossy()).unwrap();
        std::fs::remove_file(&p).unwrap();
        assert!(!m.tint);
        assert_eq!(m.picture.get_pixel(SIZE / 2, SIZE / 2).0, [200, 30, 60, 255]);
        // twice as wide as high
        assert_eq!((m.picture.get_pixel(SIZE / 2, SIZE / 2 - LOGO / 4 - 3)[3], m.picture.get_pixel(SIZE / 2 - LOGO / 2 + 3, SIZE / 2)[3]), (0, 255));
    }
}
