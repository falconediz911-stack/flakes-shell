//! The logo of the distribution: in the bar, on the system card, on the lock
//! screen and in fastfetch. Every distribution shows its own; one that Flakes
//! has no drawing of shows the logo it installs (LOGO= in os-release), or its
//! family's (a remix of Fedora shows Fedora's).

use crate::distro::{this, Distro};
use slint::Image;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// ID|NAME|CODE POINT|COLOURS|VIEW BOX|PATH, made by devtools/logos.py.
const LOGOS: &str = include_str!("logos.txt");
const NANOOS: &str = include_str!("../ui/icons/nanoos-n.svg");
const FLAKES: &str = include_str!("../ui/icons/flakes.svg");

struct Drawing { name: &'static str, code: u32, colors: &'static str, view: &'static str, path: &'static str }

/// IDs that share a logo with another one.
fn same_as(id: &str) -> &str {
    match id {
        // every openSUSE has the gecko (the new logos of Tumbleweed and Leap
        // are "tumbleweed" and "leap", to pick)
        id if id.starts_with("opensuse-") => "opensuse",
        "suse" | "sles" | "sled" | "sles_sap" | "sl-micro" => "opensuse",
        "manjaro-arm" => "manjaro",
        "archarm" => "arch",
        "redhat" => "rhel",
        "tux" => "linux",
        id => id,
    }
}

fn drawing(id: &str) -> Option<Drawing> {
    let id = same_as(id);
    LOGOS.lines().find(|l| l.split('|').next() == Some(id)).and_then(|l| {
        let mut f = l.splitn(6, '|').skip(1);
        Some(Drawing { name: f.next()?, code: u32::from_str_radix(f.next()?, 16).ok()?, colors: f.next()?, view: f.next()?, path: f.next()? })
    })
}

fn svg(d: &Drawing) -> String { format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{}\" width=\"128\" height=\"128\"><path fill=\"#fff\" d=\"{}\"/></svg>", d.view, d.path) }

#[derive(Clone, Debug, PartialEq)]
pub enum Logo {
    /// one colour (an SVG): shown in the accent colour
    Drawn(String),
    /// a picture with colours of its own
    Picture(PathBuf),
}

fn logo_of(d: &Distro, installed: impl Fn(&str) -> Option<PathBuf>) -> Logo {
    if d.id == "nanoos" { return Logo::Drawn(NANOOS.into()); }
    if let Some(x) = drawing(&d.id) { return Logo::Drawn(svg(&x)); }
    if let Some(p) = Some(&d.icon).filter(|i| !i.is_empty()).and_then(|i| installed(i)) { return Logo::Picture(p); }
    d.like.iter().find_map(|l| drawing(l)).or_else(|| drawing("linux")).map(|x| Logo::Drawn(svg(&x))).unwrap_or_else(|| Logo::Drawn(FLAKES.into()))
}

/// The picture of an icon name from os-release, where distributions put it.
fn installed(icon: &str) -> Option<PathBuf> {
    if icon.contains('/') { return None; }
    let dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    for d in dirs.split(':').filter(|d| !d.is_empty()).chain(["/usr/share"]) {
        let d = Path::new(d);
        let theme = d.join("icons/hicolor");
        let mut v = vec![];
        for kind in ["apps", "places"] { v.push(theme.join(format!("scalable/{kind}/{icon}.svg"))); }
        v.push(d.join(format!("pixmaps/{icon}.svg")));
        for size in ["512x512", "256x256", "192x192", "128x128", "96x96", "64x64", "48x48"] {
            for kind in ["apps", "places"] { v.push(theme.join(format!("{size}/{kind}/{icon}.png"))); }
        }
        v.push(d.join(format!("pixmaps/{icon}.png")));
        if let Some(p) = v.into_iter().find(|p| p.is_file()) { return Some(p); }
    }
    None
}

/// The logo for the `logo` setting: "" is this distribution's, "flakes" the
/// snowflake, an ID ("arch", "linux") that one's, a path your own picture.
pub fn find(choice: &str) -> Logo {
    let own = || logo_of(&this(), installed);
    match choice.trim() {
        "" => own(),
        "flakes" => Logo::Drawn(FLAKES.into()),
        "nanoos" => Logo::Drawn(NANOOS.into()),
        p if p.starts_with('/') || p.starts_with('~') => {
            let p = crate::config::expand(p);
            if p.is_file() { Logo::Picture(p) } else { own() }
        }
        id => drawing(id).map(|d| Logo::Drawn(svg(&d))).unwrap_or_else(own),
    }
}

/// The colours of what `find` shows, one or two, "#rrggbb"; none if it has no
/// clear ones.
pub fn colors(choice: &str) -> Vec<String> { colors_of(choice.trim(), &this()) }

fn colors_of(choice: &str, d: &Distro) -> Vec<String> {
    let list = |c: &str| c.split('/').filter(|x| !x.is_empty()).map(|x| format!("#{x}")).collect::<Vec<_>>();
    match choice {
        "flakes" | "nanoos" => list("7cc4ff/b39cff"),
        "" if d.id == "nanoos" => list("7cc4ff/b39cff"),
        "" => match drawing(&d.id) {
            Some(x) => list(x.colors),
            None if !d.color.is_empty() => vec![d.color.clone()],
            None => d.like.iter().find_map(|l| drawing(l)).map(|x| list(x.colors)).unwrap_or_default(),
        },
        c => drawing(c).map(|x| list(x.colors)).unwrap_or_default(),
    }
}

/// `find` as a picture for Slint. The second value: draw it in the accent colour.
pub fn image(choice: &str) -> (Image, bool) {
    // every window has one, and Settings shows them all: made once
    thread_local! { static MADE: RefCell<HashMap<String, (Image, bool)>> = RefCell::new(HashMap::new()); }
    if let Some(x) = MADE.with(|m| m.borrow().get(choice).cloned()) { return x; }
    let logo = find(choice);
    let (img, tint) = match &logo {
        Logo::Drawn(s) => (Image::load_from_svg_data(s.as_bytes()).ok(), true),
        Logo::Picture(p) => (Image::load_from_path(p).ok(), false),
    };
    // a picture that cannot be read: the drawing
    let (img, tint) = match img { Some(i) => (i, tint), None => (Image::load_from_svg_data(FLAKES.as_bytes()).unwrap_or_default(), true) };
    MADE.with(|m| m.borrow_mut().insert(choice.to_string(), (img.clone(), tint)));
    (img, tint)
}

/// Every logo there is a drawing of: ID and name.
pub fn all() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = LOGOS.lines().filter_map(|l| { let mut f = l.split('|'); Some((f.next()?.to_string(), f.next()?.to_string())) }).collect();
    v.push(("nanoos".into(), "NanoOS".into()));
    // Tux at the end
    v.sort_by_key(|x| (x.0 == "linux", x.1.to_lowercase()));
    v
}

/// The name of a `logo` setting, for people.
pub fn name_of(choice: &str) -> String {
    match choice {
        "" => this().short().into(),
        "flakes" => "Flakes".into(),
        "nanoos" => "NanoOS".into(),
        c if c.starts_with('/') || c.starts_with('~') => "Your picture".into(),
        c => drawing(c).map(|d| d.name.to_string()).unwrap_or_else(|| c.into()),
    }
}

/// fastfetch's own picture for this distribution, where Flakes shows another
/// one than fastfetch would pick: the gecko for every openSUSE.
pub fn fastfetch_logo(d: &Distro, small: bool) -> Option<&'static str> {
    (same_as(&d.id) == "opensuse").then_some(if small { "opensuse_small" } else { "opensuse" })
}

/// The distribution's sign in Nerd Fonts, for text. The newest ones are not in
/// every version of the fonts: then its family's.
pub fn glyph(d: &Distro) -> char {
    glyph_with(d, |c| {
        // in the fonts for ages; no need to ask
        if c <= 0xf372 { return true; }
        std::process::Command::new("fc-list").arg(format!(":charset={c:x}")).arg("family").output().is_ok_and(|o| !o.stdout.is_empty())
    })
}

fn glyph_with(d: &Distro, has: impl Fn(u32) -> bool) -> char {
    const TUX: char = '\u{f17c}';
    std::iter::once(&d.id).chain(&d.like).filter_map(|i| drawing(i)).map(|x| x.code).find(|c| has(*c)).and_then(char::from_u32).unwrap_or(TUX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::distro::parse;
    fn d(s: &str) -> Distro { parse(s) }
    fn drawn(id: &str) -> Logo { Logo::Drawn(svg(&drawing(id).unwrap())) }
    #[test]
    fn own_logo_then_the_familys() {
        let none = |_: &str| None;
        assert_eq!(logo_of(&d("ID=cachyos\nID_LIKE=arch\n"), none), drawn("cachyos"));
        assert_eq!(logo_of(&d("NAME=\"Linux Mint\"\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\n"), none), drawn("linuxmint"));
        // no drawing: what it is based on, the closest first
        assert_eq!(logo_of(&d("ID=some-remix\nID_LIKE=\"ubuntu debian\"\n"), none), drawn("ubuntu"));
        // the gecko for every openSUSE
        for id in ["opensuse-tumbleweed", "opensuse-leap", "opensuse-slowroll", "opensuse-microos", "sles"] {
            assert_eq!(logo_of(&d(&format!("ID=\"{id}\"\nID_LIKE=\"suse opensuse\"\n")), none), drawn("opensuse"), "{id}");
        }
        // the new logos are still there to pick
        assert!(drawing("tumbleweed").is_some_and(|t| t.code == 0xf37d) && drawing("leap").is_some_and(|l| l.code == 0xf37e));
        assert_eq!(logo_of(&d("ID=nobody-knows\n"), none), drawn("linux"));
        assert_eq!(logo_of(&d(""), none), drawn("linux"));
        assert_eq!(logo_of(&d("ID=nanoos\nID_LIKE=arch\n"), none), Logo::Drawn(NANOOS.into()));
        // its own picture is better than the family's drawing, not than its own drawing
        let pic = |i: &str| Some(PathBuf::from(format!("/usr/share/pixmaps/{i}.svg")));
        assert_eq!(logo_of(&d("ID=bazzite\nID_LIKE=\"fedora\"\nLOGO=bazzite-logo-icon\n"), pic), Logo::Picture("/usr/share/pixmaps/bazzite-logo-icon.svg".into()));
        assert_eq!(logo_of(&d("ID=fedora\nLOGO=fedora-logo-icon\n"), pic), drawn("fedora"));
        assert_eq!(installed("../../etc/passwd"), None);
    }
    #[test]
    fn every_drawing_loads() {
        assert!(all().len() > 50 && all().last().is_some_and(|l| l.0 == "linux"));
        for (id, name) in all() {
            assert!(!name.is_empty());
            let (img, tint) = image(&id);
            assert!(tint && img.size().width > 0, "{id}");
        }
        assert!(image("flakes").0.size().width > 0);
        // a picture that is not there: the distribution's
        assert_eq!(image("/nowhere/logo.png").0.size(), image("").0.size());
    }
    #[test]
    fn colours_of_the_projects() {
        let cachy = d("ID=cachyos\nID_LIKE=arch\nANSI_COLOR=\"38;2;23;147;209\"\n");
        assert_eq!(colors_of("", &cachy), ["#00ccaa", "#01ccff"]);
        assert_eq!(colors_of("debian", &cachy), ["#d70a53"]);
        assert_eq!(colors_of("", &d("ID=some-remix\nID_LIKE=fedora\nANSI_COLOR=\"0;38;2;1;2;3\"\n")), ["#010203"]);
        assert_eq!(colors_of("", &d("ID=some-remix\nID_LIKE=ubuntu\n")), ["#e95420", "#9b3a86"]);
        assert!(colors_of("/a/picture.png", &cachy).is_empty() && colors_of("", &d("ID=unknown\n")).is_empty());
        for (id, _) in all() { for c in colors_of(&id, &cachy) { assert!(c.len() == 7 && u32::from_str_radix(&c[1..], 16).is_ok(), "{id} {c}"); } }
    }
    #[test]
    fn signs() {
        let cachy = d("ID=cachyos\nID_LIKE=arch\n");
        assert_eq!(glyph_with(&cachy, |_| true), '\u{f385}');
        assert_eq!(glyph_with(&cachy, |c| c < 0xf380), '\u{f303}');
        assert_eq!(glyph_with(&d("ID=nixos\n"), |_| true), '\u{f313}');
        let tw = d("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n");
        assert_eq!(glyph_with(&tw, |_| true), '\u{f314}');
        assert_eq!((fastfetch_logo(&tw, false), fastfetch_logo(&tw, true), fastfetch_logo(&cachy, false)), (Some("opensuse"), Some("opensuse_small"), None));
        assert_eq!(glyph_with(&d("ID=unknown\n"), |_| true), '\u{f17c}');
    }
}
