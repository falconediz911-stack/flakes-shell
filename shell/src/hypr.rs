//! Hyprland IPC: requests on .socket.sock, events on .socket2.sock.
//! Hyprland 0.57 dispatches are Lua: `dispatch hl.dsp.focus({ workspace = 2 })`.

use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

fn dir() -> Option<PathBuf> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    Some(PathBuf::from(rt).join("hypr").join(sig))
}

pub fn request(cmd: &str) -> Option<String> {
    let mut s = UnixStream::connect(dir()?.join(".socket.sock")).ok()?;
    s.write_all(cmd.as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    Some(out)
}

pub fn json<T: DeserializeOwned>(what: &str) -> Option<T> {
    serde_json::from_str(&request(&format!("j/{what}"))?).ok()
}

/// A Lua string literal.
pub fn lua_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn dispatch(lua: &str) {
    let _ = request(&format!("dispatch {lua}"));
}

pub fn eval(lua: &str) {
    let _ = request(&format!("eval {lua}"));
}

/// A setting as Hyprland has it now, whatever its type ("true", "9", "2.5",
/// "dwindle", "5 5 5 5").
pub fn option(name: &str) -> Option<String> {
    let v: serde_json::Value = json(&format!("getoption {name}"))?;
    v.as_object()?.iter().find(|(k, _)| !["option", "set"].contains(&k.as_str())).map(|(_, v)| v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))
}

/// The gap Hyprland leaves between the windows and the screen edge.
pub fn gaps_out() -> Option<i32> {
    #[derive(Deserialize)]
    struct Opt { css: String }
    json::<Opt>("getoption general:gaps_out")?.css.split_whitespace().filter_map(|v| v.parse().ok()).max()
}

pub fn exec(cmd: &str) {
    dispatch(&format!("hl.dsp.exec_cmd({})", lua_str(cmd)));
}

pub fn focus_workspace(id: i64) {
    dispatch(&format!("hl.dsp.focus({{ workspace = {id} }})"));
}

pub fn focus_window(address: &str) {
    dispatch(&format!("hl.dsp.focus({{ window = {} }})", lua_str(&format!("address:{address}"))));
}

pub fn close_window(address: &str) {
    dispatch(&format!("hl.dsp.window.close({{ window = {} }})", lua_str(&format!("address:{address}"))));
}

pub fn exit() {
    dispatch("hl.dsp.exit()");
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct WsRef {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Client {
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub initial_class: String,
    #[serde(default)]
    pub workspace: WsRef,
    #[serde(default)]
    pub at: [i32; 2],
    #[serde(default)]
    pub size: [i32; 2],
    #[serde(default)]
    pub monitor: i64,
    #[serde(default)]
    pub floating: bool,
    #[serde(default)]
    pub mapped: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default, rename = "focusHistoryID")]
    pub focus_history_id: i64,
    #[serde(default)]
    pub pid: i64,
    #[serde(default)]
    pub fullscreen: serde_json::Value,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub monitor: String,
    #[serde(default)]
    pub windows: i64,
    #[serde(default)]
    pub hasfullscreen: bool,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub width: i64,
    #[serde(default)]
    pub height: i64,
    #[serde(default)]
    pub x: i64,
    #[serde(default)]
    pub y: i64,
    #[serde(default)]
    pub scale: f64,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub active_workspace: WsRef,
    #[serde(default)]
    pub transform: i64,
}

impl Monitor {
    /// Logical size (what layer surfaces and window coordinates use).
    pub fn logical(&self) -> (f64, f64) {
        let s = if self.scale > 0.0 { self.scale } else { 1.0 };
        let (w, h) = if self.transform % 2 == 1 { (self.height, self.width) } else { (self.width, self.height) };
        (w as f64 / s, h as f64 / s)
    }
}

pub fn clients() -> Vec<Client> { json("clients").unwrap_or_default() }
pub fn workspaces() -> Vec<Workspace> { json("workspaces").unwrap_or_default() }
pub fn monitors() -> Vec<Monitor> { json("monitors").unwrap_or_default() }
pub fn active_window() -> Option<Client> { json::<Client>("activewindow").filter(|c| !c.address.is_empty()) }

pub fn focused_monitor() -> Option<Monitor> {
    let m = monitors();
    m.iter().find(|m| m.focused).cloned().or_else(|| m.first().cloned())
}

/// Calls `f(event, data)` for every Hyprland event, on a background thread.
pub fn events(f: impl Fn(&str, &str) + Send + 'static) {
    std::thread::spawn(move || loop {
        if let Some(path) = dir().map(|d| d.join(".socket2.sock")) {
            if let Ok(s) = UnixStream::connect(path) {
                for line in BufReader::new(s).lines().map_while(Result::ok) {
                    if let Some((e, d)) = line.split_once(">>") { f(e, d); }
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn lua_strings() {
        assert_eq!(super::lua_str(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    }
}
