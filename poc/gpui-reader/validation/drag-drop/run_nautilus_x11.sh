#!/bin/bash
set -euo pipefail
if [[ $# != 3 ]]; then
    echo "Usage: $0 /absolute/path/to/binary /absolute/path/to/Library /absolute/path/to/evidence"
    exit 2
fi
script=$(realpath "$(dirname "$0")/check_nautilus_x11.py")
binary=$(realpath "$1"); library=$(realpath "$2")
mkdir -p "$3"; output=$(realpath "$3")
private=$(mktemp -d)
mkdir -p "$private"/{runtime,home,config,data,cache,state}
chmod 700 "$private/runtime"
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DBUS_SESSION_BUS_ADDRESS \
    DISPLAY=:108 HOME="$private/home" XDG_RUNTIME_DIR="$private/runtime" \
    XDG_CONFIG_HOME="$private/config" XDG_DATA_HOME="$private/data" \
    XDG_CACHE_HOME="$private/cache" XDG_STATE_HOME="$private/state" \
    XDG_SESSION_TYPE=x11 NO_AT_BRIDGE=1 \
    dbus-run-session -- bash -c '
        set -eu
        Xvfb :108 -screen 0 2000x1000x24 -nolisten tcp -ac >"$4/xvfb.log" 2>&1 &
        pid=$!
        trap "kill $pid 2>/dev/null || true" EXIT
        sleep 1
        gsettings set org.gnome.nautilus.preferences default-folder-viewer list-view
        /usr/bin/python3 "$1" "$2" "$4" "$3" "$3/01 Manga/Volume 2.cbz" "$3/01 Manga/Volume 10.pdf" "$3/01 Manga/Images"
    ' bash "$script" "$binary" "$library" "$output"
