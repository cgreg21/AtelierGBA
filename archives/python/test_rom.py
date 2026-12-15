from moteur import *
from console import Console
m=Console()
m.load(OUT/'jeu.gba',False)
for i in range(120):m.core.retro_run()
print(m.fmt,m.surface.get_width())
before=bytes(m.buf)
m.keys.add(7)
for i in range(25):m.core.retro_run()
m.surface.write_to_png('/tmp/atelier-test.png')
assert before!=bytes(m.buf)
m.stop()
