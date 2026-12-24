//! A tiny terminal: what fastfetch prints, as coloured pieces for the
//! preview, in the colours and font of your terminal.

use std::path::{Path, PathBuf};

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, PartialEq, Default, Debug)]
struct Style { fg: Option<Rgb>, bg: Option<Rgb>, bold: bool, dim: bool, reverse: bool }

/// One piece of a line: text that starts at `col`, all in one style.
#[derive(Clone, Debug, PartialEq)]
pub struct Run { pub col: usize, pub text: String, pub fg: Option<Rgb>, pub bg: Option<Rgb>, pub bold: bool, pub dim: bool }

/// Your terminal's colours (kitty's config; otherwise kitty's defaults).
#[derive(Clone, Debug)]
pub struct Colors { pub fg: Rgb, pub bg: Rgb, pub opacity: f32, pub palette: [Rgb; 16], pub font: String }

impl Default for Colors {
    fn default() -> Self {
        let p = ["000000", "cc0403", "19cb00", "cecb00", "0d73cc", "cb1ed1", "0dcdcd", "dddddd", "767676", "f2201f", "23fd00", "fffd00", "1a8fff", "fd28ff", "14ffff", "ffffff"];
        Colors { fg: [0xdd; 3], bg: [0; 3], opacity: 1.0, palette: p.map(|h| hex(h).unwrap_or_default()), font: String::new() }
    }
}

fn hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 { return None; }
    let v = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    Some([v(0)?, v(2)?, v(4)?])
}

/// kitty.conf and the files it includes (the last one wins, like in kitty).
pub fn kitty() -> Colors {
    let dir = crate::config::config_dir().parent().map(|p| p.join("kitty")).unwrap_or_default();
    let mut c = Colors::default();
    read(&dir.join("kitty.conf"), &dir, &mut c, 0);
    c
}

fn read(file: &Path, dir: &Path, c: &mut Colors, depth: u32) {
    if depth > 4 { return; }
    let Ok(text) = std::fs::read_to_string(file) else { return };
    for l in text.lines() {
        let l = l.trim();
        let (k, v) = l.split_once(char::is_whitespace).map(|(k, v)| (k, v.trim())).unwrap_or((l, ""));
        match k {
            "include" | "globinclude" => {
                let files: Vec<PathBuf> = if k == "include" { vec![dir.join(v)] } else { glob(dir, v) };
                for f in files { read(&f, dir, c, depth + 1); }
            }
            "foreground" => if let Some(x) = hex(v) { c.fg = x },
            "background" => if let Some(x) = hex(v) { c.bg = x },
            "background_opacity" => if let Ok(x) = v.parse::<f32>() { c.opacity = x.clamp(0.0, 1.0) },
            "font_family" => c.font = v.trim_matches('"').to_string(),
            _ => if let Some(n) = k.strip_prefix("color").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 16) {
                if let Some(x) = hex(v) { c.palette[n] = x; }
            },
        }
    }
}

/// "rice-*.conf" in the kitty folder.
fn glob(dir: &Path, pat: &str) -> Vec<PathBuf> {
    let (a, b) = pat.split_once('*').unwrap_or((pat, ""));
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path())
        .filter(|p| p.file_name().map(|n| n.to_string_lossy()).is_some_and(|n| n.starts_with(a) && n.ends_with(b))).collect()).unwrap_or_default();
    v.sort();
    v
}

fn color256(n: u32, pal: &[Rgb; 16]) -> Rgb {
    match n {
        0..=15 => pal[n as usize],
        16..=231 => {
            let n = n - 16;
            let l = |v: u32| if v == 0 { 0 } else { (55 + v * 40) as u8 };
            [l(n / 36), l(n / 6 % 6), l(n % 6)]
        }
        _ => { let g = (8 + (n.min(255) - 232) * 10) as u8; [g; 3] }
    }
}

/// SGR: colours, bold and so on.
fn sgr(params: &[u32], st: &mut Style, pal: &[Rgb; 16]) {
    let mut i = 0;
    if params.is_empty() { *st = Style::default(); }
    while i < params.len() {
        match params[i] {
            0 => *st = Style::default(),
            1 => st.bold = true,
            2 => st.dim = true,
            22 => { st.bold = false; st.dim = false; }
            7 => st.reverse = true,
            27 => st.reverse = false,
            n @ 30..=37 => st.fg = Some(pal[(n - 30) as usize]),
            n @ 90..=97 => st.fg = Some(pal[(n - 90 + 8) as usize]),
            39 => st.fg = None,
            n @ 40..=47 => st.bg = Some(pal[(n - 40) as usize]),
            n @ 100..=107 => st.bg = Some(pal[(n - 100 + 8) as usize]),
            49 => st.bg = None,
            n @ (38 | 48) => {
                let c = match params.get(i + 1) {
                    Some(5) => { let c = params.get(i + 2).map(|&x| color256(x, pal)); i += 2; c }
                    Some(2) => {
                        let c = (params.len() > i + 4).then(|| [params[i + 2], params[i + 3], params[i + 4]].map(|x| x.min(255) as u8));
                        i += 4;
                        c
                    }
                    _ => None,
                };
                if n == 38 { st.fg = c.or(st.fg); } else { st.bg = c.or(st.bg); }
            }
            _ => {}
        }
        i += 1;
    }
}

/// The screen after `s` was printed: lines of runs (trailing blanks left out).
pub fn parse(s: &str, pal: &[Rgb; 16]) -> Vec<Vec<Run>> {
    let mut grid: Vec<Vec<(char, Style)>> = vec![vec![]];
    let (mut row, mut col) = (0usize, 0usize);
    let mut st = Style::default();
    let mut it = s.chars().peekable();
    let put = |grid: &mut Vec<Vec<(char, Style)>>, row: usize, col: usize, ch: char, st: Style| {
        while grid.len() <= row { grid.push(vec![]); }
        let line = &mut grid[row];
        while line.len() <= col { line.push((' ', Style::default())); }
        line[col] = (ch, st);
    };
    while let Some(ch) = it.next() {
        match ch {
            '\u{1b}' => match it.next() {
                Some('[') => {
                    let mut p = String::new();
                    let mut fin = '\0';
                    for c in it.by_ref() { if ('\u{40}'..='\u{7e}').contains(&c) { fin = c; break; } p.push(c); }
                    let nums: Vec<u32> = p.trim_start_matches('?').split([';', ':']).map(|x| x.parse().unwrap_or(0)).collect();
                    let n = nums.first().copied().unwrap_or(0).max(1) as usize;
                    match fin {
                        'm' => sgr(if p.is_empty() { &[] } else { &nums }, &mut st, pal),
                        'A' => row = row.saturating_sub(n),
                        'B' => row += n,
                        'C' => col += n,
                        'D' => col = col.saturating_sub(n),
                        'G' => col = n - 1,
                        'H' | 'f' => { row = n - 1; col = nums.get(1).copied().unwrap_or(1).max(1) as usize - 1; }
                        _ => {}
                    }
                }
                // OSC, DCS, APC (kitty pictures): skipped to their end
                Some(']') | Some('P') | Some('_') => {
                    while let Some(c) = it.next() {
                        if c == '\u{7}' { break; }
                        if c == '\u{1b}' && it.peek() == Some(&'\\') { it.next(); break; }
                    }
                }
                _ => {}
            },
            '\n' => { row += 1; col = 0; }
            '\r' => col = 0,
            '\t' => col = (col / 8 + 1) * 8,
            c if c < ' ' => {}
            c => { put(&mut grid, row, col, c, st); col += 1; }
        }
    }
    while grid.last().is_some_and(|l| l.iter().all(|c| c.0 == ' ' && c.1.bg.is_none())) && grid.len() > 1 { grid.pop(); }
    grid.into_iter().map(|line| {
        let mut runs: Vec<Run> = vec![];
        for (i, (ch, s)) in line.into_iter().enumerate() {
            let (fg, bg) = if s.reverse { (s.bg, s.fg) } else { (s.fg, s.bg) };
            match runs.last_mut() {
                Some(r) if r.fg == fg && r.bg == bg && r.bold == s.bold && r.dim == s.dim && r.col + r.text.chars().count() == i => r.text.push(ch),
                _ => runs.push(Run { col: i, text: ch.to_string(), fg, bg, bold: s.bold, dim: s.dim }),
            }
        }
        // blanks are only space
        runs.retain(|r| r.bg.is_some() || !r.text.trim().is_empty());
        // blanks around the text are only space too
        for r in &mut runs {
            if r.bg.is_none() {
                let lead = r.text.chars().take_while(|c| *c == ' ').count();
                r.col += lead;
                r.text = r.text.trim().to_string();
            }
        }
        runs
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours_and_places() {
        let pal = Colors::default().palette;
        let out = parse("\u{1b}[1m\u{1b}[38;2;255;102;204m  /\\\u{1b}[m   \u{1b}[36mos\u{1b}[m  Arch\n\u{1b}[41m  \u{1b}[m\n\n", &pal);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0][0], Run { col: 2, text: "/\\".into(), fg: Some([255, 102, 204]), bg: None, bold: true, dim: false });
        assert_eq!((out[0][1].col, out[0][1].text.as_str(), out[0][1].fg), (7, "os", Some(pal[6])));
        assert_eq!((out[0][2].col, out[0][2].text.as_str(), out[0][2].fg), (11, "Arch", None));
        assert_eq!((out[1][0].bg, out[1][0].text.as_str()), (Some(pal[1]), "  "));
        // the cursor going back up (fastfetch on a real terminal)
        let up = parse("L1\nL2\n\u{1b}[2A\u{1b}[5Cinfo", &pal);
        assert_eq!((up[0][0].col, up[0][0].text.as_str()), (0, "L1   info"));
        assert_eq!(color256(196, &pal), [255, 0, 0]);
        assert_eq!(color256(232, &pal), [8, 8, 8]);
        // broken or odd sequences do not hurt
        let _ = parse("\u{1b}[38;2;1m\u{1b}]0;title\u{7}x\u{1b}_Gabc\u{1b}\\\u{1b}[", &pal);
    }
}
