<p align="center"><img src="data/icons/flakes.svg" width="104" alt=""></p>
<h1 align="center">Flakes</h1>
<p align="center">A shell for <a href="https://hypr.land">Hyprland</a> that is at home on your distribution.<br>
Written in Rust and <a href="https://slint.dev">Slint</a>.</p>
<p align="center">
<a href="https://github.com/falconediz911-stack/flakes-shell/actions/workflows/ci.yml"><img src="https://github.com/falconediz911-stack/flakes-shell/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-7cc4ff" alt="GPL-3.0"></a>
</p>

![Flakes on Arch Linux, CachyOS, Fedora, Debian, Ubuntu and openSUSE](docs/distros.jpg)
<p align="center"><sub>How it starts on Arch Linux, CachyOS, Fedora, Debian, Ubuntu and openSUSE (pictures from one computer)</sub></p>

Bar, dock, launcher, notifications, quick settings, workspace overview, desktop
widgets, live wallpapers, lock screen, screenshots and a settings app, all in
one look that follows your wallpaper.

![Windows on the desktop](docs/desktop.jpg)

## What is in it

- **Your distribution's logo** in the bar, on the system card, on the lock
  screen and in fastfetch: 53 of them are drawn in, others show the picture
  they ship. The preset **Home** puts it into a live wallpaper, and the whole
  shell takes its colours. Or pick another logo, or a picture of yours.
- **Bar** in five styles (full, floating, islands, pills, dynamic island), on
  any side of the screen. It lines up with your window gaps.
  ![Bar styles](docs/bars.jpg)
- **Dynamic island**: grows for the volume and notifications, and into a music
  card or a big clock under the mouse.
- **Widgets** you drag and resize: clock (big, stretched, stacked, thin,
  analog), date and calendar, weather, location, system card, now playing and a
  search bar. Each has its own style, size, colour and background.
  ![Widgets](docs/widgets.jpg)
- **Windows**: roundness, corner smoothness (circle to squircle), gaps, accent
  borders, blur, shadows, animations and layout. Off until you change
  something; then it starts from the settings you have.
- **Wallpapers**: pictures, videos and live ones drawn on the graphics card.
  They pause while windows cover them (in the performance profile only if you
  want).
- **Colours** from the wallpaper, from a scheme, or your own with a picker.
- **Fastfetch** looks (Flakes, Box, pfetch, Arch, Neofetch, Minimal, Tree,
  Bars, Snowflake) with a live preview drawn like your terminal.
- **Monitors**: resolution, refresh rate, scale, rotation, variable refresh
  and HDR, and where your screens are (drag them). A change goes back by
  itself after 15 seconds unless you keep it.
- **Cursor** picker with real previews, any size.
- **Presets**, and your whole look in one small file to share.

Everything is in **Flakes Settings** (`SUPER + U`), with live previews and a
search field (`Ctrl + F`). `Esc` closes it.

![Flakes Settings](docs/settings.jpg)

## Install

```sh
git clone https://github.com/falconediz911-stack/flakes-shell
cd flakes-shell
./install.sh
```

`install.sh` finds out which distribution this is, shows the packages it needs
and asks before it installs them. Then it builds Flakes (a few minutes) and
puts it in `~/.local`. The first time, the guided setup makes a **Hyprland
(Flakes)** entry on the login screen; your own Hyprland config stays as it is,
with a backup. Run `./install.sh` again to update.

| Distribution | Hyprland | Packages |
|---|---|---|
| Arch Linux, CachyOS, EndeavourOS, Manjaro, Garuda, Artix, NanoOS | in the repositories | `install.sh` |
| Debian 14 and unstable, Kali, Parrot | in the repositories | `install.sh` |
| Debian 13 | in the [backports](https://backports.debian.org) | `install.sh` |
| Ubuntu 26.10 and newer | in the repositories | `install.sh` |
| openSUSE Tumbleweed, Mageia Cauldron | in the repositories | `install.sh` |
| Fedora, Nobara | from [COPR](https://copr.fedorainfracloud.org/coprs/lionheartp/Hyprland/), as Hyprland's wiki recommends | `install.sh` |
| NixOS 26.05 and unstable | in nixpkgs | [a module](#nixos) |
| Void Linux | not in the repositories | `install.sh`, without Hyprland |
| Alpine edge | still too old there | `install.sh`, without Hyprland |
| Solus | in the repositories | `install.sh` tells you which |
| Gentoo | in [hyproverlay](https://codeberg.org/hyproverlay/hyproverlay) | `install.sh` tells you which |
| Fedora Atomic, Bazzite, openSUSE MicroOS | as above | `install.sh` tells you which to layer |

Flakes needs **Hyprland 0.55 or newer**, the first with the Lua config, and
builds with Rust 1.95 or newer (`install.sh` gets it with rustup where the
distribution's is older). It does not need systemd. Every push is
[installed and checked](.github/on-distro.sh) on thirteen of these, and in a
NixOS virtual machine; the last three rows are not tested yet.

Something is missing or does not work? `flakes doctor` tells what Flakes finds
on this computer, what is missing, and the command that installs it. So does
Settings → About.

Flakes also runs in a Hyprland session of your own: start `flakes` from its
config, and nothing else of that config changes.

To take it away again: `flakes-install --uninstall`, then delete
`~/.local/bin/flakes*` and `~/.local/share/flakes`.

### NixOS

The repository is a Nix flake. In your system's `flake.nix`:

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flakes-shell.url = "github:falconediz911-stack/flakes-shell";
    flakes-shell.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, flakes-shell, ... }: {
    nixosConfigurations.my-pc = nixpkgs.lib.nixosSystem {
      modules = [
        ./configuration.nix
        flakes-shell.nixosModules.default
        { programs.flakes.enable = true; }
      ];
    };
  };
}
```

`programs.flakes.enable` brings Hyprland, the **Hyprland (Flakes)** login
entry, the lock screen's password check (PAM), and the fonts. The first login
writes your Flakes config, like `flakes-install` does on other systems. The
network, Bluetooth, sound and power parts of the quick settings use the
services you have (`networking.networkmanager`, `hardware.bluetooth`,
`services.pipewire`, `services.power-profiles-daemon`).

With Home Manager, the settings can live in Nix too:

```nix
{
  imports = [ flakes-shell.homeModules.default ];
  programs.flakes = {
    enable = true;
    settings = {
      bar = { style = "dynamic"; position = "top"; };
      fastfetch = { preset = "box"; logo = "banner"; };
    };
  };
}
```

They are written to `~/.config/flakes/config.toml` whenever they change in
Nix; Flakes Settings can still change things in between.

Just the package: `nix run github:falconediz911-stack/flakes-shell#flakes-settings`
or `nix build`. `nix develop` gives a shell with everything to work on it.

## Keys

| | |
|---|---|
| `SUPER + Q` | terminal |
| `SUPER + C` | close the window |
| `SUPER + R` or `Space` | launcher |
| `SUPER + V` | quick settings and notifications |
| `SUPER + U` | Flakes Settings |
| `SUPER + W` | wallpapers |
| `SUPER + TAB` | all workspaces |
| `SUPER + A` | rice mode (only the wallpaper and widgets) |
| `SUPER + SHIFT + A` | arrange the widgets |
| `SUPER + L` / `SUPER + M` | lock / power menu |
| `SUPER + SHIFT + S` | screenshot |

All of them are in Settings → Keys. Your own go in
`~/.config/hypr/flakes/my-keys.lua`, which updates never touch.

## Files

| | |
|---|---|
| `~/.config/flakes/config.toml` | all settings (Flakes reloads after `flakes msg reload`) |
| `~/.config/flakes/presets/` | your own presets |
| `~/.config/hypr/flakes.lua` | the Hyprland config of the Flakes session: your `hyprland.lua`, or a new one with your keyboard layout and monitors |
| `~/.config/hypr/flakes/monitors.lua` | your monitors, as set in Settings → Monitors |
| `~/.config/fastfetch/config.jsonc` | written by Flakes only when you pick a fastfetch look (yours is kept as `config.jsonc.before-flakes`) |

`flakes --help` lists the commands for keybinds and scripts.

## The code

| | |
|---|---|
| `wayland/` | a Slint platform for layer-shell and session-lock surfaces |
| `shell/` | the shell itself (`flakes`) |
| `wall/` | wallpapers (`flakes-wall`) |
| `lock/` | the lock screen (`flakes-lock`, PAM) |
| `settings/` | Flakes Settings |
| `install/` | the guided setup |
| `devtools/` | tools for working on Flakes: a virtual pointer for tests, the logo drawings |
| `data/` | Hyprland config, session files, wallpapers |

`cargo test` runs the tests. `FLAKES_OS_RELEASE=some-os-release flakes` shows
how it looks on another distribution.

## Privacy

Weather and place search use [Open-Meteo](https://open-meteo.com) (no account).
Nothing is looked up until you pick a place yourself; then only its
coordinates, rounded to about 1 km, are sent. Covers of songs are downloaded
from where your music player says they are. That is all Flakes gets from the
internet.

## Thanks

[Hyprland](https://hypr.land), [Slint](https://slint.dev),
[Smithay](https://smithay.github.io)'s client toolkit, [mpv](https://mpv.io),
[cava](https://github.com/karlstav/cava) and
[fastfetch](https://github.com/fastfetch-cli/fastfetch). The logo drawings are
from [font-logos](https://github.com/lukas-w/font-logos) (public domain). The
logos and names of the distributions belong to their projects; showing yours
does not mean that they made or endorse Flakes.

## License

GPL-3.0-or-later
