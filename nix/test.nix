# A NixOS machine with programs.flakes.enable = true. It logs in to
# "Hyprland (Flakes)", has to show the bar, opens Flakes Settings, locks the
# screen, and unlocks only with the right password.
#   nix build .#checks.x86_64-linux.nixos -L    (screenshots end up in result/)
self:
{ lib, ... }:

let
  # the test driver counts in timedelta since NixOS 26.11
  seconds =
    if lib.versionAtLeast lib.trivial.release "26.11" then
      ''
        from datetime import timedelta

        def secs(n: int) -> timedelta:
            return timedelta(seconds=n)

        def nap(n: int) -> None:
            machine.sleep(duration=secs(n))

      ''
    else
      ''
        def secs(n: int) -> int:
            return n

        def nap(n: int) -> None:
            machine.sleep(n)

      '';
in
{
  name = "flakes-shell";

  nodes.machine = {
    imports = [ self.nixosModules.default ];

    programs.flakes.enable = true;
    services.xserver.xkb.layout = "de";

    users.users.alice = {
      isNormalUser = true;
      uid = 1000;
      # only in this machine
      password = "snow";
    };

    services.displayManager = {
      sddm.enable = true;
      sddm.wayland.enable = true;
      autoLogin.enable = true;
      autoLogin.user = "alice";
      defaultSession = "hyprland-flakes";
    };

    virtualisation.cores = 4;
    virtualisation.memorySize = 4096;
    # Hyprland needs a card it can drive (drawn by the processor here)
    virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci,xres=1920,yres=1080" ];
  };

  testScript = seconds + ''
    def alice(cmd: str) -> str:
        env = "export XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1"
        return f"su - alice -c '{env}; {cmd}'"

    locked = "pgrep -f '[b]in/flakes-lock'"

    machine.wait_for_unit("graphical.target")

    with subtest("the first login sets Flakes up"):
        machine.wait_for_file("/home/alice/.config/hypr/flakes.lua")
        machine.wait_for_file("/home/alice/.config/hypr/flakes/init.lua")
        # yours to write, not the store's read-only mode
        machine.succeed("test -w /home/alice/.config/hypr/flakes/init.lua")
        machine.succeed("[ $(stat -c %a /home/alice/.config/hypr/flakes/init.lua) = 644 ]")
        # the keyboard of the login screen
        machine.succeed("grep 'kb_layout = \"de\"' /home/alice/.config/hypr/flakes/input.lua")

    with subtest("the bar and the wallpaper are there"):
        for layer in ["flakes-bar", "flakes-wallpaper", "flakes-dock"]:
            machine.wait_until_succeeds(alice(f"hyprctl -i 0 layers | grep {layer}"), timeout=secs(120))
        errors = machine.succeed(alice("hyprctl -i 0 configerrors")).strip()
        assert errors in ["", "no errors"], errors
        nap(10)
        machine.screenshot("desktop")

    with subtest("it is at home on NixOS"):
        # the wallpaper with the snowflake, and its blue for the shell
        machine.succeed("grep live:logo /home/alice/.config/flakes/wall.json")
        machine.succeed("grep live:logo /home/alice/.cache/flakes/colors.json")
        found = machine.succeed(alice("flakes doctor"))
        print(found)
        assert "missing: programs.flakes" not in found
        # the window that asks for your password when an app needs it
        machine.wait_until_succeeds("pgrep hyprpolkit", timeout=secs(30))

    with subtest("Flakes Settings opens"):
        machine.succeed(alice("flakes msg settings"))
        machine.wait_until_succeeds(alice("hyprctl -i 0 clients | grep \"title: Flakes Settings\""), timeout=secs(60))
        nap(8)
        machine.screenshot("settings")
        machine.send_key("esc")
        machine.wait_until_fails(alice("hyprctl -i 0 clients | grep \"title: Flakes Settings\""), timeout=secs(30))

    with subtest("the lock screen wants the right password"):
        machine.succeed(alice("flakes msg lock"))
        machine.wait_until_succeeds(locked, timeout=secs(30))
        nap(6)
        machine.screenshot("locked")
        machine.send_chars("wrong\n")
        nap(6)
        machine.succeed(locked)
        machine.screenshot("wrong-password")
        machine.send_chars("snow\n")
        machine.wait_until_fails(locked, timeout=secs(30))
        machine.succeed(alice("hyprctl -i 0 layers | grep flakes-bar"))

    with subtest("a new keybind file replaces the old one"):
        machine.succeed("echo old > /home/alice/.config/hypr/flakes/init.lua")
        machine.succeed(alice("flakes-install --update-user"))
        machine.succeed(
            "cmp /home/alice/.config/hypr/flakes/init.lua /run/current-system/sw/share/flakes/hypr/init.lua"
        )
  '';
}
