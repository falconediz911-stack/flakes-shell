# Changes

## Unreleased

- Widgets can hide on a monitor while a window is open there: Settings →
  Widgets → Hide when a window is open.
- Live wallpapers and videos can keep moving behind windows in the performance
  profile: Settings → Wallpapers → Except in performance.
- The icon of a newly installed app shows without restarting Flakes.

## 1.3.0

- **Monitors** in Flakes Settings: resolution, refresh rate, scale, rotation,
  variable refresh and HDR for each monitor, turning one off, and where they
  are (drag one next to another). A change shows at once and goes back by
  itself after 15 seconds unless you keep it (Enter keeps, Esc goes back).
  Only scales that Hyprland takes as they are are offered. Saved for the
  Flakes session in `~/.config/hypr/flakes/monitors.lua`.
- The bar, widgets and wallpaper stay when a monitor changes its scale or
  resolution; before, they were made again and were gone for a few seconds.

## 1.2.1

- openSUSE shows its gecko again, in the shell and in fastfetch: Tumbleweed
  and Leap had their new logos (the infinity and the diamond). Those are
  still in Settings → Bar → Logo, to pick.

## 1.2.0

Flakes is at home on every distribution.

- The logo of your distribution in the bar, on the system card, on the lock
  screen, in Settings and in fastfetch: 53 drawn ones, or the picture your
  distribution ships. Settings → Bar has a picker for all of them, or a
  picture of yours.
- A live wallpaper with that logo, glowing in the snow, and the preset
  **Home**: the whole shell in your distribution's colours.
- `install.sh` knows Arch, Debian, Fedora, openSUSE, Mageia, Void, Alpine and
  everything based on them, installs what is needed after asking, and gets a
  newer Rust where the distribution's is too old. Tested on thirteen
  distributions and in a NixOS virtual machine.
- A Nix flake with a NixOS and a Home Manager module.
- `flakes doctor` and Settings → About: what works on this computer, what is
  missing, and the command that installs it.
- The Flakes session starts with your keyboard layout and, from an older
  `hyprland.conf`, your monitors. Another bar or notification service in your
  `hyprland.lua` is left out of it.
- Fastfetch in Settings: nine looks with a live preview.
- The dock starts with the browser, file manager, terminal and editor you have.
- Quick settings show only what your computer has.
- Works without systemd and NetworkManager, with PulseAudio and with tuned.
- Fixes: long song titles in the bar, presets picked with `flakes msg`, tools
  that answer in your language, a sleeping NVIDIA card is not woken up, a
  monitor that changes no longer leaves a second wallpaper drawing underneath.

## 1.1.0

- Widgets that you drag and resize: clock (also stretched), date, weather,
  location, search and more.
- Bar in five styles, on all four sides, with a dynamic island.
- Pages for windows, cursor and widgets in Flakes Settings, with live previews.

## 1.0.0

- The first Flakes.
