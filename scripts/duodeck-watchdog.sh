#!/bin/bash
# Restart duodeck if its layer is missing from DP-1.
# Ignore a process that is still starting, and require the layer to be
# gone across a long gap so a restack unmap is not treated as a crash.
set -euo pipefail
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}"
export DBUS_SESSION_BUS_ADDRESS="${DBUS_SESSION_BUS_ADDRESS:-unix:path=${XDG_RUNTIME_DIR}/bus}"
if [ -z "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && [ -d "${XDG_RUNTIME_DIR}/hypr" ]; then
  HYPRLAND_INSTANCE_SIGNATURE=$(ls "${XDG_RUNTIME_DIR}/hypr/" 2>/dev/null | head -1 || true)
  export HYPRLAND_INSTANCE_SIGNATURE
fi

LOG="${HOME}/.duo-duodeck.log"
ts() { date '+%Y-%m-%dT%H:%M:%S%z'; }
log() { echo "$(ts) watchdog: $*" >>"$LOG"; }

layer_ok() {
  hyprctl layers 2>/dev/null | awk '
    /^Monitor / { mon=$2; sub(/:$/, "", mon) }
    /namespace: duodeck/ && mon == "DP-1" { found=1; exit }
    END { exit found ? 0 : 1 }
  '
}

pid=$(pgrep -n -x duodeck 2>/dev/null || true)
if [ -n "$pid" ]; then
  # /proc/pid/stat field 22 is starttime in ticks; use etimes from ps
  age=$(ps -o etimes= -p "$pid" 2>/dev/null | tr -d ' ')
  if [ -n "$age" ] && [ "$age" -lt 8 ]; then
    exit 0
  fi
fi

if layer_ok; then
  exit 0
fi
sleep 8
if layer_ok; then
  exit 0
fi

# If the process is gone, or the layer stayed missing, restart.
log "duodeck layer missing on DP-1 (pid=${pid:-none} age=${age:-n/a}); restarting"
systemctl --user restart duodeck.service 2>/dev/null || true
sleep 1
if ! layer_ok; then
  if [ -x "${HOME}/.local/bin/duo-duodeck.sh" ]; then
    log "unit restart did not restore the layer; running duo-duodeck.sh"
    "${HOME}/.local/bin/duo-duodeck.sh" || true
  fi
fi
exit 0
