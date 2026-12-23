//! The stretched clock: digits drawn as one round line, so they can be as
//! tall as you like and the line stays the same width (scaling a font would
//! make it thin on one side and fat on the other).

/// One digit, 100 wide, `h` tall, drawn with a `s` wide round line.
fn digit(c: char, x: f32, h: f32, s: f32) -> String {
    let w = 100.0;
    let (l, r) = (x + s / 2.0, x + w - s / 2.0);
    let (t, b) = (s / 2.0, h - s / 2.0);
    let cx = x + w / 2.0;
    let rx = (r - l) / 2.0;
    // quarter bends: round while there is room for them
    let ry = rx.min((b - t) / 4.0);
    let m = t + (b - t) * 0.47;
    match c {
        '0' => format!("M {l} {} A {rx} {ry} 0 0 1 {r} {} L {r} {} A {rx} {ry} 0 0 1 {l} {} Z ", t + ry, t + ry, b - ry, b - ry),
        '1' => {
            // narrower than the others (see `advance`)
            let a = x + advance(c) - s / 2.0;
            format!("M {l} {} L {a} {t} L {a} {b} ", t + (w * 0.22).min((b - t) * 0.2))
        }
        '2' => {
            let e = m - (m - t - ry) * 0.25;
            format!("M {l} {} A {rx} {ry} 0 0 1 {r} {} L {r} {e} C {r} {} {l} {} {l} {b} L {r} {b} ", t + ry, t + ry, e + (b - e) * 0.42, b - (b - e) * 0.52)
        }
        '3' => format!("M {l} {} A {rx} {ry} 0 0 1 {r} {} L {r} {} A {rx} {ry} 0 0 1 {cx} {m} L {} {m} M {cx} {m} A {rx} {ry} 0 0 1 {r} {} L {r} {} A {rx} {ry} 0 0 1 {l} {} ",
            t + ry, t + ry, m - ry, cx - w * 0.08, m + ry, b - ry, b - ry),
        '4' => {
            let y = t + (b - t) * 0.70;
            let v = x + w * 0.72;
            format!("M {} {t} L {l} {y} L {r} {y} M {v} {} L {v} {b} ", x + w * 0.56, y - (b - t) * 0.26)
        }
        '5' => {
            let n = t + (b - t) * 0.40;
            let v = cx - rx * 0.866;
            format!("M {} {t} L {v} {t} L {v} {} A {rx} {ry} 0 0 1 {r} {} L {r} {} A {rx} {ry} 0 0 1 {l} {} ", r - w * 0.05, n + ry * 0.5, n + ry, b - ry, b - ry)
        }
        '6' => format!("M {r} {} A {rx} {ry} 0 0 0 {l} {} L {l} {} A {rx} {ry} 0 0 0 {r} {} L {r} {} A {rx} {ry} 0 0 0 {l} {} ", t + ry, t + ry, b - ry, b - ry, m + ry, m + ry),
        '7' => format!("M {l} {t} L {r} {t} C {r} {} {} {} {} {b} ", t + (b - t) * 0.36, cx - w * 0.12, t + (b - t) * 0.52, cx - w * 0.12),
        '8' => {
            // two rounds that share the middle; the upper one a little smaller
            let (u, d) = (rx * 0.92, ry.min((m - t) / 2.0));
            format!("M {} {} A {u} {d} 0 0 1 {} {} L {} {} A {u} {d} 0 0 1 {} {} Z M {l} {} A {rx} {ry} 0 0 1 {r} {} L {r} {} A {rx} {ry} 0 0 1 {l} {} Z ",
                cx - u, t + d, cx + u, t + d, cx + u, m - d, cx - u, m - d, m + ry, m + ry, b - ry, b - ry)
        }
        '9' => {
            let n = b - (m - t);
            format!("M {l} {} A {rx} {ry} 0 0 0 {r} {} L {r} {} A {rx} {ry} 0 0 0 {l} {} L {l} {} A {rx} {ry} 0 0 0 {r} {} ", b - ry, b - ry, t + ry, t + ry, n - ry, n - ry)
        }
        _ => String::new(),
    }
}

fn advance(c: char) -> f32 { if c == '1' { 62.0 } else { 100.0 } }

/// "9:41" as SVG path commands, and how wide they are.
pub fn tall(text: &str, h: f32, s: f32) -> (String, f32) {
    let mut out = String::new();
    let mut x = 0.0;
    let mut first = true;
    for c in text.chars() {
        if !first { x += 14.0; }
        first = false;
        if c == ':' {
            // round dots: lines with (almost) no length
            let cx = x + s / 2.0;
            for y in [0.36, 0.64] { out += &format!("M {cx} {} L {cx} {} ", h * y, h * y + 0.1); }
            x += s;
        } else if c.is_ascii_digit() {
            out += &digit(c, x, h, s);
            x += advance(c);
        }
    }
    (out, x)
}

/// The edge of a corner with Hyprland's smoothness (rounding_power): 2 is a
/// circle, more is a squircle. In a 100 x 100 box, for the preview.
pub fn corner(radius: f32, power: f32) -> String {
    let r = radius.clamp(0.0, 100.0);
    let p = power.clamp(1.0, 10.0);
    let mut out = format!("M 0 100 L 0 {r} ");
    for i in 0..=24 {
        let a = i as f32 / 24.0 * std::f32::consts::FRAC_PI_2;
        let (x, y) = (r * (1.0 - a.cos().max(0.0).powf(2.0 / p)), r * (1.0 - a.sin().max(0.0).powf(2.0 / p)));
        out += &format!("L {x:.2} {y:.2} ");
    }
    out + "L 100 0 L 100 100 Z"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widths_and_shapes() {
        let (p, w) = tall("12:34", 300.0, 20.0);
        assert_eq!(w, 62.0 + 3.0 * 100.0 + 20.0 + 4.0 * 14.0);
        assert!(p.starts_with('M') && !p.contains("NaN"));
        // every digit draws something, even very short
        for c in "0123456789".chars() { assert!(digit(c, 0.0, 120.0, 24.0).len() > 20, "{c}"); }
        assert_eq!(tall("", 100.0, 10.0), (String::new(), 0.0));
        assert!(corner(0.0, 2.0).contains("L 0.00 0.00"));
    }
    /// `cargo test -- --ignored sheet` writes the digits to look at.
    #[test]
    #[ignore]
    fn sheet() {
        let mut svg = String::from("<svg xmlns='http://www.w3.org/2000/svg' width='1300' height='900'><rect width='1300' height='900' fill='#123'/>");
        for (i, (h, s)) in [(140.0, 26.0), (260.0, 26.0), (400.0, 26.0)].iter().enumerate() {
            let y = [20.0, 180.0, 460.0][i];
            svg += &format!("<path transform='translate(20,{y})' d='{}' fill='none' stroke='#fff' stroke-width='{s}' stroke-linecap='round' stroke-linejoin='round'/>", tall("01234:56789", *h, *s).0);
        }
        std::fs::write(std::env::var("OUT").unwrap(), svg + "</svg>").unwrap();
    }
}
