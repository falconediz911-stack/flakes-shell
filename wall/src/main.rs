//! flakes-wall: wallpapers for Flakes. Pictures (Slint), videos (libmpv)
//! and live GPU wallpapers on the background layer of every monitor; they
//! pause while a window covers them or Game Mode is on, and every change
//! writes the colours the shell fades to.
//!
//!   flakes-wall [--set PATH]           run (started by the shell)
//!   flakes-wall set PATH [OUTPUT]       pictures, videos or live:snow|aurora|sunset|glacier|logo
//!   flakes-wall snapshot ID OUT.jpg     a thumbnail of a live wallpaper

slint::include_modules!();

mod mark;
mod mpv;
mod palette;
mod shaders;
#[path = "../../shell/src/config.rs"]
#[allow(dead_code)]
mod config;
#[path = "../../shell/src/distro.rs"]
#[allow(dead_code)]
mod distro;
#[path = "../../shell/src/logo.rs"]
#[allow(dead_code)]
mod logo;

use flakes_wayland::{self as fw, Anchor, Layer, Spec};
use glow::HasContext;
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, GraphicsAPI, Image, RenderingState, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[link(name = "EGL")]
extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
}

fn gl_proc(name: &CStr) -> *const c_void { unsafe { eglGetProcAddress(name.as_ptr()) } }

fn config_file() -> PathBuf { config::config_dir().join("wall.json") }
fn colors_file() -> PathBuf { config::cache_dir().join("colors.json") }
fn socket() -> PathBuf {
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let disp = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    PathBuf::from(rt).join(format!("flakes-wall-{disp}.sock"))
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
struct Saved { current: String, outputs: HashMap<String, String> }

fn load_saved() -> Saved { std::fs::read_to_string(config_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save(s: &Saved) {
    let _ = std::fs::create_dir_all(config::config_dir());
    let _ = std::fs::write(config_file(), serde_json::to_string_pretty(s).unwrap_or_default());
}

#[derive(Clone, Debug, PartialEq)]
enum Kind { None, Picture(String), Video(String), Live(String) }

fn kind_of(s: &str) -> Kind {
    if let Some(id) = s.strip_prefix("live:") { return Kind::Live(id.into()); }
    let l = s.to_lowercase();
    if s.is_empty() { Kind::None }
    else if ["mp4", "webm", "mkv", "mov", "gif", "avi"].iter().any(|e| l.ends_with(&format!(".{e}"))) { Kind::Video(s.into()) }
    else { Kind::Picture(s.into()) }
}

fn is_gl(k: &Kind) -> bool { matches!(k, Kind::Video(_) | Kind::Live(_)) }

// ------------------------------------------------------------ GL side

struct Prog { prog: glow::Program, res: Option<glow::UniformLocation>, time: Option<glow::UniformLocation>, hour: Option<glow::UniformLocation> }

struct Gl {
    gl: glow::Context,
    vao: Option<glow::VertexArray>,
    progs: HashMap<String, Prog>,
    player: Option<mpv::Player>,
    player_path: String,
    logo: Option<LogoPaint>,
}

/// The logo on the graphics card, for the live wallpaper "logo".
struct LogoPaint { gen: u32, shape: Option<glow::Texture>, picture: Option<glow::Texture>, tint: bool, colors: [[f32; 3]; 3] }

/// Which logo that is: yours from Settings, or your distribution's.
fn logo_choice() -> String { config::Config::load().logo }

fn logo_palette() -> (String, String, String) {
    let choice = logo_choice();
    let mut colors = logo::colors(&choice);
    // a picture of yours: the colours that are in it
    if colors.is_empty() {
        if let Some((p, false)) = mark::picture(&choice) { let (_, a, a2) = palette::from_image(&image::DynamicImage::ImageRgba8(p)); colors = vec![a, a2]; }
    }
    palette::from_colors(&colors)
}

fn logo_paint(gl: &glow::Context, gen: u32) -> LogoPaint {
    let mark = mark::load(&logo_choice()).or_else(|| mark::load("flakes"));
    let (base, a, a2) = logo_palette();
    let texture = |inner: u32, format: u32, kind: u32, bytes: &[u8]| unsafe {
        let t = gl.create_texture().ok()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        for (k, v) in [(glow::UNPACK_ALIGNMENT, 4), (glow::UNPACK_ROW_LENGTH, 0), (glow::UNPACK_SKIP_ROWS, 0), (glow::UNPACK_SKIP_PIXELS, 0)] { gl.pixel_store_i32(k, v); }
        gl.tex_image_2d(glow::TEXTURE_2D, 0, inner as i32, mark::SIZE as i32, mark::SIZE as i32, 0, format, kind, glow::PixelUnpackData::Slice(Some(bytes)));
        gl.bind_texture(glow::TEXTURE_2D, None);
        Some(t)
    };
    let (shape, picture, tint) = match &mark {
        Some(m) => {
            let d: Vec<u8> = m.shape.iter().flat_map(|x| x.to_ne_bytes()).collect();
            (texture(glow::R16F, glow::RED, glow::FLOAT, &d), texture(glow::RGBA8, glow::RGBA, glow::UNSIGNED_BYTE, &m.picture), m.tint)
        }
        None => (None, None, true),
    };
    LogoPaint { gen, shape, picture, tint, colors: [palette::floats(&base), palette::floats(&a), palette::floats(&a2)] }
}

/// The logo and its colours for the shader (made when it is first shown, and
/// again when you pick another one).
fn use_logo(gl: &glow::Context, paint: &mut Option<LogoPaint>, prog: glow::Program) {
    let gen = LOGO_GEN.with(|g| g.get());
    if paint.as_ref().is_none_or(|p| p.gen != gen) {
        if let Some(old) = paint.take() { for t in [old.shape, old.picture].into_iter().flatten() { unsafe { gl.delete_texture(t) } } }
        *paint = Some(logo_paint(gl, gen));
    }
    let Some(p) = paint else { return };
    unsafe {
        let at = |n: &str| gl.get_uniform_location(prog, n);
        for (unit, name, tex) in [(0, "uShape", p.shape), (1, "uPicture", p.picture)] {
            gl.active_texture(glow::TEXTURE0 + unit);
            gl.bind_texture(glow::TEXTURE_2D, tex);
            gl.uniform_1_i32(at(name).as_ref(), unit as i32);
        }
        gl.active_texture(glow::TEXTURE0);
        gl.uniform_1_f32(at("uTint").as_ref(), if p.tint { 1.0 } else { 0.0 });
        for (name, c) in ["uBase", "uAccent", "uAccent2"].iter().zip(&p.colors) { gl.uniform_3_f32(at(name).as_ref(), c[0], c[1], c[2]); }
    }
}

fn drop_textures(gl: &glow::Context) {
    unsafe {
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, None);
    }
}

fn compile(gl: &glow::Context, frag: &str) -> Result<glow::Program, String> {
    unsafe {
        let p = gl.create_program()?;
        for (kind, src) in [(glow::VERTEX_SHADER, shaders::VERTEX), (glow::FRAGMENT_SHADER, frag)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) { return Err(gl.get_shader_info_log(s)); }
            gl.attach_shader(p, s);
        }
        gl.link_program(p);
        if !gl.get_program_link_status(p) { return Err(gl.get_program_info_log(p)); }
        Ok(p)
    }
}

fn prog<'a>(g: &'a mut Gl, id: &str) -> Option<&'a Prog> {
    if !g.progs.contains_key(id) {
        let frag = shaders::fragment(id)?;
        match compile(&g.gl, &frag) {
            Ok(p) => unsafe {
                let pr = Prog { res: g.gl.get_uniform_location(p, "uRes"), time: g.gl.get_uniform_location(p, "uTime"), hour: g.gl.get_uniform_location(p, "uHour"), prog: p };
                g.progs.insert(id.into(), pr);
            },
            Err(e) => { eprintln!("flakes-wall: shader {id}: {e}"); return None; }
        }
    }
    g.progs.get(id)
}

fn local_hour() -> f32 {
    // seconds since midnight, local time
    let out = std::process::Command::new("date").arg("+%H %M %S").output().ok();
    let s = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let v: Vec<f32> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if v.len() == 3 { v[0] + v[1] / 60.0 + v[2] / 3600.0 } else { 12.0 }
}

fn draw_live(g: &mut Gl, id: &str, w: i32, h: i32, t: f32, hour: f32) {
    let vao = g.vao;
    let Some(p) = prog(g, id) else { return };
    let (prog, res, time, hr) = (p.prog, p.res, p.time, p.hour);
    unsafe {
        let gl = &g.gl;
        gl.viewport(0, 0, w, h);
        gl.disable(glow::BLEND);
        gl.disable(glow::SCISSOR_TEST);
        gl.disable(glow::STENCIL_TEST);
        gl.use_program(Some(prog));
        gl.uniform_2_f32(res.as_ref(), w as f32, h as f32);
        gl.uniform_1_f32(time.as_ref(), t);
        gl.uniform_1_f32(hr.as_ref(), hour);
        if id == "logo" { use_logo(gl, &mut g.logo, prog); }
        gl.bind_vertex_array(vao);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);
        if id == "logo" { drop_textures(gl); }
        gl.use_program(None);
        gl.enable(glow::BLEND);
    }
}

fn restore_after_mpv(gl: &glow::Context) {
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.use_program(None);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
        gl.disable(glow::SCISSOR_TEST);
        gl.enable(glow::BLEND);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
    }
}

// ------------------------------------------------------------ outputs

struct Out {
    name: String,
    index: usize,
    ui: Wall,
    kind: Rc<RefCell<Kind>>,
    gl_kind: Rc<RefCell<Kind>>,
    paused: Rc<Cell<bool>>,
    clock: Rc<RefCell<(Instant, f32)>>,
    fade: Timer,
}

thread_local! {
    static OUTS: RefCell<Vec<Rc<Out>>> = const { RefCell::new(Vec::new()) };
    static GAMEMODE: Cell<bool> = const { Cell::new(false) };
    /// the power profile is "performance" (the shell says so)
    static PERFORMANCE: Cell<bool> = const { Cell::new(false) };
    /// goes up when you pick another logo
    static LOGO_GEN: Cell<u32> = const { Cell::new(0) };
    static HOUR: Cell<f32> = const { Cell::new(12.0) };
}

fn outs() -> Vec<Rc<Out>> { OUTS.with(|o| o.borrow().clone()) }

extern "C" fn on_video_frame(data: *mut c_void) {
    let idx = data as usize;
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(o) = outs().into_iter().find(|o| o.index == idx) { o.ui.window().request_redraw(); }
    });
}

fn make_out(name: &str, index: usize) -> Option<Rc<Out>> {
    let ui = fw::layer(Spec::new("flakes-wallpaper").layer(Layer::Background).anchor(Anchor::all()).exclusive(-1).output(Some(name.into())), Wall::new).ok()?;
    let kind = Rc::new(RefCell::new(Kind::None));
    let gl_kind = Rc::new(RefCell::new(Kind::None));
    let paused = Rc::new(Cell::new(false));
    let clock = Rc::new(RefCell::new((Instant::now(), 0.0f32)));
    let gl_state: Rc<RefCell<Option<Gl>>> = Rc::new(RefCell::new(None));
    let (gk, ps, ck, weak) = (gl_kind.clone(), paused.clone(), clock.clone(), ui.as_weak());
    let r = ui.window().set_rendering_notifier(move |state, api| match state {
        RenderingState::RenderingSetup => {
            if let GraphicsAPI::NativeOpenGL { .. } = api {
                let gl = unsafe { glow::Context::from_loader_function_cstr(gl_proc) };
                let vao = unsafe { gl.create_vertex_array().ok() };
                *gl_state.borrow_mut() = Some(Gl { gl, vao, progs: HashMap::new(), player: None, player_path: String::new(), logo: None });
            }
        }
        RenderingState::BeforeRendering => {
            let Some(ui) = weak.upgrade() else { return };
            let sz = ui.window().size();
            let (w, h) = (sz.width as i32, sz.height as i32);
            let mut st = gl_state.borrow_mut();
            let Some(g) = st.as_mut() else { return };
            match &*gk.borrow() {
                Kind::Live(id) => {
                    let mut c = ck.borrow_mut();
                    if !ps.get() { c.1 += c.0.elapsed().as_secs_f32().min(0.25); }
                    c.0 = Instant::now();
                    draw_live(g, id, w, h, c.1, HOUR.with(|x| x.get()));
                }
                Kind::Video(path) => {
                    if g.player.is_none() {
                        g.player = mpv::Player::new(Box::new(|n: &CStr| gl_proc(n)), on_video_frame, index);
                    }
                    if let Some(p) = &g.player {
                        if g.player_path != *path { p.load(path); g.player_path = path.clone(); }
                        p.set_paused(ps.get());
                        p.render(w, h);
                        restore_after_mpv(&g.gl);
                    }
                }
                _ => {
                    // no video any more: let mpv go
                    if g.player.is_some() { g.player = None; g.player_path.clear(); }
                }
            }
        }
        RenderingState::RenderingTeardown => { gl_state.borrow_mut().take(); }
        _ => {}
    });
    if let Err(e) = r { eprintln!("flakes-wall: no OpenGL hook: {e:?}"); }
    let _ = ui.show();
    Some(Rc::new(Out { name: name.into(), index, ui, kind, gl_kind, paused, clock, fade: Timer::default() }))
}

/// Fades a property from a to b over `ms`, then calls `done`.
fn tween(t: &Timer, ms: u64, f: impl Fn(f32) + 'static, done: impl FnOnce() + 'static) {
    let start = Instant::now();
    let done = RefCell::new(Some(done));
    let timer_done: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let td = timer_done.clone();
    t.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        if td.get() { return; }
        let x = (start.elapsed().as_millis() as f32 / ms as f32).min(1.0);
        let e = 1.0 - (1.0 - x).powi(3);
        f(e);
        if x >= 1.0 {
            td.set(true);
            if let Some(d) = done.borrow_mut().take() { d(); }
        }
    });
}

fn set_out(o: &Rc<Out>, path: &str) {
    let new = kind_of(path);
    let old = o.kind.borrow().clone();
    if new == old { return; }
    *o.kind.borrow_mut() = new.clone();
    let ui = o.ui.as_weak();
    let oo = Rc::downgrade(o);
    match (&old, &new) {
        (_, Kind::Picture(p)) => {
            let Ok(img) = Image::load_from_path(std::path::Path::new(p)) else { eprintln!("flakes-wall: cannot open {p}"); return };
            let u = o.ui.clone_strong();
            if matches!(old, Kind::Picture(_)) { u.set_old_pic(u.get_pic()); u.set_old_opacity(1.0); }
            if is_gl(&old) {
                // the picture fades in over the GL content, then GL stops
                u.set_old_pic(img.clone());
                u.set_old_opacity(0.0);
                u.set_has_pic(false);
                tween(&o.fade, 900, { let ui = ui.clone(); move |x| if let Some(u) = ui.upgrade() { u.set_old_opacity(x) } }, move || {
                    let (Some(u), Some(o)) = (ui.upgrade(), oo.upgrade()) else { return };
                    u.set_pic(img);
                    u.set_has_pic(true);
                    u.set_old_opacity(0.0);
                    *o.gl_kind.borrow_mut() = Kind::None;
                    u.window().request_redraw();
                });
                return;
            }
            u.set_pic(img);
            u.set_has_pic(true);
            if matches!(old, Kind::Picture(_)) {
                tween(&o.fade, 900, move |x| if let Some(u) = ui.upgrade() { u.set_old_opacity(1.0 - x) }, || {});
            }
        }
        (Kind::Picture(_), k) | (Kind::None, k) => {
            // GL starts underneath; the old picture fades away on top
            let u = o.ui.clone_strong();
            *o.gl_kind.borrow_mut() = k.clone();
            if matches!(old, Kind::Picture(_)) {
                u.set_old_pic(u.get_pic());
                u.set_old_opacity(1.0);
            }
            u.set_has_pic(false);
            *o.clock.borrow_mut() = (Instant::now(), 0.0);
            u.window().request_redraw();
            tween(&o.fade, 900, move |x| if let Some(u) = ui.upgrade() { u.set_old_opacity(1.0 - x); u.window().request_redraw(); }, || {});
        }
        (_, k) => {
            // GL to GL: a short dip through the theme colour
            let k = k.clone();
            tween(&o.fade, 260, { let ui = ui.clone(); move |x| if let Some(u) = ui.upgrade() { u.set_veil(x) } }, move || {
                let Some(o) = oo.upgrade() else { return };
                *o.gl_kind.borrow_mut() = k;
                *o.clock.borrow_mut() = (Instant::now(), 0.0);
                let ui2 = o.ui.as_weak();
                tween(&o.fade, 500, move |x| if let Some(u) = ui2.upgrade() { u.set_veil(1.0 - x); u.window().request_redraw(); }, || {});
            });
        }
    }
}

/// Colours for the shell, from what is on the first monitor.
fn write_colors(path: String) {
    std::thread::spawn(move || {
        let (base, a, a2) = match kind_of(&path) {
            Kind::Live(id) if id == "logo" => logo_palette(),
            Kind::Live(id) => { let (b, a, a2) = shaders::palette(&id); (b.to_string(), a.to_string(), a2.to_string()) }
            Kind::Picture(p) => match image::open(&p) { Ok(img) => palette::from_image(&img), Err(_) => return },
            Kind::Video(p) => {
                let tmp = std::env::temp_dir().join(format!("flakes-wall-frame-{}.jpg", std::process::id()));
                let ok = std::process::Command::new("ffmpeg").args(["-loglevel", "error", "-y", "-ss", "2", "-i", &p, "-frames:v", "1", "-vf", "scale=320:-2"])
                    .arg(&tmp).stdin(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
                let r = if ok { image::open(&tmp).ok().map(|i| palette::from_image(&i)) } else { None };
                let _ = std::fs::remove_file(&tmp);
                match r { Some(r) => r, None => return }
            }
            Kind::None => return,
        };
        let json = format!("{{\n  \"base\": \"{base}\",\n  \"accent\": \"{a}\",\n  \"accent2\": \"{a2}\",\n  \"wallpaper\": {}\n}}\n", serde_json::to_string(&path).unwrap_or_default());
        let f = colors_file();
        let tmp = f.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() { let _ = std::fs::rename(&tmp, &f); }
    });
}

fn apply_saved() {
    let s = load_saved();
    for (i, o) in outs().iter().enumerate() {
        let p = s.outputs.get(&o.name).cloned().unwrap_or_else(|| s.current.clone());
        let p = if p.is_empty() { "live:snow".to_string() } else { p };
        set_out(o, &p);
        if i == 0 { write_colors(p); }
    }
}

/// Monitors changed: new windows only when one came or went (the others
/// follow a new size or scale by themselves); several changes come at once.
fn outputs_changed() {
    thread_local! { static SETTLE: Timer = Timer::default(); }
    SETTLE.with(|t| t.start(TimerMode::SingleShot, Duration::from_millis(250), || {
        let now: Vec<String> = fw::outputs().into_iter().map(|o| o.name).collect();
        let had: Vec<String> = outs().iter().map(|o| o.name.clone()).collect();
        if now == had {
            for o in outs() { o.ui.window().request_redraw(); }
            update_paused(pause_covered_setting());
        } else {
            build_outputs();
        }
    }));
}

fn build_outputs() {
    let old = outs();
    let list = fw::outputs();
    let mut v = vec![];
    for (i, o) in list.iter().enumerate() {
        if let Some(out) = make_out(&o.name, i) { v.push(out); }
    }
    OUTS.with(|o| *o.borrow_mut() = v);
    apply_saved();
    update_paused(pause_covered_setting());
    // The windows from before a monitor changed go once the new ones are drawn.
    // (One that is shown stays, and draws, even when nobody holds it.)
    if !old.is_empty() {
        Timer::single_shot(Duration::from_millis(700), move || for o in &old { let _ = o.ui.hide(); });
    }
}

// ------------------------------------------------------------ pausing

fn hypr(cmd: &str) -> Option<String> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let mut s = UnixStream::connect(PathBuf::from(rt).join("hypr").join(sig).join(".socket.sock")).ok()?;
    s.write_all(cmd.as_bytes()).ok()?;
    let mut o = String::new();
    s.read_to_string(&mut o).ok()?;
    Some(o)
}

/// What the windows on an output leave of the wallpaper.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cover {
    /// a maximized or fullscreen window, or windows over most of it
    most: bool,
    /// a fullscreen window: no gaps, no bar
    full: bool,
}

/// Whether a wallpaper rests. `keep`: it moves behind windows too.
fn rests(gamemode: bool, pause_covered: bool, keep: bool, c: Cover) -> bool {
    gamemode || (pause_covered && if keep { c.full } else { c.most })
}

fn covered() -> HashMap<String, Cover> {
    let mons: Vec<serde_json::Value> = hypr("j/monitors").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let wss: Vec<serde_json::Value> = hypr("j/workspaces").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let cls: Vec<serde_json::Value> = hypr("j/clients").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut out = HashMap::new();
    for m in &mons {
        let name = m["name"].as_str().unwrap_or("").to_string();
        let ws = m["activeWorkspace"]["id"].as_i64().unwrap_or(0);
        let full = wss.iter().any(|w| w["id"].as_i64() == Some(ws) && w["hasfullscreen"].as_bool() == Some(true));
        let scale = m["scale"].as_f64().unwrap_or(1.0).max(0.1);
        let area = (m["width"].as_f64().unwrap_or(1.0) / scale) * (m["height"].as_f64().unwrap_or(1.0) / scale);
        let used: f64 = cls.iter().filter(|c| c["workspace"]["id"].as_i64() == Some(ws) && c["mapped"].as_bool() != Some(false))
            .map(|c| c["size"][0].as_f64().unwrap_or(0.0) * c["size"][1].as_f64().unwrap_or(0.0)).sum();
        // 1 is maximized, 2 fullscreen
        let real = cls.iter().any(|c| c["workspace"]["id"].as_i64() == Some(ws) && c["fullscreen"].as_i64().unwrap_or(0) >= 2);
        out.insert(name, Cover { most: full || used / area.max(1.0) > 0.85, full: real });
    }
    out
}

fn update_paused(pause_covered: bool) {
    let cov = if pause_covered { covered() } else { HashMap::new() };
    let gm = GAMEMODE.with(|g| g.get());
    let keep = PERFORMANCE.with(|p| p.get()) && live_in_performance_setting();
    for o in outs() {
        let p = rests(gm, pause_covered, keep, cov.get(&o.name).copied().unwrap_or_default());
        if o.paused.get() != p {
            o.paused.set(p);
            o.ui.window().request_redraw();
        }
    }
}

fn pause_covered_setting() -> bool {
    std::fs::read_to_string(config::config_path()).map(|s| !s.contains("pause_when_covered = false")).unwrap_or(true)
}

fn live_in_performance_setting() -> bool {
    std::fs::read_to_string(config::config_path()).is_ok_and(|s| s.contains("live_in_performance = true"))
}

// ------------------------------------------------------------ commands

fn handle(cmd: &str) {
    let mut it = cmd.splitn(2, ' ');
    let (verb, rest) = (it.next().unwrap_or(""), it.next().unwrap_or("").trim());
    match verb {
        "set" => {
            // "set PATH" or "set PATH @OUTPUT"
            let (path, output) = match rest.rsplit_once(" @") { Some((p, o)) => (p.to_string(), Some(o.to_string())), None => (rest.to_string(), None) };
            let mut s = load_saved();
            match &output {
                Some(o) => { s.outputs.insert(o.clone(), path.clone()); }
                None => { s.current = path.clone(); s.outputs.clear(); }
            }
            save(&s);
            for (i, o) in outs().iter().enumerate() {
                if output.as_ref().is_none_or(|n| *n == o.name) {
                    set_out(o, &path);
                    if i == 0 || output.is_some() { write_colors(path.clone()); }
                }
            }
        }
        // you picked another logo in Settings
        "logo" => {
            LOGO_GEN.with(|g| g.set(g.get() + 1));
            for (i, o) in outs().iter().enumerate() {
                if *o.kind.borrow() != Kind::Live("logo".into()) { continue; }
                o.ui.window().request_redraw();
                if i == 0 { write_colors("live:logo".into()); }
            }
        }
        "pause" => { GAMEMODE.with(|g| g.set(true)); update_paused(false); }
        "resume" => { GAMEMODE.with(|g| g.set(false)); update_paused(pause_covered_setting()); }
        "gamemode" => { GAMEMODE.with(|g| g.set(rest == "on")); update_paused(pause_covered_setting()); }
        // the shell tells it every few seconds
        "profile" => {
            let perf = rest == "performance";
            if PERFORMANCE.with(|p| p.replace(perf)) != perf { update_paused(pause_covered_setting()); }
        }
        // the settings changed
        "recheck" => update_paused(pause_covered_setting()),
        "quit" => { let _ = slint::quit_event_loop(); }
        _ => {}
    }
}

fn snapshot(id: &str, out: &str) -> Result<(), String> { render(id, out, 480, 270, 18.6, 37.0) }

/// A still picture of a live wallpaper, any size (Flakes' own pictures).
fn render(id: &str, out: &str, w: i32, h: i32, hour: f32, time: f32) -> Result<(), String> {
    let frag = shaders::fragment(id).ok_or("no such live wallpaper")?;
    let pixels = fw::offscreen_gl(w, h, |_| unsafe {
        let gl = glow::Context::from_loader_function_cstr(gl_proc);
        let p = compile(&gl, &frag)?;
        let vao = gl.create_vertex_array().ok();
        gl.viewport(0, 0, w, h);
        gl.use_program(Some(p));
        gl.uniform_2_f32(gl.get_uniform_location(p, "uRes").as_ref(), w as f32, h as f32);
        gl.uniform_1_f32(gl.get_uniform_location(p, "uTime").as_ref(), time);
        gl.uniform_1_f32(gl.get_uniform_location(p, "uHour").as_ref(), hour);
        if id == "logo" { use_logo(&gl, &mut None, p); }
        gl.bind_vertex_array(vao);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.finish();
        let mut buf = vec![0u8; (w * h * 4) as usize];
        gl.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut buf)));
        Ok::<_, String>(buf)
    })??;
    let mut img = image::RgbaImage::from_raw(w as u32, h as u32, pixels).ok_or("bad pixels")?;
    image::imageops::flip_vertical_in_place(&mut img);
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    if out.ends_with(".jpg") {
        let f = std::fs::File::create(out).map_err(|e| e.to_string())?;
        image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 94).encode_image(&rgb).map_err(|e| e.to_string())
    } else {
        rgb.save(out).map_err(|e| e.to_string())
    }
}

fn send(cmd: &str) -> bool {
    UnixStream::connect(socket()).and_then(|mut s| s.write_all(format!("{cmd}\n").as_bytes())).is_ok()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("snapshot") if args.len() >= 3 => {
            if let Err(e) = snapshot(&args[1], &args[2]) { eprintln!("flakes-wall: {e}"); std::process::exit(1); }
            return;
        }
        Some("render") if args.len() >= 3 => {
            // render ID OUT [W H HOUR TIME]
            let n = |i: usize, d: f32| args.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
            let r = render(&args[1], &args[2], n(3, 3840.0) as i32, n(4, 2160.0) as i32, n(5, 18.6), n(6, 37.0));
            if let Err(e) = r { eprintln!("flakes-wall: {e}"); std::process::exit(1); }
            return;
        }
        Some("set") if args.len() >= 2 => {
            let cmd = if args.len() >= 3 { format!("set {} @{}", args[1], args[2]) } else { format!("set {}", args[1]) };
            if send(&cmd) { return; }
            // not running: start with it
            let mut s = load_saved();
            s.current = args[1].clone();
            save(&s);
        }
        Some("colors") if args.len() >= 2 => {
            match image::open(&args[1]) { Ok(i) => println!("{:?}", palette::from_image(&i)), Err(e) => eprintln!("{e}") }
            return;
        }
        Some("-h") | Some("--help") => { println!("flakes-wall [--set PATH] | set PATH [OUTPUT] | snapshot ID OUT.jpg | colors PICTURE"); return; }
        Some("--set") if args.len() >= 2 => {
            if send(&format!("set {}", args[1])) { return; }
            let mut s = load_saved();
            s.current = args[1].clone();
            s.outputs.clear();
            save(&s);
        }
        _ => {}
    }
    if send("ping") { eprintln!("flakes-wall is already running"); return; }

    if let Err(e) = fw::init() { eprintln!("flakes-wall: {e}"); std::process::exit(1); }
    let _ = std::fs::remove_file(socket());
    let listener = match UnixListener::bind(socket()) { Ok(l) => l, Err(e) => { eprintln!("flakes-wall: {e}"); std::process::exit(1) } };
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(&s).read_line(&mut line).is_ok() {
                let cmd = line.trim().to_string();
                let _ = slint::invoke_from_event_loop(move || handle(&cmd));
            }
        }
    });
    build_outputs();
    fw::on_outputs_changed(outputs_changed);

    // live wallpapers: 30 frames a second while visible
    let live = Timer::default();
    live.start(TimerMode::Repeated, Duration::from_millis(33), || {
        for o in outs() {
            if !o.paused.get() && matches!(&*o.gl_kind.borrow(), Kind::Live(_)) { o.ui.window().request_redraw(); }
        }
    });
    let hour = Timer::default();
    HOUR.with(|h| h.set(local_hour()));
    hour.start(TimerMode::Repeated, Duration::from_secs(60), || HOUR.with(|h| h.set(local_hour())));

    // pause when covered: Hyprland's events
    std::thread::spawn(|| loop {
        let Some(sig) = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok() else { return };
        let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
        if let Ok(s) = UnixStream::connect(PathBuf::from(rt).join("hypr").join(sig).join(".socket2.sock")) {
            // windows may be there already
            let _ = slint::invoke_from_event_loop(|| update_paused(pause_covered_setting()));
            for line in BufReader::new(s).lines().map_while(Result::ok) {
                let e = line.split(">>").next().unwrap_or("");
                if ["workspace", "workspacev2", "openwindow", "closewindow", "movewindow", "fullscreen", "focusedmon", "changefloatingmode", "windowtitle"].contains(&e) {
                    let _ = slint::invoke_from_event_loop(|| update_paused(pause_covered_setting()));
                }
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    });

    let _ = slint::run_event_loop();
    let _ = std::fs::remove_file(socket());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn when_a_wallpaper_rests() {
        let (free, tiled, full) = (Cover::default(), Cover { most: true, full: false }, Cover { most: true, full: true });
        // as always: behind windows, unless you switched that off
        assert!(!rests(false, true, false, free) && rests(false, true, false, tiled) && rests(false, true, false, full));
        assert!(!rests(false, false, false, full));
        // performance: only behind a fullscreen window
        assert!(!rests(false, true, true, tiled) && rests(false, true, true, full));
        // Game Mode always
        assert!(rests(true, false, true, free));
    }
}
