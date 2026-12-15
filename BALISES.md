# Les Trois Balises

Le [jeu prêt à lancer](exemples/balises.gba) fonctionne dans mGBA. Le [modèle complet](templates/balises.json) réunit quatre scènes et leurs ressources. Le [rapport de distribution](exemples/balises-rapport.json) donne la taille, le SHA-256 et les budgets estimés des sprites.

## 1. Créer une copie

Depuis le dossier de l’EDI, sur un poste configuré selon le [guide Linux](README.md#installation-linux), choisissez un nom libre et lancez les commandes suivantes.

```sh
./atelier-gba --new mon_voyage balises
./atelier-gba --project mon_voyage
```

Le menu des projets propose aussi **Trois Balises**. Ouvrez la scène **village**, vérifiez avec **F4**, puis lancez **F5**. La première compilation de Butano prend plus de temps que les suivantes.

## 2. Jouer et vérifier la reprise

1. Choisissez la musique avec les flèches et confirmez avec **X** (bouton A de la GBA).
2. Allez à droite. Mira allume la première balise et rejoint la forêt. Revenez immédiatement à gauche pour essayer le portail de retour.
3. Retournez dans la forêt et longez la route vers la droite. Quand le compteur indique deux feux, fermez puis relancez le jeu. Vous reprenez à l’entrée de la forêt avec les deux feux mémorisés.
4. Suivez la route jusqu’au virage à droite de la carte. Descendez en suivant la flèche. Dans les ruines, allez à droite pour récupérer la clé et allumer la dernière balise. La sortie s’ouvre quand vous avez les deux objectifs.
5. Sur l’écran de victoire, **Entrée** (Start) recommence la partie en conservant le record.

## 3. Modifier une scène

Dans **village**, sélectionnez **Vol**. Ce nœud `Path2D` déplace son enfant **Etincelle**. Essayez le trajet `0,0 48,0 48,24 0,24`. Chaque paire indique un décalage en pixels par rapport à la position du nœud. Modifiez la vitesse, enregistrez avec **Ctrl+S** et comparez avec **F6**. L’essai utilise sa propre sauvegarde.

Les trois TileMap du village sont **Herbe** (fond), **Sol** (terrain) et **Canopee** (avant). Les collisions appartiennent au terrain. Dans **foret**, la carte de 128 × 64 tuiles mesure 2 048 × 1 024 pixels. Ajoutez une Camera2D avant d’agrandir une petite carte. Le redimensionnement s’applique aux trois couches et refuse de tronquer des tuiles occupées.

Pour le pinceau **Raccord**, préparez seize sprites de 16 × 16 nommés `lac_0` à `lac_15`. Le nombre additionne les voisins du même jeu de tuiles, nord 1, est 2, sud 4 et ouest 8. Par exemple, `lac_6` relie l’est et le sud.

Le graphe des scènes ouvre les destinations des portails et les changements de scène écrits directement dans les scripts. Un `Portal2D` vise un `Marker2D` dans une autre scène. Pour déplacer l’arrivée, ouvrez le marqueur et modifiez ses coordonnées. Vérifiez avec F4.

## 4. Modifier le script et la musique

Dans **voyage0**, remplacez `Audio.fade(70, 60)` par `Audio.fade(45, 120)`. Le niveau cible passe à 45 % en deux secondes environ. Essayez avec la musique activée. La ressource **orbite** contient trois pistes. Choisissez une piste, un instrument et un tempo, puis cliquez dans les colonnes pour écrire les notes. Les changements de motif concernent toutes les pistes.

Pour remplacer un effet, ouvrez **laser**, importez un WAV PCM mono ou stéréo de 8 ou 16 bits, réglez le gain et cliquez sur **Écouter**. L’EDI conserve le signal converti en mono 16 kHz dans le projet. L’import accepte jusqu’à dix secondes et 8 Mio. Utilisez Annuler pour revenir à la synthèse.

Le menu **Choix** suspend le jeu pendant la sélection. Son signal de fin fournit la position du choix à partir de zéro. Dans le modèle, le script stocke 1 ou 2 pour distinguer le choix de l’état initial.

```gdscript
func _on_Choix_finished():
    Save.set(4, $Choix.value + 1)
    Save.checkpoint()
```

`Save.get(i)` et `Save.set(i, valeur)` utilisent 32 cases numérotées de 0 à 31, avec des entiers de 0 à 32 000. Les cases 0 à 2 correspondent aux feux, la case 3 à la clé et la case 4 à la musique. **Vie** est une HealthBar mise à jour par `$Vie.value = $Hero.health`. Avant de modifier la structure des scènes, conservez une copie de la sauvegarde du jeu. Les renommages simples conservent les identifiants, mais déplacer ou supprimer des nœuds peut invalider une reprise.

## 5. Récupérer le projet

Après deux enregistrements distincts, retrouvez la version précédente dans une nouvelle copie avec la première commande. Après une interruption, l’EDI propose d’ouvrir le dernier secours valide. La seconde commande permet aussi cette récupération. Choisissez un nom de destination libre.

```sh
./atelier-gba --project mon_voyage --recover voyage_precedent
./atelier-gba --project mon_voyage --secours voyage_secours
```

L’EDI écrit un secours toutes les 30 secondes si les modifications ont changé. Une fermeture normale enregistre le projet et retire le secours de la session. Ces copies concernent le projet. La progression du joueur se trouve séparément dans `projets/mon_voyage/jeu/jeu.sav`. Fermez le jeu avant de la copier.

## 6. Distribuer

Ouvrez **Lancer → Profil de distribution et budgets**. Saisissez le nom sans extension et la version du jeu, appliquez et enregistrez. **F8** produit `distribution/distribution.gba`, une copie nommée `balises.gba` avec le profil du modèle, `rapport.json` et les crédits des paquets locaux. Vérifiez le SHA-256 du fichier distribué avec `sha256sum`. Les valeurs de VRAM du rapport sont des estimations pour les sprites.

Pour rejouer automatiquement les parcours dans mGBA depuis le dossier des sources, avec le cœur libretro installé, utilisez les commandes suivantes.

```sh
cargo test --locked three_beacons -- --ignored
cargo test --locked genre_campaigns -- --ignored
```

Le premier test utilise la ROM fournie. Pour tester votre compilation, définissez `BALISES_ROM=projets/mon_voyage/distribution/balises.gba` devant la première commande. Les tests travaillent sur des copies temporaires.
