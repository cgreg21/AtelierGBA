import ctypes as c, subprocess, os, cairo
P,U,S,B=c.c_void_p,c.c_uint,c.c_size_t,c.c_bool
class Game(c.Structure):
    _fields_=[('path',c.c_char_p),('data',P),('size',S),('meta',c.c_char_p)]
class AV(c.Structure):
    _fields_=[('geometry',U*4),('aspect',c.c_float),('fps',c.c_double),('rate',c.c_double)]
class Console:
    def __init__(self):
        self.core=m=c.CDLL(os.getenv('MGBA_CORE','/usr/lib64/libretro/mgba_libretro.so'))
        self.keys=set(); self.refs=[]; self.surface=None; self.proc=None; self.loaded=False
        def bind(name,func,*sig):
            cb=c.CFUNCTYPE(*sig)(func); self.refs.append(cb)
            getattr(m,'retro_set_'+name)(cb)
        bind('environment',self.env,B,U,P)
        bind('video_refresh',self.video,None,P,U,U,S)
        bind('audio_sample_batch',self.audio,S,P,S)
        bind('audio_sample',lambda l,r:None,None,c.c_short,c.c_short)
        bind('input_poll',lambda:None,None)
        bind('input_state',lambda port,d,i,key:int(key in self.keys),c.c_short,U,U,U,U)
        m.retro_load_game.restype=B
        m.retro_init()
    def env(self,cmd,data):
        if cmd==10:
            self.fmt=U.from_address(data).value
            return self.fmt in (1,2)
        return False
    def video(self,data,w,h,pitch):
        if not data:return
        self.buf=bytearray(c.string_at(data,h*pitch))
        self.surface=cairo.ImageSurface.create_for_data(self.buf,cairo.FORMAT_RGB16_565 if self.fmt==2 else cairo.FORMAT_RGB24,w,h,pitch)
    def audio(self,data,n):
        if self.proc:
            try: os.write(self.proc.stdin.fileno(),c.string_at(data,n*4))
            except OSError: pass
        return n
    def stop(self):
        if self.loaded:self.core.retro_unload_game()
        self.loaded=False; self.keys.clear()
        if self.proc:self.proc.stdin.close(); self.proc=None
    def load(self,path,sound=True):
        self.stop()
        self.rom=path.read_bytes()
        game=Game(bytes(path),c.cast(c.c_char_p(self.rom),P),len(self.rom),None)
        if not self.core.retro_load_game(c.byref(game)):raise ValueError('ROM refusée par mGBA')
        self.loaded=True
        av=AV(); self.core.retro_get_system_av_info(c.byref(av))
        if sound:
            self.proc=subprocess.Popen(['aplay','-q','-t','raw','-f','S16_LE','-c','2','-r',str(round(av.rate))],stdin=subprocess.PIPE)
            os.set_blocking(self.proc.stdin.fileno(),False)
