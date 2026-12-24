#!/bin/sh
# Installs Flakes in a distribution's container the way a person would, and
# checks that it works there (see workflows/distros.yml). Run as root:
#
#   on-distro.sh [deps]     deps: only the packages
#
# The repository is in /src, results go to /out.
set -eu
step() { printf '\n\033[1;35m== %s\033[0m\n' "$*"; }
have() { command -v "$1" >/dev/null 2>&1; }
as_user() { su -s /bin/sh tester -c "cd ~/flakes && PATH=\$HOME/.local/bin:\$PATH && $1"; }

step "A user with sudo"
export DEBIAN_FRONTEND=noninteractive
if   have pacman; then pacman -Syu --noconfirm --needed sudo
elif have apt-get; then apt-get update -q && apt-get install -yq sudo
elif have dnf; then dnf install -y sudo shadow-utils util-linux || dnf install -y sudo
elif have zypper; then zypper --non-interactive --gpg-auto-import-keys install sudo shadow util-linux
elif have xbps-install; then xbps-install -Syu xbps && xbps-install -Syu && { xbps-install -y sudo shadow util-linux || :; }
elif have apk; then apk add sudo shadow linux-pam util-linux-login
fi
id tester >/dev/null 2>&1 || useradd -m -s /bin/sh tester 2>/dev/null || adduser -D -s /bin/sh tester
[ -e /etc/shadow ] || pwconv # some images leave it out
password=$(od -An -N9 -tx1 /dev/urandom | tr -d ' \n')
echo "tester:$password" | chpasswd
mkdir -p /etc/sudoers.d
printf 'tester ALL=(ALL) NOPASSWD: ALL\nDefaults env_keep += "DEBIAN_FRONTEND"\n' > /etc/sudoers.d/tester
rm -rf /home/tester/flakes
mkdir /home/tester/flakes
for f in /src/* /src/.[!.]*; do case ${f##*/} in target|.git) ;; *) cp -R "$f" /home/tester/flakes/ ;; esac; done
chown -R tester: /home/tester

# A mirror that is slow or out of step for a moment should not fail the run:
# try again with fresh package lists, and on pacman start at another mirror.
refresh() {
    if have pacman; then
        for list in /etc/pacman.d/mirrorlist*; do
            [ -f "$list" ] && [ "$(grep -c '^Server' "$list")" -gt 1 ] || continue
            awk '/^Server/ && !moved { first = $0; moved = 1; next } { print } END { print first }' \
                "$list" > "$list.new" && mv "$list.new" "$list"
        done
        pacman -Syy || :
    elif have apt-get; then apt-get update -q || :
    elif have dnf; then dnf makecache --refresh || :
    elif have zypper; then zypper --non-interactive refresh || :
    elif have xbps-install; then xbps-install -S || :
    elif have apk; then apk update || :
    fi
}

step "install.sh --deps"
try=1
until as_user "./install.sh --yes --deps"; do
    [ "$try" -lt 3 ] || exit 1
    try=$((try + 1))
    step "install.sh --deps, try $try of 3"
    sleep 20
    refresh
done
[ "${1:-}" != deps ] || exit 0

step "install.sh"
as_user "./install.sh --yes --no-deps ${JOBS:+-j $JOBS}"

step "The setup"
as_user "flakes-install --preview welcome"
as_user "flakes-install --setup-user"
as_user "flakes-install --system"
cat /etc/pam.d/flakes-lock
as_user "flakes doctor" || :

step "The lock screen's password check"
printf '%s\n' "$password" | as_user "flakes-lock --check"
if printf 'not it\n' | as_user "flakes-lock --check"; then echo "a wrong password was accepted" >&2; exit 1; fi

if have Hyprland; then
    step "The Hyprland config"
    as_user "XDG_RUNTIME_DIR=/tmp Hyprland --verify-config --config ~/.config/hypr/flakes.lua"
fi
