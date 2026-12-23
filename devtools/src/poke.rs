//! flakes-poke: drive the pointer of a (nested, test) Wayland compositor.
//!   flakes-poke OUTPUT move X Y | click [left|right] | scroll DY | tap X Y | drag X1 Y1 X2 Y2
//! X/Y are logical pixels on OUTPUT.
use std::time::{SystemTime, UNIX_EPOCH};
use wayland_client::protocol::{wl_output::{self, WlOutput}, wl_pointer, wl_registry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::virtual_pointer::v1::client::{zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1};

#[derive(Default)]
struct S { seat: Option<WlSeat>, mgr: Option<ZwlrVirtualPointerManagerV1>, outputs: Vec<(WlOutput, String, (i32, i32))> }

impl Dispatch<wl_registry::WlRegistry, ()> for S {
    fn event(s: &mut Self, r: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = e {
            match interface.as_str() {
                "wl_seat" => s.seat = Some(r.bind(name, 1, qh, ())),
                "zwlr_virtual_pointer_manager_v1" => s.mgr = Some(r.bind(name, version.min(2), qh, ())),
                "wl_output" => { let o: WlOutput = r.bind(name, version.min(4), qh, ()); s.outputs.push((o, String::new(), (0, 0))); }
                _ => {}
            }
        }
    }
}
impl Dispatch<WlOutput, ()> for S {
    fn event(s: &mut Self, o: &WlOutput, e: wl_output::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(entry) = s.outputs.iter_mut().find(|x| &x.0 == o) else { return };
        match e {
            wl_output::Event::Name { name } => entry.1 = name,
            wl_output::Event::Mode { width, height, .. } => entry.2 = (width, height),
            _ => {}
        }
    }
}
macro_rules! noop { ($($t:ty),*) => { $(impl Dispatch<$t, ()> for S { fn event(_: &mut Self, _: &$t, _: <$t as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} })* } }
noop!(WlSeat, ZwlrVirtualPointerManagerV1, ZwlrVirtualPointerV1);

fn now() -> u32 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u32).unwrap_or(0) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 { eprintln!("flakes-poke OUTPUT move X Y | click [left|right] | scroll DY | tap X Y | drag X1 Y1 X2 Y2"); std::process::exit(2); }
    let conn = Connection::connect_to_env().expect("wayland");
    let mut q = conn.new_event_queue();
    let qh = q.handle();
    conn.display().get_registry(&qh, ());
    let mut s = S::default();
    q.roundtrip(&mut s).unwrap(); q.roundtrip(&mut s).unwrap();
    let (Some(seat), Some(mgr)) = (s.seat.clone(), s.mgr.clone()) else { eprintln!("no seat or virtual pointer"); std::process::exit(1) };
    let out = s.outputs.iter().find(|o| o.1 == a[0]).map(|o| o.0.clone());
    let p = mgr.create_virtual_pointer_with_output(Some(&seat), out.as_ref(), &qh, ());
    let num = |i: usize| a.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let ext = (100_000u32, 100_000u32);
    let mv = |x: f64, y: f64| {
        // Logical position on the output; the compositor maps the extent onto it.
        let (lw, lh) = (num(99).max(1.0), 1.0); let _ = (lw, lh);
        let (w, h) = std::env::var("POKE_SIZE").ok().and_then(|v| { let (a, b) = v.split_once('x')?; Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)) }).unwrap_or((2880.0, 1620.0));
        p.motion_absolute(now(), (x / w * ext.0 as f64) as u32, (y / h * ext.1 as f64) as u32, ext.0, ext.1);
        p.frame();
    };
    let click = |b: u32| {
        p.button(now(), b, wl_pointer::ButtonState::Pressed); p.frame();
        conn.flush().ok(); std::thread::sleep(std::time::Duration::from_millis(40));
        p.button(now(), b, wl_pointer::ButtonState::Released); p.frame();
    };
    match a[1].as_str() {
        "move" => mv(num(2), num(3)),
        "tap" => { mv(num(2), num(3)); conn.flush().ok(); std::thread::sleep(std::time::Duration::from_millis(60)); click(0x110) }
        "drag" => {
            let (x1, y1, x2, y2) = (num(2), num(3), num(4), num(5));
            let step = |ms| { conn.flush().ok(); std::thread::sleep(std::time::Duration::from_millis(ms)); };
            mv(x1, y1); step(80);
            p.button(now(), 0x110, wl_pointer::ButtonState::Pressed); p.frame(); step(60);
            for i in 1..=20 { let f = i as f64 / 20.0; mv(x1 + (x2 - x1) * f, y1 + (y2 - y1) * f); step(16); }
            p.button(now(), 0x110, wl_pointer::ButtonState::Released); p.frame();
        }
        "click" => click(if a.get(2).map(String::as_str) == Some("right") { 0x111 } else { 0x110 }),
        "scroll" => { p.axis(now(), wl_pointer::Axis::VerticalScroll, num(2)); p.axis_discrete(now(), wl_pointer::Axis::VerticalScroll, num(2), (num(2) / 15.0) as i32); p.frame(); }
        other => { eprintln!("unknown: {other}"); std::process::exit(2) }
    }
    conn.flush().ok();
    q.roundtrip(&mut s).ok();
    std::thread::sleep(std::time::Duration::from_millis(30));
}
