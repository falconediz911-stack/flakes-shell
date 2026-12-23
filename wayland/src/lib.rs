//! flakes-wayland: Slint on Wayland layer-shell and session-lock surfaces.
//!
//! Every Flakes panel (bar, dock, popups, overlays) is a wlr-layer-shell
//! surface, the lock screen an ext-session-lock surface. Slint draws them
//! with its FemtoVG OpenGL renderer on one shared EGL context, at the
//! compositor's fractional scale, paced by frame callbacks.
//!
//! ```ignore
//! flakes_wayland::init()?;
//! let bar = flakes_wayland::layer(Spec::new("flakes-bar").anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT).height(44).exclusive(44), || Bar::new())?;
//! bar.show()?;
//! slint::run_event_loop()?;
//! ```

mod egl;

use std::cell::{Cell, RefCell};
use std::num::NonZeroU32;
use std::rc::{Rc, Weak};
use std::sync::Mutex;

use slint::platform::femtovg_renderer::{FemtoVGRenderer, OpenGLInterface};
use slint::platform::{EventLoopProxy, Key, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{EventLoopError, LogicalPosition, LogicalSize, PhysicalSize, PlatformError};

use smithay_client_toolkit as sctk;
use sctk::compositor::{CompositorHandler, CompositorState, Region};
use sctk::output::{OutputHandler, OutputState};
use sctk::reexports::calloop::{channel, EventLoop, LoopHandle};
use sctk::reexports::calloop_wayland_source::WaylandSource;
use sctk::registry::{ProvidesRegistryState, RegistryState};
use sctk::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use sctk::seat::pointer::cursor_shape::CursorShapeManager;
use sctk::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use sctk::seat::{Capability, SeatHandler, SeatState};
use sctk::session_lock::{
    SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface, SessionLockSurfaceConfigure,
};
use sctk::shell::wlr_layer::{LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure};
pub use sctk::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use sctk::shell::WaylandSurface;
use sctk::{
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_pointer,
    delegate_registry, delegate_seat, delegate_session_lock, registry_handlers,
};
use wayland_client::backend::ObjectId;
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{
    wl_keyboard::WlKeyboard, wl_output::WlOutput, wl_pointer::WlPointer, wl_seat::WlSeat, wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};

// ------------------------------------------------------------------ public API

/// Where and how a layer surface sits on the screen.
#[derive(Clone, Debug)]
pub struct Spec {
    pub namespace: String,
    pub layer: Layer,
    pub anchor: Anchor,
    /// Logical size; 0 = stretch between the anchored edges.
    pub width: u32,
    pub height: u32,
    pub exclusive_zone: i32,
    /// top, right, bottom, left
    pub margin: [i32; 4],
    pub keyboard: KeyboardInteractivity,
    /// Output name (e.g. "DP-1"); None lets the compositor pick.
    pub output: Option<String>,
}

impl Spec {
    pub fn new(namespace: &str) -> Self {
        Spec {
            namespace: namespace.into(),
            layer: Layer::Top,
            anchor: Anchor::empty(),
            width: 0,
            height: 0,
            exclusive_zone: 0,
            margin: [0; 4],
            keyboard: KeyboardInteractivity::None,
            output: None,
        }
    }
    pub fn layer(mut self, l: Layer) -> Self { self.layer = l; self }
    pub fn anchor(mut self, a: Anchor) -> Self { self.anchor = a; self }
    pub fn size(mut self, w: u32, h: u32) -> Self { self.width = w; self.height = h; self }
    pub fn height(mut self, h: u32) -> Self { self.height = h; self }
    pub fn width(mut self, w: u32) -> Self { self.width = w; self }
    pub fn exclusive(mut self, z: i32) -> Self { self.exclusive_zone = z; self }
    pub fn margin(mut self, m: [i32; 4]) -> Self { self.margin = m; self }
    pub fn keyboard(mut self, k: KeyboardInteractivity) -> Self { self.keyboard = k; self }
    pub fn output(mut self, o: Option<String>) -> Self { self.output = o; self }
    /// Fill the whole output (overlays, lock-like panels).
    pub fn fullscreen(self) -> Self { self.anchor(Anchor::all()).exclusive(-1) }
}

/// A connected monitor, in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub name: String,
    pub description: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: i32,
}

/// Connects to the compositor and makes Flakes the Slint platform.
pub fn init() -> Result<(), PlatformError> {
    let platform = FlakesPlatform::new().map_err(PlatformError::Other)?;
    SHARED.with(|s| *s.borrow_mut() = Some(platform.shared.clone()));
    slint::platform::set_platform(Box::new(platform)).map_err(|e| PlatformError::Other(e.to_string()))
}

/// Creates a Slint component on a layer surface: `layer(spec, || Bar::new())`.
pub fn layer<T>(spec: Spec, create: impl FnOnce() -> T) -> T {
    NEXT.with(|n| *n.borrow_mut() = Some(Kind::Layer(spec)));
    let r = create();
    NEXT.with(|n| n.borrow_mut().take());
    r
}

/// Creates a Slint component on the lock surface of an output (after `lock`).
pub fn lock_surface<T>(output: &str, create: impl FnOnce() -> T) -> T {
    NEXT.with(|n| *n.borrow_mut() = Some(Kind::Lock(output.into())));
    let r = create();
    NEXT.with(|n| n.borrow_mut().take());
    r
}

/// The monitors right now.
pub fn outputs() -> Vec<Output> {
    shared().map(|s| s.outputs.borrow().iter().map(|(_, o)| o.clone()).collect()).unwrap_or_default()
}

/// Called when monitors are added, removed or changed.
pub fn on_outputs_changed(f: impl Fn() + 'static) {
    if let Some(s) = shared() { *s.outputs_changed.borrow_mut() = Some(Rc::new(f)); }
}

/// Locks the session (ext-session-lock). `on_state(true)` once locked,
/// `on_state(false)` if the compositor refused. Then create lock surfaces.
pub fn lock(on_state: impl Fn(bool) + 'static) -> bool {
    let Some(s) = shared() else { return false };
    *s.lock_changed.borrow_mut() = Some(Rc::new(on_state));
    match s.lock_state.lock(&s.qh) {
        Ok(l) => { *s.lock.borrow_mut() = Some(l); true }
        Err(_) => false,
    }
}

/// Unlocks the session (after a correct password).
pub fn unlock() {
    if let Some(s) = shared() {
        if let Some(l) = s.lock.borrow_mut().take() { l.unlock(); }
        let _ = s.conn.flush();
        let _ = s.conn.roundtrip();
    }
}

/// Keyboard focus for a layer window (Exclusive while a launcher is open).
pub fn set_keyboard(window: &slint::Window, k: KeyboardInteractivity) {
    with_window(window, |w| w.update_spec(|s| s.keyboard = k));
}

/// Only these rectangles (x, y, w, h, logical) take the pointer; None = all.
pub fn set_input_region(window: &slint::Window, rects: Option<Vec<(i32, i32, i32, i32)>>) {
    with_window(window, |w| { *w.input.borrow_mut() = rects; w.apply_input_region(); });
}

pub fn set_exclusive_zone(window: &slint::Window, zone: i32) {
    with_window(window, |w| w.update_spec(|s| s.exclusive_zone = zone));
}

pub fn set_layer_size(window: &slint::Window, width: u32, height: u32) {
    with_window(window, |w| w.update_spec(|s| { s.width = width; s.height = height; }));
}

pub fn set_margin(window: &slint::Window, margin: [i32; 4]) {
    with_window(window, |w| w.update_spec(|s| s.margin = margin));
}

pub fn set_anchor(window: &slint::Window, anchor: Anchor) {
    with_window(window, |w| w.update_spec(|s| s.anchor = anchor));
}

/// Moves a layer window up or down (widgets over the windows while arranging).
pub fn set_layer(window: &slint::Window, layer: Layer) {
    with_window(window, |w| w.update_spec(|s| s.layer = layer));
}

/// Which monitor a (hidden) layer window opens on next time it is shown.
pub fn set_output(window: &slint::Window, output: Option<String>) {
    with_window(window, |w| {
        if let Kind::Layer(s) = &mut *w.kind.borrow_mut() {
            s.output = output;
        }
    });
}

/// The output this window was asked to show on.
pub fn window_output(window: &slint::Window) -> Option<String> {
    let mut out = None;
    with_window(window, |w| if let Kind::Layer(s) = &*w.kind.borrow() { out = s.output.clone() });
    out
}

/// Draws off-screen, with no window: `f` gets the GL loader of a current
/// context on a w x h surface (for thumbnails of live wallpapers).
pub fn offscreen_gl<R>(w: i32, h: i32, f: impl FnOnce(&dyn Fn(&std::ffi::CStr) -> *const std::ffi::c_void) -> R) -> Result<R, String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland compositor: {e}"))?;
    let egl = egl::Egl::new(conn.backend().display_ptr() as *mut _)?;
    let pb = egl.pbuffer(w, h).map_err(|e| e.to_string())?;
    egl.make_current(Some(pb)).map_err(|e| e.to_string())?;
    let r = f(&|n| egl.proc_address(n));
    egl.destroy_surface(pb);
    Ok(r)
}

// ------------------------------------------------------------------ internals

thread_local! {
    static SHARED: RefCell<Option<Rc<Shared>>> = const { RefCell::new(None) };
    static NEXT: RefCell<Option<Kind>> = const { RefCell::new(None) };
}

fn shared() -> Option<Rc<Shared>> { SHARED.with(|s| s.borrow().clone()) }

fn with_window(window: &slint::Window, f: impl FnOnce(&FlakeWindow)) {
    let Some(s) = shared() else { return };
    let found = s.live_windows().into_iter().find(|w| std::ptr::eq(&w.window, window));
    if let Some(w) = found { f(&w); }
}

#[derive(Clone)]
enum Kind {
    Layer(Spec),
    Lock(String),
}

struct Shared {
    conn: Connection,
    qh: QueueHandle<State>,
    compositor: CompositorState,
    layer_shell: LayerShell,
    lock_state: SessionLockState,
    lock: RefCell<Option<SessionLock>>,
    fractional: Option<WpFractionalScaleManagerV1>,
    viewporter: Option<WpViewporter>,
    egl: Rc<egl::Egl>,
    windows: RefCell<Vec<Weak<FlakeWindow>>>,
    outputs: RefCell<Vec<(WlOutput, Output)>>,
    outputs_changed: RefCell<Option<Rc<dyn Fn()>>>,
    lock_changed: RefCell<Option<Rc<dyn Fn(bool)>>>,
    quit: Cell<bool>,
}

impl Shared {
    fn live_windows(&self) -> Vec<Rc<FlakeWindow>> {
        let mut ws = self.windows.borrow_mut();
        ws.retain(|w| w.strong_count() > 0);
        ws.iter().filter_map(Weak::upgrade).collect()
    }
    fn window_for(&self, surface: &WlSurface) -> Option<Rc<FlakeWindow>> {
        self.window_by_id(&surface.id())
    }
    fn window_by_id(&self, id: &ObjectId) -> Option<Rc<FlakeWindow>> {
        self.live_windows().into_iter().find(|w| w.surface_id().as_ref() == Some(id))
    }
    fn output(&self, name: &str) -> Option<WlOutput> {
        self.outputs.borrow().iter().find(|(_, o)| o.name == name).map(|(w, _)| w.clone())
    }
    fn output_scale(&self, name: Option<&str>) -> f64 {
        let outs = self.outputs.borrow();
        let o = name.and_then(|n| outs.iter().find(|(_, o)| o.name == n)).or(outs.first());
        o.map_or(1.0, |(_, o)| o.scale.max(1) as f64)
    }
    fn render(&self) {
        for w in self.live_windows() { w.render(); }
    }
}

// ------------------------------------------------------------------ windows

struct Surf {
    wl: WlSurface,
    layer: Option<LayerSurface>,
    lock: Option<SessionLockSurface>,
    fractional: Option<WpFractionalScaleV1>,
    viewport: Option<WpViewport>,
}

/// The GL side of a window, shared with the renderer's OpenGLInterface.
struct GlSurface {
    egl: Rc<egl::Egl>,
    window: RefCell<Option<wayland_egl::WlEglSurface>>,
    surface: Cell<Option<khronos_egl::Surface>>,
}

struct GlIface(Rc<GlSurface>);

unsafe impl OpenGLInterface for GlIface {
    fn ensure_current(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.0.egl.make_current(self.0.surface.get()).map_err(|e| e.to_string().into())
    }
    fn swap_buffers(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        match self.0.surface.get() {
            Some(s) => self.0.egl.swap(s).map_err(|e| e.to_string().into()),
            None => Ok(()),
        }
    }
    fn resize(&self, width: NonZeroU32, height: NonZeroU32) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if let Some(w) = self.0.window.borrow().as_ref() {
            w.resize(width.get() as i32, height.get() as i32, 0, 0);
        }
        Ok(())
    }
    fn get_proc_address(&self, name: &std::ffi::CStr) -> *const std::ffi::c_void {
        self.0.egl.proc_address(name)
    }
}

pub struct FlakeWindow {
    window: slint::Window,
    renderer: FemtoVGRenderer,
    shared: Rc<Shared>,
    kind: RefCell<Kind>,
    surf: RefCell<Option<Surf>>,
    gl: Rc<GlSurface>,
    input: RefCell<Option<Vec<(i32, i32, i32, i32)>>>,
    logical: Cell<(u32, u32)>,
    scale: Cell<f64>,
    fractional_known: Cell<bool>,
    redraw: Cell<bool>,
    frame_pending: Cell<bool>,
    frame_sent: Cell<std::time::Instant>,
    configured: Cell<bool>,
}

impl FlakeWindow {
    fn new(shared: Rc<Shared>, kind: Kind) -> Result<Rc<Self>, PlatformError> {
        let gl = Rc::new(GlSurface { egl: shared.egl.clone(), window: RefCell::new(None), surface: Cell::new(None) });
        // The renderer sets up its GL state right away: the context must be current.
        shared.egl.make_current(None).map_err(|e| PlatformError::Other(format!("EGL make_current: {e}")))?;
        let renderer = FemtoVGRenderer::new(GlIface(gl.clone()))?;
        let (w, h, scale) = match &kind {
            Kind::Layer(s) => (s.width.max(1), s.height.max(1), shared.output_scale(s.output.as_deref())),
            Kind::Lock(o) => (1, 1, shared.output_scale(Some(o))),
        };
        let win = Rc::new_cyclic(|weak: &Weak<FlakeWindow>| FlakeWindow {
            window: slint::Window::new(weak.clone() as Weak<dyn WindowAdapter>),
            renderer,
            shared: shared.clone(),
            kind: RefCell::new(kind),
            surf: RefCell::new(None),
            gl,
            input: RefCell::new(None),
            logical: Cell::new((w, h)),
            scale: Cell::new(scale),
            fractional_known: Cell::new(false),
            redraw: Cell::new(true),
            frame_pending: Cell::new(false),
            frame_sent: Cell::new(std::time::Instant::now()),
            configured: Cell::new(false),
        });
        shared.windows.borrow_mut().push(Rc::downgrade(&win));
        Ok(win)
    }

    fn surface_id(&self) -> Option<ObjectId> {
        self.surf.borrow().as_ref().map(|s| s.wl.id())
    }

    fn buffer_size(&self) -> (u32, u32) {
        let (w, h) = self.logical.get();
        let s = self.scale.get();
        (((w as f64) * s).round().max(1.0) as u32, ((h as f64) * s).round().max(1.0) as u32)
    }

    fn map(&self) {
        if self.surf.borrow().is_some() { return; }
        let sh = &self.shared;
        let wl = sh.compositor.create_surface(&sh.qh);
        let fractional = sh.fractional.as_ref().map(|m| m.get_fractional_scale(&wl, &sh.qh, wl.id()));
        let viewport = sh.viewporter.as_ref().map(|v| v.get_viewport(&wl, &sh.qh, ()));
        let kind = self.kind.borrow().clone();
        let surf = match kind {
            Kind::Layer(spec) => {
                let out = spec.output.as_deref().and_then(|n| sh.output(n));
                let layer = sh.layer_shell.create_layer_surface(&sh.qh, wl.clone(), spec.layer, Some(spec.namespace.clone()), out.as_ref());
                apply_spec(&layer, &spec);
                layer.commit();
                Surf { wl, layer: Some(layer), lock: None, fractional, viewport }
            }
            Kind::Lock(name) => {
                let lock = sh.lock.borrow();
                let (Some(lock), Some(out)) = (lock.as_ref(), sh.output(&name)) else { return };
                let ls = lock.create_lock_surface(wl.clone(), &out, &sh.qh);
                Surf { wl, layer: None, lock: Some(ls), fractional, viewport }
            }
        };
        *self.surf.borrow_mut() = Some(surf);
        self.configured.set(false);
        self.frame_pending.set(false);
        self.redraw.set(true);
    }

    fn unmap(&self) {
        if let Some(s) = self.gl.surface.take() { self.gl.egl.destroy_surface(s); }
        self.gl.window.borrow_mut().take();
        if let Some(surf) = self.surf.borrow_mut().take() {
            drop(surf.layer);
            drop(surf.lock);
            if let Some(f) = surf.fractional { f.destroy(); }
            if let Some(v) = surf.viewport { v.destroy(); }
        }
        self.configured.set(false);
        self.frame_pending.set(false);
        let _ = self.shared.conn.flush();
    }

    fn update_spec(&self, f: impl FnOnce(&mut Spec)) {
        let spec = {
            let mut k = self.kind.borrow_mut();
            let Kind::Layer(spec) = &mut *k else { return };
            f(spec);
            spec.clone()
        };
        if let Some(layer) = self.surf.borrow().as_ref().and_then(|s| s.layer.as_ref()) {
            apply_spec(layer, &spec);
            layer.commit();
        }
        if spec.width > 0 && spec.height > 0 && !self.configured.get() {
            self.logical.set((spec.width, spec.height));
        }
        self.redraw.set(true);
    }

    fn apply_input_region(&self) {
        let surf = self.surf.borrow();
        let Some(s) = surf.as_ref() else { return };
        match self.input.borrow().as_ref() {
            None => s.wl.set_input_region(None),
            Some(rects) => {
                if let Ok(region) = Region::new(&self.shared.compositor) {
                    for &(x, y, w, h) in rects { region.add(x, y, w, h); }
                    s.wl.set_input_region(Some(region.wl_region()));
                }
            }
        }
        // applied with the next frame's commit (a lock surface must never be
        // committed without a buffer)
        self.redraw.set(true);
    }

    /// First and later configures: the size the compositor gave us.
    fn configured_with(&self, w: u32, h: u32) {
        let (sw, sh) = match &*self.kind.borrow() {
            Kind::Layer(s) => (s.width, s.height),
            Kind::Lock(_) => (0, 0),
        };
        let w = if w == 0 { sw.max(1) } else { w };
        let h = if h == 0 { sh.max(1) } else { h };
        self.logical.set((w, h));
        self.configured.set(true);
        self.apply_size();
        self.apply_input_region();
    }

    fn set_scale(&self, scale: f64) {
        if (self.scale.get() - scale).abs() < 0.001 { return; }
        self.scale.set(scale);
        if self.configured.get() { self.apply_size(); }
    }

    /// Buffer, viewport and Slint sizes after a configure or scale change.
    fn apply_size(&self) {
        let (lw, lh) = self.logical.get();
        let (bw, bh) = self.buffer_size();
        {
            let surf = self.surf.borrow();
            let Some(s) = surf.as_ref() else { return };
            match &s.viewport {
                Some(v) if self.shared.fractional.is_some() => {
                    s.wl.set_buffer_scale(1);
                    v.set_destination(lw as i32, lh as i32);
                }
                _ => s.wl.set_buffer_scale(self.scale.get().round().max(1.0) as i32),
            }
            let mut win = self.gl.window.borrow_mut();
            match win.as_ref() {
                Some(w) => w.resize(bw as i32, bh as i32, 0, 0),
                None => match wayland_egl::WlEglSurface::new(s.wl.id(), bw as i32, bh as i32) {
                    Ok(w) => {
                        match self.gl.egl.create_window_surface(w.ptr()) {
                            Ok(es) => self.gl.surface.set(Some(es)),
                            Err(e) => eprintln!("flakes: EGL surface: {e}"),
                        }
                        *win = Some(w);
                    }
                    Err(e) => eprintln!("flakes: wl_egl_window: {e}"),
                },
            }
        }
        self.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: self.scale.get() as f32 });
        self.window.dispatch_event(WindowEvent::Resized { size: LogicalSize::new(lw as f32, lh as f32) });
        self.redraw.set(true);
    }

    fn render(&self) {
        // A frame callback that never comes (the compositor skipped the
        // surface) must not freeze the window.
        if self.frame_pending.get() && self.redraw.get() && self.frame_sent.get().elapsed() > std::time::Duration::from_millis(250) {
            if std::env::var_os("FLAKES_DEBUG").is_some() { eprintln!("flakes: frame callback lost, drawing anyway"); }
            self.frame_pending.set(false);
        }
        if !self.configured.get() || !self.redraw.get() || self.frame_pending.get() { return; }
        let Some(wl) = self.surf.borrow().as_ref().map(|s| s.wl.clone()) else { return };
        if self.gl.surface.get().is_none() { return; }
        self.redraw.set(false);
        wl.frame(&self.shared.qh, wl.clone());
        self.frame_pending.set(true);
        self.frame_sent.set(std::time::Instant::now());
        if let Err(e) = self.renderer.render() {
            eprintln!("flakes: render: {e}");
        }
        if self.window.has_active_animations() { self.redraw.set(true); }
    }
}

fn apply_spec(layer: &LayerSurface, s: &Spec) {
    layer.set_anchor(s.anchor);
    layer.set_size(s.width, s.height);
    layer.set_exclusive_zone(s.exclusive_zone);
    layer.set_margin(s.margin[0], s.margin[1], s.margin[2], s.margin[3]);
    layer.set_keyboard_interactivity(s.keyboard);
    layer.set_layer(s.layer);
}

impl WindowAdapter for FlakeWindow {
    fn window(&self) -> &slint::Window { &self.window }

    fn size(&self) -> PhysicalSize {
        let (w, h) = self.buffer_size();
        PhysicalSize::new(w, h)
    }

    fn renderer(&self) -> &dyn slint::platform::Renderer { &self.renderer }

    fn set_visible(&self, visible: bool) -> Result<(), PlatformError> {
        if visible { self.map() } else { self.unmap() }
        Ok(())
    }

    fn request_redraw(&self) { self.redraw.set(true); }

    fn set_size(&self, size: slint::WindowSize) {
        let l = size.to_logical(self.scale.get() as f32);
        self.update_spec(|s| { s.width = l.width.round() as u32; s.height = l.height.round() as u32; });
    }
}

// ------------------------------------------------------------------ platform

enum Msg {
    Call(Box<dyn FnOnce() + Send>),
    Quit,
}

struct LoopProxy(Mutex<channel::Sender<Msg>>);

impl EventLoopProxy for LoopProxy {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        self.0.lock().map_err(|_| EventLoopError::EventLoopTerminated)?.send(Msg::Quit).map_err(|_| EventLoopError::EventLoopTerminated)
    }
    fn invoke_from_event_loop(&self, f: Box<dyn FnOnce() + Send>) -> Result<(), EventLoopError> {
        self.0.lock().map_err(|_| EventLoopError::EventLoopTerminated)?.send(Msg::Call(f)).map_err(|_| EventLoopError::EventLoopTerminated)
    }
}

struct FlakesPlatform {
    shared: Rc<Shared>,
    event_loop: RefCell<Option<(EventLoop<'static, State>, State)>>,
    proxy: channel::Sender<Msg>,
}

impl FlakesPlatform {
    fn new() -> Result<Self, String> {
        let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland compositor: {e}"))?;
        let (globals, mut queue) = registry_queue_init(&conn).map_err(|e| e.to_string())?;
        let qh: QueueHandle<State> = queue.handle();
        let compositor = CompositorState::bind(&globals, &qh).map_err(|e| format!("wl_compositor: {e}"))?;
        let layer_shell = LayerShell::bind(&globals, &qh).map_err(|e| format!("layer shell: {e}"))?;
        let lock_state = SessionLockState::new(&globals, &qh);
        let fractional = globals.bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ()).ok();
        let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
        let cursor_shape = CursorShapeManager::bind(&globals, &qh).ok();
        let egl = Rc::new(egl::Egl::new(conn.backend().display_ptr() as *mut _)?);

        let shared = Rc::new(Shared {
            conn: conn.clone(),
            qh: qh.clone(),
            compositor,
            layer_shell,
            lock_state,
            lock: RefCell::new(None),
            fractional,
            viewporter,
            egl,
            windows: RefCell::new(Vec::new()),
            outputs: RefCell::new(Vec::new()),
            outputs_changed: RefCell::new(None),
            lock_changed: RefCell::new(None),
            quit: Cell::new(false),
        });
        let event_loop: EventLoop<'static, State> = EventLoop::try_new().map_err(|e| e.to_string())?;
        let mut state = State {
            registry: RegistryState::new(&globals),
            seats: SeatState::new(&globals, &qh),
            outputs: OutputState::new(&globals, &qh),
            shared: shared.clone(),
            loop_handle: event_loop.handle(),
            cursor_shape,
            pointer: None,
            shape_device: None,
            keyboard: None,
            kb_focus: None,
            mods: Modifiers::default(),
        };
        // Outputs and seats before the first window is made.
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        state.refresh_outputs(false);
        WaylandSource::new(conn, queue).insert(event_loop.handle()).map_err(|e| e.to_string())?;

        let (tx, rx) = channel::channel::<Msg>();
        event_loop
            .handle()
            .insert_source(rx, |ev, _, state: &mut State| match ev {
                channel::Event::Msg(Msg::Call(f)) => f(),
                channel::Event::Msg(Msg::Quit) => state.shared.quit.set(true),
                channel::Event::Closed => {}
            })
            .map_err(|e| e.to_string())?;
        Ok(FlakesPlatform { shared, event_loop: RefCell::new(Some((event_loop, state))), proxy: tx })
    }
}

impl slint::platform::Platform for FlakesPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let kind = NEXT.with(|n| n.borrow().clone()).unwrap_or_else(|| Kind::Layer(Spec::new("flakes")));
        Ok(FlakeWindow::new(self.shared.clone(), kind)? as Rc<dyn WindowAdapter>)
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        let (mut el, mut state) = self.event_loop.borrow_mut().take().ok_or_else(|| PlatformError::Other("event loop already running".into()))?;
        self.shared.quit.set(false);
        let result = loop {
            slint::platform::update_timers_and_animations();
            self.shared.render();
            let _ = self.shared.conn.flush();
            if self.shared.quit.get() { break Ok(()); }
            let mut timeout = slint::platform::duration_until_next_timer_update();
            if self.shared.live_windows().iter().any(|w| w.redraw.get() && w.frame_pending.get()) {
                let cap = std::time::Duration::from_millis(260);
                timeout = Some(timeout.map_or(cap, |t| t.min(cap)));
            }
            if let Err(e) = el.dispatch(timeout, &mut state) {
                break Err(PlatformError::Other(format!("event loop: {e}")));
            }
        };
        *self.event_loop.borrow_mut() = Some((el, state));
        result
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(LoopProxy(Mutex::new(self.proxy.clone()))))
    }
}

// ------------------------------------------------------------------ Wayland state

struct State {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shared: Rc<Shared>,
    loop_handle: LoopHandle<'static, State>,
    cursor_shape: Option<CursorShapeManager>,
    pointer: Option<WlPointer>,
    shape_device: Option<WpCursorShapeDeviceV1>,
    keyboard: Option<WlKeyboard>,
    kb_focus: Option<ObjectId>,
    mods: Modifiers,
}

impl State {
    fn refresh_outputs(&mut self, notify: bool) {
        let list: Vec<(WlOutput, Output)> = self
            .outputs
            .outputs()
            .filter_map(|o| {
                let i = self.outputs.info(&o)?;
                let (x, y) = i.logical_position.unwrap_or(i.location);
                let (w, h) = i.logical_size.unwrap_or((i.modes.first().map_or(1920, |m| m.dimensions.0), i.modes.first().map_or(1080, |m| m.dimensions.1)));
                Some((o.clone(), Output {
                    name: i.name.clone().unwrap_or_default(),
                    description: i.description.clone().unwrap_or_default(),
                    x, y, width: w, height: h,
                    scale: i.scale_factor,
                }))
            })
            .collect();
        let changed = {
            let old = self.shared.outputs.borrow();
            old.len() != list.len() || old.iter().zip(&list).any(|(a, b)| a.1 != b.1)
        };
        *self.shared.outputs.borrow_mut() = list;
        if changed && notify {
            let cb = self.shared.outputs_changed.borrow().clone();
            if let Some(cb) = cb { cb(); }
        }
    }

    fn kb_window(&self) -> Option<Rc<FlakeWindow>> {
        self.kb_focus.as_ref().and_then(|id| self.shared.window_by_id(id))
    }

    fn key(&mut self, event: &KeyEvent, kind: u8) {
        let Some(w) = self.kb_window() else { return };
        let Some(text) = key_text(event) else { return };
        let ev = match kind {
            0 => WindowEvent::KeyPressed { text },
            1 => WindowEvent::KeyPressRepeated { text },
            _ => WindowEvent::KeyReleased { text },
        };
        w.window.dispatch_event(ev);
    }
}

fn key_text(ev: &KeyEvent) -> Option<slint::SharedString> {
    let k = match ev.keysym {
        Keysym::Escape => Key::Escape,
        Keysym::Return | Keysym::KP_Enter => Key::Return,
        Keysym::BackSpace => Key::Backspace,
        Keysym::Tab => Key::Tab,
        Keysym::ISO_Left_Tab => Key::Backtab,
        Keysym::Delete | Keysym::KP_Delete => Key::Delete,
        Keysym::Left | Keysym::KP_Left => Key::LeftArrow,
        Keysym::Right | Keysym::KP_Right => Key::RightArrow,
        Keysym::Up | Keysym::KP_Up => Key::UpArrow,
        Keysym::Down | Keysym::KP_Down => Key::DownArrow,
        Keysym::Home | Keysym::KP_Home => Key::Home,
        Keysym::End | Keysym::KP_End => Key::End,
        Keysym::Page_Up | Keysym::KP_Page_Up => Key::PageUp,
        Keysym::Page_Down | Keysym::KP_Page_Down => Key::PageDown,
        Keysym::Insert => Key::Insert,
        _ => {
            return ev.utf8.as_ref().filter(|s| !s.is_empty() && !s.chars().all(char::is_control)).map(|s| s.as_str().into());
        }
    };
    Some(k.into())
}

impl CompositorHandler for State {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, factor: i32) {
        if let Some(w) = self.shared.window_for(surface) {
            if !w.fractional_known.get() { w.set_scale(factor as f64); }
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: wayland_client::protocol::wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, _: u32) {
        if let Some(w) = self.shared.window_for(surface) { w.frame_pending.set(false); }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState { &mut self.outputs }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) { self.refresh_outputs(true); }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) { self.refresh_outputs(true); }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) { self.refresh_outputs(true); }
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(w) = self.shared.window_for(layer.wl_surface()) { w.unmap(); }
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        if let Some(w) = self.shared.window_for(layer.wl_surface()) { w.configured_with(c.new_size.0, c.new_size.1); }
    }
}

impl SessionLockHandler for State {
    fn locked(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        let cb = self.shared.lock_changed.borrow().clone();
        if let Some(cb) = cb { cb(true); }
    }
    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        self.shared.lock.borrow_mut().take();
        let cb = self.shared.lock_changed.borrow().clone();
        if let Some(cb) = cb { cb(false); }
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: SessionLockSurface, c: SessionLockSurfaceConfigure, _: u32) {
        if let Some(w) = self.shared.window_for(surface.wl_surface()) { w.configured_with(c.new_size.0, c.new_size.1); }
    }
}

impl SeatHandler for State {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seats }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: WlSeat, cap: Capability) {
        if cap == Capability::Keyboard && self.keyboard.is_none() {
            let kb = self.seats.get_keyboard_with_repeat(
                qh, &seat, None, self.loop_handle.clone(),
                Box::new(|state: &mut State, _kb: &WlKeyboard, ev: KeyEvent| state.key(&ev, 1)),
            );
            self.keyboard = kb.ok();
        }
        if cap == Capability::Pointer && self.pointer.is_none() {
            if let Ok(p) = self.seats.get_pointer(qh, &seat) {
                self.shape_device = self.cursor_shape.as_ref().map(|m| m.get_shape_device(&p, qh));
                self.pointer = Some(p);
            }
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, cap: Capability) {
        if cap == Capability::Keyboard { if let Some(k) = self.keyboard.take() { k.release(); } }
        if cap == Capability::Pointer {
            if let Some(d) = self.shape_device.take() { d.destroy(); }
            if let Some(p) = self.pointer.take() { p.release(); }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}

impl KeyboardHandler for State {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, surface: &WlSurface, _: u32, _: &[u32], _: &[Keysym]) {
        self.kb_focus = Some(surface.id());
        if let Some(w) = self.kb_window() { w.window.dispatch_event(WindowEvent::WindowActiveChanged(true)); }
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: &WlSurface, _: u32) {
        if let Some(w) = self.kb_window() { w.window.dispatch_event(WindowEvent::WindowActiveChanged(false)); }
        self.kb_focus = None;
    }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, ev: KeyEvent) { self.key(&ev, 0); }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, ev: KeyEvent) { self.key(&ev, 1); }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, ev: KeyEvent) { self.key(&ev, 2); }
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, m: Modifiers, _: RawModifiers, _: u32) {
        let old = self.mods;
        self.mods = m;
        let Some(w) = self.kb_window() else { return };
        for (was, now, key) in [(old.shift, m.shift, Key::Shift), (old.ctrl, m.ctrl, Key::Control), (old.alt, m.alt, Key::Alt), (old.logo, m.logo, Key::Meta)] {
            if was != now {
                let text: slint::SharedString = key.into();
                w.window.dispatch_event(if now { WindowEvent::KeyPressed { text } } else { WindowEvent::KeyReleased { text } });
            }
        }
    }
}

fn button(code: u32) -> PointerEventButton {
    match code {
        0x110 => PointerEventButton::Left,
        0x111 => PointerEventButton::Right,
        0x112 => PointerEventButton::Middle,
        0x113 => PointerEventButton::Back,
        0x114 => PointerEventButton::Forward,
        _ => PointerEventButton::Other,
    }
}

impl PointerHandler for State {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlPointer, events: &[PointerEvent]) {
        let debug = std::env::var_os("FLAKES_DEBUG").is_some();
        for e in events {
            let found = self.shared.window_for(&e.surface);
            if debug {
                let ns = found.as_ref().map(|w| match &*w.kind.borrow() { Kind::Layer(s) => s.namespace.clone(), Kind::Lock(o) => format!("lock {o}") });
                eprintln!("flakes: pointer {:?} at {:?} on {:?}", e.kind, e.position, ns);
            }
            let Some(w) = found else { continue };
            let position = LogicalPosition::new(e.position.0 as f32, e.position.1 as f32);
            let ev = match e.kind {
                PointerEventKind::Enter { serial } => {
                    if let Some(d) = &self.shape_device { d.set_shape(serial, Shape::Default); }
                    WindowEvent::PointerMoved { position }
                }
                PointerEventKind::Leave { .. } => WindowEvent::PointerExited,
                PointerEventKind::Motion { .. } => WindowEvent::PointerMoved { position },
                PointerEventKind::Press { button: b, .. } => WindowEvent::PointerPressed { position, button: button(b) },
                PointerEventKind::Release { button: b, .. } => WindowEvent::PointerReleased { position, button: button(b) },
                PointerEventKind::Axis { horizontal, vertical, .. } => {
                    let d = |a: sctk::seat::pointer::AxisScroll| -> f32 {
                        if a.value120 != 0 { -(a.value120 as f32) / 120.0 * 48.0 } else { -(a.absolute as f32) * 2.0 }
                    };
                    WindowEvent::PointerScrolled { position, delta_x: d(horizontal), delta_y: d(vertical) }
                }
            };
            w.window.dispatch_event(ev);
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ObjectId> for State {
    fn event(state: &mut Self, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, id: &ObjectId, _: &Connection, _: &QueueHandle<Self>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            if let Some(w) = state.shared.window_by_id(id) {
                w.fractional_known.set(true);
                w.set_scale(scale as f64 / 120.0);
            }
        }
    }
}

impl Dispatch<WpFractionalScaleManagerV1, ()> for State {
    fn event(_: &mut Self, _: &WpFractionalScaleManagerV1, _: <WpFractionalScaleManagerV1 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpViewporter, ()> for State {
    fn event(_: &mut Self, _: &WpViewporter, _: <WpViewporter as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpViewport, ()> for State {
    fn event(_: &mut Self, _: &WpViewport, _: <WpViewport as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState { &mut self.registry }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(State);
delegate_output!(State);
delegate_seat!(State);
delegate_keyboard!(State);
delegate_pointer!(State);
delegate_layer!(State);
delegate_session_lock!(State);
delegate_registry!(State);
