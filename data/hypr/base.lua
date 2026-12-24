-- Hyprland for the Flakes session. Written by flakes-install; yours to change
-- (your keys go in flakes/my-keys.lua, monitors in flakes/monitors.lua).
hl.config({
  general = { gaps_in = 4, gaps_out = 10, border_size = 2, layout = "dwindle" },
  decoration = {
    rounding = 14,
    blur = { enabled = true, size = 8, passes = 3, popups = true, popups_ignorealpha = 0.2 },
    shadow = { enabled = true, range = 18, render_power = 3 },
  },
  input = { follow_mouse = 1, touchpad = { natural_scroll = true } },
  misc = { disable_hyprland_logo = true, disable_splash_rendering = true },
  render = { cm_auto_hdr = 0 },
})
hl.curve("flakes", { type = "bezier", points = { { 0.16, 1 }, { 0.3, 1 } } })
hl.animation({ leaf = "windows", enabled = true, speed = 4, bezier = "flakes", style = "popin 90%" })
hl.animation({ leaf = "workspaces", enabled = true, speed = 5, bezier = "flakes", style = "slide" })
hl.animation({ leaf = "fade", enabled = true, speed = 4, bezier = "flakes" })
hl.env("XCURSOR_SIZE", "24")
-- Qt apps look as you set them in qt6ct, if you have it
for _, bin in ipairs({ "/usr/bin/qt6ct", "/run/current-system/sw/bin/qt6ct" }) do
  local f = io.open(bin)
  if f then
    f:close()
    hl.env("QT_QPA_PLATFORMTHEME", "qt6ct")
    break
  end
end
if package.searchpath("user", package.path) then pcall(require, "user") end
require("flakes/init")
