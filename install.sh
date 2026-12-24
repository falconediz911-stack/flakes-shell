#!/bin/sh
# Flakes: installs what it needs, builds it, and sets it up for you.
#
#   ./install.sh             asks before it installs packages
#   ./install.sh --yes       does not ask
#   ./install.sh --deps      only the packages
#   ./install.sh --no-deps   no packages, only Flakes
#   ./install.sh -j 8        builds with 8 threads (default: half of yours)
#
# The packages come from your distribution. Flakes itself goes to ~/.local.
# Then the guided setup makes the "Hyprland (Flakes)" login entry. Run it
# again to update.
set -eu
cd "$(dirname "$0")"

RUST=1.96     # the oldest Rust that builds Flakes
HYPRLAND=0.55 # the first Hyprland with the Lua config

say()  { printf '\033[1;36m❄\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m!\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31m✖\033[0m %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }
# at_least 0.57.2 0.55
at_least() { [ -n "$1" ] && [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n 1)" = "$2" ]; }

yes=0 deps=1 build=1 jobs=$(( ($(nproc 2>/dev/null || echo 2) + 1) / 2 ))
while [ $# -gt 0 ]; do
    case $1 in
        -y|--yes) yes=1 ;;
        --deps) build=0 ;;
        --no-deps) deps=0 ;;
        -j) jobs=${2:?how many threads?}; shift ;;
        -h|--help) sed -n '2,14s/^# \{0,1\}//p' "$0"; exit 0 ;;
        *) die "I do not know $1 (see ./install.sh --help)" ;;
    esac
    shift
done

# ------------------------------------------------------------ which system

os() { (. /etc/os-release 2>/dev/null || . /usr/lib/os-release 2>/dev/null; eval "printf %s \"\${$1:-}\""); }
name=$(os PRETTY_NAME)
is() { # is it one of these, or based on one?
    for i in "$@"; do case " $(os ID) $(os ID_LIKE) " in *" $i "*) return 0 ;; esac; done
    return 1
}

if [ -e /etc/NIXOS ]; then
    say "This is NixOS: Flakes is a module there. In your configuration:"
    echo '    inputs.flakes-shell.url = "github:falconediz911-stack/flakes-shell";'
    echo '    modules = [ flakes-shell.nixosModules.default { programs.flakes.enable = true; } ];'
    echo "See the README for a whole example."
    exit 0
fi

if   is arch archlinux && have pacman; then family=arch
elif is debian ubuntu && have apt-get; then family=debian
elif is suse opensuse && have zypper; then family=suse
elif is void && have xbps-install; then family=void
elif is alpine postmarketos && have apk; then family=alpine
elif is gentoo; then family=gentoo
elif is solus; then family=solus
elif have dnf; then family=dnf # Fedora, Nobara, Mageia, OpenMandriva
elif have pacman; then family=arch
elif have apt-get; then family=debian
elif have zypper; then family=suse
elif have xbps-install; then family=void
elif have apk; then family=alpine
elif have eopkg; then family=solus
else family=other
fi
say "${name:-This system} ($family)"

root=
if [ "$(id -u)" != 0 ]; then for r in sudo doas run0; do have $r && root=$r && break; done; fi

# ------------------------------------------------------------ packages

# need: to build and run it; want: what the parts of the shell use. The
# network, Bluetooth, sound and power services are yours to choose: Flakes
# uses NetworkManager, BlueZ, WirePlumber and power-profiles-daemon if there.
want="wl-clipboard grim playerctl cava ffmpeg curl fastfetch brightnessctl hyprsunset xdg-utils"
case $family in
arch)
    need="gcc pkgconf rust wayland libxkbcommon libglvnd fontconfig freetype2 mpv pam"
    want="$want libpulse inter-font ttf-jetbrains-mono-nerd"
    installed() { pacman -T "$1" >/dev/null 2>&1; }
    offered() { pacman -Si "$1" >/dev/null 2>&1; }
    candidate() { pacman -Si "$1" 2>/dev/null | sed -n 's/^Version *: *//p' | head -n 1; }
    get="pacman -S --needed" auto=--noconfirm ;;
debian)
    need="gcc pkg-config libwayland-dev libxkbcommon-dev libegl-dev libfontconfig-dev libfreetype-dev libmpv-dev libpam0g-dev"
    want="$want pulseaudio-utils fonts-inter fonts-jetbrains-mono"
    installed() { dpkg -s "$1" 2>/dev/null | grep -q '^Status:.* installed$'; }
    offered() { apt-cache show "$1" 2>/dev/null | grep -q '^Package:'; }
    candidate() { apt-cache policy "$1" 2>/dev/null | sed -n 's/^ *Candidate: *//p' | grep -v none; }
    # theirs if it is new enough, else rustup, which keeps it new
    if ! have cargo && ! have rustup; then
        if at_least "$(candidate rustc | sed 's/^[0-9]*://')" $RUST; then need="$need rustc cargo"; else need="$need rustup"; fi
    fi
    get="apt-get install" auto=-y ;;
dnf|suse)
    # named by what they provide: the same on every RPM distribution
    need="gcc cargo rust pkgconfig(wayland-client) pkgconfig(xkbcommon) pkgconfig(egl) pkgconfig(fontconfig) pkgconfig(freetype2) pkgconfig(mpv) pam-devel"
    installed() { rpm -q --whatprovides "$1" >/dev/null 2>&1; }
    offered() { :; } # both can skip what they do not have
    if [ $family = suse ]; then
        need="$need pkgconf-pkg-config"
        want="$want pulseaudio-utils inter-fonts jetbrains-mono-fonts symbols-only-nerd-fonts"
        candidate() { zypper --non-interactive info "$1" 2>/dev/null | sed -n 's/^Version *: *//p' | head -n 1; }
        get="zypper --ignore-unknown install" auto=--no-confirm
    else
        want="$want pulseaudio-utils rsms-inter-fonts jetbrains-mono-fonts"
        # Fedora calls its ffmpeg ffmpeg-free
        if is fedora; then want="$(echo "$want" | sed 's/ ffmpeg / ffmpeg-free /')"; fi
        candidate() { dnf -q repoquery --qf '%{version}\n' "$1" 2>/dev/null | sort -V | tail -n 1; }
        get="dnf install --setopt=strict=0" auto=-y
    fi ;;
void)
    need="gcc pkg-config cargo rust wayland-devel libxkbcommon-devel libglvnd-devel fontconfig-devel freetype-devel mpv-devel pam-devel"
    want="$(echo "$want" | sed 's/ ffmpeg / ffmpeg6 /') pulseaudio-utils font-inter nerd-fonts-symbols-ttf"
    installed() { xbps-query "$1" >/dev/null 2>&1; }
    offered() { xbps-query -R "$1" >/dev/null 2>&1; }
    candidate() { xbps-query -R -p pkgver "$1" 2>/dev/null | sed 's/.*-//'; }
    get="xbps-install -S" auto=-y ;;
alpine)
    need="build-base pkgconf cargo rust wayland-dev libxkbcommon-dev mesa-dev fontconfig-dev freetype-dev mpv-dev linux-pam-dev"
    want="$want pulseaudio-utils font-inter font-jetbrains-mono-nerd"
    installed() { apk info -e "$1" >/dev/null 2>&1; }
    offered() { [ -n "$(apk search -x "$1" 2>/dev/null)" ]; }
    candidate() { apk search -x "$1" 2>/dev/null | sed "s/^$1-//" | sort -V | tail -n 1; }
    get="apk add" auto= ;;
*)
    need="" want=""
    installed() { :; }
    offered() { :; }
    candidate() { :; }
    get="" auto="" ;;
esac

# a terminal, if there is none
terminal=
for t in kitty ghostty foot alacritty wezterm konsole gnome-terminal xterm; do have $t && terminal=$t && break; done
[ -n "$terminal" ] || want="$want kitty"

hyprland_version() { Hyprland --version 2>/dev/null | sed -n 's/^Hyprland v\{0,1\}\([0-9][0-9.]*\).*/\1/p' | head -n 1; }
hyprland_help() {
    case "$(os ID)" in
        debian) echo "Debian 14 has it; on Debian 13: sudo apt install -t trixie-backports hyprland" ;;
        ubuntu) echo "Ubuntu has it since 26.10" ;;
        fedora|nobara) echo "Hyprland's wiki recommends this repository: sudo dnf copr enable lionheartp/Hyprland && sudo dnf install hyprland" ;;
        gentoo) echo "It is in the hyproverlay: sudo eselect repository enable hyproverlay && sudo emaint sync -r hyproverlay && sudo emerge gui-wm/hyprland" ;;
        *) echo "How to get it on your system: https://wiki.hypr.land/getting-started/installation/" ;;
    esac
}

if [ $deps = 1 ]; then
    if [ -n "$get" ]; then
        if ! have Hyprland; then
            v=$(candidate hyprland | sed 's/^[0-9]*://')
            if at_least "$v" $HYPRLAND; then need="$need hyprland"; fi
        fi
        missing="" extra=""
        for p in $need; do installed "$p" || missing="$missing $p"; done
        for p in $want; do installed "$p" || { offered "$p" && extra="$extra $p"; } || :; done
        # shellcheck disable=SC2086 # words on purpose: package names
        if [ -n "$missing$extra" ]; then
            [ -z "$missing" ] || say "Flakes needs:$missing"
            [ -z "$extra" ] || say "Its parts use:$extra"
            go=1
            if [ $yes = 0 ]; then
                if [ -t 0 ]; then printf 'Install them with %s? [Y/n] ' "${root:+$root }${get%% *}"; read -r a; case $a in [nN]*) go=0 ;; esac
                else go=0; fi
            fi
            if [ $go = 1 ]; then
                set -f # pkgconfig(...) is a name, not a pattern
                [ $family = debian ] && [ $yes = 1 ] && $root apt-get update -q
                if [ $yes = 1 ]; then $root $get $auto $missing $extra; else $root $get $missing $extra; fi
                set +f
            else
                warn "Without them the build may fail. The command: ${root:+$root }$get$missing$extra"
            fi
        else
            say "Everything it needs is installed."
        fi
    else
        warn "I do not know the packages of this system. Flakes needs: a C compiler, pkg-config, Rust $RUST, and the development files of wayland, libxkbcommon, EGL (libglvnd), fontconfig, freetype, libmpv and PAM."
        warn "Its parts use: $(echo wl-clipboard grim playerctl cava ffmpeg curl fastfetch brightnessctl hyprsunset pactl), the Inter font and a Nerd Font."
    fi
fi

v=$(hyprland_version)
if [ -z "$v" ]; then warn "There is no Hyprland $HYPRLAND or newer yet, which Flakes runs on. $(hyprland_help)"
elif ! at_least "$v" $HYPRLAND; then warn "Hyprland $v is too old: Flakes needs $HYPRLAND or newer (the Lua config). $(hyprland_help)"
fi

# ------------------------------------------------------------ Rust

version_of() { "$@" --version 2>/dev/null | sed -n 's/^rustc \([0-9.]*\).*/\1/p'; }
cargo=
find_cargo() {
    if at_least "$(version_of rustc)" $RUST && have cargo; then cargo=cargo
    elif [ -x "$HOME/.cargo/bin/rustc" ] && at_least "$(version_of "$HOME/.cargo/bin/rustc")" $RUST; then cargo=$HOME/.cargo/bin/cargo; PATH=$HOME/.cargo/bin:$PATH
    elif have rustup && at_least "$(version_of rustup run stable rustc)" $RUST; then cargo="rustup run stable cargo"
    else return 1; fi
}
if ! find_cargo; then
    if ! have rustup && ! have rustup-init && [ $yes = 1 ] && [ -n "$get" ] && offered rustup; then
        # shellcheck disable=SC2086
        $root $get $auto rustup || :
    fi
    if have rustup; then
        say "Your Rust is older than $RUST: getting a new one with rustup (for you only)"
        rustup toolchain install stable --profile minimal
    elif have rustup-init; then
        say "Getting Rust with rustup (for you only, in ~/.cargo)"
        rustup-init -y --profile minimal --no-modify-path --default-toolchain stable
    fi
    find_cargo || die "Flakes needs Rust $RUST or newer (you have: $(version_of rustc || :)). Get it from https://rustup.rs and run this again."
fi

[ $build = 1 ] || exit 0

# ------------------------------------------------------------ Flakes

for c in cc pkg-config; do have $c || die "There is no $c. Run ./install.sh without --no-deps, or install it."; done
say "Building with $jobs threads. The first time takes a few minutes."
# shellcheck disable=SC2086
$cargo build --release --locked -j "$jobs"

bin=$HOME/.local/bin
data=${XDG_DATA_HOME:-$HOME/.local/share}
mkdir -p "$bin" "$data/flakes" "$data/applications"
for b in flakes flakes-wall flakes-lock flakes-settings flakes-install; do
    install -m755 "target/release/$b" "$bin/$b"
done
install -m755 data/bin/flakes-session "$bin/flakes-session"
for d in bin hooks hypr live wallpapers; do
    mkdir -p "$data/flakes/$d"
    cp data/"$d"/* "$data/flakes/$d/"
done
install -m644 data/applications/*.desktop "$data/applications/"
say "Installed in $bin and $data/flakes"

conf=${XDG_CONFIG_HOME:-$HOME/.config}/hypr
if [ -f "$conf/flakes.lua" ]; then
    # an update: new keybinds, your my-keys.lua stays
    "$bin/flakes-install" --update-user || :
    if "$bin/flakes" msg restart 2>/dev/null; then
        hyprctl reload >/dev/null 2>&1 || :
        say "Updated and restarted."
    else
        say "Updated. Log into \"Hyprland (Flakes)\" to use it."
    fi
elif [ -t 0 ] && [ $yes = 0 ]; then
    exec "$bin/flakes-install"
else
    say "Now run: $bin/flakes-install"
fi
