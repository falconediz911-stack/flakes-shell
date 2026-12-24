//! The music visualizer: cava's raw output, 16 bars, ~30 times a second.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

pub const BARS: usize = 16;

pub struct Viz { child: Option<Child>, pub levels: Arc<Mutex<Vec<f32>>> }

impl Viz {
    pub fn new() -> Self { Viz { child: None, levels: Arc::new(Mutex::new(vec![0.0; BARS])) } }

    pub fn running(&self) -> bool { self.child.is_some() }

    pub fn start(&mut self) {
        if self.child.is_some() || !crate::sys::have("cava") { return; }
        let conf = crate::config::cache_dir().join("cava.conf");
        // cava takes PipeWire first; tell it if there is only PulseAudio
        let rt = std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_default());
        let input = if !rt.join("pipewire-0").exists() && rt.join("pulse/native").exists() { "[input]\nmethod = pulse\n" } else { "" };
        let _ = std::fs::write(&conf, format!(
            "[general]\nbars = {BARS}\nframerate = 30\nsleep_timer = 2\n{input}[output]\nmethod = raw\nraw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = 100\nbar_delimiter = 59\nframe_delimiter = 10\n[smoothing]\nnoise_reduction = 66\n"
        ));
        let Ok(mut child) = Command::new("cava").arg("-p").arg(&conf).stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null()).spawn() else { return };
        let out = child.stdout.take();
        let levels = self.levels.clone();
        std::thread::spawn(move || {
            let Some(out) = out else { return };
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let v: Vec<f32> = line.split(';').filter(|s| !s.is_empty()).filter_map(|s| s.parse::<f32>().ok()).map(|x| (x / 100.0).clamp(0.0, 1.0)).collect();
                if v.len() == BARS { if let Ok(mut l) = levels.lock() { *l = v; } }
            }
        });
        self.child = Some(child);
    }

    pub fn stop(&mut self) {
        if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = c.wait(); }
        if let Ok(mut l) = self.levels.lock() { *l = vec![0.0; BARS]; }
    }
}

impl Drop for Viz { fn drop(&mut self) { self.stop(); } }
