"""X11 integration test. Only run inside a fresh Xvfb display."""
import ctypes as c
from time import sleep
import subprocess as sp
import os
assert os.environ.get('ATELIER_DOCK_TEST')=='1'
X=c.CDLL('libX11.so.6')
T=c.CDLL('libXtst.so.6')
X.XOpenDisplay.restype=c.c_void_p
d=c.c_void_p(X.XOpenDisplay(None))
root=X.XDefaultRootWindow(d)
def windows():
    result=[]
    children=c.POINTER(c.c_ulong)()
    count=c.c_uint()
    parent=c.c_ulong()
    r=c.c_ulong()
    X.XQueryTree(d,root,c.byref(r),c.byref(parent),c.byref(children),c.byref(count))
    for i in range(count.value):
        attrs=[c.c_ulong()]+[c.c_int() for _ in range(6)]
        X.XGetGeometry(d,children[i],*[c.byref(v) for v in attrs])
        if attrs[3].value>100:result.append((children[i],attrs[3].value))
    X.XFree(children)
    return result
def wait():
    X.XSync(d,0);sleep(.14)
def move(x,y):
    T.XTestFakeMotionEvent(d,-1,int(x),int(y),0);wait()
def click(x,y):
    move(x,y)
    for pressed in (1,0):
        T.XTestFakeButtonEvent(d,1,pressed,0);wait()
def drag(x,y,a,b,button=1):
    move(x,y)
    T.XTestFakeButtonEvent(d,button,1,0);wait()
    for i in range(1,11):move(x+(a-x)*i/10,y+(b-y)*i/10)
    shot('motion')
    T.XTestFakeButtonEvent(d,button,0,0);wait()
def shot(name):
    sleep(.6)
    sp.run(['magick','import','-window','root','-resize','780',f'/tmp/panel-{name}.png'],check=True)
for _ in range(100):
    main=next((i for i,n in windows() if n>900),None)
    if main:break
    sleep(.15)
assert main,windows()
sleep(3)
shot('before')
print('main',main,windows(),flush=True)
if os.getenv("ATELIER_REFS_TEST"):
    import json
    from pathlib import Path
    def key(sym,ctrl=False):
        mod=X.XKeysymToKeycode(d,0xffe3)
        if ctrl:T.XTestFakeKeyEvent(d,mod,1,0);wait()
        for down in (1,0):T.XTestFakeKeyEvent(d,X.XKeysymToKeycode(d,sym),down,0);wait()
        if ctrl:T.XTestFakeKeyEvent(d,mod,0,0);wait()
    def saved(name):
        key(ord("s"),True)
        data=json.loads(Path(os.environ["ATELIER_REFS_TEST"],"projet.json").read_text())
        assert name in data["scene"]["jardin"],list(data["scene"]["jardin"])
        assert "$"+name+".score" in data["script"]["partie"]
        assert "_on_"+name+"_picked" in data["script"]["partie"]
    X.XSetInputFocus(d,main,1,0);wait()
    if os.getenv("ATELIER_ART_TEST"):
        click(135,500)
        shot("map")
        click(357,508)
        shot("palette")
        key(0xff1b)
        click(430,503)
        key(0xff54);key(0xff54);key(0xff0d)
        drag(510,267,557,291)
        shot("rect")
        click(430,503)
        key(0xff54);key(0xff54);key(0xff54);key(0xff0d)
        drag(510,267,557,291)
        click(650,267)
        shot("pasted")
        click(132,536)
        shot("hero")
        click(525,505)
        shot("clips")
        click(542,369)
        click(463,456)
        key(ord("s"),True)
        scene=json.loads(Path(os.environ["ATELIER_REFS_TEST"],"projet.json").read_text())["scene"]["crete"]
        print("robots",scene["Terrain"]["tiles"].count("robot"),"images",scene["Hero"]["animation"]["clips"]["repos"]["frames"],flush=True)
        assert scene["Hero"]["animation"]["clips"]["repos"]["frames"]==[["robot",12],["robot",8]]
        assert scene["Terrain"]["tiles"].count("robot")==12
        raise SystemExit
    if os.getenv("ATELIER_PROPERTIES_TEST"):
        folder=Path(os.environ["ATELIER_REFS_TEST"])
        click(132,565)
        click(453,539)
        click(584,539)
        key(ord("s"),True)
        shot("vars")
        p=json.loads((folder/"projet.json").read_text())
        assert p["scene"]["jardin"]["Garde"]["exports"]=={"vitesse":2,"clignote":False}
        click(475,503)
        shot("receiver")
        click(556,572)
        key(ord("s"),True)
        key(0xffc1)
        shot("connected")
        data=json.loads((folder/"projet.json").read_text())
        assert "func _on_Garde_alerte(force):" in data["script"]["partie"]
        assert "validation true" in (folder/"gtk.log").read_text()
        raise SystemExit
    if os.getenv("ATELIER_DIAGNOSTIC_TEST"):
        folder=Path(os.environ["ATELIER_REFS_TEST"])
        click(132,565)
        shot("exports")
        key(0xffc4)
        for _ in range(360):
            log=folder/"compilation.log"
            if log.exists() and ("ROM fixed!" in log.read_text() or "Error " in log.read_text()):break
            sleep(1)
        sleep(3)
        shot("diagnostic")
        print(log.read_text()[-650:],flush=True)
        assert (folder/"diagnostic/diagnostic.gba").stat().st_size>0
        assert not (folder/"jeu/jeu.gba").exists()
        trace=(folder/"gtk.log").read_text()
        assert "Hero.score" in trace and "World_butin" in trace
        import re
        def frame():
            probes=[l for l in (folder/"gtk.log").read_text().splitlines() if l.startswith("probe jardin · trame ")]
            assert probes and "Veilleur" in probes[-1],probes[-3:]
            return int(re.search(r"trame (\d+)",probes[-1]).group(1))
        click(1130,116)
        sleep(1)
        paused=frame()
        sleep(1)
        assert frame()==paused
        click(1165,116)
        click(1165,116)
        sleep(.5)
        assert frame()==paused+2,(paused,frame())
        print("pas à pas",paused,frame(),flush=True)
        raise SystemExit
    if os.getenv("ATELIER_PATROL_TEST"):
        folder=Path(os.environ["ATELIER_REFS_TEST"])
        click(132,533 if os.getenv("ATELIER_ANIMATION_TEST") else 565)
        key(0xffc3)
        for _ in range(360):
            if (folder/"essai/essai.gba").exists():break
            if (folder/"compilation.log").exists() and "Error " in (folder/"compilation.log").read_text():break
            sleep(1)
        sleep(2)
        shot("patrol")
        print((folder/"compilation.log").read_text()[-500:])
        assert (folder/"essai/essai.gba").stat().st_size>0
        raise SystemExit
    if os.getenv("ATELIER_INSTANCE_TEST"):
        click(132,533 if os.getenv("ATELIER_ANIMATION_TEST") else 565)
        click(67,404)
        shot("instances")
        click(80,618)
        for c in "ennemi":key(ord(c))
        click(85,653)
        shot("extracted")
        click(115,469)
        click(67,404)
        shot("insert")
        click(170,477)
        key(0xff54);key(0xff54)
        key(0xff0d)
        click(80,511)
        for c in "alpha":key(ord(c))
        shot("pending")
        click(80,544)
        shot("placed")
        key(ord("s"),True)
        data=json.loads(Path(os.environ["ATELIER_REFS_TEST"],"projet.json").read_text())
        assert data["scene"]["jardin"]["Garde"]["instance"]=="ennemi"
        assert data["scene"]["jardin"]["alpha"]["instance"]=="ennemi"
        raise SystemExit
    click(135,533)
    shot("name")
    click(352,503)
    sleep(.4)
    print(windows(),flush=True)
    dialog=next(i for i,w in windows() if 510<=w<600)
    X.XSetInputFocus(d,dialog,1,0);wait()
    click(116,25)
    key(ord("a"),True)
    for c in "alex":key(ord(c))
    shot("preview")
    click(469,285)
    sleep(.4)
    X.XSetInputFocus(d,main,1,0);wait()
    shot("after")
    saved("alex")
    key(0xffc1)
    shot("valid")
    click(230,404)
    saved("Hero")
    key(0xffc1)
    click(267,404)
    saved("alex")
    click(389,125)
    click(503,180)
    key(0xff57,True)
    key(0xff0d)
    key(ord("z"))
    click(478,125)
    key(0xffc1)
    shot("lint")
    click(132,670)
    shot("jump")
    raise SystemExit
if os.getenv("ATELIER_VIEW_TEST"):
    import json
    from pathlib import Path
    folder=Path(os.environ["ATELIER_VIEW_TEST"])
    click(135,500)
    move(640,244)
    for pressed in (1,0):T.XTestFakeButtonEvent(d,4,pressed,0);wait()
    click(640,244)
    shot("paint")
    key=X.XKeysymToKeycode(d,0xffc3)
    for pressed in (1,0):T.XTestFakeKeyEvent(d,key,pressed,0);wait()
    sleep(1)
    tiles=json.loads((folder/"projet.json").read_text())["scene"]["tour"]["Terrain"]["tiles"]
    print("robot",[i for i,t in enumerate(tiles) if t=="robot"],flush=True)
    for _ in range(360):
        if (folder/"essai/essai.gba").exists():break
        if (folder/"compilation.log").exists() and "Error " in (folder/"compilation.log").read_text():break
        sleep(1)
    sleep(3)
    shot("rom")
    assert (folder/"essai/essai.gba").stat().st_size>0
    assert tiles[339]=="robot"
    raise SystemExit
if os.getenv("ATELIER_SCENE_TEST"):
    if not os.getenv("ATELIER_GRID_TEST"):
        drag(133,567,133,533)
        shot("parent")
        click(230,404)
        shot("undo-parent")
        click(258,534)
        shot("lock")
        click(258,534)
        click(237,534)
        shot("eye")
        click(237,534)
        drag(455,315,495,290)
        shot("move")
        click(202,403)
        shot("copy")
        click(230,404)
        click(230,404)
        drag(432,288,545,342)
        shot("group")
        drag(455,315,477,331)
        shot("moved-group")
        click(230,404)
        move(455,315)
        for pressed in (1,0):T.XTestFakeButtonEvent(d,4,pressed,0);wait()
        shot("zoom")
        drag(455,315,530,303,2)
        shot("pan")
        click(355,165)
        shot("fit")
    click(455,315)
    shift=X.XKeysymToKeycode(d,0xffe1)
    T.XTestFakeKeyEvent(d,shift,1,0);wait()
    click(520,315)
    T.XTestFakeKeyEvent(d,shift,0,0);wait()
    shot("shift")
    click(721,165)
    shot("options")
    for key in (0xff54,0xff54,0xff0d):
        for pressed in (1,0):T.XTestFakeKeyEvent(d,X.XKeysymToKeycode(d,key),pressed,0);wait()
    drag(455,315,488,333)
    shot("grid8")
    raise SystemExit
drag(115,89,1010,330)
shot('swap')
click(238,90)
shot('float')
assert any(w==570 for _,w in windows()), windows()
print(windows(),flush=True)
click(540,35)
X.XResizeWindow(d,main,800,540);wait()
shot('small')
assert (main,800) in windows() and all(w!=570 for _,w in windows()),windows()
X.XResizeWindow(d,main,1230,770);wait()
shot('restore')
drag(1000,89,595,110)
shot('split')
click(26,710)
sleep(.5)
drag(115,89,1080,330)
shot('tabs')
click(966,91)
shot('selected')
drag(951,91,1100,91)
shot('reordered')
click(990,91)
shot('hidden')
click(26,99)
shot('reopened')
