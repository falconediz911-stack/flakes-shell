//! One EGL display and OpenGL ES context shared by every Flakes surface.

use khronos_egl as k;
use std::ffi::{c_void, CStr};

pub struct Egl {
    inst: k::Instance<k::Static>,
    display: k::Display,
    config: k::Config,
    context: k::Context,
    /// A 1x1 off-screen surface: the context is current on it while a window
    /// has no on-screen surface yet (Slint sets up its renderer at creation).
    idle: k::Surface,
}

impl Egl {
    pub fn new(wl_display: *mut c_void) -> Result<Self, String> {
        let inst = k::Instance::new(k::Static);
        let display = unsafe { inst.get_display(wl_display as k::NativeDisplayType) }
            .ok_or("no EGL display for this Wayland connection")?;
        inst.initialize(display).map_err(|e| format!("EGL initialize: {e}"))?;
        inst.bind_api(k::OPENGL_ES_API).map_err(|e| format!("EGL bind_api: {e}"))?;
        let attrs = [
            k::RED_SIZE, 8, k::GREEN_SIZE, 8, k::BLUE_SIZE, 8, k::ALPHA_SIZE, 8,
            k::STENCIL_SIZE, 8,
            k::SURFACE_TYPE, k::WINDOW_BIT | k::PBUFFER_BIT,
            k::RENDERABLE_TYPE, k::OPENGL_ES3_BIT,
            k::NONE,
        ];
        let config = inst
            .choose_first_config(display, &attrs)
            .map_err(|e| format!("EGL choose_config: {e}"))?
            .ok_or("no EGL config with RGBA8 + stencil")?;
        let context = inst
            .create_context(display, config, None, &[k::CONTEXT_MAJOR_VERSION, 3, k::NONE])
            .map_err(|e| format!("EGL create_context: {e}"))?;
        let idle = inst
            .create_pbuffer_surface(display, config, &[k::WIDTH, 1, k::HEIGHT, 1, k::NONE])
            .map_err(|e| format!("EGL pbuffer: {e}"))?;
        Ok(Egl { inst, display, config, context, idle })
    }

    pub fn make_current(&self, surface: Option<k::Surface>) -> Result<(), k::Error> {
        let s = surface.unwrap_or(self.idle);
        self.inst.make_current(self.display, Some(s), Some(s), Some(self.context))
    }

    pub fn create_window_surface(&self, window: *const c_void) -> Result<k::Surface, k::Error> {
        let s = unsafe {
            self.inst.create_window_surface(self.display, self.config, window as k::NativeWindowType, None)
        }?;
        // Frame callbacks pace the drawing; swapping never blocks.
        if self.make_current(Some(s)).is_ok() {
            let _ = self.inst.swap_interval(self.display, 0);
        }
        Ok(s)
    }

    /// An off-screen surface of this size (thumbnails, snapshots).
    pub fn pbuffer(&self, w: i32, h: i32) -> Result<k::Surface, k::Error> {
        self.inst.create_pbuffer_surface(self.display, self.config, &[k::WIDTH, w, k::HEIGHT, h, k::NONE])
    }

    pub fn destroy_surface(&self, s: k::Surface) {
        let _ = self.make_current(None);
        let _ = self.inst.destroy_surface(self.display, s);
    }

    pub fn swap(&self, s: k::Surface) -> Result<(), k::Error> {
        self.inst.swap_buffers(self.display, s)
    }

    pub fn proc_address(&self, name: &CStr) -> *const c_void {
        name.to_str()
            .ok()
            .and_then(|n| self.inst.get_proc_address(n))
            .map_or(std::ptr::null(), |f| f as *const c_void)
    }
}
