
// Données de GBS : chaînes, tableaux de taille variable et tableaux passés en
// paramètre. Inclus seulement par les projets qui s’en servent.
#include <type_traits>
#include <initializer_list>
using atelier_text=bn::string<40>;
template<class T,int N> int atelier_size(const T(&)[N]){return N;}
template<class T,int N> int atelier_size(const bn::vector<T,N>& v){return v.size();}
// Comme en GDScript, -1 désigne le dernier élément. Un indice hors limites
// désigne le premier ou le dernier élément ; un tableau vide renvoie une valeur neutre.
template<class A> auto& atelier_at(A& a,bn::fixed i){
    using T=std::remove_reference_t<decltype(a[0])>;
    static T none{};
    int n=atelier_size(a);
    if(n<=0){none=T{};return none;}
    int k=i.integer();
    if(k<0)k+=n;
    return a[k<0?0:(k>=n?n-1:k)];
}
template<class A,class V> bool atelier_has(const A& a,const V& v){for(const auto& x:a)if(x==v)return true;return false;}
template<class A,class V> bn::fixed atelier_find(const A& a,const V& v){int i=0;for(const auto& x:a){if(x==v)return bn::fixed(i);++i;}return bn::fixed(-1);}
template<class T,int N,class V> void atelier_append(bn::vector<T,N>& v,const V& x){if(!v.full())v.push_back(T(x));}
template<class T,int N,class V> void atelier_push_front(bn::vector<T,N>& v,const V& x){if(!v.full())v.insert(v.begin(),T(x));}
template<class T,int N> T atelier_pop_back(bn::vector<T,N>& v){if(v.empty())return T{};T x=v.back();v.pop_back();return x;}
template<class T,int N> T atelier_pop_front(bn::vector<T,N>& v){if(v.empty())return T{};T x=v.front();v.erase(v.begin());return x;}
template<class T,int N> void atelier_remove_at(bn::vector<T,N>& v,bn::fixed i){int k=i.integer();if(k>=0&&k<v.size())v.erase(v.begin()+k);}
template<class T,int N,class V> void atelier_insert(bn::vector<T,N>& v,bn::fixed i,const V& x){int k=i.integer();if(!v.full()&&k>=0&&k<=v.size())v.insert(v.begin()+k,T(x));}
template<class T,int N,class V> void atelier_erase(bn::vector<T,N>& v,const V& x){for(auto it=v.begin();it!=v.end();++it)if(*it==x){v.erase(it);return;}}
// null : un nœud caché qui ne touche rien, pour qu’une référence vide reste sûre.
inline Node* atelier_none(){
    static Node none{nullptr,0,0,false,0,0};
    none.visible=false;none.freed=true;
    return &none;
}
// Instance d’une scène préchargée : le premier exemplaire libre, ou null.
inline Node* atelier_spawn(std::initializer_list<Node*> pool){
    for(Node* n:pool)if(n->freed){
        n->freed=false;n->fresh=true;n->visible=true;n->running=true;n->x=0;n->y=0;
        return n;
    }
    return atelier_none();
}
// Profondeur d’une fonction récursive, rendue à chaque retour.
struct atelier_depth{int& d;explicit atelier_depth(int& v):d(v){++d;}~atelier_depth(){--d;}};
// Référence à une fonction définie plus bas dans le script, liée une fois toutes
// les fonctions créées. Sans allocation : un pointeur vers le lambda et un appelant.
template<class S> struct atelier_ref;
template<class R,class... A> struct atelier_ref<R(A...)>{
    void* o=nullptr;
    R(*f)(void*,A...)=nullptr;
    template<class F> void bind(F& g){o=&g;f=[](void* p,A... a)->R{return (*static_cast<F*>(p))(a...);};}
    R operator()(A... a) const {return f(o,a...);}
};
// Vector2 de GDScript.
struct atelier_vec{
    bn::fixed x,y;
    atelier_vec& operator+=(const atelier_vec& o){x+=o.x;y+=o.y;return *this;}
    atelier_vec& operator-=(const atelier_vec& o){x-=o.x;y-=o.y;return *this;}
};
inline atelier_vec operator+(atelier_vec a,atelier_vec b){return {a.x+b.x,a.y+b.y};}
inline atelier_vec operator-(atelier_vec a,atelier_vec b){return {a.x-b.x,a.y-b.y};}
inline atelier_vec operator-(atelier_vec a){return {-a.x,-a.y};}
// Calculs sur 64 bits : la multiplication rapide de Butano arrondit chaque facteur à 1/64.
inline atelier_vec operator*(atelier_vec a,bn::fixed k){return {a.x.safe_multiplication(k),a.y.safe_multiplication(k)};}
inline atelier_vec operator*(bn::fixed k,atelier_vec a){return a*k;}
inline bool operator==(atelier_vec a,atelier_vec b){return a.x==b.x&&a.y==b.y;}
inline bool operator!=(atelier_vec a,atelier_vec b){return !(a==b);}
inline atelier_vec atelier_div(atelier_vec a,bn::fixed k){return k==0?atelier_vec{}:atelier_vec{a.x.safe_division(k),a.y.safe_division(k)};}
inline bn::fixed atelier_dot(atelier_vec a,atelier_vec b){return a.x.safe_multiplication(b.x)+a.y.safe_multiplication(b.y);}
// Longueur calculée sur 64 bits, sans débordement jusqu’à 32000.
inline bn::fixed atelier_len(atelier_vec v){
    long long a=v.x.data(),b=v.y.data();
    unsigned long long n=(unsigned long long)(a*a+b*b),r=0,bit=1ULL<<62;
    while(bit>n)bit>>=2;
    while(bit){if(n>=r+bit){n-=r+bit;r=(r>>1)+bit;}else r>>=1;bit>>=2;}
    return bn::fixed::from_data(int(r));
}
inline atelier_vec atelier_norm(atelier_vec v){bn::fixed l=atelier_len(v);return atelier_div(v,l);}
inline atelier_vec atelier_toward(atelier_vec a,atelier_vec b,bn::fixed d){
    atelier_vec e=b-a;bn::fixed l=atelier_len(e);
    return (l<=d||l==0)?b:a+atelier_div(e,l)*d;
}
// Input.get_vector : une diagonale a la même longueur qu’une direction droite.
inline atelier_vec atelier_dir(int x,int y){
    bn::fixed k=(x&&y)?bn::fixed::from_data(2896):bn::fixed(1);
    return {bn::fixed(x)*k,bn::fixed(y)*k};
}
// Concaténation tronquée à 40 caractères, la longueur d’une ligne de Label.
inline atelier_text atelier_cat(const atelier_text& a,const atelier_text& b){
    atelier_text r(a);
    for(char c:b){if(r.full())break;r.push_back(c);}
    return r;
}
// (x, y) d’un Vector2, défini après atelier_str.
inline atelier_text atelier_vstr(atelier_vec v);
// 12, 1.5 ou -0.25 : deux décimales au plus, comme le journal F7.
inline atelier_text atelier_str(bn::fixed v){
    atelier_text r;
    if(v<0){r.push_back('-');v=-v;}
    int i=v.integer();
    int f=((v-bn::fixed(i))*100).round_integer();
    if(f>=100){++i;f=0;}
    r+=bn::to_string<12>(i);
    if(f){r.push_back('.');r.push_back(char('0'+f/10));if(f%10)r.push_back(char('0'+f%10));}
    return r;
}
inline atelier_text atelier_vstr(atelier_vec v){
    return atelier_cat(atelier_cat(atelier_cat(atelier_cat(atelier_text("("),atelier_str(v.x)),atelier_text(", ")),atelier_str(v.y)),atelier_text(")"));
}
// Formatage de "%d" % n : partie entière tronquée vers zéro, comme GDScript.
inline atelier_text atelier_fint(bn::fixed v){
    int i=v.data()<0?-((-v).integer()):v.integer();
    atelier_text r;
    r+=bn::to_string<12>(i);
    return r;
}
// "%.2f" % n : nombre de décimales fixe, de 0 à 3, arrondi.
inline atelier_text atelier_ffix(bn::fixed v,int d){
    atelier_text r;
    if(v<0){r.push_back('-');v=-v;}
    int scale=1;for(int k=0;k<d;++k)scale*=10;
    long long n=((long long)v.data()*scale+2048)>>12;
    r+=bn::to_string<12>(int(n/scale));
    if(d){
        r.push_back('.');
        int f=int(n%scale);
        for(int k=scale/10;k>0;k/=10){r.push_back(char('0'+f/k%10));}
    }
    return r;
}
// "%5d" et "%05d" : complète à gauche ; le signe reste devant les zéros.
inline atelier_text atelier_pad(const atelier_text& t,int w,char c){
    if(int(t.size())>=w)return t;
    atelier_text r;
    int start=0;
    if(c=='0'&&!t.empty()&&t[0]=='-'){r.push_back('-');start=1;}
    for(int k=int(t.size());k<w&&!r.full();++k)r.push_back(c);
    for(int k=start;k<int(t.size())&&!r.full();++k)r.push_back(t[k]);
    return r;
}
// texte[i] : un caractère, -1 pour le dernier, vide hors limites.
inline atelier_text atelier_char(const atelier_text& t,bn::fixed i){
    int n=int(t.size()),k=i.integer();
    if(k<0)k+=n;
    atelier_text r;
    if(k>=0&&k<n)r.push_back(t[k]);
    return r;
}
inline atelier_text atelier_sub(const atelier_text& t,bn::fixed from,bn::fixed len){
    int n=int(t.size()),a=from.integer(),l=len.integer();
    if(a<0)a=0;
    int b=(l<0||a+l>n)?n:a+l;
    atelier_text r;
    for(int k=a;k<b;++k)r.push_back(t[k]);
    return r;
}
inline atelier_text atelier_right(const atelier_text& t,bn::fixed len){
    int n=int(t.size()),l=len.integer();
    if(l>n)l=n;
    return atelier_sub(t,bn::fixed(n-(l<0?0:l)),bn::fixed(-1));
}
inline int atelier_tfind(const atelier_text& t,const atelier_text& p,int from){
    int n=int(t.size()),m=int(p.size());
    if(from<0)from=0;
    for(int k=from;k+m<=n;++k){
        int j=0;while(j<m&&t[k+j]==p[j])++j;
        if(j==m)return k;
    }
    return -1;
}
inline bool atelier_ends(const atelier_text& t,const atelier_text& p){
    int n=int(t.size()),m=int(p.size());
    return m<=n&&atelier_tfind(t,p,n-m)==n-m;
}
inline int atelier_count(const atelier_text& t,const atelier_text& p){
    if(p.empty())return 0;
    int c=0,k=atelier_tfind(t,p,0);
    while(k>=0){++c;k=atelier_tfind(t,p,k+int(p.size()));}
    return c;
}
inline atelier_text atelier_replace(const atelier_text& t,const atelier_text& a,const atelier_text& b){
    if(a.empty())return t;
    atelier_text r;
    int n=int(t.size()),k=0;
    while(k<n){
        if(atelier_tfind(t,a,k)==k){r=atelier_cat(r,b);k+=int(a.size());}
        else{if(!r.full())r.push_back(t[k]);++k;}
    }
    return r;
}
inline atelier_text atelier_repeat(const atelier_text& t,bn::fixed n){
    atelier_text r;
    for(int k=0;k<n.integer()&&!r.full();++k)r=atelier_cat(r,t);
    return r;
}
inline atelier_text atelier_case(const atelier_text& t,bool up){
    atelier_text r;
    for(char c:t){
        if(up&&c>='a'&&c<='z')c=char(c-32);
        else if(!up&&c>='A'&&c<='Z')c=char(c+32);
        r.push_back(c);
    }
    return r;
}
inline atelier_text atelier_strip(const atelier_text& t){
    int a=0,b=int(t.size());
    while(a<b&&t[a]==' ')++a;
    while(b>a&&t[b-1]==' ')--b;
    return atelier_sub(t,bn::fixed(a),bn::fixed(b-a));
}
// "12", "-3.5" : chiffres, un point facultatif ; ce qui suit est ignoré, comme to_float.
inline bn::fixed atelier_num(const atelier_text& t){
    int k=0,n=int(t.size());
    while(k<n&&t[k]==' ')++k;
    bool neg=k<n&&t[k]=='-';
    if(neg||(k<n&&t[k]=='+'))++k;
    long long whole=0,frac=0,scale=1;
    while(k<n&&t[k]>='0'&&t[k]<='9'){if(whole<32000)whole=whole*10+(t[k]-'0');++k;}
    if(k<n&&t[k]=='.'){
        ++k;
        while(k<n&&t[k]>='0'&&t[k]<='9'){if(scale<100000){frac=frac*10+(t[k]-'0');scale*=10;}++k;}
    }
    if(whole>32000)whole=32000;
    bn::fixed v=bn::fixed::from_data(int((whole<<12)+((frac<<12)+scale/2)/scale));
    return neg?-v:v;
}
inline bool atelier_isnum(const atelier_text& t,bool dot){
    int k=0,n=int(t.size()),digits=0;
    if(k<n&&(t[k]=='-'||t[k]=='+'))++k;
    bool seen=false;
    for(;k<n;++k){
        if(t[k]>='0'&&t[k]<='9')++digits;
        else if(dot&&t[k]=='.'&&!seen)seen=true;
        else return false;
    }
    return digits>0;
}
// texte.split(sep) : 32 morceaux au plus ; keep=false écarte les morceaux vides.
template<class V> void atelier_split(V& out,const atelier_text& t,const atelier_text& sep,bool keep){
    out.clear();
    int n=int(t.size()),m=int(sep.size()),start=0;
    while(!out.full()){
        int k=m?atelier_tfind(t,sep,start):-1;
        int end=k<0?n:k;
        atelier_text part=atelier_sub(t,bn::fixed(start),bn::fixed(end-start));
        if(keep||!part.empty())out.push_back(part);
        if(k<0)break;
        start=k+m;
    }
}
template<class V> atelier_text atelier_join(const atelier_text& sep,const V& list){
    atelier_text r;
    bool first=true;
    for(const auto& part:list){if(!first)r=atelier_cat(r,sep);r=atelier_cat(r,part);first=false;}
    return r;
}
