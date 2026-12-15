#!/usr/bin/python3
import gi, threading, copy, re, tempfile
gi.require_version('Gtk','4.0')
from gi.repository import Gtk as G,Gdk,GLib
from moteur import *
from console import Console,cairo
FILE=ROOT/'projet.json'
def box(vertical=False):
    return G.Box(orientation=int(vertical),spacing=10)
def button(label,fn):
    b=G.Button(label=label); b.connect('clicked',lambda *_:fn()); return b
def label(s):
    return G.Label(label=s,xalign=0,wrap=True)
def clear(b):
    while b.get_first_child():b.remove(b.get_first_child())
def scroll(child):
    return G.ScrolledWindow(child=child,vexpand=True,hexpand=True)
class Atelier(G.ApplicationWindow):
    def __init__(self,app):
        super().__init__(application=app,title='Atelier GBA',default_width=1180,default_height=690)
        self.p=json.loads(FILE.read_text()) if FILE.exists() else demo()
        self.console=None; self.color=5; self.running=False
        css=G.CssProvider()
        css.load_from_string('window, textview text {background:#151823;color:#ebefff;} .panel {background:#202433;border-radius:14px;padding:16px;} button {background:#30364a;color:#edf0ff;border:none;box-shadow:none;} button:hover {background:#414b68;} .active {background:#83eed0;color:#142734;font-weight:bold;} .title {font-size:19px;font-weight:bold;} .caption {color:#99add1;font-weight:bold;font-size:12px;} textview {font:15px monospace;padding:12px;}')
        G.StyleContext.add_provider_for_display(self.get_display(),css,800)
        root=box(True); self.set_child(root)
        for side in ['top','bottom','start','end']:getattr(root,'set_margin_'+side)(16)
        bar=box(); root.append(bar)
        title=label('◆   Atelier GBA     /     Orbite'); title.add_css_class('title');title.set_hexpand(True);bar.append(title)
        bar.append(button('Enregistrer',self.save));self.export_button=button("Exporter Butano",self.exporter);bar.append(self.export_button)
        self.go=button('▶   Compiler et jouer',self.launch); self.go.add_css_class('active');bar.append(self.go)
        row=box();root.append(row)
        left=box(True);self.edit=box(True);right=box(True)
        for panel in [left,self.edit,right]:row.append(panel);panel.add_css_class('panel')
        self.edit.set_hexpand(True)
        self.assets=box(True); left.append(scroll(self.assets));left.set_size_request(190,-1)
        self.name=G.Entry(placeholder_text='Nom de la ressource',width_chars=14)
        left.append(self.name);left.append(button('＋  Ajouter au groupe',self.add))
        right.append(label('CONSOLE    /    mGBA'))
        self.screen=G.DrawingArea(content_width=360,content_height=240,focusable=True)
        self.screen.set_draw_func(self.render);right.append(self.screen)
        self.pause=button('▶   Lire la ROM compilée',self.toggle);right.append(self.pause)
        right.append(label('Flèches    Déplacer      X / Z    A / B\nEntrée    Start                Maj    Select'))
        right.append(G.Separator());right.append(label('SCRIPT    /    AIDE'))
        right.append(label('placer fusee 0 0\ntenir droite fusee 2 0\nappuyer a laser\nmusique orbite\n\nX positif vers la droite, Y vers le bas.\nLes scripts se combinent dans l’ordre affiché.'))
        self.status=label('Prêt   ·   Choisis une ressource à modifier.');root.append(self.status)
        ev=G.EventControllerKey();self.screen.add_controller(ev)
        for sig,down in [('key-pressed',True),('key-released',False)]:ev.connect(sig,self.key,down)
        self.screen.connect('notify::has-focus',lambda *_: self.console and self.console.keys.clear())
        click=G.GestureClick();click.connect('pressed',lambda *_:self.screen.grab_focus());self.screen.add_controller(click)
        self.connect('close-request',self.close_app)
        self.select('sprite',next(iter(self.p['sprite'])))
        GLib.timeout_add(16,self.tick)
    def close_app(self,*args):
        self.save()
        if self.console:self.console.stop()
        return False
    def save(self):
        tmp=FILE.with_suffix('.tmp');tmp.write_text(json.dumps(self.p,ensure_ascii=False,indent=2));tmp.replace(FILE)
        self.status.set_text('Enregistré   ·   '+str(FILE))
    def exporter(self):
        self.save()
        try:export(self.p)
        except Exception as e:self.status.set_text(str(e));return False
        self.status.set_text('Sources exportées   ·   '+str(OUT));return True
    def launch(self):
        if not self.exporter():return
        self.export_button.set_sensitive(False);self.go.set_sensitive(False);self.status.set_text('Compilation en cours…   ·   compilation.log')
        def worker():
            try:build()
            except Exception as e:GLib.idle_add(self.done,str(e))
            else:GLib.idle_add(self.done,None)
        threading.Thread(target=worker,daemon=True).start()
    def done(self,error):
        self.export_button.set_sensitive(True);self.go.set_sensitive(True)
        if error:self.status.set_text('Échec de compilation. Voir compilation.log   ·   '+error[:110]);return
        self.play()
    def play(self):
        try:
            self.running=False
            if not self.console:self.console=Console()
            self.console.load(OUT/'jeu.gba');self.running=True
            self.pause.set_label('Ⅱ   Pause');self.screen.grab_focus()
            self.status.set_text('Lecture   ·   '+str(OUT/'jeu.gba'))
        except Exception as e:self.status.set_text(str(e))
    def toggle(self):
        if not self.console or not self.console.loaded:return self.play()
        self.running=not self.running;self.pause.set_label('Ⅱ   Pause' if self.running else '▶   Reprendre');self.screen.grab_focus()
    def key(self,ev,k,code,state,down):
        key={'z':0,'x':8,'up':4,'down':5,'left':6,'right':7,'return':3,'shift_l':2}.get((Gdk.keyval_name(k) or '').lower())
        if self.console and key!=None:
            (self.console.keys.add if down else self.console.keys.discard)(key);return True
        return False
    def tick(self):
        if self.running:self.console.core.retro_run();self.screen.queue_draw()
        return True
    def render(self,a,c,w,h):
        c.set_source_rgb(.04,.05,.09);c.paint()
        if self.console and self.console.surface:
            s=self.console.surface;scale=min(w/s.get_width(),h/s.get_height())
            c.translate((w-scale*s.get_width())/2,(h-scale*s.get_height())/2);c.scale(scale,scale)
            c.set_source_surface(s);c.get_source().set_filter(cairo.FILTER_NEAREST);c.paint()
        else:c.set_source_rgb(.53,.65,.79);c.move_to(w/2-67,h/2);c.show_text('GBA    /    240 × 160')
    def add(self):
        n=self.name.get_text().strip()
        if not re.fullmatch('[a-z][a-z0-9_]{0,23}',n) or any(n in group for group in self.p.values()):
            self.status.set_text('Nom unique requis, 1 à 24 caractères, commencer par une lettre minuscule. Exemple : etoile_2');return
        self.p[self.kind][n]={'sprite':[0]*256,'musique':[0]*16,'son':[0]*8,'script':''}[self.kind]
        self.name.set_text('');self.select(self.kind,n)
    def select(self,k,n):
        self.kind=k;clear(self.assets);clear(self.edit)
        for group,title in zip(['sprite','musique','son','script'],['SPRITES','MUSIQUES','EFFETS SONORES','SCRIPTS']):
            l=label(title);l.add_css_class('caption');self.assets.append(l)
            for name in self.p[group]:
                b=button(name,lambda g=group,t=name:self.select(g,t));self.assets.append(b)
                if (group,name)==(k,n):b.add_css_class('active')
        title=label(n);title.add_css_class('title');self.edit.append(title)
        v=self.p[k][n]
        if k=='script':
            text=G.TextView(monospace=True);buf=text.get_buffer();buf.set_text(v)
            buf.connect('changed',lambda b:self.p[k].__setitem__(n,b.get_text(*b.get_bounds(),True)))
            self.edit.append(scroll(text));return
        sprite=k=='sprite';cols=16 if sprite else len(v);rows=16 if sprite else 8
        self.edit.append(label('16 × 16 pixels    ·    Clic droit pour effacer' if sprite else 'Do  →  Do aigu    ·    Reclique sur une note pour l’effacer'))
        area=G.DrawingArea(vexpand=True,content_width=380,content_height=300);self.edit.append(area)
        def geom(w,h):
            d=min((w-32)//cols,h//rows);return d,(w-cols*d)//2,(h-rows*d)//2
        def draw(a,c,w,h):
            d,x,y=geom(w,h)
            for j in range(rows):
                if not sprite:
                    c.set_source_rgb(.8,.85,1);c.move_to(x-16,y+(j+.6)*d);c.show_text('CBAGFEDC'[j])
                for i in range(cols):
                    idx=v[j*16+i] if sprite else (5 if v[i]==8-j else 0)
                    color=palette[idx] if idx else ('34394d' if (i+j)%2 else '2b3044')
                    c.set_source_rgb(*(b/255 for b in bytes.fromhex(color)))
                    c.rectangle(x+i*d,y+j*d,d-1,d-1);c.fill()
        area.set_draw_func(draw)
        def paint(g,px,py):
            d,x,y=geom(area.get_width(),area.get_height());i=int((px-x)//d);j=int((py-y)//d)
            if 0<=i<cols and 0<=j<rows:
                if sprite:v[j*16+i]=0 if g.get_current_button()==3 else self.color
                else:v[i]=0 if v[i]==8-j else 8-j
                area.queue_draw()
        gesture=G.GestureDrag(button=0);gesture.connect('drag-begin',paint)
        if sprite:gesture.connect('drag-update',lambda g,x,y:paint(g,g.get_start_point()[1]+x,g.get_start_point()[2]+y))
        area.add_controller(gesture)
        if sprite:
            grid=G.Grid(column_spacing=5,row_spacing=5,halign=G.Align.CENTER);self.edit.append(grid)
            def choose(i):self.color=i;self.select(k,n)
            for i,color in enumerate(palette):
                b=button('',lambda i=i:choose(i));l=label('');l.set_markup(f'<span foreground="#{color}" size="large">{"×" if i==0 else "■"}</span>');b.set_child(l)
                if self.color==i:b.add_css_class('active')
                grid.attach(b,i%8,i//8,1,1)
        else:
            def preview():
                with tempfile.NamedTemporaryFile(suffix='.wav') as f:
                    wav(f.name,v,k=='musique')
                    subprocess.Popen(['aplay','-q'],stdin=f)
            self.edit.append(button('▶   Écouter',preview))
if __name__=='__main__':
    app=G.Application(application_id='fr.ateliergba.Studio')
    app.connect('activate',lambda a:Atelier(a).present());app.run()
