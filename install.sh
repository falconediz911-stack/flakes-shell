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

RUST=1.95     # the oldest Rust that builds Flakes
HYPRLAND=0.55 # the first Hyprland with the Lua config

say()  { printf '\033[1;36m❄\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m!\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31m✖\033[0m %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }
# at_least 0.57.2 0.55
at_least() { [ -n "$1" ] && [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n 1)" = "$2" ]; }

yes=0 deps=1 build=1 jobs=
while [ $# -gt 0 ]; do
    case $1 in
        -y|--yes) yes=1 ;;
        --deps) build=0 ;;
        --no-deps) deps=0 ;;
        -j) jobs=${2:?how many threads?}; shift ;;
        -h|--help) sed -n '2,13s/^# \{0,1\}//p' "$0"; exit 0 ;;
        *) die "I do not know $1 (see ./install.sh --help)" ;;
    esac
    shift
done
# half of the threads, and about 2 GB of free memory for each: the PC stays usable
if [ -z "$jobs" ]; then
    jobs=$(( ($(nproc 2>/dev/null || echo 2) + 1) / 2 ))
    room=$(awk '/^MemAvailable:/ { print int($2 / 2000000) }' /proc/meminfo 2>/dev/null || echo 1)
    [ "$jobs" -le "${room:-1}" ] || jobs=${room:-1}
    [ "$jobs" -ge 1 ] || jobs=1
fi

ask() { # yes with --yes, no without a terminal
    [ $yes = 0 ] || return 0
    [ -t 0 ] || return 1
    printf '%s [Y/n] ' "$1"
    read -r answer || return 1
    case $answer in [nN]*) return 1 ;; esac
}

# ------------------------------------------------------------ which system

release=/etc/os-release
[ -r $release ] || release=/usr/lib/os-release
[ -r $release ] || release=/dev/null
os() { ( # shellcheck disable=SC1090
    . $release; eval "printf %s \"\${$1:-}\""); }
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
name=$(os PRETTY_NAME)
say "${name:-Linux}"
[ "$(id -u)" != 0 ] || warn "You are root, so this installs Flakes for root only. Better run it as yourself: it asks for your password when it needs it."

root=
if [ "$(id -u)" != 0 ]; then for r in sudo doas run0; do if have $r; then root=$r; break; fi; done; fi

# ------------------------------------------------------------ packages

# need: to build and run it; want: what the parts of the shell use. The
# network, Bluetooth, sound and power services are yours to choose: Flakes
# uses NetworkManager, BlueZ, WirePlumber and power-profiles-daemon if there.
#   installed NAME   is this package there?
#   offered NAME     does the distribution have it?
#   candidate NAME   the version it would install
#   refresh          gets the newest package lists
# image: /usr is one image, and packages are only there after a restart
need="" get="" auto="" image=0
want="wl-clipboard grim playerctl cava ffmpeg curl fastfetch brightnessctl hyprsunset xdg-utils"
installed() { return 1; }
offered() { return 0; }
candidate() { :; }
refresh() { :; }
case $family in
arch)
    need="gcc pkgconf rust wayland libxkbcommon libglvnd fontconfig freetype2 mpv pam"
    want="$want libpulse inter-font ttf-jetbrains-mono-nerd"
    installed() { pacman -T "$1" >/dev/null 2>&1; }
    offered() { pacman -Si "$1" >/dev/null 2>&1; }
    candidate() { LC_ALL=C pacman -Si "$1" 2>/dev/null | sed -n 's/^Version *: *//p' | head -n 1; }
    get="pacman -S --needed" auto=--noconfirm ;;
debian)
    need="gcc pkg-config libwayland-dev libxkbcommon-dev libegl-dev libfontconfig-dev libfreetype-dev libmpv-dev libpam0g-dev"
    want="$want pulseaudio-utils fonts-inter fonts-jetbrains-mono"
    installed() { dpkg -s "$1" 2>/dev/null | grep -q '^Status:.* installed$'; }
    offered() { [ -n "$(candidate "$1")" ]; }
    candidate() { LC_ALL=C apt-cache policy "$1" 2>/dev/null | sed -n 's/^ *Candidate: *//p' | grep -v '(none)'; }
    refresh() { $root apt-get update -q; }
    get="apt-get install" auto=-y ;;
dnf|suse)
    if [ -e /run/ostree-booted ] || have transactional-update; then image=1; fi
    # named by what they provide: the same on every RPM distribution
    need="gcc cargo rust pkgconfig(wayland-client) pkgconfig(xkbcommon) pkgconfig(egl) pkgconfig(fontconfig) pkgconfig(freetype2) pkgconfig(mpv) pam-devel"
    want="$want pulseaudio-utils"
    installed() { rpm -q --whatprovides "$1" >/dev/null 2>&1; }
    if [ $family = suse ]; then
        need="$need pkgconf-pkg-config"
        want="$want inter-fonts jetbrains-mono-fonts symbols-only-nerd-fonts"
        # it skips the ones it does not have
        candidate() { LC_ALL=C zypper --non-interactive --quiet info "$1" 2>/dev/null | sed -n 's/^Version *: *//p' | head -n 1; }
        get="zypper --ignore-unknown install" auto=--no-confirm
        [ $image = 0 ] || get="transactional-update pkg install"
    elif [ $image = 1 ]; then
        need="gcc cargo rust wayland-devel libxkbcommon-devel libglvnd-devel fontconfig-devel freetype-devel mpv-devel pam-devel"
        want=$(echo "$want rsms-inter-fonts jetbrains-mono-fonts" | sed 's/ ffmpeg / ffmpeg-free /; s/ hyprsunset / /')
        get="rpm-ostree install"
    else
        want="$want rsms-inter-fonts jetbrains-mono-fonts"
        # Fedora's own ffmpeg
        if is fedora && ! is mageia; then want=$(echo "$want" | sed 's/ ffmpeg / ffmpeg-free /'); fi
        has="" # asked once for all of them: each question takes dnf a second
        offered() { echo "$has" | grep -qx "$1"; }
        # shellcheck disable=SC2086
        refresh() { has=$(dnf -q repoquery --qf '%{name}\n' $want gcc kitty rustup xdg-desktop-portal-hyprland hyprpolkitagent 2>/dev/null); }
        candidate() { dnf -q repoquery --qf '%{version}\n' "$1" 2>/dev/null | sort -V | tail -n 1; }
        get="dnf install" auto=-y
    fi ;;
void)
    need="gcc pkg-config cargo rust wayland-devel libxkbcommon-devel libglvnd-devel fontconfig-devel freetype-devel mpv-devel pam-devel"
    want=$(echo "$want pulseaudio-utils font-inter nerd-fonts-symbols-ttf" | sed 's/ ffmpeg / ffmpeg6 /')
    installed() { xbps-query "$1" >/dev/null 2>&1; }
    offered() { xbps-query -R "$1" >/dev/null 2>&1; }
    candidate() { xbps-query -R -p pkgver "$1" 2>/dev/null | sed 's/.*-//'; }
    refresh() { $root xbps-install -S; }
    get="xbps-install" auto=-y ;;
gentoo)
    need="dev-lang/rust-bin dev-util/pkgconf dev-libs/wayland x11-libs/libxkbcommon media-libs/libglvnd media-libs/fontconfig media-libs/freetype media-video/mpv sys-libs/pam"
    want="gui-apps/wl-clipboard gui-apps/grim media-sound/playerctl media-sound/cava media-video/ffmpeg net-misc/curl app-misc/fastfetch x11-misc/xdg-utils media-fonts/jetbrains-mono" ;;
solus)
    need="rust wayland-devel libxkbcommon-devel libglvnd-devel fontconfig-devel freetype2-devel mpv-libs-devel pam-devel hyprland"
    want="wl-clipboard grim playerctl cava ffmpeg curl fastfetch xdg-utils font-inter-ttf" ;;
alpine)
    need="build-base pkgconf cargo rust wayland-dev libxkbcommon-dev mesa-dev fontconfig-dev freetype-dev mpv-dev linux-pam-dev"
    want="$want pulseaudio-utils font-inter font-jetbrains-mono-nerd"
    installed() { apk info -e "$1" >/dev/null 2>&1; }
    offered() { [ -n "$(candidate "$1")" ]; }
    candidate() { apk search -x "$1" 2>/dev/null | sed "s/^$1-//" | sort -V | tail -n 1; }
    refresh() { $root apk update -q; }
    get="apk add" ;;
esac

# there, as a package or some other way (Flatpak's, your own build)?
there() {
    installed "$1" && return
    case $1 in
        ffmpeg*) have ffmpeg ;;
        wl-clipboard) have wl-copy ;;
        xdg-utils) have xdg-open ;;
        libpulse|pulseaudio-utils) have pactl ;;
        *) have "$1" ;;
    esac
}

add() { # shellcheck disable=SC2086
    if [ $yes = 1 ]; then $root $get $auto "$@"; else $root $get "$@"; fi
}

# (some versions do not even say it without XDG_RUNTIME_DIR)
hyprland_version() { XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/tmp} Hyprland --version 2>/dev/null | sed -n 's/^Hyprland v\{0,1\}\([0-9][0-9.]*\).*/\1/p' | head -n 1; }
hyprland_help() {
    case "$(os ID)" in
        debian) echo "Debian 14 has it. On Debian 13, with backports: sudo apt install -t trixie-backports hyprland" ;;
        ubuntu) echo "Ubuntu has it since 26.10." ;;
        fedora|nobara) echo "Hyprland's wiki recommends this repository: sudo dnf copr enable lionheartp/Hyprland && sudo dnf install hyprland" ;;
        gentoo) echo "It is in the hyproverlay repository: sudo eselect repository enable hyproverlay && sudo emaint sync -r hyproverlay && sudo emerge gui-wm/hyprland" ;;
        *) echo "How to get it: https://wiki.hypr.land/getting-started/installation/" ;;
    esac
}

if [ $deps = 1 ] && [ -z "$get" ]; then
    case $family in
        gentoo) warn "On Gentoo you install packages yourself. The ones for Flakes: sudo emerge --ask --noreplace $need $want" ;;
        solus) warn "On Solus, install these first: sudo eopkg install -c system.devel, then sudo eopkg install $need $want" ;;
        *) warn "I do not know the packages of this system. Flakes needs a C compiler, pkg-config, Rust $RUST, and the development files of wayland, libxkbcommon, EGL (libglvnd or Mesa), fontconfig, freetype, libmpv and PAM."
           warn "Its parts use $want, pactl, the Inter font and a Nerd Font." ;;
    esac
elif [ $deps = 1 ]; then
    # a fresh system has no package lists yet
    if [ $yes = 1 ] || ! offered gcc; then refresh || :; fi

    if [ $family = debian ] && ! have cargo && ! have rustup; then
        # Debian's Rust if it is new enough, else rustup, which keeps it new
        if at_least "$(candidate rustc | sed 's/^[0-9]*://')" $RUST; then need="$need rustc cargo"; else need="$need rustup"; fi
    elif have rustup; then
        need=$(echo "$need " | sed 's/ cargo / /; s/ rust / /')
    fi
    # Hyprland's companions: screen sharing, and the window that asks for your
    # password when an app needs it (if no other desktop brought one)
    want="$want xdg-desktop-portal-hyprland"
    agent=
    for a in /usr/lib*/hyprpolkitagent* /usr/libexec/*polkit*agent* /usr/lib/*polkit*/*agent* /usr/lib/polkit-*-agent-1 /usr/lib/*/libexec/polkit-*; do if [ -e "$a" ]; then agent=$a; fi; done
    [ -n "$agent" ] || want="$want hyprpolkitagent"
    # a terminal, if there is none
    terminal=
    for t in kitty ghostty foot alacritty wezterm konsole gnome-terminal ptyxis xterm; do if have $t; then terminal=$t; break; fi; done
    [ -n "$terminal" ] || want="$want kitty"
    if ! have Hyprland && at_least "$(candidate hyprland | sed 's/^[0-9]*://')" $HYPRLAND; then need="$need hyprland"; fi

    missing="" extra=""
    for p in $need; do installed "$p" || missing="$missing $p"; done
    for p in $want; do if ! there "$p" && offered "$p"; then extra="$extra $p"; fi; done
    if [ -z "$missing$extra" ]; then
        say "Everything it needs is installed."
    else
        [ -z "$missing" ] || say "Flakes needs:$missing"
        [ -z "$extra" ] || say "Its parts use:$extra"
        if [ $image = 1 ]; then
            say "This system is one image. To add them to it: ${root:+$root }$get$missing$extra"
            [ -z "$missing" ] || die "Do that, restart, and run this again."
        elif ask "Install them with ${root:+$root }${get%% *}?"; then
            set -f # pkgconfig(...) is a name, not a pattern
            # shellcheck disable=SC2086 # words on purpose: package names
            if [ $family = debian ]; then
                # what is only in the backports has to be asked for
                now="" later=""
                for p in $missing $extra; do case $(candidate "$p") in *~bpo*) later="$later $p" ;; *) now="$now $p" ;; esac; done
                [ -z "$now" ] || add $now
                [ -z "$later" ] || add -t "$(os VERSION_CODENAME)-backports" $later
            elif [ $family = arch ]; then
                add $missing $extra || die "pacman could not install them. If its package lists are old: sudo pacman -Syu, then run this again."
            else
                add $missing $extra
            fi
            set +f
        else
            warn "Without them it may not build. To install them: ${root:+$root }$get$missing$extra"
        fi
    fi
fi

v=$(hyprland_version)
if [ -z "$v" ]; then warn "Flakes runs on Hyprland $HYPRLAND or newer, which is not installed yet. $(hyprland_help)"
elif ! at_least "$v" $HYPRLAND; then warn "Hyprland $v is too old: Flakes needs $HYPRLAND or newer (the Lua config). $(hyprland_help)"
fi

# ------------------------------------------------------------ Rust

version_of() { "$@" --version 2>/dev/null | sed -n 's/^rustc \([0-9.]*\).*/\1/p'; }
find_cargo() {
    if at_least "$(version_of rustc)" $RUST && have cargo; then return 0; fi
    # one from rustup, in your home
    for d in "${CARGO_HOME:-$HOME/.cargo}/bin" "$(rustup which rustc 2>/dev/null | sed 's:/rustc$::')" "$(rustup which --toolchain stable rustc 2>/dev/null | sed 's:/rustc$::')"; do
        if [ -x "$d/cargo" ] && at_least "$(version_of "$d/rustc")" $RUST; then PATH=$d:$PATH; return 0; fi
    done
    return 1
}
if ! find_cargo; then
    old=$(version_of rustc)
    say "Flakes needs Rust $RUST or newer${old:+ (this is $old)}: getting it with rustup, only for you."
    if ! have rustup && ! have rustup-init && [ -n "$get" ] && offered rustup && ask "Install rustup with ${root:+$root }${get%% *}?"; then
        add rustup || :
    fi
    if have rustup; then rustup toolchain install stable --profile minimal
    elif have rustup-init; then rustup-init -y --profile minimal --no-modify-path --default-toolchain stable
    fi
    find_cargo || die "There is no Rust $RUST or newer. Get it from https://rustup.rs and run this again."
fi
# Rust's own toolchain for musl links everything statically; EGL cannot be
if [ "$(rustc -vV | sed -n 's/^host: //p')" = "$(uname -m)-unknown-linux-musl" ]; then
    export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=-crt-static"
fi

[ $build = 1 ] || exit 0

# ------------------------------------------------------------ Flakes

for c in cc pkg-config; do have $c || die "There is no $c. Run ./install.sh without --no-deps, or install it."; done
say "Building with $jobs threads. The first time takes a few minutes."
cargo build --release --locked -j "$jobs"

bin=$HOME/.local/bin
data=${XDG_DATA_HOME:-$HOME/.local/share}
mkdir -p "$bin" "$data/flakes" "$data/applications" "$data/icons/hicolor/scalable/apps"
for b in flakes flakes-wall flakes-lock flakes-settings flakes-install; do
    install -m755 "target/release/$b" "$bin/$b"
done
install -m755 data/bin/flakes-session "$bin/flakes-session"
for d in bin hooks hypr live wallpapers; do
    mkdir -p "$data/flakes/$d"
    cp data/"$d"/* "$data/flakes/$d/"
done
install -m644 data/applications/*.desktop "$data/applications/"
install -m644 data/icons/flakes.svg "$data/icons/hicolor/scalable/apps/"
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
