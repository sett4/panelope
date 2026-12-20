import ctypes as c, os, re, subprocess, time, sys, shutil, io, zipfile
from PIL import Image, ImageDraw, ImageFont
from pathlib import Path

root = Path(sys.argv[1]).resolve()
root.mkdir(parents=True, exist_ok=True)
binary = Path(__file__).resolve().parents[2] / 'target/release/panelope-poc'
assert os.environ.get('DISPLAY') == ':104', 'Use the dedicated Xvfb display :104'
font = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf', 150)
small = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf', 32)
folder = root / 'Images'
folder.mkdir(exist_ok=True)
with zipfile.ZipFile(root / '300-pages.cbz','w',zipfile.ZIP_STORED) as archive:
    for index in range(1,301):
        image = Image.new('RGB',(800,1200),(220+(index%3)*10,232-(index%5)*5,244))
        draw = ImageDraw.Draw(image)
        draw.rectangle((20,20,780,1180),outline='#31343d',width=9)
        draw.text((400,560),str(index),font=font,fill='#202630',anchor='mm')
        draw.text((400,730),'THUMBNAIL TEST',font=small,fill='#202630',anchor='mm')
        data = io.BytesIO()
        image.save(data,format='JPEG',quality=85)
        contents = data.getvalue()
        archive.writestr(f'p{index}.jpg',contents)
        if index <= 12:
            (folder / f'p{index}.jpg').write_bytes(contents)
shutil.copyfile(Path(__file__).resolve().parents[1] / 'pdf/mixed.pdf',root / 'mixed.pdf')
env = os.environ.copy(); env["PANELOPE_TRACE"]="1"
env['VK_ICD_FILENAMES'] = '/usr/share/vulkan/icd.d/lvp_icd.json'
env.pop('WAYLAND_DISPLAY', None)
env.pop('WAYLAND_SOCKET', None)
x = c.CDLL('libX11.so.6')
t = c.CDLL('libXtst.so.6')
x.XOpenDisplay.restype = c.c_void_p
display = x.XOpenDisplay(None)
assert display
x.XFlush.argtypes = [c.c_void_p]
t.XTestFakeMotionEvent.argtypes = [c.c_void_p,c.c_int,c.c_int,c.c_int,c.c_ulong]
t.XTestFakeButtonEvent.argtypes = [c.c_void_p,c.c_uint,c.c_int,c.c_ulong]
def target():
    tree = subprocess.check_output(['xwininfo','-root','-tree'],text=True)
    match = re.search(r'(0x[0-9a-f]+) "Panelope GPUI PoC"', tree)
    return match[1] if match else None
def check_target(wid):
    assert target() == wid, 'PoC window missing, no input sent'
def snapshot(wid, name):
    check_target(wid)
    subprocess.run(['ffmpeg','-nostdin','-hide_banner','-loglevel','error','-y','-f','x11grab','-window_id',wid,'-i',os.environ['DISPLAY'],'-frames:v','1','-vf','scale=1120:820',str(root/name)],check=True)
def click(wid, a, b):
    check_target(wid)
    info = subprocess.check_output(['xwininfo','-id',wid],text=True)
    def param(name):
        return int(re.search(rf'{name}:\s*(-?\d+)',info)[1])
    x0=param('Absolute upper-left X')
    y0=param('Absolute upper-left Y')
    width=param('Width')
    height=param('Height')
    t.XTestFakeMotionEvent(display,-1,x0+int(a*width/1120),y0+int(b*height/820),0)
    t.XTestFakeButtonEvent(display,1,1,0)
    t.XTestFakeButtonEvent(display,1,0,0)
    x.XFlush(display)
    time.sleep(0.8)


def wait_for(log, predicate, timeout=10):
    start=time.monotonic()
    while time.monotonic()-start<timeout:
        if predicate(log.read_text()): return
        time.sleep(.1)
    raise RuntimeError(log.read_text())

log=root/'thumb.log'
with log.open('w') as f:
    proc=subprocess.Popen([str(binary),str(root/'300-pages.cbz')],env=env,stdout=f,stderr=f)
    try:
        wait_for(log,lambda text:'Displayed pages: [1]' in text)
        wid=target()
        assert wid
        snapshot(wid,'before.png')
        click(wid, 111, 26)
        wait_for(log,lambda text:text.count('thumb_ready') >= 6)
        time.sleep(1)
        snapshot(wid,'initial.png')
        assert 'thumb_range epoch=1 pages=0..10' in log.read_text()
        assert len(re.findall(r'^thumb_ready ', log.read_text(), re.M)) == 10
        info=subprocess.check_output(['xwininfo','-id',wid],text=True)
        def param(name): return int(re.search(rf'{name}:\s*(-?\d+)',info)[1])
        t.XTestFakeMotionEvent(display,-1,param('Absolute upper-left X')+int(1020*param('Width')/1120),param('Absolute upper-left Y')+int(400*param('Height')/820),0)
        for _ in range(25):
            for _ in range(8):
                t.XTestFakeButtonEvent(display,5,1,0)
                t.XTestFakeButtonEvent(display,5,0,0)
            x.XFlush(display)
            time.sleep(.4)
        time.sleep(1)
        snapshot(wid,'scroll.png')
        ready=re.findall(r'^thumb_ready .*?entries=(\d+) bytes=(\d+)', log.read_text(), re.M)
        assert len(ready)>64 and max(int(n) for n,_ in ready)==64
        assert max(int(n) for _,n in ready) <= 64 * 128 * 128 * 4
        click(wid, 949, 330)
        wait_for(log,lambda text:'Displayed pages: [211]' in text)
        snapshot(wid,'selected.png')
        click(wid, 95, 242)
        wait_for(log,lambda text:'thumb_ready epoch=2 page=1' in text)
        snapshot(wid,'pdf.png')
        click(wid, 87, 184)
        click(wid, 82, 116)
        wait_for(log,lambda text:'thumb_ready epoch=3 page=1' in text)
        snapshot(wid,'folder.png')
        click(wid,111,26)
        snapshot(wid,'hidden.png')
        assert 'thumb_error' not in log.read_text()
        print(f'PASS: {len(ready)} thumbnail ready events; cap {max(int(n) for n,_ in ready)}, peak bytes {max(int(n) for _,n in ready)}',flush=True)
    finally:
        proc.terminate()
        try: proc.wait(timeout=3)
        except subprocess.TimeoutExpired: proc.kill(); proc.wait()
