# Flakes

A shell for [Hyprland](https://hypr.land), written in Rust and [Slint](https://slint.dev).
Bar, dock, launcher, notifications, quick settings, workspace overview, desktop
widgets, live wallpapers, lock screen, screenshots and a settings app, all in
one look that follows your wallpaper.

![The desktop](docs/desktop.jpg)

| | |
|---|---|
| ![Widgets](docs/widgets.jpg) | ![Colours](docs/colours.jpg) |

## What is in it

- **Bar** in five styles (full, floating, islands, pills, dynamic island), on
  any side of the screen. It lines up with your window gaps.
  ![Bar styles](docs/bars.jpg)
- **Dynamic island**: grows for the volume and notifications, and into a music
  card or a big clock under the mouse.
- **Widgets** you drag and resize: clock (big, stretched, stacked, thin,
  analog), date and calendar, weather, location, system card, now playing and a
  search bar. Each has its own style, size, colour and background.
- **Windows**: roundness, corner smoothness (circle to squircle), gaps, accent
  borders, blur, shadows, animations and layout. Off until you change
  something; then it starts from the settings you have.
- **Cursor** picker with real previews, any size.
- **Fastfetch** looks (Flakes, Box, pfetch, Arch, Neofetch, Minimal, Tree,
  Bars, Snowflake) with a live preview drawn like your terminal: logos, Nerd
  Font icons, your Flakes colours (they follow the wallpaper), and a switch
  to run it when a terminal opens. Your own config is kept and comes back with
  "Your own".
- **Colours** from the wallpaper, from a scheme, or your own with a picker.
- **Wallpapers**: pictures, videos and live ones drawn on the GPU. They pause
  while windows cover them.
- **Presets**, and your whole look in one small file to share.

Everything is in **Flakes Settings** (`SUPER + U`), with live previews and a
search field (`Ctrl + F`). `Esc` closes it.

## Install

On Arch:

```sh
sudo pacman -S --needed rust pkgconf hyprland mpv pam fontconfig libxkbcommon wayland \
    inter-font wl-clipboard grim playerctl cava ffmpeg networkmanager bluez-utils \
    wireplumber libpulse brightnessctl power-profiles-daemon curl
./install.sh
```

`install.sh` builds everything and installs it in `~/.local`. The first time,
the guided setup (`flakes-install`) makes a **Hyprland (Flakes)** entry on the
login screen; your own Hyprland config stays as it is, with a backup. Run
`./install.sh` again to update, and `flakes-install --uninstall` to take the
setup away.

Made for Hyprland 0.57 (the Lua config). Most of the tools above are optional:
what is missing is simply not shown.

### NixOS

The repository is a Nix flake. In your system's `flake.nix`:

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # private for now: git+ssh uses your SSH key for GitHub
    flakes-shell.url = "git+ssh://git@github.com/falconediz911-stack/flakes-shell";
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
  imports = [ flakes-shell.homeManagerModules.default ];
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

Just the package: `nix run git+ssh://git@github.com/falconediz911-stack/flakes-shell#flakes-settings`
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
| `~/.config/hypr/flakes.lua` | the Hyprland config of the Flakes session |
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
| `devtools/` | a virtual pointer for testing in a nested Hyprland |
| `data/` | Hyprland config, session files, wallpapers |

`cargo test` runs the tests.

## Privacy

Weather and place search use [Open-Meteo](https://open-meteo.com) (no account).
Nothing is looked up until you pick a place yourself; then only its
coordinates, rounded to about 1 km, are sent. Covers of songs are downloaded
from where your music player says they are. That is all Flakes gets from the
internet.

## License

GPL-3.0-or-later
