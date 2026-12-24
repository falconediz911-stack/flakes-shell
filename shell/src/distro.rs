//! Which distribution this is, and what it is based on (/etc/os-release).

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Distro {
    pub id: String,
    /// what it is based on, closest first
    pub like: Vec<String>,
    /// "CachyOS Linux"
    pub name: String,
    /// the icon name of its logo
    pub icon: String,
    /// its colour, "#rrggbb", if it says one
    pub color: String,
}

impl Distro {
    /// Is it this one, or based on it?
    pub fn is(&self, id: &str) -> bool { self.id == id || self.like.iter().any(|l| l == id) }
    /// "Debian GNU/Linux" -> "Debian"
    pub fn short(&self) -> &str {
        let n = self.name.trim();
        n.strip_suffix(" GNU/Linux").or_else(|| n.strip_suffix(" Linux")).unwrap_or(n)
    }
}

/// ANSI_COLOR="0;38;2;60;110;180" -> "#3c6eb4". (The others, like "1;31", only
/// say "red".)
fn ansi(v: &str) -> String {
    let n: Vec<&str> = v.split(';').collect();
    let rgb = n.windows(5).find(|w| w[0] == "38" && w[1] == "2").map(|w| [w[2], w[3], w[4]].map(|x| x.parse::<u8>().ok()));
    match rgb { Some([Some(r), Some(g), Some(b)]) => format!("#{r:02x}{g:02x}{b:02x}"), _ => String::new() }
}

pub fn parse(os_release: &str) -> Distro {
    let get = |k: &str| os_release.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('='))
        .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\'').to_string()).unwrap_or_default();
    Distro {
        id: get("ID").to_lowercase(),
        like: get("ID_LIKE").to_lowercase().split_whitespace().map(String::from).collect(),
        name: Some(get("NAME")).filter(|n| !n.is_empty()).unwrap_or_else(|| "Linux".into()),
        icon: get("LOGO"),
        color: ansi(&get("ANSI_COLOR")),
    }
}

/// ($FLAKES_OS_RELEASE: to see how Flakes looks on another one.)
pub fn os_release() -> String {
    let other = std::env::var("FLAKES_OS_RELEASE").unwrap_or_default();
    [other.as_str(), "/etc/os-release", "/usr/lib/os-release"].iter().filter(|p| !p.is_empty()).find_map(|p| std::fs::read_to_string(p).ok()).unwrap_or_default()
}

pub fn this() -> Distro { parse(&os_release()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn os_release_quotes() {
        let x = parse("NAME='Pop!_OS'\nID=pop\nID_LIKE=\"ubuntu debian\"\nLOGO=distributor-logo-pop-os\n");
        assert_eq!((x.name.as_str(), x.like.len(), x.icon.as_str()), ("Pop!_OS", 2, "distributor-logo-pop-os"));
        assert!(x.is("debian") && x.is("pop") && !x.is("arch"));
        assert_eq!(parse("").name, "Linux");
        assert_eq!((parse("NAME=\"Debian GNU/Linux\"").short(), parse("NAME=\"Void Linux\"").short(), parse("NAME=\"Linux Mint\"").short(), parse("").short()), ("Debian", "Void", "Linux Mint", "Linux"));
        assert_eq!(parse("ANSI_COLOR=\"0;38;2;60;110;180\"").color, "#3c6eb4");
        assert_eq!(parse("ANSI_COLOR=\"1;31\"").color + &parse("ANSI_COLOR=\"38;2;1;2\"").color + &parse("ANSI_COLOR=\"38;2;1;2;999\"").color, "");
    }
}
