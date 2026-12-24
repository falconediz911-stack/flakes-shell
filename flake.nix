{
  description = "Flakes: a shell for Hyprland, in Rust and Slint";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      each = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = each (pkgs: {
        flakes-shell = pkgs.callPackage ./nix/package.nix { };
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.flakes-shell;
      });

      overlays.default = final: prev: { flakes-shell = final.callPackage ./nix/package.nix { }; };

      # programs.flakes.enable = true; in your NixOS configuration
      nixosModules.default = import ./nix/nixos.nix self;
      # programs.flakes.settings = { ... }; in Home Manager
      homeModules.default = import ./nix/home.nix self;

      # nix flake check: a NixOS machine that logs in to Flakes, locks and unlocks (needs KVM)
      checks.x86_64-linux.nixos = nixpkgs.legacyPackages.x86_64-linux.testers.runNixOSTest (
        import ./nix/test.nix self
      );

      devShells = each (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
          packages = with pkgs; [
            clippy
            rustfmt
            rust-analyzer
          ];
          # what Slint opens while it runs
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (
            with pkgs;
            [
              wayland
              libxkbcommon
              libGL
              fontconfig
              freetype
            ]
          );
        };
      });

      formatter = each (pkgs: pkgs.nixfmt);
    };
}
