-- Flakes: keybinds, autostart and the look of Flakes' own layers.
-- Written by flakes-install (updates replace it). Your own keys and
-- settings go in flakes/my-keys.lua, which Flakes never changes.
-- The keys follow Hyprland's habits: SUPER + Q is the terminal, SUPER + C
-- closes, SUPER + R or Space opens the apps.

-- files that may be there. (Looked for first: Hyprland 0.55 reports a missing
-- one as a mistake in your config, even inside pcall.)
local function optional(name)
  if package.searchpath(name, package.path) then pcall(require, name) end
end
optional("flakes/monitors")
optional("flakes/input")
optional("flakes/cursor")
optional("flakes/borders")

local function flakes(cmd) return hl.dsp.exec_cmd("flakes msg " .. cmd) end
local function bind(keys, what, flags)
  hl.unbind(keys)
  hl.bind(keys, what, flags)
end

-- apps
bind("SUPER + Q", flakes("terminal"))
bind("SUPER + Return", flakes("terminal"))
bind("SUPER + E", flakes("files"))
bind("SUPER + B", flakes("browser"))
bind("SUPER + R", flakes("launcher"))
bind("SUPER + Space", flakes("launcher"))
bind("SUPER + Z", flakes("launcher"))
bind("SUPER + U", flakes("settings"))
bind("SUPER + ALT + H", flakes("settings"))
bind("SUPER + P", flakes("keys"))
bind("SUPER + SHIFT + slash", flakes("keys"))
bind("SUPER + Escape", flakes("tasks"))

-- Flakes panels
bind("SUPER + V", flakes("control"))
bind("SUPER + N", flakes("control"))
bind("SUPER + D", flakes("control"))
bind("SUPER + X", flakes("control"))
bind("SUPER + ALT + M", flakes("control"))
bind("SUPER + ALT + V", flakes("clipboard"))
bind("SUPER + ALT + C", flakes("clipboard"))
bind("SUPER + W", flakes("wallpapers"))
bind("SUPER + ALT + W", flakes("wallpapers"))
bind("SUPER + TAB", flakes("overview"))
bind("SUPER + O", flakes("overview"))
bind("SUPER + A", flakes("rice"))
bind("SUPER + SHIFT + A", flakes("widgets"))
bind("SUPER + H", flakes("restart"))

-- lock, power
bind("SUPER + L", flakes("lock"))
bind("SUPER + ALT + L", flakes("lock"))
bind("SUPER + M", flakes("power"))
bind("CTRL + ALT + Delete", flakes("power"))
bind("SUPER + SHIFT + E", hl.dsp.exit())
bind("SUPER + SHIFT + P", hl.dsp.dpms({ action = "disable" }))

-- screenshots
bind("Print", flakes("screenshot area"))
bind("SHIFT + Print", flakes("screenshot area"))
bind("SUPER + SHIFT + S", flakes("screenshot area"))
bind("SUPER + S", flakes("screenshot clip"))
bind("CTRL + Print", flakes("screenshot full"))
bind("SUPER + Print", flakes("screenshot full"))

-- windows
bind("SUPER + C", hl.dsp.window.close())
bind("SUPER + F", hl.dsp.window.fullscreen({ mode = "fullscreen", action = "toggle" }))
bind("SUPER + T", hl.dsp.window.fullscreen({ mode = "maximized", action = "toggle" }))
bind("SUPER + SHIFT + F", hl.dsp.window.fullscreen({ mode = "maximized", action = "toggle" }))
bind("SUPER + SHIFT + T", hl.dsp.window.float({ action = "toggle" }))
bind("SUPER + SHIFT + W", hl.dsp.group.toggle())
bind("ALT + TAB", hl.dsp.window.cycle_next())
bind("ALT + SHIFT + TAB", hl.dsp.window.cycle_next({ prev = true }))
bind("SUPER + minus", hl.dsp.window.resize({ x = -100, y = 0, relative = true }), { repeating = true })
bind("SUPER + equal", hl.dsp.window.resize({ x = 100, y = 0, relative = true }), { repeating = true })
bind("SUPER + SHIFT + minus", hl.dsp.window.resize({ x = 0, y = -100, relative = true }), { repeating = true })
bind("SUPER + SHIFT + equal", hl.dsp.window.resize({ x = 0, y = 100, relative = true }), { repeating = true })

-- focus and move: arrows, or J K (and CTRL + H J K L to move)
local dirs = { Left = "l", Right = "r", Up = "u", Down = "d" }
for key, d in pairs(dirs) do
  bind("SUPER + " .. key, hl.dsp.focus({ direction = d }))
  bind("SUPER + CTRL + " .. key, hl.dsp.window.move({ direction = d }))
  bind("SUPER + SHIFT + " .. key, hl.dsp.focus({ monitor = d }))
  bind("SUPER + ALT + " .. key, hl.dsp.focus({ monitor = d }))
  bind("SUPER + SHIFT + CTRL + " .. key, hl.dsp.window.move({ monitor = d }))
end
bind("SUPER + J", hl.dsp.focus({ direction = "d" }))
bind("SUPER + K", hl.dsp.focus({ direction = "u" }))
for key, d in pairs({ H = "l", L = "r", K = "u", J = "d" }) do
  bind("SUPER + CTRL + " .. key, hl.dsp.window.move({ direction = d }))
  bind("SUPER + SHIFT + " .. key, hl.dsp.focus({ monitor = d }))
  bind("SUPER + SHIFT + CTRL + " .. key, hl.dsp.window.move({ monitor = d }))
end

-- workspaces: SUPER + 1-0, move a window there with SHIFT or CTRL
for i = 1, 10 do
  local key = tostring(i % 10)
  bind("SUPER + " .. key, hl.dsp.focus({ workspace = i }))
  bind("SUPER + SHIFT + " .. key, hl.dsp.window.move({ workspace = i }))
  bind("SUPER + CTRL + " .. key, hl.dsp.window.move({ workspace = i }))
end
bind("SUPER + Next", hl.dsp.focus({ workspace = "e+1" }))
bind("SUPER + Prior", hl.dsp.focus({ workspace = "e-1" }))
bind("SUPER + mouse_down", hl.dsp.focus({ workspace = "e+1" }))
bind("SUPER + mouse_up", hl.dsp.focus({ workspace = "e-1" }))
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
bind("XF86AudioStop", flakes("media stop"), { locked = true })
bind("XF86AudioNext", flakes("media next"), { locked = true })
bind("XF86AudioPrev", flakes("media previous"), { locked = true })

-- Flakes draws and animates its own layers: Hyprland only blurs behind them
hl.layer_rule({ name = "flakes-blur", match = { namespace = "^flakes-(bar|dock|launcher|clipboard|power|overview|carousel|control|traymenu|osd|popups|desk)$" }, blur = true, ignore_alpha = 0.22, no_anim = true })
hl.layer_rule({ name = "flakes-plain", match = { namespace = "^flakes-(wallpaper|shot)$" }, no_anim = true })

-- Flakes Settings floats in the middle, like a panel
hl.window_rule({
  name = "flakes-settings-float",
  match = { title = "^(Flakes Settings)$" },
  float = true,
  center = true,
  size = "1180 780",
})

-- start Flakes
hl.on("hyprland.start", function()
  hl.exec_cmd("flakes")
end)

optional("flakes/my-keys")
