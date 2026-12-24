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
}

impl Distro {
    /// Is it this one, or based on it?
    pub fn is(&self, id: &str) -> bool { self.id == id || self.like.iter().any(|l| l == id) }
}

pub fn parse(os_release: &str) -> Distro {
    let get = |k: &str| os_release.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('='))
        .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\'').to_string()).unwrap_or_default();
    Distro {
        id: get("ID").to_lowercase(),
        like: get("ID_LIKE").to_lowercase().split_whitespace().map(String::from).collect(),
        name: Some(get("NAME")).filter(|n| !n.is_empty()).unwrap_or_else(|| "Linux".into()),
        icon: get("LOGO"),
    }
}

pub fn os_release() -> String {
    ["/etc/os-release", "/usr/lib/os-release"].iter().find_map(|p| std::fs::read_to_string(p).ok()).unwrap_or_default()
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
    }
}
