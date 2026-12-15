from atelier import *
app=G.Application();app.register()
w=Atelier(app);w.present()
def test():
    for k,n in [('musique','orbite'),('son','laser'),('script','depart'),('sprite','fusee')]:w.select(k,n)
    w.play()
    GLib.timeout_add(2000,end)
def end():
    print(w.status.get_text(),w.get_width(),w.get_height())
    subprocess.run(['import','-window','root','/tmp/atelier-ui.png'])
    w.console.stop();loop.quit()
loop=GLib.MainLoop();GLib.idle_add(test);loop.run()
