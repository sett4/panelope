#!/usr/bin/python3
"""External GTK4 drag source: drag real file:// URI-list payloads."""
import sys
from pathlib import Path

import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gdk, GLib

paths = [Path(path).resolve() for path in sys.argv[1:]]
assert paths and all(path.exists() for path in paths)
app = Gtk.Application(application_id="local.panelope.DragSource")

def activate(app):
    window = Gtk.ApplicationWindow(application=app, title="Panelope DnD Source")
    window.set_default_size(350, 300)
    rows = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
    for path in paths:
        row = Gtk.Button(label=path.name)
        row.set_vexpand(True)
        drag = Gtk.DragSource(actions=Gdk.DragAction.COPY)
        def prepare(_drag, _x, _y, path=path):
            print("prepare", path, flush=True)
            files = GLib.Bytes.new((path.as_uri() + "\r\n").encode())
            return Gdk.ContentProvider.new_for_bytes("text/uri-list", files)
        drag.connect("prepare", prepare)
        row.add_controller(drag)
        rows.append(row)
    window.set_child(rows)
    window.present()

app.connect("activate", activate)
app.run([])
