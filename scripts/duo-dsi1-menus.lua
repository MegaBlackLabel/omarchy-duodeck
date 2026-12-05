-- Pin Omarchy menus and launchers to the top screen (DSI-1).
-- Rollback for the no-warp change: restore ~/.config/hypr/duo-dsi1-menus.lua.bak-nowarp
-- (and hyprland.lua.bak-nowarp if the require line was changed).

local TOP = "DSI-1"
local BOTTOM = "DP-1"

local PINNED = {
  ["omarchy-menu"] = true,
  ["omarchy-keyboard-panel"] = true,
  ["omarchy-image-selector"] = true,
  ["omarchy-emojis"] = true,
  ["omarchy-clipboard"] = true,
}


-- Touching the deck focuses DP-1; bouncing focus back to DSI-1 would
-- otherwise warp the pointer to the monitor centre. In 0.57.2,
-- cursor:no_warps covers hl.dsp.focus({ monitor = ... });
-- cursor:warp_on_monitor_change = 0 does not (different code path).
hl.config({ cursor = { no_warps = true } })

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
