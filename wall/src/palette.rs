//! Colours for the shell from a picture: a dark base and two accents.

use image::DynamicImage;

fn hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 { 0.0 } else if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } / 6.0;
    (h.rem_euclid(1.0), if max == 0.0 { 0.0 } else { d / max }, max)
}

fn rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    match i as i32 % 6 { 0 => [v, t, p], 1 => [q, v, p], 2 => [p, v, t], 3 => [p, q, v], 4 => [t, p, v], _ => [v, p, q] }
}

fn hex(c: [f32; 3]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

/// Bright, readable on a dark glass panel.
fn accentize(c: [f32; 3]) -> [f32; 3] {
    let (h, s, v) = hsv(c[0], c[1], c[2]);
    rgb(h, s.clamp(0.38, 0.8), v.max(0.88))
}

pub fn floats(h: &str) -> [f32; 3] { unhex(h).unwrap_or_default() }

fn unhex(h: &str) -> Option<[f32; 3]> {
    let n = u32::from_str_radix(h.strip_prefix('#')?, 16).ok()?;
    Some([(n >> 16 & 255) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0])
}

/// The colours that go with a logo's one or two ("#rrggbb"), or Flakes' own.
pub fn from_colors(colors: &[String]) -> (String, String, String) {
    let c: Vec<[f32; 3]> = colors.iter().filter_map(|h| unhex(h)).collect();
    let first = c.first().copied().unwrap_or([0.486, 0.769, 1.0]);
    let (h, s, _) = hsv(first[0], first[1], first[2]);
    let accent = accentize(first);
    let accent2 = c.get(1).map(|x| accentize(*x)).unwrap_or_else(|| { let (_, s, v) = hsv(accent[0], accent[1], accent[2]); rgb((h + 0.1).rem_euclid(1.0), s * 0.85, v) });
    (hex(rgb(h, s.min(0.55), 0.115)), hex(accent), hex(accent2))
}

pub fn from_image(img: &DynamicImage) -> (String, String, String) {
    let small = img.thumbnail(80, 80).to_rgb8();
    let mut bins = [(0.0f32, [0.0f32; 3]); 18];
    let mut dark = [0.0f32; 3];
    let mut dark_n = 0.0;
    let mut all = [0.0f32; 3];
    let mut n = 0.0;
    for p in small.pixels() {
        let c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
        let (h, s, v) = hsv(c[0], c[1], c[2]);
        for k in 0..3 { all[k] += c[k]; }
        n += 1.0;
        if v < 0.55 { for k in 0..3 { dark[k] += c[k]; } dark_n += 1.0; }
        if s > 0.22 && v > 0.3 {
            let w = s * s * v;
            let b = &mut bins[((h * 18.0) as usize).min(17)];
            b.0 += w;
            for k in 0..3 { b.1[k] += c[k] * w; }
        }
    }
    let avg = |s: [f32; 3], c: f32| [s[0] / c.max(1.0), s[1] / c.max(1.0), s[2] / c.max(1.0)];
    let mut base = if dark_n > n * 0.1 { avg(dark, dark_n) } else { avg(all, n) };
    // a deep panel colour that keeps a hint of the picture
    let (h, s, _) = hsv(base[0], base[1], base[2]);
    base = rgb(h, (s * 1.1).min(0.6), 0.11);
    let mut order: Vec<usize> = (0..18).filter(|&i| bins[i].0 > 0.0).collect();
    order.sort_by(|a, b| bins[*b].0.total_cmp(&bins[*a].0));
    let total: f32 = bins.iter().map(|b| b.0).sum();
    let (accent, accent2) = if order.is_empty() || total < n * 0.004 {
        // a black-and-white picture: icy greys
        ([0.62, 0.75, 0.88], [0.78, 0.74, 0.95])
    } else {
        let a = order[0];
        let a1 = accentize(avg(bins[a].1, bins[a].0));
        let second = order.iter().copied().find(|&i| { let d = (i as i32 - a as i32).rem_euclid(18); (3..=15).contains(&d) });
        let a2 = match second {
            Some(i) => accentize(avg(bins[i].1, bins[i].0)),
            None => { let (h, s, v) = hsv(a1[0], a1[1], a1[2]); rgb((h + 0.11).rem_euclid(1.0), s, v) }
        };
        (a1, a2)
    };
    (hex(base), hex(accent), hex(accent2))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours_from_a_picture() {
        let mut img = image::RgbImage::new(40, 40);
        for (x, _, p) in img.enumerate_pixels_mut() {
            *p = if x < 20 { image::Rgb([10, 20, 60]) } else { image::Rgb([230, 120, 40]) };
        }
        let (base, a, _) = from_image(&DynamicImage::ImageRgb8(img));
        assert!(base.starts_with('#') && base.len() == 7);
        // the orange half wins the accent
        let r = u8::from_str_radix(&a[1..3], 16).unwrap();
        let b = u8::from_str_radix(&a[5..7], 16).unwrap();
        assert!(r > b, "{a}");
        let grey = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(10, 10, image::Rgb([128, 128, 128])));
        assert_eq!(from_image(&grey).1, "#9ebfe0");
    }
    #[test]
    fn colours_of_a_logo() {
        let v = |c: &[&str]| from_colors(&c.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        // Alpine's dark blue gets bright enough to read, and stays blue
        let (base, a, _) = v(&["#0d597f"]);
        let [r, g, b] = unhex(&a).unwrap();
        assert!(b > 0.85 && b > g && g > r, "{a}");
        assert!(unhex(&base).unwrap().iter().all(|x| *x < 0.13), "{base}");
        // two colours: both
        let (_, a, a2) = v(&["#73ba25", "#35b9ab"]);
        let (g1, g2) = (unhex(&a).unwrap(), unhex(&a2).unwrap());
        assert!(g1[1] > g1[2] && g2[2] > g2[0]);
        assert_eq!(v(&[]).1, v(&["not a colour"]).1);
    }
}
