#include <gb/gb.h>

// Généré par Atelier GBA. Les modifications manuelles sont écrasées à l’export.
#define NODES @NODES@
#define TILES @TILES@
// Comme sur GBA, (0, 0) est le centre de l’écran et le sprite est centré sur sa
// position : coin haut gauche d’un sprite 8 × 8 placé en (0, 0).
#define LEFT (160 / 2 - 4)
#define TOP (144 / 2 - 4)

const unsigned char atelier_tiles[] = {@DATA@};

// Nœuds de la scène en profondeur d’abord : les descendants d’un nœud le suivent
// et occupent la plage [first, end[. Positions absolues, à jour à chaque écriture.
static INT16 atelier_x[NODES] = {@X@};
static INT16 atelier_y[NODES] = {@Y@};
static UINT8 atelier_visible[NODES] = {@VISIBLE@};
// Visible, ancêtres compris.
static UINT8 atelier_shown[NODES] = {@SHOWN@};
static const UINT8 atelier_parent[NODES] = {@PARENT@};
// Tuile 0 : nœud sans sprite.
static const UINT8 atelier_tile[NODES] = {@TILE@};

// Déplace un nœud et ses descendants sur un axe.
static void atelier_move(INT16 *axis, UINT8 first, UINT8 end, INT16 delta) {
    for (; first != end; first++) axis[first] += delta;
}

// Place un nœud par rapport à son parent.
static void atelier_place(INT16 *axis, UINT8 first, UINT8 end, INT16 value) {
    if (first) value += axis[atelier_parent[first]];
    atelier_move(axis, first, end, value - axis[first]);
}

static void atelier_show(UINT8 first, UINT8 end, UINT8 visible) {
    atelier_visible[first] = visible;
    for (; first != end; first++)
        atelier_shown[first] = atelier_visible[first] && (!first || atelier_shown[atelier_parent[first]]);
}

static void atelier_ready(void) {
@READY@}

static void atelier_process(void) {
@PROCESS@}

static void atelier_draw(void) {
    // Variables statiques : plus rapides que la pile sur ce processeur.
    static UINT8 i;
    static INT16 x, y;
    static OAM_item_t *sprite;
    sprite = shadow_OAM;
    for (i = 0; i != NODES; i++) {
        if (!atelier_tile[i]) continue;
        x = atelier_x[i];
        y = atelier_y[i];
        // À l’écran au moins en partie : une comparaison non signée par axe.
        if (atelier_shown[i] && (UINT16)(x + LEFT + 7) < 167 && (UINT16)(y + TOP + 7) < 151) {
            sprite->y = (UINT8)(y + TOP + 16);
            sprite->x = (UINT8)(x + LEFT + 8);
            sprite->tile = atelier_tile[i];
        } else {
            sprite->y = 0;
        }
        sprite++;
    }
}

void main(void) {
    set_sprite_data(0, TILES, atelier_tiles);
    atelier_ready();
    SHOW_SPRITES;
    DISPLAY_ON;
    while (1) {
        wait_vbl_done();
        atelier_process();
        atelier_draw();
    }
}
