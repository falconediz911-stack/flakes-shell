# NixOS: programs.flakes.enable = true;
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.flakes;
in
{
  options.programs.flakes = {
    enable = lib.mkEnableOption "Flakes, a shell for Hyprland";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "flakes-shell.packages.\${system}.default";
      description = "The Flakes package.";
    };

    extraPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [
        pkgs.kitty
        pkgs.fastfetch
      ];
      defaultText = lib.literalExpression "[ pkgs.kitty pkgs.fastfetch ]";
      description = ''
        Programs that come with Flakes: the terminal (SUPER + Q uses another one
        if this has none) and fastfetch, whose looks are in Flakes Settings.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    # Hyprland and its portal. Flakes needs Hyprland 0.55 or newer (the Lua config).
    programs.hyprland.enable = true;

    environment.systemPackages = [
      cfg.package
      # the window that asks for your password when an app needs it; Flakes
      # starts it if no other one runs
      pkgs.hyprpolkitagent
    ]
    ++ cfg.extraPackages;
    # Flakes' wallpapers under a path that stays the same with every update
    environment.pathsToLink = [
      "/share/flakes"
      "/libexec"
    ];

    # "Hyprland (Flakes)" on the login screen
    services.displayManager.sessionPackages = [ cfg.package ];

    # the lock screen checks your password with this
    security.pam.services.flakes-lock = { };

    # new Flakes users start with the keyboard of the login screen
    environment.etc."flakes/keyboard".text =
      let
        inherit (config.services.xserver.xkb) layout variant options;
      in
      ''
        XKBLAYOUT="${layout}"
        XKBVARIANT="${variant}"
        XKBOPTIONS="${options}"
      '';

    # the fonts of the panels and the icons of the widgets and fastfetch
    fonts.packages = [
      pkgs.inter
      pkgs.nerd-fonts.jetbrains-mono
    ];

    # GTK apps read the cursor and the theme from here
    programs.dconf.enable = lib.mkDefault true;
  };
}
