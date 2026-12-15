
// A per-frame snapshot in working RAM, separate from cartridge save data.
struct AtelierDebug {
    unsigned magic,version,frame,boxes,events;
    int box[64][3];
    struct Event { int value; char name[64]; } event[32];
    int scene;
    unsigned nodes;
    int node[64][2];
    // GBS variables of the scene, in the order given by scene::watched: value and kind (0 bool, 1 fixed).
    unsigned slots;
    int slot[128][2];
    void begin(int index) volatile {
        magic=0x41474244;version=0x32374742;frame=frame+1;boxes=0;events=0;scene=index;nodes=0;slots=0;
    }
    void watch(unsigned i,bn::fixed value) volatile {
        if(i>=128)return;
        slot[i][0]=value.data();slot[i][1]=1;
        if(i>=slots)slots=i+1;
    }
    void watch(unsigned i,bool value) volatile {
        if(i>=128)return;
        slot[i][0]=value;slot[i][1]=0;
        if(i>=slots)slots=i+1;
    }
    void place(const Node& n) volatile {
        unsigned i=nodes;
        if(i>=64)return;
        node[i][0]=n.wx().integer();node[i][1]=n.wy().integer();nodes=i+1;
    }
    void trace(const char* label,int value) volatile {
        unsigned i=events;
        if(i>=32)return;
        event[i].value=value;
        unsigned j=0;
        while(j<63 && label[j]){event[i].name[j]=label[j];++j;}
        event[i].name[j]=0;events=i+1;
    }
    void bounds(const Node& n,bn::fixed x,bn::fixed y) volatile {
        unsigned i=boxes;
        if(i>=64 || !n.shown())return;
        box[i][0]=(n.wx()-x).integer()+120;
        box[i][1]=(n.wy()-y).integer()+80;
        box[i][2]=n.radius;boxes=i+1;
    }
};
static __attribute__((section(".ewram"))) volatile AtelierDebug atelier_debug;
