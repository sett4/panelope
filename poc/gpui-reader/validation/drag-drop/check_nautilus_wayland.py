#!/usr/bin/python3
import os
from pathlib import Path
import subprocess,time,sys
from gi.repository import Gio,GLib
assert len(sys.argv) == 4
root=Path(sys.argv[3]); root.mkdir(parents=True, exist_ok=True)
assert os.environ['WAYLAND_DISPLAY']=='panelope-drop-test'
assert 'DISPLAY' not in os.environ
bus=Gio.bus_get_sync(Gio.BusType.SESSION,None)
def call(dest,path,iface,method,signature=None,*values):
    return bus.call_sync(dest,path,iface,method,GLib.Variant(signature,values) if signature else None,None,Gio.DBusCallFlags.NONE,5000,None).unpack()
remote='org.gnome.Mutter.RemoteDesktop'
session=call(remote,'/org/gnome/Mutter/RemoteDesktop',remote,'CreateSession')[0]
iface=remote+'.Session'
call(remote,session,iface,'Start')
def key(code,pressed):
    call(remote,session,iface,'NotifyKeyboardKeycode','(ub)',code,pressed)
def clickkey(code):
    key(code,True); key(code,False)
def tile(code):
    key(125,True); clickkey(code); key(125,False); time.sleep(1)
def rel(dx,dy):
    call(remote,session,iface,'NotifyPointerMotionRelative','(dd)',float(dx),float(dy));time.sleep(.12)
def abspos(x,y):
    rel(-5000,-5000); rel(x,y)
def drag(sx,sy,tx,ty):
    abspos(sx,sy)
    call(remote,session,iface,'NotifyPointerButton','(ib)',272,True)
    time.sleep(.3)
    for i in range(10): rel((tx-sx)/10,(ty-sy)/10)
    time.sleep(.5)
    call(remote,session,iface,'NotifyPointerButton','(ib)',272,False)
    time.sleep(1)
env=dict(os.environ,WAYLAND_DEBUG='1',PANELOPE_TRACE='1',VK_ICD_FILENAMES='/usr/share/vulkan/icd.d/lvp_icd.json',GDK_BACKEND='wayland',GSETTINGS_BACKEND='dconf')
initial=str(Path(sys.argv[2]).resolve())
subprocess.run(['gsettings','set','org.gnome.nautilus.preferences','default-folder-viewer','list-view'],env=env,check=True)
app_log=root/'reader.log'; source_log=root/'nautilus.log'
with app_log.open('w') as a, source_log.open('w') as n:
    app=subprocess.Popen([sys.argv[1],initial],env=env,stdout=a,stderr=a)
    nautilus=None
    try:
        for _ in range(80):
            if 'tree_scan_done' in app_log.read_text():break
            time.sleep(.1)
        clickkey(1);time.sleep(.5);tile(105)
        nautilus=subprocess.Popen(['/usr/bin/nautilus','--new-window',initial+'/01 Manga'],env=env,stdout=n,stderr=n)
        time.sleep(5)
        tile(106)
        time.sleep(1)
        for row in [195,247,143]:
            drag(1350,row,600,450)
        lines=app_log.read_text().splitlines()
        expected=[f"external_drop path={initial}/01 Manga/{name} count=1" for name in ("Volume 2.cbz","Volume 10.pdf","Images")]
        for line in expected:
            assert line in lines, line
        assert sum("Displayed pages: [1]" in line for line in lines) >= 3
        print("PASS CBZ, PDF, image folder",flush=True)
    finally:
        if nautilus:
            nautilus.terminate();nautilus.wait(timeout=3)
        app.terminate();app.wait(timeout=3)
        call(remote,session,iface,'Stop')
