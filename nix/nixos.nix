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
  };

  config = lib.mkIf cfg.enable {
    # Hyprland and its portal. Flakes needs Hyprland 0.57 or newer (the Lua config).
    programs.hyprland.enable = true;

    environment.systemPackages = [ cfg.package ];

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
