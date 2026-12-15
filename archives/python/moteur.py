from pathlib import Path
import math, struct, wave, json, shutil, subprocess, os
from PIL import Image
ROOT=Path(__file__).resolve().parents[2]
OUT=ROOT/'jeu'
BUT=ROOT/'vendor/butano'
palette=['242538','fff0c8','ff6976','ad384b','562750','61e6c6','2c9dba','653fd3','ffa845','ffffff','101329','bdaaef','80b448','ff99cd','5572ff','a5eeff']
def demo():
    rows=['0000002200000000','0000021120000000','0000021120000000','0000211112000000','0000215512000000','0002116651200000','0002116651200000','0002115551200000','0022111111220000','0222111111222000','0232111111232000','0332333333233000','0300444444003000','0000081180000000','0000008800000000','0000008000000000']
    return {'sprite':{'fusee':list(map(int,''.join(rows)))},'musique':{'orbite':[1,3,5,8,0,5,3,0,2,4,6,8,0,6,4,0]},'son':{'laser':[8,7,6,5,4,3,2,1]},'script':{'depart':'''# Le centre de l’écran est en 0 0
placer fusee 0 0
musique orbite
tenir gauche fusee -2 0
tenir droite fusee 2 0
tenir haut fusee 0 -2
tenir bas fusee 0 2
appuyer a laser
'''}}
keys=dict(gauche='left',droite='right',haut='up',bas='down',a='a',b='b',start='start',select='select')
def compile_script(p):
    start=[]; loop=[]; placed=set()
    for name,s in p['script'].items():
        for i,line in enumerate(s.splitlines(),1):
            t=line.partition('#')[0].split()
            if not t: continue
            try:
                match t:
                    case ['placer',n,x,y] if n in p['sprite'] and n not in placed and abs(int(x))<=112 and abs(int(y))<=72:
                        start.append(f'auto obj_{n}=bn::sprite_items::{n}.create_sprite({int(x)},{int(y)});')
                        placed.add(n)
                    case ['musique',n] if n in p['musique']:
                        start.append(f'bn::music_items::{n}.play();')
                    case ['appuyer',k,n] if n in p['son']:
                        loop.append(f'if(bn::keypad::{keys[k]}_pressed()) bn::sound_items::{n}.play();')
                    case ['tenir',k,n,x,y] if n in placed and max(abs(int(x)),abs(int(y)))<=16:
                        loop.append(f'if(bn::keypad::{keys[k]}_held()) {{')
                        for a,v,b in [('x',x,112),('y',y,72)]:
                            loop.append(f'obj_{n}.set_{a}(limite(obj_{n}.{a}()+({int(v)}),bn::fixed(-{b}),bn::fixed({b})));')
                        loop.append('}')
                    case _: raise ValueError()
            except (ValueError,KeyError):
                raise ValueError(f'{name} ligne {i} — vérifier commande, nom, touche ou coordonnées : {line}')
    headers=['core','keypad','sprite_ptr','algorithm','music_items','sound_items']+['sprite_items_'+n for n in p['sprite']]
    return '\n'.join([f'#include "bn_{h}.h"' for h in headers]+['bn::fixed limite(bn::fixed x,bn::fixed a,bn::fixed b){return x<a?a:x>b?b:x;}','int main(){','bn::core::init();',*start,'while(true){',*loop,'bn::core::update();','}}'])
periods=[0,428,381,339,320,285,254,226,214]
def module(notes):
    sample=bytes([60]*16+[196]*16)
    header=bytes(20)+bytes(22)+struct.pack('>HBBHH',16,0,40,0,16)+bytes(30*30)+bytes([1,127])+bytes(128)+b'M.K.'
    pattern=bytearray(1024)
    for i,n in enumerate(notes*4):
        if n: struct.pack_into('>HH',pattern,i*16,periods[n],0x1000)
        else: pattern[i*16+2:i*16+4]=b'\x0c\x00'
    return header+pattern+sample
def wav(path,notes,music=False):
    size=1920 if music else 640
    with wave.open(str(path),'wb') as w:
        w.setparams((1,1,16000,0,'NONE',''))
        for n in notes:
            f=3546895/(periods[n] or 1)/32*(1 if music else 3)
            w.writeframes(bytes(128+(44 if (i*f/16000)%1<.5 else -44) if n else 128 for i in range(size)))
def export(p):
    code=compile_script(p)
    for d in ['src','audio','graphics','include','dmg_audio']: (OUT/d).mkdir(parents=True,exist_ok=True)
    (OUT/'src/main.cpp').write_text(code)
    (OUT/'Makefile').write_text((BUT/'template/Makefile').read_text().replace('../butano','../vendor/butano/butano').replace('ROM TITLE','ATELIER GBA').replace(':=  python\n',':=  python3\n'))
    for n,pixels in p['sprite'].items():
        im=Image.new('P',(16,16)); im.putpalette(bytes.fromhex(''.join(palette))+bytes(720)); im.putdata(pixels)
        im.save(OUT/f'graphics/{n}.bmp')
        (OUT/f'graphics/{n}.json').write_text('{"type":"sprite","bpp_mode":"bpp_4"}')
    for n,v in p['son'].items(): wav(OUT/f'audio/{n}.wav',v)
    for n,v in p['musique'].items(): (OUT/f'audio/{n}.mod').write_bytes(module(v))
def build():
    cmd=['make','-j6']
    if not (os.getenv('DEVKITARM') or os.getenv('WONDERFUL_TOOLCHAIN')):
        cmd=['podman','run','--rm','--network=none','--userns=keep-id','-v',f'{ROOT}:/atelier:ro,Z','-v',f'{OUT}:/atelier/jeu:Z','-w','/atelier/jeu','docker.io/devkitpro/devkitarm:latest']+cmd
    with (ROOT/'compilation.log').open('w') as log:
        subprocess.run(cmd,cwd=OUT,stdout=log,stderr=subprocess.STDOUT,check=True)
