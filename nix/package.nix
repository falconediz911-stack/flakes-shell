# The Flakes shell, built from this repository.
{
  lib,
  rustPlatform,
  pkg-config,
  makeWrapper,
  wayland,
  libxkbcommon,
  libGL,
  fontconfig,
  freetype,
  mpv-unwrapped,
  linux-pam,
  # programs Flakes starts; one that is missing only hides its part
  wl-clipboard,
  grim,
  playerctl,
  cava,
  ffmpeg,
  curl,
  fastfetch,
  brightnessctl,
  hyprsunset,
  util-linux,
  pciutils,
  procps,
  glib,
  xdg-user-dirs,
}:

let
  # libraries Slint opens while it runs: Wayland, the keyboard, OpenGL, fonts
  runtimeLibs = [
    wayland
    libxkbcommon
    libGL
    fontconfig
    freetype
  ];
  # The network, Bluetooth, sound and power tools (nmcli, bluetoothctl, wpctl,
  # pactl, powerprofilesctl) come with their services in your configuration.
  tools = [
    wl-clipboard
    grim
    playerctl
    cava
    ffmpeg
    curl
    fastfetch
    brightnessctl
    hyprsunset
    util-linux
    pciutils
    procps
    glib
    xdg-user-dirs
    fontconfig
  ];
  bins = [
    "flakes"
    "flakes-wall"
    "flakes-lock"
    "flakes-settings"
    "flakes-install"
  ];
in
rustPlatform.buildRustPackage {
  pname = "flakes-shell";
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../wayland
      ../shell
      ../wall
      ../lock
      ../settings
      ../install
      ../devtools
      ../data
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [
    pkg-config
    makeWrapper
  ];
  buildInputs = runtimeLibs ++ [
    mpv-unwrapped
    linux-pam
  ];

  # the shell and its programs (not the test tools in devtools)
  cargoBuildFlags = lib.concatMap (b: [
    "-p"
    b
  ]) bins;
  # the tests want a home and a desktop: they run with `cargo test` in the repository
  doCheck = false;

  postInstall = ''
    install -Dm755 data/bin/flakes-session $out/bin/flakes-session
    mkdir -p $out/share/flakes
    cp -r data/hypr data/live data/wallpapers $out/share/flakes/
    install -Dm644 -t $out/share/applications data/applications/*.desktop
    install -Dm644 -t $out/share/icons/hicolor/scalable/apps data/icons/flakes.svg
    install -Dm644 data/sessions/hyprland-flakes.desktop $out/share/wayland-sessions/hyprland-flakes.desktop
    substituteInPlace $out/share/wayland-sessions/hyprland-flakes.desktop \
      --replace-fail "Exec=flakes-session" "Exec=$out/bin/flakes-session"
  '';

  postFixup = ''
    for b in ${lib.concatStringsSep " " bins}; do
      patchelf --add-rpath ${lib.makeLibraryPath runtimeLibs} $out/bin/$b
      wrapProgram $out/bin/$b --suffix PATH : ${lib.makeBinPath tools}
    done
  '';

  # for services.displayManager.sessionPackages
  passthru.providedSessions = [ "hyprland-flakes" ];

  meta = {
    description = "A shell for Hyprland: bar, dock, launcher, widgets, live wallpapers, lock screen and settings";
    license = lib.licenses.gpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "flakes";
  };
}
