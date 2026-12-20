#!/bin/bash
set -euo pipefail
if [[ $# != 3 ]]; then
    echo "Usage: $0 /absolute/path/to/binary /absolute/path/to/Library /absolute/path/to/evidence"
    exit 2
fi
script=$(realpath "$(dirname "$0")/check_nautilus_wayland.py")
binary=$(realpath "$1"); library=$(realpath "$2")
mkdir -p "$3"; output=$(realpath "$3")
private=$(mktemp -d)
mkdir -p "$private"/{runtime,home,config,data,cache,state}
chmod 700 "$private/runtime"
env -u DISPLAY -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DBUS_SESSION_BUS_ADDRESS \
    HOME="$private/home" XDG_RUNTIME_DIR="$private/runtime" \
    XDG_CONFIG_HOME="$private/config" XDG_DATA_HOME="$private/data" \
    XDG_CACHE_HOME="$private/cache" XDG_STATE_HOME="$private/state" \
    GSETTINGS_BACKEND=memory NO_AT_BRIDGE=1 XDG_SESSION_TYPE=wayland \
    timeout 60s dbus-run-session -- bash -c '
        set -e
        gnome-shell --headless --wayland --no-x11 --wayland-display=panelope-drop-test \
            --virtual-monitor=2000x1000 >"$4/gnome-shell.log" 2>&1 &
        shell_pid=$!
        trap "kill $shell_pid 2>/dev/null || true" EXIT
        for i in {1..60}; do
            test -S "$XDG_RUNTIME_DIR/panelope-drop-test" && break
            sleep .2
        done
        sleep 4
        export WAYLAND_DISPLAY=panelope-drop-test
        /usr/bin/python3 "$1" "$2" "$3" "$4"
    ' bash "$script" "$binary" "$library" "$output"
