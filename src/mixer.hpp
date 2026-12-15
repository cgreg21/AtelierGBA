#include "bn_sound.h"
struct AtelierMixer {
    bn::fixed level=1, target=1;
    int remaining=0;
    void fade(int percent,int frames){
        target=bn::fixed(percent)/100;
        remaining=frames;
        if(!frames) level=target;
    }
    void update(){
        if(remaining){
            level+=(target-level)/remaining;
            if(!--remaining) level=target;
        }
        if(bn::music::playing() && bn::music::volume()!=level) bn::music::set_volume(level);
    }
};
AtelierMixer atelier_mixer;
