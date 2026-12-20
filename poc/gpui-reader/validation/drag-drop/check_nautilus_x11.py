#!/usr/bin/python3
"""Drive separate GTK source to GPUI destination on dedicated Xvfb."""
import ctypes as c
import os
import re
import subprocess
import sys
import time
from pathlib import Path

assert os.environ.get('DISPLAY') == ':108', 'Dedicated Xvfb only'
binary, out, initial, *files = sys.argv[1:]
assert len(files) == 3
output = Path(out)
output.mkdir(parents=True, exist_ok=True)
x = c.CDLL('libX11.so.6')
t = c.CDLL('libXtst.so.6')
x.XOpenDisplay.restype = c.c_void_p
display = x.XOpenDisplay(None)
assert display
x.XInternAtom.argtypes = [c.c_void_p,c.c_char_p,c.c_int]
x.XInternAtom.restype = c.c_ulong
x.XGetSelectionOwner.argtypes = [c.c_void_p,c.c_ulong]
x.XGetSelectionOwner.restype = c.c_ulong
x.XFlush.argtypes = [c.c_void_p]
x.XMoveResizeWindow.argtypes = [c.c_void_p,c.c_ulong,c.c_int,c.c_int,c.c_uint,c.c_uint]
t.XTestFakeMotionEvent.argtypes = [c.c_void_p,c.c_int,c.c_int,c.c_int,c.c_ulong]
t.XTestFakeButtonEvent.argtypes = [c.c_void_p,c.c_uint,c.c_int,c.c_ulong]

def window(title):
    for _ in range(100):
        tree = subprocess.check_output(['xwininfo','-root','-tree'], text=True)
        match = re.search(r'(0x[0-9a-f]+) "' + re.escape(title) + '"', tree)
        if match:
            return int(match[1], 16)
        time.sleep(.1)
    raise RuntimeError(title + ' missing')

def move(wid, ox, oy, width, height):
    x.XMoveResizeWindow(display, wid, ox, oy, width, height)
    x.XFlush(display)
    time.sleep(0.3)

def motion(sx, sy):
    t.XTestFakeMotionEvent(display, -1, sx, sy, 0)
    x.XFlush(display)
    time.sleep(.12)

def drag(row):
    motion(1460, row)
    t.XTestFakeButtonEvent(display,1,1,0)
    x.XFlush(display)
    time.sleep(.3)
    for index in range(1,12):
        motion(1460-int(760*index/11),row+int((400-row)*index/11))
    time.sleep(.6)
    owner = x.XGetSelectionOwner(display,x.XInternAtom(display,b"XdndSelection",0))
    print("XDND owner",hex(owner),flush=True)
    if owner:
        print(subprocess.run(["xprop","-id",hex(owner),"XdndTypeList"],capture_output=True,text=True).stdout,flush=True)
    subprocess.run(["ffmpeg","-nostdin","-hide_banner","-loglevel","error","-y","-f","x11grab","-video_size","2000x1000","-i",":108","-frames:v","1",str(output/"mid-drag.png")],check=True)
    t.XTestFakeButtonEvent(display,1,0,0)
    x.XFlush(display)

def capture(wid, dest):
    subprocess.run(['ffmpeg','-nostdin','-hide_banner','-loglevel','error','-y','-f','x11grab','-window_id',hex(wid),'-i',':108','-frames:v','1',str(dest)],check=True)

def wait_log(path, predicate):
    for _ in range(120):
        data = path.read_text()
        if predicate(data):
            return
        time.sleep(.1)
    raise RuntimeError('Not observed: ' + path.read_text())

env = os.environ.copy()
env.pop('WAYLAND_DISPLAY', None)
env.pop('WAYLAND_SOCKET', None)
env['GDK_BACKEND'] = 'x11'
env['PANELOPE_TRACE'] = '1'
env['VK_ICD_FILENAMES'] = '/usr/share/vulkan/icd.d/lvp_icd.json'
log_path = output/'x11.log'
with log_path.open('w') as log, (output/'source.log').open('w') as source_log:
    app = subprocess.Popen([binary,initial], env=env, stdout=log, stderr=log)
    source = subprocess.Popen(['/usr/bin/nautilus','--new-window',str(Path(files[0]).parent)], env=env, stdout=source_log, stderr=source_log)
    try:
        reader_wid = window('Panelope GPUI PoC')
        source_wid = window('01 Manga')
        move(reader_wid,0,0,1120,820)
        move(source_wid,1170,0,800,800)
        wait_log(log_path, lambda data: 'tree_scan_done' in data)
        time.sleep(1)
        subprocess.run(["ffmpeg","-nostdin","-hide_banner","-loglevel","error","-y","-f","x11grab","-video_size","2000x1000","-i",":108","-frames:v","1",str(output/"desktop.png")],check=True)
        time.sleep(1)
        for index,(row,path) in enumerate(zip([170,223,118],files)):
            old = log_path.read_text().count('Displayed pages: [1]')
            drag(row)
            wait_log(log_path, lambda data: f'external_drop path={Path(path).resolve()} count=1' in data and data.count('Displayed pages: [1]')>old)
            time.sleep(.5)
            capture(reader_wid,output/f'drop-{index+1}.png')
            print('PASS',path,flush=True)
    finally:
        for proc in (source,app):
            proc.terminate()
            try: proc.wait(timeout=3)
            except subprocess.TimeoutExpired: proc.kill(); proc.wait()
