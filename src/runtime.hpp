#include "bn_core.h"
#include "bn_keypad.h"
#include "bn_sprite_ptr.h"
#include "bn_sprite_item.h"
#include "bn_sprite_affine_mat_ptr.h"
#include "bn_sprite_double_size_mode.h"
#include "bn_math.h"
#include "bn_optional.h"
#include "bn_vector.h"
#include "bn_music.h"
#if __has_include("bn_music_items.h")
#include "bn_music_items.h"
#endif
#if __has_include("bn_sound_items.h")
#include "bn_sound_items.h"
#endif

struct Node {
    Node* parent;
    bn::fixed x,y;
    bool visible;
    int radius,frames;
    int elapsed=0;
    bool timeout=false;
    // queue_free() et exemplaires de preload : libre, puis tout juste instancié.
    bool freed=false,fresh=false;
    bn::fixed wx() const { return parent ? parent->wx()+x : x; }
    bn::fixed wy() const { return parent ? parent->wy()+y : y; }
    bool shown() const { return visible && (!parent || parent->shown()); }
    bool overlaps(const Node& other) const {
        auto dx=wx()-other.wx(), dy=wy()-other.wy();
        int r=radius+other.radius;
        return shown() && other.shown() && dx>-r && dx<r && dy>-r && dy<r;
    }
    bn::fixed value=0;
    bool running=true;
    int page=0;
    bool finished=false;
    int health=3,score=0,shield=0;
    bool hurt=false,picked=false,taken=false,collected=false;
    void begin_frame(){hurt=false;picked=false;if(shield>0)--shield;}
    void contact(const Node& enemy,int damage,int protection){
        if(health>0 && shield==0 && overlaps(enemy)){
            health-=damage;
            if(health<0)health=0;
            shield=protection;hurt=true;
        }
    }
    void collect(Node& pickup,int points){
        if(health>0 && overlaps(pickup)){
            pickup.visible=false;pickup.taken=true;pickup.collected=true;picked=true;
            score+=points;if(score>32000)score=32000;
        }
    }
    bool grounded=false;
    int vy4=0,subpixel=0,grace=0,queued=0;
    // Transformation d’un sprite, comme Node2D de Godot : rotation_degrees (sens
    // horaire), scale.x et scale.y, flip_h et flip_v. Propres au nœud, non héritées.
    bn::fixed rotation=0,scale_x=1,scale_y=1;
    bool flip_h=false,flip_v=false;
    bool blocked(const Node& map,const unsigned* rows,int columns,int height,const unsigned* ledges,bool falling) const {
        if(!map.shown())return false;
        int px=(wx()-map.wx()).floor_integer()+120;
        int py=(wy()-map.wy()).floor_integer()+80;
        int left=(px-radius)>>4,right=(px+radius-1)>>4;
        int top=(py-radius)>>4,bottom=(py+radius-1)>>4;
        if(left<0)left=0;
        if(right>=columns)right=columns-1;
        if(top<0)top=0;
        if(bottom>=height)bottom=height-1;
        if(left>right || top>bottom)return false;
        const int stride=(columns+31)/32;
        const bool on_edge=falling && !bn::keypad::down_held() && ((py+radius-1)&15)==0;
        for(int word=left/32;word<=right/32;++word){
            unsigned bits=~0u;
            if(word==left/32)bits&=(~0u<<(left&31));
            if(word==right/32)bits&=(~0u>>(31-(right&31)));
            if(on_edge && (ledges[bottom*stride+word]&bits))return true;
            for(int i=top;i<=bottom;++i)if(rows[i*stride+word]&bits)return true;
        }
        return false;
    }
    template<class Test> void control(int speed,int end_x,bool platform,int jump,int end_y,Test blocked_now) {
        int dx=bn::keypad::right_held()-bn::keypad::left_held();
        for(int i=0;dx && i<speed;++i){
            x+=dx;
            if(wx()>end_x || wx()<-112 || blocked_now(false)){x-=dx;break;}
        }
        int dy=(bn::keypad::down_held()-bn::keypad::up_held())*speed;
        if(platform){
            if(grounded)grace=5;else if(grace>0)--grace;
            if(bn::keypad::a_pressed())queued=6;else if(queued>0)--queued;
            if(grace && queued){vy4=-4*jump;subpixel=0;grounded=false;grace=queued=0;}
            if(vy4<28)++vy4;
            subpixel+=vy4;
            dy=subpixel/4;
            subpixel-=dy*4;
        }
        int step=dy<0?-1:1;
        for(int i=0;i!=dy;i+=step){
            y+=step;
            if(wy()<-72 || (!platform && wy()>end_y) || blocked_now(platform && step>0)){
                y-=step;vy4=0;subpixel=0;break;
            }
        }
        if(platform){
            y+=1;grounded=blocked_now(true) && vy4>=0;y-=1;
            if(grounded){vy4=0;subpixel=0;}
            if(wy()>end_y+48){y-=wy()-(end_y+48);vy4=0;}
        }
    }
    bool approach(int tx,int ty,int speed){
        auto step=[speed](bn::fixed& pos,int goal){
            auto d=goal-pos;
            if(d>speed)pos+=speed;else if(d<-speed)pos-=speed;else pos=goal;
        };
        step(x,tx);step(y,ty);
        return x==tx && y==ty;
    }
    void update(){ timeout=running && ++elapsed>=frames; if(timeout)elapsed=0; }
};
#include "bn_regular_bg_ptr.h"
#include "bn_sprite_text_generator.h"
#include "bn_string.h"
#include "bn_vector.h"
#include "common_variable_8x8_sprite_font.h"

struct Caption {
    bn::vector<bn::sprite_ptr,10> letters;
    bn::fixed last_x=0,last_y=0;
    int previous=-999999;
    void draw(const Node& node,const bn::string_view& title,bool counter) {
        int value=node.value.integer();
        if(!node.shown()){ letters.clear(); return; }
        if(!letters.empty() && previous==value && last_x==node.wx() && last_y==node.wy())return;
        letters.clear();
        last_x=node.wx();last_y=node.wy();previous=value;
        bn::sprite_text_generator gen(common::variable_8x8_sprite_font);
        gen.set_center_alignment();
        bn::string<40> line(title);
        if(counter){line+=" ";line+=bn::to_string<12>(value);}
        gen.generate(last_x,last_y,line,letters);
    }
};

struct Patrol {
    bn::fixed center;
    int direction=1;
    void advance(bn::fixed& pos,int travel,int speed){
        if(!travel)return;
        pos+=direction*speed;
        if(pos>=center+travel){pos=center+travel;direction=-1;}
        else if(pos<=center-travel){pos=center-travel;direction=1;}
    }
};

// Sprite de taille libre : N morceaux matériels d’une même forme, images
// successives d’un sprite_item, recollés autour du centre du nœud.
template<int N> struct Pieces {
    bn::vector<bn::sprite_ptr,N> parts;
    int cols,pw,ph,w,h;
    Pieces(const bn::sprite_item& item,int columns,int piece_w,int piece_h)
        :cols(columns),pw(piece_w),ph(piece_h),w(columns*piece_w),h((N/columns)*piece_h){
        for(int k=0;k<N;++k){
            parts.push_back(item.create_sprite(0,0,k));
        }
    }
    void set_item(const bn::sprite_item& item){
        for(int k=0;k<N;++k){
            parts[k].set_item(item,k);
        }
    }
    void set_visible(bool visible){
        for(auto& part:parts){
            part.set_visible(visible);
        }
    }
    // Rotation et échelle : une matrice affine partagée par les morceaux, créée
    // seulement quand il en faut une (32 au plus sur la GBA), et les morceaux
    // replacés autour du centre. Sans matrice libre, le sprite reste droit.
    bn::optional<bn::sprite_affine_mat_ptr> mat;
    static bn::fixed clamp_scale(bn::fixed s){return s<bn::fixed(0.1)?bn::fixed(0.1):(s>bn::fixed(7.9)?bn::fixed(7.9):s);}
    void place(bn::fixed x,bn::fixed y,const Node& n){
        bool shown=n.shown();
        int deg=n.rotation.round_integer()%360;
        if(deg<0)deg+=360;
        bn::fixed sx=clamp_scale(n.scale_x),sy=clamp_scale(n.scale_y);
        bool affine=deg!=0 || sx!=1 || sy!=1;
        if(affine && !mat){
            mat=bn::sprite_affine_mat_ptr::create_optional();
            if(mat){
                for(auto& part:parts){
                    part.set_affine_mat(*mat);
                    part.set_double_size_mode(bn::sprite_double_size_mode::ENABLED);
                }
            }
        }else if(!affine && mat){
            for(auto& part:parts){
                part.remove_affine_mat();
                part.set_double_size_mode(bn::sprite_double_size_mode::DISABLED);
            }
            mat.reset();
        }
        if(mat){
            // Butano tourne dans le sens trigonométrique : l’angle est inversé.
            mat->set_rotation_angle(deg?360-deg:0);
            mat->set_horizontal_scale(sx);
            mat->set_vertical_scale(sy);
            mat->set_horizontal_flip(n.flip_h);
            mat->set_vertical_flip(n.flip_v);
        }else{
            deg=0;sx=1;sy=1;
            for(auto& part:parts){
                part.set_horizontal_flip(n.flip_h);
                part.set_vertical_flip(n.flip_v);
            }
        }
        bn::fixed c=bn::degrees_lut_cos(deg),s=bn::degrees_lut_sin(deg);
        int reach=(w>h?w:h)*(sx>sy?sx:sy).ceil_integer();
        for(int k=0;k<N;++k){
            bn::fixed ox=-w/2+pw/2+(k%cols)*pw;
            bn::fixed oy=-h/2+ph/2+(k/cols)*ph;
            if(n.flip_h)ox=-ox;
            if(n.flip_v)oy=-oy;
            ox*=sx;oy*=sy;
            bn::fixed px=x+ox*c-oy*s;
            bn::fixed py=y+ox*s+oy*c;
            parts[k].set_position(px,py);
            parts[k].set_visible(shown && px>-120-reach && px<120+reach && py>-80-reach && py<80+reach);
        }
    }
    void place(bn::fixed x,bn::fixed y,bool shown){
        for(int k=0;k<N;++k){
            bn::fixed px=x-w/2+pw/2+(k%cols)*pw;
            bn::fixed py=y-h/2+ph/2+(k/cols)*ph;
            parts[k].set_position(px,py);
            parts[k].set_visible(shown && px>-120-pw/2 && px<120+pw/2 && py>-80-ph/2 && py<80+ph/2);
        }
    }
};

template<int N> struct Burst {
    bn::vector<bn::sprite_ptr,N> sprites;
    bn::fixed x=0,y=0;
    int age=100;
    explicit Burst(const bn::sprite_item& item){
        for(int i=0;i<N;++i){
            sprites.push_back(item.create_sprite(0,0));
            sprites.back().set_visible(false);
        }
    }
    void start(const Node& source){x=source.wx();y=source.wy();age=0;}
    void step(){if(age<100)++age;}
    void draw(bn::fixed vx,bn::fixed vy,bool visible,int duration,int speed){
        static constexpr int dx[]={8,7,4,0,-4,-7,-8,-7,-4,0,4,7};
        static constexpr int dy[]={0,4,7,8,7,4,0,-4,-7,-8,-7,-4};
        for(int i=0;i<N;++i){
            auto& sp=sprites[i];
            if(!visible || age>=duration){sp.set_visible(false);continue;}
            int d=i*12/N;
            auto px=x-vx+(dx[d]*age*speed)/8;
            auto py=y-vy+(dy[d]*age*speed)/8+age*age/24-age;
            sp.set_visible(px>-128&&px<128&&py>-88&&py<88);
            sp.set_position(px,py);
        }
    }
};

#include "bn_sram.h"
struct Record { unsigned magic; int score; unsigned check; };
[[maybe_unused]] static int best_score(){
    Record r;
    bn::sram::read(r);
    return r.magic==0x41474237u && r.score>=0 && r.score<=32000 && r.check==(r.magic^unsigned(r.score)) ? r.score : 0;
}
[[maybe_unused]] static void submit_score(int score){
    if(score>best_score() && score<=32000){
        Record r{0x41474237u,score,0x41474237u^unsigned(score)};
        bn::sram::write(r);
    }
}

// Save slots: slot n keeps its progress at n*1024+12 and its inventory at n*1024+412.
// Without Save.load, SAVE_BASE is the constant 0 and the code is unchanged.
#ifdef ATELIER_SLOTS
static int save_base=0;
#define SAVE_BASE save_base
#else
#define SAVE_BASE 0
#endif
// The first twelve SRAM bytes retain the original Record layout.
struct Progress {
    unsigned magic, layout, scene;
    unsigned levels[32][3]; // pickup bits 0..31, 32..63, player score
    unsigned check;
    unsigned checksum() const {
        unsigned sum=magic^layout^scene;
        for(const auto& level:levels)
            for(unsigned value:level)sum=(sum^value)*16777619u;
        return sum;
    }
};
static_assert(sizeof(Progress)==400);
// Optional versioned extension after the 1.0 record and checkpoint.
struct Inventory {
    unsigned magic=0x494e5631u;
    int values[32]={};
    unsigned check=0;
    unsigned checksum() const {
        unsigned sum=magic;
        for(int value:values)sum=(sum^unsigned(value))*16777619u;
        return sum;
    }
    void set(int index,int value){
        values[index]=value<0 ? 0 : (value>32000 ? 32000 : value);
    }
};
static_assert(sizeof(Inventory)==136);
static Inventory inventory;
static bool has_inventory=false;
static Progress progress;
static int save_request=0;
static bool writable=true;
[[maybe_unused]] static int resume_game(unsigned layout,int first){
    bn::sram::read_offset(progress,SAVE_BASE+12);
    if(progress.magic==0x50524731u && (progress.scene<32 || progress.scene==0xffffffffu) && progress.check==progress.checksum()){
        if(progress.layout==layout){
            Inventory stored;
            bn::sram::read_offset(stored,SAVE_BASE+412);
            if(stored.magic==inventory.magic && stored.check==stored.checksum()){
                inventory=stored;has_inventory=true;
            }else if(stored.magic!=0xffffffffu && stored.magic!=0u){writable=false;}
            return progress.scene==0xffffffffu ? first : int(progress.scene);
        }
        writable=progress.scene==0xffffffffu;
    }else if(progress.magic!=0xffffffffu && progress.magic!=0u){
        writable=false;
    }
    progress=Progress{};
    progress.magic=0x50524731u;
    progress.layout=layout;
    return first;
}
[[maybe_unused]] static void checkpoint(unsigned scene,unsigned low,unsigned high,unsigned score){
    if(writable){
        if(save_request==2){
            for(auto& level:progress.levels)for(auto& value:level)value=0;
            inventory=Inventory{};
            progress.scene=0xffffffffu;
        }else{
            progress.scene=scene;
            progress.levels[scene][0]=low;
            progress.levels[scene][1]=high;
            progress.levels[scene][2]=score;
        }
        progress.check=progress.checksum();
        Record r{0x41474237u,best_score(),0u};
        r.check=r.magic^unsigned(r.score);
        bn::sram::write(r);
        bn::sram::write_offset(progress,SAVE_BASE+12);
        for(int value:inventory.values)if(value)has_inventory=true;
        if(has_inventory){
            inventory.check=inventory.checksum();
            bn::sram::write_offset(inventory,SAVE_BASE+412);
        }
    }
    save_request=0;
}
#ifdef ATELIER_SLOTS
static unsigned save_layout=0;
static bool slots_locked=false;
// Save.load(n, "scène") : reprend l’emplacement n, ou commence à first s’il est vide.
static int load_slot(int n,int first){
    if(slots_locked)return first;
    save_base=n*1024;writable=true;has_inventory=false;inventory=Inventory{};
    return resume_game(save_layout,first);
}
static bool slot_used(int n){
    Progress p;
    bn::sram::read_offset(p,n*1024+12);
    return p.magic==0x50524731u && p.layout==save_layout && p.scene<32 && p.check==p.checksum();
}
#endif
