#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
if [[ ${1:-} != --isolated ]]; then
    exec xvfb-run -a -s "-screen 0 1240x780x24" env DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/no-atelier-bus GTK_A11Y=none bash "$0" --isolated
fi
export GDK_BACKEND=x11 GSK_RENDERER=cairo ATELIER_DOCK_TEST=1
python3 - <<'PY'
import ctypes as c
from time import sleep
import pathlib, subprocess, tempfile
X=c.CDLL('libX11.so.6')
T=c.CDLL('libXtst.so.6')
X.XOpenDisplay.restype=c.c_void_p
d=c.c_void_p(X.XOpenDisplay(None))
root=X.XDefaultRootWindow(d)
def windows():
    children=c.POINTER(c.c_ulong)()
    count=c.c_uint()
    X.XQueryTree(d,root,c.byref(c.c_ulong()),c.byref(c.c_ulong()),c.byref(children),c.byref(count))
    result=[]
    for i in range(count.value):
        attrs=[c.c_ulong()]+[c.c_int() for _ in range(6)]
        X.XGetGeometry(d,children[i],*[c.byref(v) for v in attrs])
        if attrs[3].value>400:result.append(children[i])
    X.XFree(children)
    return result
def key(sym,on):
    T.XTestFakeKeyEvent(d,X.XKeysymToKeycode(d,sym),on,0)
    X.XSync(d,0)
    sleep(.045)
with tempfile.TemporaryDirectory(prefix="palette",dir="projets") as name:
    folder=pathlib.Path(name)
    source=pathlib.Path("templates/balises.json").read_bytes()
    (folder/"projet.json").write_bytes(source)
    app=subprocess.Popen(["./atelier-gba","--project",folder.name])
    try:
        for i in range(100):
            if windows():break
            sleep(.12)
        sleep(1)
        main=windows()[-1]
        for commands,text in [(False,"orbite"),(False,"foret"),(True,"F4")]:
            X.XSetInputFocus(d,main,1,0)
            key(0xffe3,1)
            if commands:key(0xffe1,1)
            key(ord("p"),1);key(ord("p"),0)
            if commands:key(0xffe1,0)
            key(0xffe3,0)
            sleep(.45)
            dialog=windows()[-1]
            assert dialog!=main,windows()
            X.XSetInputFocus(d,dialog,1,0)
            for letter in text.lower():
                key(ord(letter),1);key(ord(letter),0)
            key(0xff0d,1);key(0xff0d,0)
            sleep(.7)
            assert app.poll() is None and dialog not in windows(),windows()
        assert (folder/"projet.json").read_bytes()==source
        print("Ouverture rapide et commandes validées")
    finally:
        app.terminate()
        app.wait(timeout=10)
PY
