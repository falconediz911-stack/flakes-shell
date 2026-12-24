//! flakes: a shell for Hyprland.

slint::include_modules!();

mod clip;
mod desk;
mod ipc;
mod notify;
mod shell;
mod shot;
mod tray;
mod viz;

// also part of Flakes Settings, which uses more of them
#[allow(dead_code)]
mod apps;
#[allow(dead_code)]
mod config;
#[allow(dead_code)]
mod digits;
#[allow(dead_code)]
mod distro;
#[allow(dead_code)]
mod doctor;
#[allow(dead_code)]
mod fetch;
#[allow(dead_code)]
mod hypr;
#[allow(dead_code)]
mod logo;
#[allow(dead_code)]
mod sys;
#[allow(dead_code)]
mod theme;
#[allow(dead_code)]
mod wall;
#[allow(dead_code)]
mod weather;

const HELP: &str = "flakes: a shell for Hyprland

  flakes                       run the shell (started by the Flakes session)
  flakes msg COMMAND           tell the running shell to do something:
      launcher | clipboard | power | overview | wallpapers | control
      rice | widgets | lock | settings | keys | gamemode | dnd
      terminal | files | browser | tasks
      screenshot area|full|clip
      volume up|down|mute | mic mute | brightness up|down
      media play-pause|next|previous
      preset NAME | reload | restart | quit
  flakes preset list
  flakes preset export NAME FILE    share your rice as one file
  flakes preset import FILE
  flakes doctor                     what works on this computer, what is missing
  flakes clip-store text|image      (used by wl-paste --watch)
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `flakes doctor | head` ends quietly
    if !args.is_empty() { unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL); } }
    let code = match args.first().map(String::as_str) {
        None => match shell::run() {
            Ok(()) => 0,
            Err(e) => { eprintln!("flakes: {e}"); 1 }
        },
        Some("msg") => match ipc::send(&args[1..].join(" ")) {
            Ok(_) => 0,
            Err(e) => { eprintln!("flakes: {e}"); 1 }
        },
        Some("clip-store") => { clip::store(args.get(1).map(String::as_str).unwrap_or("text")); 0 }
        Some("preset") => preset(&args[1..]),
        Some("doctor") => doctor::run(),
        Some("-V") | Some("--version") => { println!("flakes {}", env!("CARGO_PKG_VERSION")); 0 }
        _ => { print!("{HELP}"); if matches!(args[0].as_str(), "-h" | "--help" | "help") { 0 } else { 2 } }
    };
    std::process::exit(code);
}

fn preset(a: &[String]) -> i32 {
    match a.first().map(String::as_str) {
        Some("list") => {
            for p in config::all_presets() { println!("{:<12} {}", p.name, p.description); }
            0
        }
        Some("export") if a.len() >= 3 => {
            let cfg = config::Config::load();
            let p = cfg.as_preset(&a[1]);
            match std::fs::write(&a[2], toml::to_string_pretty(&p).unwrap_or_default()) {
                Ok(()) => { println!("Saved your rice as {} ({})", a[2], a[1]); 0 }
                Err(e) => { eprintln!("flakes: {}: {e}", a[2]); 1 }
            }
        }
        Some("import") if a.len() >= 2 => {
            let p: Option<config::Preset> = std::fs::read_to_string(&a[1]).ok().and_then(|s| toml::from_str(&s).ok());
            match p {
                Some(p) if !p.name.is_empty() => match config::save_preset(&p) {
                    Ok(path) => { println!("Added preset {} ({}). Use it: flakes msg preset {}", p.name, path.display(), p.name); 0 }
                    Err(e) => { eprintln!("flakes: {e}"); 1 }
                },
                _ => { eprintln!("flakes: {} is not a Flakes preset", a[1]); 1 }
            }
        }
        _ => { eprintln!("flakes preset list | export NAME FILE | import FILE"); 2 }
    }
}
