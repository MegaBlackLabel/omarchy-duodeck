#!/bin/bash
# Keep Hyprland focus on DSI-1 so Omarchy menus/launchers do not open on DP-1.
# Socket2 is more reliable than a Lua monitor.focused hook (which may see
# stale active-monitor state, or not run for dispatch-driven focus).
set -uo pipefail
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}"
export DBUS_SESSION_BUS_ADDRESS="${DBUS_SESSION_BUS_ADDRESS:-unix:path=${XDG_RUNTIME_DIR}/bus}"
if [ -z "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && [ -d "${XDG_RUNTIME_DIR}/hypr" ]; then
  HYPRLAND_INSTANCE_SIGNATURE=$(ls "${XDG_RUNTIME_DIR}/hypr/" 2>/dev/null | head -1 || true)
  export HYPRLAND_INSTANCE_SIGNATURE
fi
TOP="${DUO_TOP_OUTPUT:-DSI-1}"
BOTTOM="${DUO_BOTTOM_OUTPUT:-DP-1}"
SOCK="${XDG_RUNTIME_DIR}/hypr/${HYPRLAND_INSTANCE_SIGNATURE}/.socket2.sock"

focus_top() {
  hyprctl dispatch "hl.dsp.focus({ monitor = \"${TOP}\" })" >/dev/null 2>&1 || true
}

# Bounce immediately if we start already focused on the bottom screen.
if hyprctl monitors 2>/dev/null | awk -v b="$BOTTOM" '
  /^Monitor / { mon=$2; sub(/:$/, "", mon) }
  /focused: yes/ && mon==b { found=1 }
  END { exit found ? 0 : 1 }
'; then
  focus_top
fi

# socat is installed on the Duo; fall back to a python unix socket.
listen() {
  if command -v socat >/dev/null 2>&1; then
    socat -u UNIX-CONNECT:"$SOCK" STDOUT
  else
    python3 - "$SOCK" << 'PY'
import os, socket, sys
path=sys.argv[1]
s=socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(path)
buf=b""
while True:
    data=s.recv(4096)
    if not data:
        break
    buf += data
    while b"\n" in buf:
        line, buf = buf.split(b"\n", 1)
        sys.stdout.buffer.write(line+b"\n")
        sys.stdout.buffer.flush()
PY
  fi
}

while true; do
  if [ ! -S "$SOCK" ]; then
    sleep 2
    if [ -d "${XDG_RUNTIME_DIR}/hypr" ]; then
      HYPRLAND_INSTANCE_SIGNATURE=$(ls "${XDG_RUNTIME_DIR}/hypr/" 2>/dev/null | head -1 || true)
      export HYPRLAND_INSTANCE_SIGNATURE
      SOCK="${XDG_RUNTIME_DIR}/hypr/${HYPRLAND_INSTANCE_SIGNATURE}/.socket2.sock"
    fi
    continue
  fi
  listen | while IFS= read -r line; do
    case "$line" in
      "focusedmon>>${BOTTOM},"*|"focusedmonv2>>${BOTTOM},"*|"focusedmon>>${BOTTOM}"|"focusedmonv2>>${BOTTOM}")
        focus_top
        ;;
      "openlayer>>omarchy-menu"|"openlayer>>omarchy-keyboard-panel")
        # If a menu/panel still landed on DP-1 (race), close it and
        # reopen after focus is back on the top screen.
        sleep 0.12
        if hyprctl layers 2>/dev/null | awk -v b="$BOTTOM" '
          /^Monitor / { mon=$2; sub(/:$/, "", mon) }
          /namespace: omarchy-menu/ && mon==b { found=1 }
          /namespace: omarchy-keyboard-panel,/ && mon==b { found=1 }
          END { exit found ? 0 : 1 }
        '; then
          focus_top
          if echo "$line" | grep -q omarchy-menu; then
            timeout 5 omarchy-menu close >/dev/null 2>&1 || true
            timeout 5 omarchy-menu summon root >/dev/null 2>&1 || true
          fi
        fi
        ;;
    esac
  done || true
  sleep 1
done
