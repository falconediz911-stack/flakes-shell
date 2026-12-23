//! Smoke test: a translucent bar with a live clock and an animated pill.
use flakes_wayland::{Anchor, Spec};

slint::slint! {
    export component TestBar inherits Window {
        in property <string> clock: "--:--:--";
        in-out property <bool> wide: false;
        background: #0c1322c0;
        HorizontalLayout {
            padding: 8px; spacing: 12px;
            Rectangle {
                width: wide ? 220px : 90px; height: 28px; border-radius: 14px; background: #7cc4ff;
                animate width { duration: 450ms; easing: cubic-bezier(0.2, 1.4, 0.4, 1); }
                TouchArea { clicked => { wide = !wide; } }
                Text { text: wide ? "Flakes ❄ test bar" : "Flakes"; color: #0c1322; font-weight: 700; }
            }
            Rectangle {}
            Text { text: clock; color: #e6f1ff; font-size: 16px; vertical-alignment: center; }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    flakes_wayland::init()?;
    for o in flakes_wayland::outputs() { eprintln!("output {o:?}"); }
    let bar = flakes_wayland::layer(
        Spec::new("flakes-test").anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT).height(44).exclusive(44),
        TestBar::new,
    )?;
    bar.show()?;
    let weak = bar.as_weak();
    let t = slint::Timer::default();
    t.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(500), move || {
        let now = std::process::Command::new("date").arg("+%H:%M:%S").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        if let Some(b) = weak.upgrade() { b.set_clock(now.into()); }
    });
    slint::run_event_loop()?;
    Ok(())
}
