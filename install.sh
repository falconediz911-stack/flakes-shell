#!/bin/sh
# Builds Flakes and installs it for this user (no root, nothing outside your
# home). Run it again to update. The first time, the guided setup follows: it
# makes the "Hyprland (Flakes)" login entry and asks for your password itself.
#   ./install.sh          half of the CPU threads
#   ./install.sh -j 16    that many
set -eu
cd "$(dirname "$0")"

jobs=$(( ($(nproc) + 1) / 2 ))
[ "${1:-}" = "-j" ] && jobs=${2:?how many jobs?}

for c in cargo cc pkg-config Hyprland; do
    command -v "$c" >/dev/null || { echo "Missing: $c (see the README for what to install)"; exit 1; }
done

cargo build --release --locked -j "$jobs"

bin=$HOME/.local/bin
data=${XDG_DATA_HOME:-$HOME/.local/share}
mkdir -p "$bin" "$data/flakes" "$data/applications"
for b in flakes flakes-wall flakes-lock flakes-settings flakes-install; do
    install -m755 "target/release/$b" "$bin/$b"
done
install -m755 data/bin/flakes-session "$bin/flakes-session"
for d in bin hooks hypr live pam sessions wallpapers; do
    mkdir -p "$data/flakes/$d"
    cp data/"$d"/* "$data/flakes/$d/"
done
install -m644 data/applications/*.desktop "$data/applications/"
echo "Installed in $bin and $data/flakes"

conf=${XDG_CONFIG_HOME:-$HOME/.config}/hypr
if [ -f "$conf/flakes.lua" ]; then
    # an update: new keybinds, your my-keys.lua stays
    cp data/hypr/init.lua "$conf/flakes/init.lua"
    if "$bin/flakes" msg restart 2>/dev/null; then
        hyprctl reload >/dev/null 2>&1 || true
        echo "Updated and restarted."
    else
        echo "Updated. Log into \"Hyprland (Flakes)\" to use it."
    fi
elif [ -t 0 ]; then
    exec "$bin/flakes-install"
else
    echo "Now run: $bin/flakes-install"
fi
