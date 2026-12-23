-- Flakes: keybinds, autostart and the look of Flakes' own layers.
-- Written by flakes-install (updates replace it). Your own keys and
-- settings go in flakes/my-keys.lua, which Flakes never changes.

pcall(require, "flakes/monitors")
pcall(require, "flakes/input")
pcall(require, "flakes/cursor")
pcall(require, "flakes/borders")

local function flakes(cmd) return hl.dsp.exec_cmd("flakes msg " .. cmd) end
local function bind(keys, what, flags)
  hl.unbind(keys)
  hl.bind(keys, what, flags)
end

-- apps
bind("SUPER + Return", flakes("terminal"))
bind("SUPER + Space", flakes("launcher"))
bind("SUPER + E", flakes("files"))
bind("SUPER + B", flakes("browser"))
bind("SUPER + Q", hl.dsp.window.close())

-- Flakes
bind("SUPER + V", flakes("clipboard"))
bind("SUPER + W", flakes("wallpapers"))
bind("SUPER + N", flakes("control"))
bind("SUPER + Tab", flakes("overview"))
bind("SUPER + R", flakes("rice"))
bind("SUPER + L", flakes("lock"))
bind("SUPER + Escape", flakes("power"))
bind("Print", flakes("screenshot area"))
bind("SHIFT + Print", flakes("screenshot full"))
bind("SUPER + SHIFT + S", flakes("screenshot clip"))

-- windows
bind("SUPER + F", hl.dsp.window.fullscreen({ mode = "fullscreen", action = "toggle" }))
bind("SUPER + T", hl.dsp.window.float({ action = "toggle" }))
for _, d in ipairs({ "left", "right", "up", "down" }) do
  bind("SUPER + " .. d, hl.dsp.focus({ direction = d }))
  bind("SUPER + SHIFT + " .. d, hl.dsp.window.move({ direction = d }))
end
for i = 1, 9 do
  bind("SUPER + " .. i, hl.dsp.focus({ workspace = i }))
  bind("SUPER + SHIFT + " .. i, hl.dsp.window.move({ workspace = i }))
end
bind("SUPER + mouse:272", hl.dsp.window.drag(), { mouse = true })
bind("SUPER + mouse:273", hl.dsp.window.resize(), { mouse = true })

-- media keys (also on the lock screen), with Flakes' popups
bind("XF86AudioRaiseVolume", flakes("volume up"), { locked = true, repeating = true })
bind("XF86AudioLowerVolume", flakes("volume down"), { locked = true, repeating = true })
bind("XF86AudioMute", flakes("volume mute"), { locked = true })
bind("XF86AudioMicMute", flakes("mic mute"), { locked = true })
bind("XF86MonBrightnessUp", flakes("brightness up"), { locked = true, repeating = true })
bind("XF86MonBrightnessDown", flakes("brightness down"), { locked = true, repeating = true })
bind("XF86AudioPlay", flakes("media play-pause"), { locked = true })
bind("XF86AudioNext", flakes("media next"), { locked = true })
bind("XF86AudioPrev", flakes("media previous"), { locked = true })

-- Flakes draws and animates its own layers: Hyprland only blurs behind them
hl.layer_rule({ name = "flakes-blur", match = { namespace = "^flakes-(bar|dock|launcher|clipboard|power|overview|carousel|control|traymenu|osd|popups|desk)$" }, blur = true, ignore_alpha = 0.22, no_anim = true })
hl.layer_rule({ name = "flakes-plain", match = { namespace = "^flakes-(wallpaper|shot)$" }, no_anim = true })

-- start Flakes
hl.on("hyprland.start", function()
  hl.exec_cmd("flakes")
end)

pcall(require, "flakes/my-keys")
