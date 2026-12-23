//! The flakes socket: keybinds run `flakes msg launcher` and the running
//! shell does it.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

pub fn socket() -> PathBuf {
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let disp = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    PathBuf::from(rt).join(format!("flakes-{disp}.sock"))
}

/// Sends a command; Err if no Flakes shell is running.
pub fn send(cmd: &str) -> Result<String, String> {
    let mut s = UnixStream::connect(socket()).map_err(|_| "Flakes is not running in this session".to_string())?;
    s.write_all(format!("{cmd}\n").as_bytes()).map_err(|e| e.to_string())?;
    let _ = s.shutdown(std::net::Shutdown::Write);
    let mut reply = String::new();
    let _ = BufReader::new(s).read_line(&mut reply);
    Ok(reply.trim().to_string())
}

pub fn running() -> bool { UnixStream::connect(socket()).is_ok() }

/// Listens on a thread; every line goes to `handle` on the UI thread.
pub fn listen(handle: fn(String)) -> Result<(), String> {
    let path = socket();
    if running() { return Err("Flakes is already running in this session".into()); }
    let _ = std::fs::remove_file(&path);
    let l = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(&s).read_line(&mut line).is_ok() {
                let cmd = line.trim().to_string();
                let _ = s.write_all(b"ok\n");
                let _ = slint::invoke_from_event_loop(move || handle(cmd));
            }
        }
    });
    Ok(())
}
