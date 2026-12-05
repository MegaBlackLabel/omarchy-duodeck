#!/bin/bash
set -euo pipefail

LOG="${HOME}/.duo-lowerdeck.log"
exec >>"$LOG" 2>&1

ts() { date '+%Y-%m-%dT%H:%M:%S%z'; }
log() { echo "$(ts) $*"; }

log "duo-lowerdeck start pid=$$"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
if [ -z "${HYPRLAND_INSTANCE_SIGNATURE:-}" ] && [ -d "${XDG_RUNTIME_DIR}/hypr" ]; then
  HYPRLAND_INSTANCE_SIGNATURE=$(ls "${XDG_RUNTIME_DIR}/hypr/" | head -1 || true)
  export HYPRLAND_INSTANCE_SIGNATURE
fi
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}"
export DBUS_SESSION_BUS_ADDRESS="${DBUS_SESSION_BUS_ADDRESS:-unix:path=${XDG_RUNTIME_DIR}/bus}"

log "env XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-} HYPRLAND_INSTANCE_SIGNATURE=${HYPRLAND_INSTANCE_SIGNATURE:-} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-} PATH=${PATH:-}"

wait_for_dp1() {
  local i
  for i in $(seq 1 40); do
    if hyprctl monitors 2>/dev/null | grep -q '^Monitor DP-1'; then
      log "DP-1 is available"
      return 0
    fi
    sleep 0.5
  done
  log "timeout waiting for DP-1"
  hyprctl monitors || true
  return 1
}

wait_for_lowerdeck_on_dp1() {
  local i line
  for i in $(seq 1 25); do
    line=$(hyprctl layers 2>/dev/null | awk '
      /^Monitor / { mon=$2; sub(/:$/, "", mon) }
      /namespace: lowerdeck/ && mon == "DP-1" { print; found=1; exit }
      END { exit found ? 0 : 1 }
    ' || true)
    if [ -n "$line" ]; then
      log "lowerdeck layer on DP-1: $line"
      return 0
    fi
    sleep 0.2
  done
  log "timeout waiting for lowerdeck on DP-1"
  hyprctl layers || true
  return 1
}

wait_for_dp1

# Prefer the persistent user unit (Restart=always). Fall back to systemd-run.
UNIT_SRC="${HOME}/.config/systemd/user/lowerdeck.service"
if [ -f "$UNIT_SRC" ]; then
  systemctl --user stop duo-wvkbd.service lowerdeck-test.service 2>/dev/null || true
  # Stop a leftover transient systemd-run unit if it is not our file-backed one.
  if systemctl --user show lowerdeck.service -p FragmentPath --value 2>/dev/null | grep -q '/run/user/'; then
    systemctl --user stop lowerdeck.service 2>/dev/null || true
    sleep 0.3
  fi
  systemctl --user daemon-reload || true
  if systemctl --user start lowerdeck.service; then
    log "started lowerdeck.service (Restart=always)"
  else
    log "systemctl start lowerdeck.service failed; falling back to systemd-run"
    systemctl --user stop lowerdeck.service 2>/dev/null || true
    systemd-run --user --unit=lowerdeck --collect --property=Restart=always --property=RestartSec=1 \
      -E WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}" \
      -E RUST_LOG=info,zbus=warn,tracing=warn \
      bash -c 'exec "$HOME/.local/bin/lowerdeck" >> "$HOME/lowerdeck.log" 2>&1' \
      && log "started lowerdeck via systemd-run unit=lowerdeck" \
      || { log "systemd-run failed; falling back to setsid"; setsid --fork bash -c 'exec "$HOME/.local/bin/lowerdeck" >> "$HOME/lowerdeck.log" 2>&1'; }
  fi
else
  systemctl --user stop duo-wvkbd.service lowerdeck-test.service lowerdeck.service || true
  systemctl --user reset-failed duo-wvkbd.service lowerdeck-test.service lowerdeck.service || true
  if systemd-run --user --unit=lowerdeck --collect --property=Restart=always --property=RestartSec=1 \
    -E WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}" \
    -E RUST_LOG=info,zbus=warn,tracing=warn \
    bash -c 'exec "$HOME/.local/bin/lowerdeck" >> "$HOME/lowerdeck.log" 2>&1'; then
    log "started lowerdeck via systemd-run unit=lowerdeck (no unit file yet)"
  else
    log "systemd-run failed; falling back to setsid"
    setsid --fork bash -c 'exec "$HOME/.local/bin/lowerdeck" >> "$HOME/lowerdeck.log" 2>&1'
  fi
fi

if ! wait_for_lowerdeck_on_dp1; then
  log "continuing after lowerdeck DP-1 wait failure"
fi

hyprctl dispatch 'hl.dsp.focus({ monitor = "DSI-1" })' || true

# Ensure the watchdog timer is running if installed.
if [ -f "${HOME}/.config/systemd/user/lowerdeck-watchdog.timer" ]; then
  systemctl --user daemon-reload || true
  systemctl --user start lowerdeck-watchdog.timer || true
fi
if [ -f "${HOME}/.config/systemd/user/duo-pin-dsi1.service" ]; then
  systemctl --user start duo-pin-dsi1.service || true
fi

log "duo-lowerdeck done"
