//! Colours: from the wallpaper (~/.cache/flakes/colors.json, written by
//! flakes-wall) or the preset; changes fade over ~0.6 s.

use crate::config::{cache_dir, Config};
use serde::{Deserialize, Serialize};
use slint::Color;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub f32, pub f32, pub f32);

impl Rgb {
    pub fn hex(s: &str) -> Option<Rgb> {
        let s = s.trim().trim_start_matches('#');
        if s.len() < 6 { return None; }
        let v = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok().map(|x| x as f32 / 255.0);
        Some(Rgb(v(0)?, v(2)?, v(4)?))
    }
    pub fn mix(self, o: Rgb, t: f32) -> Rgb {
        Rgb(self.0 + (o.0 - self.0) * t, self.1 + (o.1 - self.1) * t, self.2 + (o.2 - self.2) * t)
    }
    pub fn color(self) -> Color {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color::from_rgb_u8(c(self.0), c(self.1), c(self.2))
    }
    pub fn to_hex(self) -> String {
        let c = self.color();
        format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
    }
    pub fn luma(self) -> f32 { 0.2126 * self.0 + 0.7152 * self.1 + 0.0722 * self.2 }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub base: Rgb,
    pub surface: Rgb,
    pub surface2: Rgb,
    pub text: Rgb,
    pub subtext: Rgb,
    pub accent: Rgb,
    pub accent2: Rgb,
    pub on_accent: Rgb,
}

impl Default for Palette {
    fn default() -> Self { Palette::from_parts(Rgb::hex("#0c1424").unwrap(), Rgb::hex("#7cc4ff").unwrap(), Rgb::hex("#b39cff").unwrap()) }
}

impl Palette {
    pub fn from_parts(base: Rgb, accent: Rgb, accent2: Rgb) -> Palette {
        let white = Rgb(1.0, 1.0, 1.0);
        let text = Rgb(0.91, 0.945, 1.0).mix(accent, 0.06);
        Palette {
            base,
            surface: base.mix(white, 0.07).mix(accent, 0.04),
            surface2: base.mix(white, 0.14).mix(accent, 0.06),
            text,
            subtext: text.mix(base, 0.38),
            accent,
            accent2,
            on_accent: if accent.luma() > 0.5 { base.mix(Rgb(0.0, 0.0, 0.0), 0.3) } else { white },
        }
    }
    pub fn lerp(&self, o: &Palette, t: f32) -> Palette {
        Palette {
            base: self.base.mix(o.base, t),
            surface: self.surface.mix(o.surface, t),
            surface2: self.surface2.mix(o.surface2, t),
            text: self.text.mix(o.text, t),
            subtext: self.subtext.mix(o.subtext, t),
            accent: self.accent.mix(o.accent, t),
            accent2: self.accent2.mix(o.accent2, t),
            on_accent: self.on_accent.mix(o.on_accent, t),
        }
    }
}

/// The wallpaper's palette (flakes-wall writes it), if any.
#[derive(Deserialize)]
struct WallColors { base: String, accent: String, accent2: String }

pub fn colors_file() -> std::path::PathBuf { cache_dir().join("colors.json") }

pub fn wallpaper_palette() -> Option<Palette> {
    let c: WallColors = serde_json::from_str(&std::fs::read_to_string(colors_file()).ok()?).ok()?;
    Some(Palette::from_parts(Rgb::hex(&c.base)?, Rgb::hex(&c.accent)?, Rgb::hex(&c.accent2)?))
}

pub fn target(cfg: &Config) -> Palette {
    let mut p = if cfg.look.colors == "wallpaper" { wallpaper_palette().unwrap_or_default() } else { Palette::default() };
    let base = Rgb::hex(&cfg.look.base);
    let a = Rgb::hex(&cfg.look.accent);
    let a2 = Rgb::hex(&cfg.look.accent2);
    if base.is_some() || a.is_some() || a2.is_some() {
        p = Palette::from_parts(base.unwrap_or(p.base), a.unwrap_or(p.accent), a2.unwrap_or(p.accent2));
    }
    p
}

/// Fades every window's Theme (each Slint window has its own copy of the
/// global) from the current palette to a new one.
pub struct Fader {
    current: RefCell<Palette>,
    sinks: RefCell<Vec<Box<dyn Fn(&Palette)>>>,
    timer: slint::Timer,
}

impl Fader {
    pub fn new() -> Rc<Self> {
        Rc::new(Fader { current: RefCell::new(Palette::default()), sinks: RefCell::new(vec![]), timer: slint::Timer::default() })
    }

    /// A window to keep themed; it gets the current palette right away.
    pub fn add(&self, sink: impl Fn(&Palette) + 'static) {
        sink(&self.current.borrow());
        self.sinks.borrow_mut().push(Box::new(sink));
    }

    pub fn current(&self) -> Palette { *self.current.borrow() }

    fn apply(&self, p: &Palette) {
        for s in self.sinks.borrow().iter() { s(p); }
    }

    pub fn set_now(&self, p: Palette) {
        *self.current.borrow_mut() = p;
        self.apply(&p);
    }

    pub fn fade_to(self: &Rc<Self>, to: Palette) {
        let from = *self.current.borrow();
        if from == to { return; }
        let start = std::time::Instant::now();
        let me = Rc::downgrade(self);
        self.timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(16), move || {
            let Some(me) = me.upgrade() else { return };
            let t = (start.elapsed().as_secs_f32() / 0.6).min(1.0);
            let e = 1.0 - (1.0 - t).powi(3);
            let p = from.lerp(&to, e);
            *me.current.borrow_mut() = p;
            me.apply(&p);
            if t >= 1.0 { me.timer.stop(); }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_and_mix() {
        let a = Rgb::hex("#000000").unwrap();
        let b = Rgb::hex("ffffff").unwrap();
        assert_eq!(a.mix(b, 0.5), Rgb(0.5, 0.5, 0.5));
        assert!(Rgb::hex("#12").is_none());
        let p = Palette::from_parts(a, Rgb::hex("#7cc4ff").unwrap(), b);
        assert_eq!(p.on_accent.luma() < 0.2, true);
    }
}
