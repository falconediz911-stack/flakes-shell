# Home Manager: Flakes, and its settings in Nix.
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.flakes;
  toml = pkgs.formats.toml { };
in
{
  options.programs.flakes = {
    enable = lib.mkEnableOption "Flakes for this user";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "flakes-shell.packages.\${system}.default";
      description = "The Flakes package.";
    };

    settings = lib.mkOption {
      type = toml.type;
      default = { };
      example = lib.literalExpression ''
        {
          bar = { style = "dynamic"; position = "top"; };
          look = { radius = 18; glass = 0.6; };
          fastfetch = { preset = "box"; logo = "banner"; };
        }
      '';
      description = ''
        Flakes' settings, as in ~/.config/flakes/config.toml; what you leave out
        keeps its default. The file is written again whenever these change, and
        Flakes Settings can still change it in between.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ];

    home.activation.flakesSettings = lib.mkIf (cfg.settings != { }) (
      lib.hm.dag.entryAfter [ "writeBoundary" ] ''
        dir="${config.xdg.configHome}/flakes"
        new="${toml.generate "flakes-config.toml" cfg.settings}"
        if [ "$(readlink "$dir/.from-nix" 2>/dev/null)" != "$new" ]; then
          run mkdir -p "$dir"
          run install -m 644 "$new" "$dir/config.toml"
          run ln -sfn "$new" "$dir/.from-nix"
          # a running Flakes takes them at once
          run ${lib.getExe cfg.package} msg reload || true
        fi
      ''
    );
  };
}
