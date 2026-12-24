//! flakes-lock: the Flakes lock screen (ext-session-lock, PAM).

slint::include_modules!();

mod pam;
#[path = "../../shell/src/config.rs"]
#[allow(dead_code)]
mod config;
#[path = "../../shell/src/distro.rs"]
#[allow(dead_code)]
mod distro;
#[path = "../../shell/src/logo.rs"]
#[allow(dead_code)]
mod logo;
#[path = "../../shell/src/digits.rs"]
#[allow(dead_code)]
mod digits;

use flakes_wayland as fw;
use slint::{ComponentHandle, Image, Timer, TimerMode};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

fn strftime(fmt: &str) -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let mut buf = [0u8; 128];
        let f = std::ffi::CString::new(fmt).unwrap_or_default();
        let n = libc::strftime(buf.as_mut_ptr() as *mut libc::c_char, buf.len(), f.as_ptr(), &tm);
        String::from_utf8_lossy(&buf[..n]).into_owned()
    }
}

fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/root".into())) }

/// Who is locked out: the owner of this session, whatever $USER says.
fn user() -> String {
    unsafe {
        let p = libc::getpwuid(libc::getuid());
        if !p.is_null() && !(*p).pw_name.is_null() { return std::ffi::CStr::from_ptr((*p).pw_name).to_string_lossy().into_owned(); }
    }
    std::env::var("USER").unwrap_or_else(|_| "user".into())
}

/// `flakes-lock --check`: tries your password like the lock screen does,
/// without locking anything.
fn try_password() -> i32 {
    let Some(service) = pam::service() else {
        println!("✖ There is no PAM service to check a password with. Run flakes-install.");
        return 1;
    };
    let u = user();
    let mut old: libc::termios = unsafe { std::mem::zeroed() };
    let tty = unsafe { libc::isatty(0) == 1 && libc::tcgetattr(0, &mut old) == 0 };
    if tty {
        eprint!("Password of {u} (nothing is locked, this only tries it): ");
        let mut quiet = old;
        quiet.c_lflag &= !libc::ECHO;
        unsafe { libc::tcsetattr(0, libc::TCSANOW, &quiet); }
    }
    let mut pw = String::new();
    let read = std::io::stdin().read_line(&mut pw);
    if tty { unsafe { libc::tcsetattr(0, libc::TCSANOW, &old); } eprintln!(); }
    let ok = read.is_ok() && pam::check(&u, pw.trim_end_matches(['\n', '\r']));
    println!("{}", if ok { format!("✔ The lock screen takes this password (PAM service: {service}).") } else { format!("✖ Not accepted (PAM service: {service}).") });
    if ok { 0 } else { 1 }
}

fn display_name(u: &str) -> String {
    std::fs::read_to_string("/etc/passwd").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with(&format!("{u}:"))).and_then(|l| l.split(':').nth(4).map(|g| g.split(',').next().unwrap_or("").to_string())))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| u.to_string())
}

fn avatar(u: &str) -> Option<Image> {
    [home().join(".face"), home().join(".face.icon"), PathBuf::from(format!("/var/lib/AccountsService/icons/{u}"))]
        .iter().find(|p| p.is_file()).and_then(|p| Image::load_from_path(p).ok())
}

fn colors() -> (slint::Color, slint::Color) {
    let f = std::env::var("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|_| home().join(".cache")).join("flakes/colors.json");
    let v: serde_json::Value = std::fs::read_to_string(f).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let c = |k: &str, d: (u8, u8, u8)| {
        let s = v[k].as_str().unwrap_or("").trim_start_matches('#').to_string();
        let p = |i: usize| s.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
        match (p(0), p(2), p(4)) { (Some(r), Some(g), Some(b)) => slint::Color::from_rgb_u8(r, g, b), _ => slint::Color::from_rgb_u8(d.0, d.1, d.2) }
    };
    (c("accent", (0x7c, 0xc4, 0xff)), c("base", (0x0c, 0x14, 0x24)))
}

/// A blurred, small snapshot of the output (taken before locking).
fn snapshot(output: &str) -> Option<(u32, u32, Vec<u8>)> {
    let tmp = std::env::temp_dir().join(format!("flakes-lock-{}-{output}.png", std::process::id()));
    let ok = std::process::Command::new("grim").args(["-s", "0.25", "-o", output]).arg(&tmp).status().is_ok_and(|s| s.success());
    if !ok { return None; }
    let img = image::open(&tmp).ok();
    let _ = std::fs::remove_file(&tmp);
    let small = img?.thumbnail(640, 640);
    let blurred = image::imageops::blur(&small.to_rgba8(), 7.0);
    let (w, h) = blurred.dimensions();
    Some((w, h, blurred.into_raw()))
}

/// The time, like the clock on the desktop (stretched if that one is).
fn tick(s: &LockScreen, cfg: &config::Config) {
    let t = strftime(if cfg.bar.clock24 { "%H:%M" } else { "%-I:%M" });
    if s.get_time() != t.as_str() {
        let w = cfg.widgets.get("clock");
        if w.style() == "stretched" {
            // room for the picture and the password below
            let h = (150.0 * w.stretch.clamp(1.0, 4.0)).min(330.0);
            let (p, width) = digits::tall(&t, h, 27.0);
            s.set_tall(p.into());
            s.set_tall_w(width);
            s.set_tall_h(h);
        }
        s.set_time(t.into());
    }
    s.set_date(strftime("%A, %-d %B").into());
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--check") => std::process::exit(try_password()),
        Some(a) => { println!("flakes-lock            locks the screen\nflakes-lock --check    tries your password without locking"); std::process::exit(if a == "-h" || a == "--help" { 0 } else { 2 }); }
    }
    if pam::service().is_none() {
        let what = "The screen was not locked: there is no PAM service to unlock it with. Run flakes-install.";
        eprintln!("flakes-lock: {what}");
        let _ = std::process::Command::new("notify-send").args(["Flakes", what]).status();
        std::process::exit(1);
    }
    if let Err(e) = fw::init() { eprintln!("flakes-lock: {e}"); std::process::exit(1); }
    let outs = fw::outputs();
    // snapshots first, while the desktop is still visible
    let shots: Vec<Option<(u32, u32, Vec<u8>)>> = outs.iter().map(|o| snapshot(&o.name)).collect();

    if !fw::lock(|locked| if !locked { eprintln!("flakes-lock: the session is already locked or locking is not supported"); std::process::exit(1); }) {
        eprintln!("flakes-lock: this compositor cannot lock the session");
        std::process::exit(1);
    }

    let u = user();
    let name = display_name(&u);
    let av = avatar(&u);
    let (accent, base) = colors();
    let cfg = config::Config::load();
    let screens: Rc<RefCell<Vec<LockScreen>>> = Rc::new(RefCell::new(vec![]));
    for (i, o) in outs.iter().enumerate() {
        let Ok(s) = fw::lock_surface(&o.name, LockScreen::new) else { continue };
        if let Some(Some((w, h, px))) = shots.get(i) {
            let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(px, *w, *h);
            s.set_bg(Image::from_rgba8(buf));
            s.set_has_bg(true);
        }
        s.set_user(name.clone().into());
        if let Some(a) = &av { s.set_avatar(a.clone()); s.set_has_avatar(true); }
        let (logo, tint) = logo::image(&cfg.logo);
        s.set_logo(logo);
        s.set_logo_tint(tint);
        s.set_accent(accent);
        s.set_base(base);
        s.set_main(i == 0);
        tick(&s, &cfg);
        let _ = s.show();
        if i == 0 { s.invoke_focus_input(); }
        screens.borrow_mut().push(s);
    }

    let clock = Timer::default();
    let sc = screens.clone();
    clock.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        for s in sc.borrow().iter() { tick(s, &cfg); }
    });

    let shake = Rc::new(Timer::default());
    if let Some(first) = screens.borrow().first() {
        let sc = Rc::downgrade(&screens);
        let shake = shake.clone();
        let user = u.clone();
        first.on_submit(move |pw| {
            let Some(screens) = sc.upgrade() else { return };
            if let Some(s) = screens.borrow().first() { s.set_busy(true); s.set_message("".into()); }
            let pw = pw.to_string();
            let user = user.clone();
            let sc2 = Rc::downgrade(&screens);
            let shake = shake.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || { let _ = tx.send(pam::check(&user, &pw)); });
            // poll the answer on the UI thread
            let poll = Rc::new(Timer::default());
            let p2 = poll.clone();
            poll.start(TimerMode::Repeated, Duration::from_millis(30), move || {
                let Ok(ok) = rx.try_recv() else { return };
                p2.stop();
                let Some(screens) = sc2.upgrade() else { return };
                if ok {
                    for s in screens.borrow().iter() { s.set_leaving(true); }
                    Timer::single_shot(Duration::from_millis(380), || { fw::unlock(); let _ = slint::quit_event_loop(); });
                } else {
                    let first = screens.borrow().first().map(|s| s.as_weak());
                    if let Some(w) = first {
                        if let Some(s) = w.upgrade() { s.set_busy(false); s.set_message("That password didn't work. Try again.".into()); s.invoke_clear(); s.invoke_focus_input(); }
                        let start = std::time::Instant::now();
                        shake.start(TimerMode::Repeated, Duration::from_millis(16), move || {
                            let t = start.elapsed().as_secs_f32();
                            let x = if t < 0.45 { (t * 55.0).sin() * 16.0 * (1.0 - t / 0.45) } else { 0.0 };
                            if let Some(s) = w.upgrade() { s.set_shake(x); }
                        });
                    }
                }
            });
            std::mem::forget(poll);
        });
    }
    let _ = slint::run_event_loop();
}
