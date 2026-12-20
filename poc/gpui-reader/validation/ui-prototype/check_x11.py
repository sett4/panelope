#!/usr/bin/env python3
"""Exercise the GPUI UI prototype on a disposable X11 server."""
import argparse
import os
from pathlib import Path
import subprocess
import time
from PIL import Image
from Xlib import X, Xatom, XK, display
from Xlib.ext import xtest

parser = argparse.ArgumentParser()
parser.add_argument("--display", default=":107")
parser.add_argument("--binary", type=Path, required=True)
parser.add_argument("--book", type=Path, required=True)
parser.add_argument("--out", type=Path, required=True)
args = parser.parse_args()
assert args.display.startswith(":") and args.display[1:].isdigit() and int(args.display[1:]) >= 100
args.out.mkdir(parents=True, exist_ok=True)

d = display.Display(args.display)
root = d.screen().root
root.change_attributes(event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
state_atom = d.intern_atom("_NET_WM_STATE")
fullscreen = d.intern_atom("_NET_WM_STATE_FULLSCREEN")
focused = d.intern_atom("_NET_WM_STATE_FOCUSED")
root.change_property(d.intern_atom("_NET_SUPPORTED"), Xatom.ATOM, 32, [state_atom, fullscreen, focused])
d.sync()
restore = {}

def geometry(w):
    g = w.get_geometry()
    return (g.x, g.y, g.width, g.height)

def events():
    while d.pending_events():
        e = d.next_event()
        if e.type == X.MapRequest:
            e.window.map()
            e.window.change_property(state_atom, Xatom.ATOM, 32, [focused])
            e.window.set_input_focus(X.RevertToParent, X.CurrentTime)
        elif e.type == X.ConfigureRequest:
            values = {name: getattr(e, name) for bit, name in [
                (X.CWX, "x"), (X.CWY, "y"), (X.CWWidth, "width"),
                (X.CWHeight, "height"), (X.CWBorderWidth, "border_width"),
                (X.CWStackMode, "stack_mode")] if e.value_mask & bit}
            e.window.configure(**values)
        elif e.type == X.ClientMessage and e.client_type == state_atom:
            action, first, second, *_ = e.data[1]
            if fullscreen not in (first, second):
                continue
            w = e.window
            enable = action == 1 or (action == 2 and w.id not in restore)
            if enable and w.id not in restore:
                restore[w.id] = geometry(w)
                w.change_property(state_atom, Xatom.ATOM, 32, [focused, fullscreen])
                w.configure(x=0, y=0, width=d.screen().width_in_pixels,
                            height=d.screen().height_in_pixels)
            elif not enable and w.id in restore:
                x, y, width, height = restore.pop(w.id)
                w.change_property(state_atom, Xatom.ATOM, 32, [focused])
                w.configure(x=x, y=y, width=width, height=height)
            print(f"EWMH request action={action}, fullscreen={enable}", flush=True)
    d.flush()

def wait(predicate, label, timeout=15):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        events()
        result = predicate()
        if result:
            return result
        time.sleep(.05)
    raise RuntimeError(f"Timed out: {label}")

def settle(seconds=.6):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        events()
        time.sleep(.05)

def find_window():
    for w in root.query_tree().children:
        if w.get_wm_name() == "Panelope GPUI PoC" and w.get_attributes().map_state == X.IsViewable:
            return w

def key(w, symbol):
    w.set_input_focus(X.RevertToParent, X.CurrentTime)
    code = d.keysym_to_keycode(XK.string_to_keysym(symbol))
    xtest.fake_input(d, X.KeyPress, code)
    xtest.fake_input(d, X.KeyRelease, code)
    d.sync()

def capture(w, name):
    settle(.4)
    _, _, width, height = geometry(w)
    raw = w.get_image(0, 0, width, height, X.ZPixmap, 0xffffffff)
    img = Image.frombytes("RGB", (width, height), raw.data, "raw", "BGRX")
    img.save(args.out / f"{name}.png")
    print(name, geometry(w), flush=True)
    if name in ("normal", "fullscreen-controls", "restored"):
        # The demo page has a bright paper background. Its last row must fit
        # above the bottom toolbar, including after fullscreen is revealed.
        x = int(width * .70)
        page_rows = [y for y in range(height) if min(img.getpixel((x,y))) > 150]
        assert page_rows and max(page_rows) <= height - 41, (name, max(page_rows, default=-1), height)
        print(f"{name}: last bright page row={max(page_rows)}, toolbar begins={height-40}", flush=True)
    if name == "fullscreen-controls":
        # Both 2:3 demo pages must shrink to the available height. Checking the
        # displayed width distinguishes true fitting from simply clipping them.
        page_columns = [x for x in range(width) if min(img.getpixel((x,41))) > 150]
        expected = 2 * (height - 80) * 2 / 3 + 8
        assert page_columns and abs((max(page_columns) - min(page_columns) + 1) - expected) < 4, (name, expected, page_columns[:1], page_columns[-1:])

def move(w,x,y):
    a,b,_,_=geometry(w)
    xtest.fake_input(d,X.MotionNotify,x=a+x,y=b+y)
    d.sync()
    settle(.15)

def click(w,x,y):
    move(w,x,y)
    xtest.fake_input(d,X.ButtonPress,1)
    xtest.fake_input(d,X.ButtonRelease,1)
    d.sync()
    settle(.4)

def drag(w,x,y,to):
    move(w,x,y)
    xtest.fake_input(d,X.ButtonPress,1)
    d.sync()
    for pos in range(x,to,10): move(w,pos,y)
    move(w,to,y)
    xtest.fake_input(d,X.ButtonRelease,1)
    d.sync()
    settle(.5)

env=os.environ.copy();env.update(DISPLAY=args.display,PANELOPE_UI_PROTOTYPE="1",PANELOPE_TRACE="1",VK_ICD_FILENAMES="/usr/share/vulkan/icd.d/lvp_icd.json",GPUI_X11_SCALE_FACTOR="1")
env.pop("WAYLAND_DISPLAY",None);env.pop("WAYLAND_SOCKET",None)
log=args.out/"x11.log"
with log.open("w") as stream:
    proc=subprocess.Popen([str(args.binary.resolve()),str(args.book.resolve())],env=env,stdout=stream,stderr=stream)
    try:
        w=wait(find_window,"window")
        wait(lambda:"Displayed pages: [1]" in log.read_text(),"first page")
        capture(w,"normal")
        click(w,1015,20)
        key(w,"space")
        capture(w,"spread")
        click(w,24,65)
        capture(w,"collapsed")
        click(w,24,65)
        drag(w,290,300,390)
        capture(w,"resized")
        click(w,24,105)
        capture(w,"pages")
        click(w,24,145)
        capture(w,"history")
        click(w,24,65)
        click(w,155,199)
        wait(lambda: "Displayed pages: [1]" in log.read_text().rsplit("request id=",1)[-1], "second book")
        capture(w,"second-book")
        click(w,987,20)
        click(w,24,185)
        capture(w,"bookmarks")
        click(w,24,65)
        click(w,700,800)
        capture(w,"seek")
        before=geometry(w)
        key(w,"F11")
        wait(lambda:geometry(w)[2:]==(d.screen().width_in_pixels,d.screen().height_in_pixels),"fullscreen")
        move(w,500,300)
        capture(w,"fullscreen")
        move(w,500,10)
        capture(w,"fullscreen-controls")
        key(w,"Escape")
        wait(lambda:geometry(w)==before,"restored")
        capture(w,"restored")
    finally:
        proc.terminate()
        proc.wait(timeout=10)
