#!/usr/bin/env bash
set -euo pipefail
binary=$(realpath "${1:?pass the release binary}")
script=$(realpath "$(dirname "$0")/gpu.py")
private=$(mktemp -d)
trap 'rm -rf "$private"' EXIT
export HOME=$private XDG_RUNTIME_DIR=$private/runtime
mkdir -m700 "$XDG_RUNTIME_DIR"
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS XDG_{CONFIG,DATA,CACHE,STATE}_HOME
unset PIPEWIRE_REMOTE PIPEWIRE_RUNTIME_DIR
export GSETTINGS_BACKEND=memory NO_AT_BRIDGE=1
dbus-run-session -- bash -eu -c '
    children=()
    cleanup() {
        kill "${children[@]}" 2>/dev/null || true
        wait
    }
    trap cleanup EXIT
    case "${GPU_WORKLOAD:-standard}" in
        burst|paced|formats|zoom|thumbnails)
            pipewire >"$HOME/pipewire.log" 2>&1 &
            children+=("$!")
            wireplumber -p policy >"$HOME/policy.log" 2>&1 &
            children+=("$!")
            ;;
    esac
    gnome-shell --headless --wayland --wayland-display=bench \
        --virtual-monitor=1920x1200 >"$HOME/shell.log" 2>&1 &
    children+=("$!")
    export WAYLAND_DISPLAY=bench
    sleep 5
    python3 -u "$@"
' bash "$script" "$binary" "${@:2}"
