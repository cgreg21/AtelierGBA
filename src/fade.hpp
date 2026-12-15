#include "bn_bg_palettes.h"
#include "bn_sprite_palettes.h"
#include "bn_color.h"
// fade_to_scene: 16 frames to black without running the scene's logic, then 16 frames back.
bool scene_fade=false;
int scene_fade_in=0;
void atelier_fade(int step){
    bn::fixed intensity=bn::fixed(step)/16;
    bn::bg_palettes::set_fade(bn::color(0,0,0),intensity);
    bn::sprite_palettes::set_fade(bn::color(0,0,0),intensity);
}
void atelier_fade_step(){
    if(scene_fade_in>0)atelier_fade(--scene_fade_in);
}
void atelier_fade_out(){
    if(!scene_fade)return;
    scene_fade=false;
    for(int step=1;step<=16;++step){atelier_fade(step);bn::core::update();}
    scene_fade_in=16;
}
