//! The few libmpv calls a video wallpaper needs (render API, OpenGL).

use std::ffi::{c_char, c_int, c_void, CStr, CString};

#[repr(C)]
struct Param { kind: c_int, data: *mut c_void }
#[repr(C)]
struct GlInit { get_proc_address: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void, ctx: *mut c_void }
#[repr(C)]
struct Fbo { fbo: c_int, w: c_int, h: c_int, internal_format: c_int }

extern "C" {
    fn mpv_create() -> *mut c_void;
    fn mpv_initialize(h: *mut c_void) -> c_int;
    fn mpv_set_option_string(h: *mut c_void, name: *const c_char, data: *const c_char) -> c_int;
    fn mpv_set_property_string(h: *mut c_void, name: *const c_char, data: *const c_char) -> c_int;
    fn mpv_command(h: *mut c_void, args: *mut *const c_char) -> c_int;
    fn mpv_terminate_destroy(h: *mut c_void);
    fn mpv_render_context_create(res: *mut *mut c_void, h: *mut c_void, params: *mut Param) -> c_int;
    fn mpv_render_context_set_update_callback(ctx: *mut c_void, cb: extern "C" fn(*mut c_void), data: *mut c_void);
    fn mpv_render_context_render(ctx: *mut c_void, params: *mut Param) -> c_int;
    fn mpv_render_context_free(ctx: *mut c_void);
}

type Loader = Box<dyn Fn(&CStr) -> *const c_void>;

extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let loader = unsafe { &*(ctx as *const Loader) };
    loader(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

pub struct Player {
    mpv: *mut c_void,
    render: *mut c_void,
    _loader: Box<Loader>,
}

impl Player {
    /// Needs the GL context current. `on_frame` runs on mpv's thread.
    pub fn new(loader: Loader, on_frame: extern "C" fn(*mut c_void), data: usize) -> Option<Player> {
        unsafe {
            let mpv = mpv_create();
            if mpv.is_null() { return None; }
            for (k, v) in [("vo", "libmpv"), ("hwdec", "auto-safe"), ("loop-file", "inf"), ("mute", "yes"), ("audio", "no"),
                           ("panscan", "1.0"), ("keepaspect", "yes"), ("terminal", "no"), ("osc", "no"), ("input-default-bindings", "no"),
                           ("video-sync", "display-resample"), ("profile", "fast")] {
                let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
                mpv_set_option_string(mpv, k.as_ptr(), v.as_ptr());
            }
            if mpv_initialize(mpv) < 0 { mpv_terminate_destroy(mpv); return None; }
            let loader = Box::new(loader);
            let mut init = GlInit { get_proc_address: get_proc, ctx: &*loader as *const Loader as *mut c_void };
            let api = CString::new("opengl").unwrap();
            let mut params = [
                Param { kind: 1, data: api.as_ptr() as *mut c_void },
                Param { kind: 2, data: &mut init as *mut GlInit as *mut c_void },
                Param { kind: 0, data: std::ptr::null_mut() },
            ];
            let mut render = std::ptr::null_mut();
            if mpv_render_context_create(&mut render, mpv, params.as_mut_ptr()) < 0 {
                mpv_terminate_destroy(mpv);
                return None;
            }
            mpv_render_context_set_update_callback(render, on_frame, data as *mut c_void);
            Some(Player { mpv, render, _loader: loader })
        }
    }

    pub fn load(&self, path: &str) {
        let (cmd, p) = (CString::new("loadfile").unwrap(), CString::new(path).unwrap_or_default());
        let mut args = [cmd.as_ptr(), p.as_ptr(), std::ptr::null()];
        unsafe { mpv_command(self.mpv, args.as_mut_ptr()); }
    }

    pub fn set_paused(&self, paused: bool) {
        let (k, v) = (CString::new("pause").unwrap(), CString::new(if paused { "yes" } else { "no" }).unwrap());
        unsafe { mpv_set_property_string(self.mpv, k.as_ptr(), v.as_ptr()); }
    }

    /// Draws the current frame into framebuffer 0 (the window).
    pub fn render(&self, w: i32, h: i32) {
        let mut fbo = Fbo { fbo: 0, w, h, internal_format: 0 };
        let mut flip: c_int = 1;
        let mut params = [
            Param { kind: 3, data: &mut fbo as *mut Fbo as *mut c_void },
            Param { kind: 4, data: &mut flip as *mut c_int as *mut c_void },
            Param { kind: 0, data: std::ptr::null_mut() },
        ];
        unsafe { mpv_render_context_render(self.render, params.as_mut_ptr()); }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            mpv_render_context_free(self.render);
            mpv_terminate_destroy(self.mpv);
        }
    }
}
