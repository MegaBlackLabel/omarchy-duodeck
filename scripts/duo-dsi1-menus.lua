-- Pin Omarchy menus and launchers to the top screen (DSI-1).
-- Rollback: restore ~/.config/hypr/hyprland.lua.bak-menudp1 and remove this file.

local TOP = "DSI-1"
local BOTTOM = "DP-1"

local PINNED = {
  ["omarchy-menu"] = true,
  ["omarchy-keyboard-panel"] = true,
  ["omarchy-image-selector"] = true,
  ["omarchy-emojis"] = true,
  ["omarchy-clipboard"] = true,
}

local function focus_top()
  hl.dispatch(hl.dsp.focus({ monitor = TOP }))
end

-- The event argument is the monitor that just gained focus. Reading
-- hl.get_active_monitor() inside the callback can still be the previous one.
hl.on("monitor.focused", function(mon)
  local name = mon and mon.name
  if not name then
    local active = hl.get_active_monitor()
    name = active and active.name
  end
  if name == BOTTOM then
    focus_top()
  end
end)

hl.on("layer.opened", function(layer)
  local ns = layer and layer.namespace
  if not ns or not PINNED[ns] then
    return
  end
  local mon = layer.monitor
  local name = type(mon) == "table" and mon.name or mon
  if name == BOTTOM then
    focus_top()
  end
end)
