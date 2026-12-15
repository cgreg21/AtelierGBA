# Atelier GBA 2.0.0-alpha.1 — Rust et GTK4

[Créer et terminer Les Trois Balises](BALISES.md) · [Jouer à la ROM](exemples/balises.gba) · [Rapport F8](exemples/balises-rapport.json)

Version de développement. Travaillez sur une copie de vos projets importants. Les anciens éditeurs ne savent pas lire les nouveaux nœuds ni les ressources multipistes, même si le numéro de format est resté à 3.

```sh
cargo build --locked
./atelier-gba --new mon_voyage balises
./atelier-gba --project mon_voyage
```

Les modèles [RPG](exemples/rpg.gba) et [action-aventure](exemples/action.gba) sont aussi disponibles avec `--new mon_rpg rpg` et `--new mon_action action`. Dans le RPG, marchez à droite, choisissez une commande avec les flèches et confirmez avec X. Dans la salle d’action, approchez des deux lueurs, appuyez plusieurs fois sur X, puis récupérez la clé. Z active une courte protection.

[Créer un jeu avec Relais et récupérer une version précédente](RELAIS.md) · [ROM de démonstration](exemples/relais.gba)

Lancer Atelier GBA depuis le menu des applications ou avec `./atelier-gba`.

[Guide des scènes, des nœuds et du langage GBS](GUIDE.md)
[Feuille de route vers la version 2.0](ROADMAP-V2.md) · [Bilan de la version 1.0](ROADMAP.md)


Pour essayer **Aventure**, créez un projet avec ce modèle, lancez F5 et allez à droite. Au Bosquet, ramassez une pièce puis relancez F5 pour vérifier la reprise.

Pour les autres modèles, saisissez un nom dans le menu des projets puis choisissez **Patrouille** pour essayer les scènes liées ou **Plateforme** pour les animations repos, marche et saut. Ces modèles créent des projets indépendants. Les projets existants conservent leurs ressources.

Dans **luciole**, récupérer trois pièces et éviter les deux ennemis. Le record est conservé dans jeu/jeu.sav, propre au projet. Les boutons Réduire, Agrandir ou Restaurer et Fermer sont en haut à droite.

Pour tester le suivi vertical et les signaux personnalisés, ouvrir **ascension** ou lancer `./atelier-gba --project ascension`. Le modèle Ascension crée une copie indépendante à partir du menu des projets.

Pour essayer la plateforme, sélectionner **sommet** dans le menu des projets ou exécuter `./atelier-gba --project sommet`. Appuyer sur F5 et cliquer dans mGBA. Aller à droite, sauter avec X, atteindre le drapeau et avancer dans le dialogue avec X. Entrée recommence la partie.

Dans Orbite, appuyer sur F5 pour jouer. Attraper l’étoile à droite puis à gauche, puis appuyer sur Entrée pour recommencer.

Le menu en haut à gauche ouvre un projet, crée un jeu de départ ou duplique le projet courant avec les modifications en mémoire. Chaque projet s’ouvre dans sa propre fenêtre. Orbite utilise le fichier projet.json à la racine. Les autres projets sont dans projets/<nom>/ et disposent chacun de leur fichier projet.json, de leur journal et de leur ROM. Les anciennes démos sont conservées dans `archives/demos/`. Le dossier jeu contient les fichiers générés. Les modifications directes de ces fichiers peuvent être écrasées.

## Éditeurs

Créer les ressources avec + dans le groupe correspondant. Choisir un sprite pour dessiner, utiliser le clic droit pour effacer. Les morceaux enchaînent jusqu’à 16 motifs de 16 pas. Les effets ont 8 pas avec une enveloppe de volume modifiable. Cliquer sur une note active pour la retirer. La préécoute est approximative.

## Interface

**Ctrl+P** recherche une ressource par nom, extension ou dossier. **Ctrl+Maj+P** affiche aussi les commandes principales et les panneaux. Filtrez avec plusieurs mots, utilisez les flèches et confirmez avec Entrée. Échap ferme la palette. Le bouton loupe de la barre de titre donne accès à la même recherche.

Dans la vue 2D, zoomez à la molette, glissez avec le bouton central pour déplacer la vue et cliquez sur le pourcentage pour recadrer. Tracez un rectangle depuis une zone vide ou utilisez Maj + clic pour sélectionner plusieurs objets.

- Ctrl+S enregistre toutes les ressources. Fermer un onglet garde ses modifications en mémoire. Le script .gbs est stocké dans projet.json. La ROM compilée porte l’extension .gba.
- Faites glisser un panneau par son titre pour le déplacer. Le centre crée un groupe d’onglets et les bords divisent la zone. La barre latérale commande les six panneaux. F11 agrandit l’éditeur.
- Les onglets sont réordonnables. Ctrl+Z annule la dernière saisie dans le script.
- F4 vérifie les scènes et scripts attachés sans compiler la ROM. F6 lance la scène ouverte sans modifier la scène initiale enregistrée. F6 écrit dans essai/essai.gba. F8 reconstruit distribution/distribution.gba depuis la scène initiale.
- F7 lance le projet en mode diagnostic avec le journal dans Compilation et les collisions dans mGBA. La ROM et la sauvegarde de test sont dans `diagnostic/`.
- F5 enregistre, exporte, compile puis charge la ROM. Le bouton de redémarrage de mGBA charge la dernière ROM disponible sans recompiler. Cliquer sur la console pour lui donner le focus.
- Le crayon de l’inspecteur renomme un nœud avec aperçu des références. GBS accepte les chemins relatifs comme `$./Bip` et `$../Guide`.
- En cas d’erreur de script, le panneau de compilation indique la ligne et propose de l’ouvrir. Les messages du compilateur sont dans compilation.log.

## Développement

Le code Rust se trouve dans src/. Les scènes utilisent world.rs et scene.rs, le compilateur de scripts utilise script.rs et le code GBA commun se trouve dans runtime.hpp. Le thème est dans src/theme.css. Le prototype Python est conservé dans `archives/python/` pour référence. Les captures sont regroupées dans `docs/apercus/`. Butano utilise encore ses propres outils Python lors de la compilation.

## Format des projets

`projet.json` déclare son format (clé `format`, actuellement 3). Un projet d’un format plus ancien est mis à jour à l’ouverture si l’évolution est compatible. Sinon, l’EDI crée une copie migrée avec un rapport, `migration.txt`, sans toucher à l’original. Un projet plus récent que l’EDI est refusé. La clé facultative `dossiers` range les ressources dans des dossiers virtuels du panneau Projet, sans effet sur le jeu.

```sh
./atelier-gba --project mon_jeu --migrer     # crée projets/mon_jeu_f3 et affiche le rapport
```

## Paquets de ressources

Dans le groupe **Sprites**, ouvrez **Paquets de ressources**. Choisissez un manifeste local ou fournissez un dépôt GitHub public, un commit complet et le SHA-256 du manifeste obtenu auprès de son auteur. Le téléchargement utilise `curl` en HTTPS. Contrôlez la licence et les noms proposés avant de cliquer sur Installer. L’EDI conserve les ressources dans le projet pour les compilations hors ligne. F8 écrit les crédits dans `distribution/credits.txt`.

Pour exporter, sélectionnez les ressources par leur nom dans la commande. Indiquez uniquement une licence que vous êtes autorisé à appliquer. L’exemple suppose que les ressources vous appartiennent.

```sh
./atelier-gba --project mon_projet --paquet jardin 1.0 "Mon nom" CC0 arbre feuille
sha256sum projets/mon_projet/atelier-paquet.json
```

Le manifeste unique accepte au plus 256 sprites, sons ou musiques et 8 Mio. Le fichier existant est protégé contre l’écrasement. Une personne qui veut partager son paquet place elle-même le fichier à la racine de son dépôt. Aucune publication automatique. La vérification des empreintes et le chargement local sont testés. L’accès à un dépôt distant réel reste à valider.

## Plugins

Les plugins sont des bibliothèques Rust natives écrites avec la crate `atelier-plugin` du dossier plugin/. Ils peuvent ajouter des panneaux GTK4, lire et modifier le projet, et réagir aux événements de l’EDI. Le bouton Extensions, en bas de la barre latérale, ouvre leurs panneaux.

```sh
./atelier-gba --plugin new mon_plugin        # crée plugins/mon_plugin
./atelier-gba --plugin install mon_plugin    # compile et copie dans ~/.local/share/atelier-gba/plugins
./atelier-gba --plugin list
./atelier-gba --plugin disable libmon_plugin.so
./atelier-gba --plugin enable libmon_plugin.so
./atelier-gba --sans-plugins                 # démarre sans charger de plugin
```

Les cases du panneau **Extensions → Plugins** activent ou désactivent chaque bibliothèque au prochain lancement. L’EDI ne charge que les plugins du dossier de l’utilisateur, jamais ceux d’un projet. Un plugin s’exécute avec les mêmes droits que l’EDI : n’installer que des plugins de confiance. L’exemple exemples/plugins/inutilises liste les sprites inutilisés et permet de les supprimer.

## Installation Linux

L’archive de sources contient les modèles et les ROM de démonstration. Après extraction, entrez dans son dossier puis exécutez `./install-linux.sh`. Le premier téléchargement de Butano, des crates et de l’image de compilation nécessite une connexion si ces dépendances sont absentes. Pour reconstruire l’archive depuis les sources, utilisez `python3 packaging/source.py` avec Python 3.11 ou plus récent.

Sur Fedora, prévoir les paquets `git rust cargo gcc pkgconf-pkg-config gtk4-devel gtksourceview5-devel alsa-utils libretro-mgba podman`. Depuis ce dossier, lancer `./install-linux.sh` sans privilèges administrateur. Le script vérifie la révision de Butano, télécharge les composants absents, construit l’EDI avec Cargo.lock et exécute `./atelier-gba --doctor`. Le premier téléchargement nécessite Internet. Les compilations Podman se font ensuite hors réseau. Un dossier Butano existant à une autre révision est conservé. Le script ne modifie pas les paquets système.

Environnement testé sous Fedora avec Rust, Cargo, GTK4 et les bibliothèques de développement, aplay, libretro-mgba, Podman avec l’image identifiée dans devkitarm.lock et Butano dans vendor/butano. MGBA_CORE permet de changer le chemin de la bibliothèque. DEVKITARM ou WONDERFUL_TOOLCHAIN active la compilation native si configuré.

Depuis le répertoire du projet, après une modification des sources ou du chemin du projet, reconstruire avec `cargo build --locked`.

```sh
./atelier-gba
./atelier-gba --new mon_jeu
./atelier-gba --project initiation
./atelier-gba --project initiation --build
./atelier-gba --project sommet --build
./atelier-gba --project ascension --build
./atelier-gba --project luciole --build
./atelier-gba --export
./atelier-gba --project ascension --scene tour
./atelier-gba --project ascension --release
# Vérification complète F6 et distribution sur une copie d’Aventure
bash tests/distribution.sh
./atelier-gba --build
cargo test --locked
# Projet neuf, récupération et réouverture des copies sous GTK
bash tests/stabilite.sh
# Scénarios mGBA inclus dans l’archive
cargo test --locked three_beacons -- --ignored
cargo test --locked genre_campaigns -- --ignored
python3 tests/validation_sprites.py
./atelier-gba --project mon_voyage --diagnostic
BALISES_DEBUG=projets/mon_voyage/diagnostic/diagnostic.gba cargo test --locked diagnostic_cost -- --ignored --nocapture
# Capture dans un écran virtuel avec ImageMagick
xvfb-run -a -s '-screen 0 1240x780x24' bash tests/smoke.sh
# Tests GTK isolés avec Xvfb et XTest
bash tests/dock-interactions.sh --scene
bash tests/refs.sh
ATELIER_INSTANCE_TEST=1 bash tests/refs.sh
ATELIER_PROPERTIES_TEST=1 bash tests/refs.sh
ATELIER_DIAGNOSTIC_TEST=1 bash tests/refs.sh
ATELIER_ART_TEST=1 ATELIER_ANIMATION_TEST=1 ATELIER_PATROL_TEST=1 bash tests/refs.sh
# Compiler et lancer les deux modèles dans des copies temporaires
ATELIER_PATROL_TEST=1 bash tests/refs.sh
ATELIER_ANIMATION_TEST=1 ATELIER_PATROL_TEST=1 bash tests/refs.sh
# Peinture et compilation F6 sur une copie temporaire d’Ascension
bash tests/viewport.sh
```
