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
    # Hyprland and its portal. Flakes needs Hyprland 0.57 or newer (the Lua config).
    programs.hyprland.enable = true;

    environment.systemPackages = [ cfg.package ] ++ cfg.extraPackages;
    # Flakes' wallpapers under a path that stays the same with every update
    environment.pathsToLink = [ "/share/flakes" ];

    # "Hyprland (Flakes)" on the login screen
    services.displayManager.sessionPackages = [ cfg.package ];

    # the lock screen checks your password with this
    security.pam.services.flakes-lock = { };

    # the fonts of the panels and the icons of the widgets and fastfetch
    fonts.packages = [
      pkgs.inter
      pkgs.nerd-fonts.jetbrains-mono
    ];

    # GTK apps read the cursor and the theme from here
    programs.dconf.enable = lib.mkDefault true;
  };
}
