#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 3 ]]; then
    echo "Usage: $0 /absolute/path/to/panelope-poc /absolute/path/to/fixture.pdf /absolute/path/to/output"
    exit 2
fi
script_dir=$(cd "$(dirname "$0")" && pwd)
private=$(mktemp -d)
trap 'rm -rf "$private"' EXIT
mkdir -p "$private"/{runtime,home,config,data,cache}
chmod 700 "$private/runtime"
binary=$(realpath "$1")
pdf=$(realpath "$2")
mkdir -p "$3"
out=$(realpath "$3")

env -u DISPLAY -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DBUS_SESSION_BUS_ADDRESS \
    HOME="$private/home" XDG_RUNTIME_DIR="$private/runtime" \
    XDG_CONFIG_HOME="$private/config" XDG_DATA_HOME="$private/data" XDG_CACHE_HOME="$private/cache" \
    GSETTINGS_BACKEND=memory NO_AT_BRIDGE=1 \
    timeout 55s dbus-run-session -- bash -c '
        set -e
        gnome-shell --headless --wayland --no-x11 --wayland-display=panelope-display-test \
            --virtual-monitor=2560x1800 >"$4/gnome-shell.log" 2>&1 &
        shell_pid=$!
        trap '\''kill "$shell_pid" 2>/dev/null || true'\'' EXIT
        for i in {1..60}; do
            test -S "$XDG_RUNTIME_DIR/panelope-display-test" && break
            sleep .2
        done
        sleep 4
        export WAYLAND_DISPLAY=panelope-display-test
        python3 "$1" --binary "$2" --pdf "$3" --out "$4"
    ' bash "$script_dir/check_wayland.py" "$binary" "$pdf" "$out"
