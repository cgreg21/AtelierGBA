# Créer un jeu avec Atelier GBA

**Nouveautés de la 2.0 alpha** — Consultez le [tutoriel Les Trois Balises](BALISES.md) pour les grandes cartes, les trois calques, les portails, les menus, les sauvegardes, le mixage et les profils de distribution. Les exemples ci-dessous décrivent aussi les anciens modes de carte à un, deux et quatre écrans.

Dans le modèle RPG, `RpgParty.value` passe à 1 après le nombre configuré de trames de déplacement. `RpgBattle.value` vaut zéro en attente, puis présente le numéro du prochain membre disponible, de 1 à 4. Le script remet cette valeur à zéro après la commande. Le modèle utilise trois membres et une réserve de points commune pour les deux adversaires.

Dans le modèle action, `ActionHero2D` contrôle les déplacements, l’impulsion lumineuse sur A et la protection sur B. `ActionEnemy2D` suit une patrouille ou se rapproche du héros. La poursuite est directe et ne contourne pas les obstacles. Les modèles et leurs scripts sont modifiables depuis l’EDI.

[Créer un jeu avec Relais et récupérer une version précédente](RELAIS.md) · [ROM de démonstration](exemples/relais.gba)

## Organiser son espace de travail
 
Dans **Outils**, cochez **Transparence et flou** pour rendre les panneaux translucides. Le bureau doit prendre en charge le flou d’arrière-plan. Le réglage est conservé par projet dans `.atelier-apparence`.

La barre de gauche affiche ou masque Système de fichiers (le panneau des ressources du projet, nommé comme dans Godot), Nœuds, Éditeur, Inspecteur, mGBA, Compilation et Animation. Nœuds, Inspecteur et Animation suivent la scène active. Une disposition enregistrée avant l’arrivée du panneau Animation le reçoit en onglet à côté de l’Inspecteur. Les onglets de l’éditeur peuvent changer d’ordre et restent ensemble quand on déplace l’éditeur.

- Faites glisser le titre d’un panneau au centre d’un autre pour les regrouper en onglets. Vous pouvez aussi choisir **⋮ → Ajouter comme onglet…** puis le panneau cible.
- Faites glisser un onglet dans la rangée pour changer l’ordre. Sa croix masque le panneau. Cliquez sur son icône dans la barre de gauche pour le retrouver. L’ordre et la sélection sont conservés par projet.
- Pour sortir un panneau du groupe, faites glisser son titre sous les onglets vers un bord ou utilisez le menu ⋮. Les bords divisent la zone. Pour échanger deux panneaux, décalez le pointeur à gauche ou à droite du centre jusqu’à voir **Échanger**.
- Faites glisser un séparateur pour régler les dimensions. Le menu ⋮ permet aussi de placer le panneau sur un bord de la fenêtre ou de le masquer.
- Cliquez sur l’icône de fenêtre à côté du menu pour détacher un panneau. Fermez la fenêtre flottante pour le réinsérer.
- F11 permet de se concentrer sur l’éditeur. Sous 990 pixels de largeur ou 620 pixels de hauteur, la zone principale affiche un panneau à la fois. Utilisez la barre de gauche pour changer de panneau. Agrandissez la fenêtre pour retrouver les panneaux côte à côte.
- Le dernier bouton en bas à gauche rétablit la disposition initiale, celle de Godot décrite ci-dessous. Chaque projet conserve sa disposition dans `.atelier-disposition.json`. Le bureau gère la position des fenêtres flottantes.

**Disposition Édition 2D** — Dans le menu **⋮** de n’importe quel panneau, choisissez **Disposition Édition 2D**, ou recherchez cette commande avec **Ctrl + Maj + P**. Comme dans Godot, l’arbre des nœuds est en haut à gauche et le projet en dessous, la scène au centre et l’inspecteur à droite. Compilation, Animation et mGBA partagent les onglets du bas. C’est la disposition d’un projet qui n’en a pas encore enregistré. Elle est enregistrée pour le projet ; les panneaux restent déplaçables.

**Lecture et écrans, comme dans Godot** — À droite de la barre supérieure, trois boutons jouent le projet (F5), essaient la scène éditée (F6) et arrêtent le jeu dans mGBA. Le menu à côté décrit F5 à F8. Quand un script est affiché, l’arbre des nœuds et l’inspecteur gardent la dernière scène éditée, et F6 lance cette scène. **Ctrl + F1** revient à la dernière scène affichée, ou ouvre la scène initiale. **Ctrl + F3** revient au dernier script, ou ouvre le script de la scène éditée.

**Barre de l’arbre des nœuds, comme dans Godot** — De gauche à droite : **+** crée un nœud enfant (Ctrl + Maj + A), le lien instancie une scène ou extrait une branche, puis viennent le filtre et le bouton de script. Sur un nœud sans script, ce bouton crée `nom_du_nœud.gbs` avec `extends` et le type du nœud, l’attache et l’ouvre. Sur un nœud qui a un script, il l’en détache ; le fichier reste dans le projet, signalé comme script attaché à aucun nœud. La ligne du dessous garde le graphe des scènes, la duplication de branche, Annuler et Rétablir.

**Clic droit sur un nœud** — Comme dans Godot, le clic droit sélectionne le nœud et ouvre son menu : ajouter un nœud enfant, instancier une scène enfant, renommer, dupliquer la branche, copier son chemin `$Nom` pour un script, attacher ou détacher un script, ouvrir son script, masquer ou afficher, et supprimer. La suppression reste réservée aux nœuds sans enfant, hors racine.

**Raccourcis de l’arbre, comme dans Godot** — Après un clic sur un nœud dans l’arbre ou dans la vue 2D : **F2** renomme, **Ctrl + D** duplique la branche, **Suppr** supprime après confirmation, **Ctrl + Maj + C** copie `$Nom`, **Ctrl + ↑** et **Ctrl + ↓** font passer le nœud avant ou après son frère. Ces touches sont sans effet pendant une saisie, par exemple dans le filtre.

**Glisser une ressource sur un nœud** — Comme dans Godot, faites glisser un fichier du panneau Système de fichiers sur une ligne de l’arbre des nœuds. Une scène s’instancie sous ce nœud, nommée d’après elle (`victoire` donne `Victoire`, puis `Victoire2`…). Un script s’attache au nœud. Un sprite, une musique ou un effet sonore devient sa ressource si son type en utilise une ; sinon la barre d’état explique le refus. Chaque dépôt s’annule avec Annuler.

**Inspecteur** — Les propriétés sont regroupées en sections repliables : Nœud, Transformation, Comportement, Ressources, variables de script et valeurs héritées des instances. Le champ **Filtrer les propriétés…** recherche les libellés, les noms GBS (`speed`, par exemple) et les sections. Une recherche ouvre les sections trouvées ; effacer la recherche restaure leur état de repli, conservé pendant l’ouverture de la scène. Les champs numériques ordinaires ont une flèche de retour à la valeur par défaut du type de nœud. Ce retour s’annule avec le bouton Annuler de la scène. Les exports et les instances conservent leurs commandes de retour aux valeurs héritées. L’inspecteur modifie toujours le nœud principal d’une sélection multiple.

## Personnaliser la coloration GBS

Ouvrez **Outils → Options de l’EDI** ou appuyez sur **Ctrl + virgule**. Le raccourci fonctionne aussi quand le menu Outils est masqué dans une fenêtre étroite.

**Thème de coloration.** **Système** suit le thème GTK. Les autres thèmes colorent tout l’éditeur : texte, marge des numéros, ligne courante, sélection, parenthèse correspondante, espaces pointillés et mini-carte.

- Sombres : **Monokai**, **Dracula**, **Darcula**, **One Dark**, **Tokyo Night**, **Catppuccin Mocha**, **Nord**, **Gruvbox sombre**, **Solarized sombre**, **Minuit**, **Graphite**, **Forêt**.
- Clairs : **Solarized clair**, **GitHub clair**, **Papier**.
- **Contraste élevé**, sur fond noir.

La coloration distingue les mots de contrôle (`if`, `for`, `return`…), les déclarations (`var`, `func`, `signal`, `extends`, `@export`), le nom qu’elles déclarent, les constantes `true` et `false`, les éléments intégrés (`Input`, `Save`, `self`, `delta`, `change_scene`…), les types (`int`, `float`, `Platformer2D`…), les appels, les propriétés après un point, les nœuds `$…`, les nombres, les chaînes, les commentaires et les opérateurs. Certains thèmes mettent les commentaires en italique ou les mots-clés en gras.

**Thèmes personnels.** **Dossier des thèmes** ouvre `~/.config/atelier-gba/themes` et y dépose `exemple.json.txt`. Copier ce fichier en `mon-theme.json`, changer le nom et les couleurs, puis **Recharger**. Seuls `name`, `background` et `foreground` sont obligatoires ; une couleur absente reprend celle d’une catégorie voisine, par exemple `control` celle de `keyword`. Les clés sont `line`, `selection`, `gutter`, `keyword`, `control`, `declaration`, `constant`, `builtin`, `type`, `function`, `definition`, `member`, `node`, `number`, `string`, `comment`, `operator`, `italic_comments` et `bold_keywords`. Un fichier peut aussi contenir un tableau de thèmes. Un thème invalide est ignoré, et un thème personnel du même nom qu’un thème fourni le remplace.

La taille du texte suit le système ou se règle de 10 à 30 px, aussi avec Ctrl + molette dans l’éditeur. L’aperçu et les scripts ouverts changent immédiatement. **Réglages système** réinitialise les deux choix.

Ces préférences sont communes aux projets et conservées dans `$XDG_CONFIG_HOME/atelier-gba/editeur.json` (par défaut `~/.config/atelier-gba/editeur.json`). Les autres fenêtres déjà ouvertes reprennent le choix à leur prochain lancement. Le thème des panneaux et les couleurs du jeu restent inchangés.

## Gestionnaire de projets

Comme Godot, l’atelier lancé sans projet ouvre le **gestionnaire de projets** :

- **Liste** : les dossiers de projet récents. Le champ de recherche filtre par nom ou par chemin. Le menu trie (récents d’abord, nom A → Z ou Z → A).
- **Ouvrir**, ou double-clic : ouvre le projet dans sa fenêtre et ferme le gestionnaire.
- **Nouveau projet…** : un nom, un emplacement (par défaut `~/Projets GBA`, ou **Choisir…**) et un modèle. Le dossier est créé puis ouvert.
- **Importer un dossier…** : ajoute à la liste un dossier qui contient `projet.atelier`.
- **Retirer de la liste** : oublie le projet, sans rien supprimer sur le disque.

Le menu à côté d’Atelier GBA propose aussi **Gestionnaire de projets…**. En ligne de commande, `--project` accepte un chemin de dossier source, ou le nom d’un dossier de `projets/`.

### Dossier source

Un projet est un dossier qui ne contient que ses sources :

| Fichier | Contenu |
|---|---|
| `projet.atelier` | Réglages : scène initiale, format, ordre des ressources… (l’équivalent de `project.godot`) |
| `nom.scene` | Une scène, ses nœuds en JSON |
| `nom.gbs` | Un script GBS |
| `nom.bmp` | Un sprite, BMP 8 bits sur la palette de l’atelier |
| `nom.musique`, `nom.son` | Une musique ou un effet sonore, dans la notation de l’éditeur audio |

Les dossiers du panneau Système de fichiers sont de vrais sous-dossiers. Ranger, renommer ou supprimer une ressource déplace ou retire son fichier au prochain Ctrl+S. Seuls les fichiers modifiés sont réécrits. À l’ouverture, chaque fichier reconnu, sous-dossiers compris, devient une ressource. Un nom de fichier doit suivre les règles habituelles (minuscules, chiffres et `_`) et n’être pris qu’une fois, tous genres confondus. Un BMP 8, 24 ou 32 bits dessiné ailleurs est ramené aux couleurs de la palette les plus proches. Les fichiers et dossiers cachés, comme `.git`, sont ignorés.

Les compilations (`jeu/`, `essai/`, `diagnostic/`), `compilation.log`, la disposition des panneaux, les copies de secours et la version précédente du projet restent hors du dossier, dans `~/.cache/atelier-gba/projets/`. Une modification faite sur le disque pendant que le projet est ouvert n’est relue qu’à la prochaine ouverture. D’ici là, Ctrl+S ne touche pas aux fichiers ajoutés ou modifiés ailleurs, par exemple par `git pull`, sauf si la même ressource a aussi changé dans l’EDI : c’est alors la version de l’EDI qui est gardée. Les réglages de `projet.atelier` suivent la même règle.

## Choisir un projet

Ouvrir le menu à côté d’Atelier GBA. Choisir **Aventure**, **Plateforme** ou **Patrouille** pour partir d’un modèle. Pour conserver l’original, entrer un nom en minuscules et cliquer sur **Dupliquer**. **Nouveau** crée un projet minimal avec les contrôles et les ressources de base.

| Touche | Effet |
|---|---|
| Ctrl+S | Enregistrer les ressources du projet |
| F4 | Valider les scènes et les scripts attachés, et ouvrir **Problèmes** s’il y a des erreurs |
| F5 | Compiler depuis la scène initiale et jouer |
| F6 | Compiler et jouer la scène éditée, même depuis son script |
| Ctrl+F1 | Revenir à la dernière scène affichée |
| Ctrl+F3 | Revenir au dernier script affiché |
| F2 · Ctrl+D · Suppr | Renommer, dupliquer ou supprimer le nœud sélectionné (arbre ou vue 2D) |
| Ctrl+↑ · Ctrl+↓ | Faire passer le nœud avant ou après son frère |
| Ctrl+Maj+C | Copier le chemin `$Nom` du nœud |
| F7 | Lancer le diagnostic |
| F8 | Construire la ROM de distribution |
| Ctrl+Échap | Annuler la compilation en cours |

## Ranger et retrouver les ressources

Sous la recherche, la barre du panneau Système de fichiers choisit la vue : **par genre** (scènes, scripts, sprites, musiques, sons, chacun avec ses dossiers) ou **par dossier**, comme le Système de fichiers de Godot : chaque dossier montre ses sous-dossiers puis ses fichiers, tous genres mêlés. Le bouton de tri ouvre un menu :

- **Trier** : ordre du projet, nom A → Z ou nom Z → A ;
- **Afficher** : un genre par case à cocher ;
- **Inutilisées seulement** : les ressources qu’aucune scène ni aucun script n’utilise.

Dans la vue par dossier, un clic droit sur un dossier le renomme ou le dissout pour tous les genres à la fois. Les boutons **+** de création restent dans la vue par genre.

Le champ **Rechercher** en haut du panneau Système de fichiers filtre les scènes, scripts, sprites, musiques et effets sonores par nom ou par dossier, sans tenir compte de la casse. Plusieurs mots doivent tous être trouvés : `robot héros` garde les ressources dont le nom ou le dossier contient les deux. Chaque groupe affiche alors son nombre de résultats et tous les dossiers sont ouverts. Échap efface la recherche.

Un clic droit sur une ressource ouvre la liste de ses **usages** :

- nœuds qui l’affichent, la jouent ou l’utilisent comme script ;
- images d’une suite ou d’une animation, avec le nombre d’images ;
- tuiles d’une TileMap ;
- instances d’une scène, scène initiale, lignes `change_scene` et `fade_to_scene`.

Un clic sur un usage ouvre la scène et sélectionne le nœud, ou ouvre le script à la bonne ligne. Une ressource sans usage apparaît estompée dans le panneau : la supprimer ne casserait rien.

Le même menu range la ressource dans un **dossier virtuel**. Saisir un chemin, par exemple `Personnages/Héros`, puis Entrée, ou choisir un dossier existant. Un chemin vide remet la ressource à la racine. Un dossier compte au plus 4 niveaux de 32 caractères. Il disparaît quand il ne contient plus rien. Un clic sur un dossier le replie, un clic droit le renomme, sous-dossiers compris, ou le dissout : son contenu remonte d’un niveau.

### Renommer ou supprimer une ressource

Le menu du clic droit propose aussi **Renommer…** et **Supprimer…**. La fenêtre montre, avant toute modification, chaque référence qui va changer :

- ressource, suite d’images, images d’animation et tuiles des nœuds, préfixes `!` et `^` conservés ;
- script attaché, instance de scène et scène initiale ;
- premier argument de `change_scene` et `fade_to_scene` dans les scripts, hors commentaires.

Le nouveau nom suit les règles habituelles et ne doit être pris par aucune scène ni ressource. Le dossier virtuel suit la ressource.

Une ressource inutilisée se supprime directement. Une ressource qui sert encore demande un remplacement de même type, et de même taille pour un sprite ; chaque usage passe au remplacement avant la suppression. Une scène initiale supprimée est remplacée comme scène initiale. Le projet garde toujours au moins une scène.

Un renommage ou une suppression qui rendrait invalide un projet jusque-là valide est refusé, avec l’erreur de F4. Les onglets de la ressource et des scènes ou scripts modifiés sont fermés puis rouverts : leur historique d’annulation local repart de zéro. L’opération entière, ressource et références comprises, reste annulable depuis n’importe quel onglet avec **Ctrl+Alt+Z**, et rétablie avec **Ctrl+Alt+Maj+Z**. La palette de commandes propose aussi « Annuler le renommage… ». Si le projet a changé depuis, l’annulation est refusée : annuler d’abord ces modifications dans leurs éditeurs. Une modification faite après une annulation efface le rétablissement. Le changement n’est écrit sur le disque qu’avec Ctrl+S. Revenir exactement à l’état enregistré efface l’indicateur « Modifié ».

Dans un dossier source, les dossiers sont de vrais sous-dossiers. Ils ne modifient ni les noms des ressources, ni le C++ généré, ni la ROM.

## Format de projet

AtelierGBA accepte uniquement le format 4. La clé `format` est obligatoire dans `projet.atelier`. Un fichier incompatible est refusé à l’ouverture. Les anciens formats ne sont plus lus.

Chaque sprite définit `width`, `height` et `pixels`, y compris en 16 × 16. Chaque tileset définit `tiles` et un dictionnaire `terrains`. Chaque entrée associe un nom à une liste de 16 ou 47 sprites.

## Menu Lancer et progression

La flèche à côté du bouton ▶ ouvre le menu **Lancer**. Il décrit chaque commande avec sa touche, son effet et sa ROM :

- **F5 · Jouer** produit `jeu/jeu.gba` ;
- **F6 · Essayer la scène ouverte** produit `essai/essai.gba` ;
- **F7 · Diagnostic** produit `diagnostic/diagnostic.gba` ;
- **F8 · ROM de distribution** produit `distribution/distribution.gba`.

Sous chaque commande, le menu indique la taille de la dernière ROM produite, ou qu’elle n’a pas encore été compilée. Il propose aussi F4, l’export des sources Butano sans compiler, et l’annulation.

Pendant une compilation, l’EDI reste utilisable. Une barre en haut du journal montre la commande en cours, le temps écoulé et la dernière ligne de Butano. La progression est estimée d’après la dernière compilation réussie du même type pendant la session ; la première fois, la barre oscille seulement. **Annuler**, ou Ctrl+Échap, arrête `make` et ses compilateurs, ou le conteneur Podman.

## Panneau Problèmes

Le panneau **Compilation** a deux onglets, **Journal** et **Problèmes**. Problèmes réunit, en tête de liste les erreurs puis les avertissements :

- **GBS** : la première erreur de chaque script, avec sa ligne et le nœud qui le porte, et un avertissement pour un script attaché à aucun nœud ;
- **F4** : chaque scène ou nœud invalide, sans s’arrêter au premier ;
- **Compilation** : les erreurs de la dernière compilation ratée, oubliées dès qu’une compilation réussit.

La liste se met à jour peu après chaque modification. Le titre de l’onglet indique le nombre de problèmes. Cliquer sur une entrée, ou la choisir au clavier puis appuyer sur Entrée, ouvre le script à la ligne, la scène avec le nœud sélectionné, ou la ressource. Une entrée sans endroit précis renvoie au journal. Le champ de filtre cherche dans le message, l’endroit et l’origine, et **Erreurs seulement** masque les avertissements. F4 et une compilation ratée ouvrent l’onglet Problèmes ; F5, F6, F7 et F8 reviennent au journal.

## Exporter une ROM de distribution

F5 utilise `jeu/jeu.gba`, F6 utilise `essai/essai.gba` et F7 utilise `diagnostic/diagnostic.gba`. Chaque ROM possède sa propre sauvegarde. Le bouton de redémarrage de mGBA recharge la dernière cible jouée dans la session.

Appuyez sur **F8** ou cliquez sur l’icône du paquet dans la barre supérieure. L’EDI enregistre le projet et compile dans un dossier temporaire vide. La scène initiale du projet est utilisée même après F6. Une fois la compilation réussie, récupérez **distribution/distribution.gba** dans le dossier du projet. Seule la ROM est à distribuer. Une sauvegarde de progression déjà présente chez le joueur peut le ramener à son dernier point de reprise.

La dernière ROM distribuable reste en place si la compilation échoue. Le panneau Compilation indique le chemin, la taille du fichier, la durée de compilation et les tailles des ressources traitées quand Butano les fournit. Consultez `compilation.log` pour le détail des erreurs. Le compteur i/s affiche la cadence de l’émulateur sur votre ordinateur, mesurée sur environ une seconde. Cette valeur ne prédit pas la vitesse sur une console physique.

Le menu **Outils** affiche les vérifications du démarrage. Sur une fenêtre étroite, utilisez aussi `./atelier-gba --doctor` dans le terminal.

## Jouer à Luciole

Créer un projet **Luciole** depuis le menu des projets, lancer avec F5 et cliquer dans la console. Aller à droite pour récupérer les deux premières pièces, éviter la patrouille verticale puis monter chercher la troisième. Entrée relance la partie après une victoire ou une défaite. Le modèle crée une copie avec son propre record.

- Player2D et Platformer2D ont une vie initiale de 1 à 99 et une durée de protection en images. Après un contact, le personnage clignote pendant cette durée. Les propriétés en lecture seule sont `$Hero.health`, `$Hero.score`, `$Hero.invincible`, `$Hero.hurt` et `$Hero.picked`. Les deux dernières sont vraies pendant une image. Le script décide du changement de scène à zéro vie.
- Enemy2D suit un trajet horizontal ou vertical centré sur sa position. Trajet donne la distance de chaque côté en pixels. Zéro le rend immobile. Le mouvement ignore le terrain. Choisir la vitesse, le rayon de contact et les dégâts. La propriété running permet de suspendre la patrouille.
- Pickup2D disparaît au premier contact avec un joueur, ajoute les points configurés et active collected pour une image.
- Particles2D projette de 2 à 12 sprites. Régler la vitesse et la durée en images. Sélectionner le nœud pour prévisualiser. Un nouvel appel remplace la rafale précédente.

```gdscript
extends Node2D

func _on_Hero_picked():
    Save.submit($Hero.score)

func _on_Piece1_collected():
    $Eclat.burst($Piece1)

func _on_Hero_hurt():
    $Eclat.burst($Hero)

func _process(delta):
    $Record.value = Save.best()
```

Le record est un entier compris entre 0 et 32000. Save.submit ne le remplace que si le score augmente. Dans mGBA intégré, le fichier jeu/jeu.sav de 32 Kio enregistre la SRAM du projet. Les fichiers non reconnus sont conservés sans modification. Le record est indépendant de la progression.

## Jouer à Aventure et reprendre une partie

Créez un projet **Aventure** depuis le menu des projets. Lancez F5, cliquez dans mGBA puis allez vers la droite. La première pièce ouvre le Bosquet. Prenez une pièce dans ce deuxième niveau et relancez F5. Le personnage repart de son point de départ dans le Bosquet, avec 10 points et deux pièces restantes. Après la victoire ou la défaite, Entrée efface la progression et recommence au Jardin, record conservé.

Pour ajouter cette fonction à votre jeu, attachez ce script à la racine d’une scène contenant un joueur nommé Hero.

```gdscript
extends Node2D

func _ready():
    Save.checkpoint()

func _on_Hero_picked():
    Save.submit($Hero.score)
    Save.checkpoint()
```

La commande enregistre la scène courante à la fin de l’image. Pour reprendre au niveau suivant, appelez-la dans le `_ready()` du niveau suivant. La ROM restaure avant `_ready()` les Pickup2D déjà ramassés et le score du premier joueur de chaque scène. La position, la vie et les variables de script reprennent leurs valeurs initiales. Appelez `Save.clear_progress()` avant de revenir au premier niveau pour recommencer.

**Emplacements de sauvegarde.** Trois parties indépendantes peuvent coexister, numérotées de 0 à 2. `Save.load(1, "village")` ouvre l’emplacement 1 et reprend son dernier point de reprise, ou commence au village s’il est vide. La progression, les Pickup2D ramassés, les cases `Save.get` et les variables `@save` appartiennent ensuite à cet emplacement. Le record reste commun. `Save.slot_used(1)` indique si l’emplacement contient une partie, par exemple pour afficher « vide » dans un menu. Un projet qui appelle `Save.load` démarre toujours sur sa scène initiale, qui joue le rôle d’écran titre : rien n’est repris ni enregistré avant le premier `Save.load`. L’emplacement 0 occupe la place de la sauvegarde des versions précédentes, qui reste donc lisible. Pour effacer un emplacement, l’ouvrir puis appeler `Save.clear_progress()`. F6 ignore `Save.load` et démarre directement dans la scène demandée.

```gdscript
func _process(delta):
    if Input.is_action_just_pressed("a"):
        Save.load(0, "village")
    elif Input.is_action_just_pressed("b"):
        Save.load(1, "village")
```

Les projets utilisant ces commandes acceptent jusqu’à 32 scènes, instances sources comprises. F6 ignore la progression et désactive ces deux commandes pendant le test. F7 utilise sa propre sauvegarde. Si vous modifiez les noms, types ou l’ordre des nœuds ou des scènes, la ROM peut ignorer la progression devenue incompatible et bloquer ses mises à jour. Pour repartir de zéro, fermez le jeu puis archivez le fichier .sav du projet sous un autre nom.

## Composer avec le tracker

Une nouvelle musique s’ouvre dans un **tracker multipiste**, à la manière de FastTracker 2. Le morceau est exporté en module **XM**, que Butano joue avec Maxmod comme les MOD, S3M et IT. Il compte de 1 à 16 pistes : Butano n’en mixe pas davantage, et chacune coûte du temps processeur sur la GBA.

**La grille** — Chaque ligne est un pas, chaque colonne une piste. Une case se lit `C-4 01 40 A0F` : la note, l’instrument (hexadécimal), le volume de 00 à 40 et un effet XM avec son paramètre. `===` relâche la note. Les lignes sont marquées toutes les 4 et 16 lignes. Un clic sur l’en-tête d’une piste la rend muette à l’écoute.

**Saisir** — Cliquez dans la grille, puis jouez sur le clavier comme sur un piano : la rangée Z S X D C V G B H N J M donne une octave, la rangée Q 2 W 3 E R 5 T 6 Y 7 U I l’octave au-dessus, à la même place en AZERTY qu’en QWERTY. La touche ² relâche la note. La note prend l’instrument choisi et l’octave du réglage **Octave** (* et / du pavé numérique) ; on l’entend en la saisissant. Le curseur descend du nombre de lignes de **Pas**. Dans les colonnes instrument, volume et effet, tapez les chiffres hexadécimaux.

| Touche | Effet |
|---|---|
| Flèches, Tab, Pg préc./suiv., Début, Fin | Déplacer le curseur |
| Maj + déplacement, ou glisser | Sélectionner un bloc ; Ctrl+A sélectionne tout le motif |
| Suppr | Effacer le champ, ou la sélection |
| Inser, Retour arrière | Décaler la piste vers le bas ou vers le haut |
| Ctrl+C, Ctrl+X, Ctrl+V | Copier, couper, coller un bloc |
| Ctrl+↑ / Ctrl+↓ (avec Maj : une octave) | Transposer la sélection d’un demi-ton |
| Ctrl+Pg préc./suiv. | Position précédente ou suivante |
| Espace, Entrée, Échap | Jouer le morceau, jouer le motif, arrêter |
| Ctrl+Z, Ctrl+Y | Annuler, rétablir |

**Ordre des motifs** — À gauche, la liste des positions jouées l’une après l’autre. **+** répète le motif à la position suivante, **Nouveau** ajoute un motif vide, **Cloner** une copie modifiable à part, **−** retire la position et les flèches la déplacent. Le réglage **Motif** change le motif joué à cette position, **Lignes** sa longueur (1 à 256). **Vitesse** (ticks par ligne) et **BPM** règlent le tempo ; les effets F, B et D le changent en cours de morceau.

**Instruments** — **Nouveau** crée un instrument synthétique (carré, impulsion, triangle, dent de scie, sinus, bruit), juste en Do 4. **WAV…** remplace son échantillon par un fichier WAV, converti en 8 bits à 16 kHz et accordé. Réglez le volume, la transposition en demi-tons, l’accord fin et la boucle ; la zone verte de l’onde montre la boucle. Supprimer un instrument retire ses notes de leur instrument.

**Importer et exporter** — **Importer…** remplace le morceau par un module MOD, S3M, XM ou IT, par exemple ceux des exemples de Butano. La barre d’état indique ce qui est perdu : enveloppes, instruments à plusieurs échantillons (seul celui du Do 4 est gardé), échantillons IT compressés, boucles aller-retour jouées en boucle simple, effets sans équivalent XM. **Exporter .xm…** écrit le morceau pour OpenMPT ou MilkyTracker.

**Écouter** — L’écoute calcule le mixage à 16 kHz comme le jeu, avec les effets courants (volume, glissés, portamento, arpège, tempo, sauts, coupures). Le vibrato, le trémolo, les enveloppes et le panoramique ne sont joués que dans le jeu.



## Composer et régler un effet

Ouvrez **orbite.mod** dans Aventure. Les chevrons parcourent les motifs, **+** insère 16 pas vides, **Copier** duplique le motif courant, les flèches changent son ordre et **−** le supprime. Il reste toujours entre 1 et 16 motifs. Cliquez pour placer ou retirer une note. **Écouter** joue le morceau depuis le premier motif. La ROM le joue en boucle à 125 BPM. La préécoute synthétise les notes et le mixage de mGBA peut différer.

Ouvrez **laser.wav** et cliquez sur **Volume**. Les huit colonnes règlent le volume de 0 à 8 par intervalles de 40 ms. Le clic droit met un point à zéro. Le volume évolue progressivement entre deux points et finit à zéro. Cliquez de nouveau sur **Volume** pour éditer les notes. Les anciens effets gardent leur volume constant jusqu’à la première modification de l’enveloppe. La préécoute et l’export produisent le même WAV.

## Jouer à Ascension

Créer un projet **Ascension** depuis le menu des projets, puis appuyer sur F5. Le projet créé est une copie indépendante du modèle.

1. Cliquer sur la console. Maintenir Droite et appuyer sur X pour sauter. Relâcher Droite au-dessus de la plateforme suivante. Répéter jusqu’au cristal.
2. Traverser le cristal pour rendre le drapeau visible. Continuer jusqu’au sommet. Bas permet de descendre à travers une plateforme.
3. Au drapeau, utiliser X pour lire les deux pages puis Entrée pour revenir au départ.

## Caméra et terrain sur quatre écrans

Dans Camera2D, activer **Suivi vertical**. La carte passe à 30 × 20 tuiles, soit 480 × 320 pixels. Le centre de la caméra se déplace de 0 à 240 en X et de 0 à 160 en Y. Les deux curseurs de la vue 2D parcourent la carte. La cible de la barre d’outils recentre la vue sur la caméra. Sélectionner un objet dans l’arbre le cadre dans la vue.

La TileMap propose trois modes de peinture. Décor laisse passer le joueur. Solide bloque les déplacements dans toutes les directions. Traversable crée un plancher pour Platformer2D, repéré par un trait vert dans l’éditeur. Le personnage peut passer dessous, sauter à travers, atterrir dessus et redescendre en maintenant Bas. Repeindre une case pour changer son mode.

Sur le terrain étendu, le sol de la dernière rangée place le centre du robot à Y = 216. Pour gérer une chute, tester une coordonnée supérieure à 240, par exemple `if $Hero.position.y > 248:`. Effacer les tuiles du bas avant de désactiver le suivi vertical. La validation signale les tuiles qui seraient hors champ.

## Variables modifiables dans l’inspecteur

Dans le menu des projets, créez un nouveau projet **Patrouille**. Ouvrez jardin et sélectionnez Garde. Dans l’inspecteur, changez **vitesse** et décochez **clignote**. Ces variables sont déclarées en tête de patrouille.gbs.

```gdscript
@export var vitesse = 1
@export var clignote = true
```

Utilisez un entier de −32000 à 32000 ou un booléen. La valeur de l’instance est prioritaire sur celle de la scène source, puis sur la valeur du script. La flèche à côté du champ restaure la valeur héritée. Dans cet exemple, vitesse règle le mouvement horizontal du script. Le réglage Vitesse du nœud contrôle la patrouille verticale. Recompilez pour appliquer les changements dans mGBA.

## Diagnostic F7

Appuyez sur **F7** ou utilisez le bouton F7 dans mGBA. Le projet démarre sur la scène initiale. Prenez une pièce en allant vers la droite. Dans Compilation, comparez le score de Hero et la valeur de World_butin avec le compteur Or affiché dans le jeu.

- Les contours verts dans mGBA indiquent les zones des joueurs, ennemis, objets à ramasser, Area2D et StaticBody2D. Le bouton ◇ de la vue 2D reste disponible pour les tuiles.
- Le journal conserve les 100 derniers événements, les plus récents en premier. Chaque ligne affiche le numéro d’image, le nom et une valeur entière. Pour les signaux personnalisés, seule la partie entière du premier argument est affichée. La limite est de 32 événements par image.
- Le journal indique aussi l’origine GBS de chaque entrée dans un récepteur, émission de signal, changement de scène et appel à Save, sous la forme `partie.gbs:12 butin.emit`. Cliquer sur une telle ligne ouvre le script à la ligne indiquée. Par exemple, un garde qui déclenche deux fois une alerte fait apparaître deux lignes `garde.gbs:N alerte.emit` dans la même trame.
- Sous la barre de mGBA, une ligne indique la scène en cours, le numéro de trame et la position dans le monde du nœud sélectionné dans l’éditeur, s’il existe dans cette scène. Les variables GBS de ce nœud suivent, par exemple `Hero 40, 56 · points 12 · actif oui`. Les tableaux, les textes et les dictionnaires ne sont pas affichés, et le suivi est limité à 128 variables par scène.
- **Points d’arrêt** · dans un script, F9 ou un clic dans la marge place un point d’arrêt, marqué ●, sur la ligne du curseur. C’est possible sur une ligne `func _on_…`, un `emit`, un `change_scene`, un `fade_to_scene` ou un appel à `Save`. Pendant F7, le jeu se met en pause à la fin de la trame où cet événement se produit, et le script s’ouvre sur la ligne. La barre d’état indique l’événement et la trame. › avance d’une trame et ▶ reprend. Les points d’arrêt durent jusqu’à la fermeture de l’EDI. Un point d’arrêt qui ne tombe plus sur une ligne possible après une modification est retiré.
- Le bouton pause fige le jeu. Le bouton **›** à sa droite avance d’une trame et met en pause si le jeu tournait. Le journal, les contours et la position du nœud sont mis à jour à chaque pas.
- La ROM `diagnostic/diagnostic.gba` et sa sauvegarde sont séparées de `jeu/jeu.gba` et de la sauvegarde normale. F5 produit la ROM de distribution sans instrumentation.

## Signaux personnalisés

Comme dans Godot, le panneau de l’inspecteur a deux onglets : **Inspecteur** et **Nœud**. L’onglet Nœud, aussi ouvert par le bouton **Signaux et groupes** de l’inspecteur, montre les **Signaux** et les **Groupes** du nœud sélectionné.

- **Signaux** : ceux déclarés par le script du nœud, puis les signaux intégrés sous leur classe (`timeout` du Timer, `body_entered` de l’Area2D, `collected` du Pickup2D, `finished` de DialogBox et ChoiceMenu, `picked` et `hurt` des personnages sous CharacterBody2D). Sous chaque signal, une flèche liste ses récepteurs ; un clic ouvre le script sur la fonction.
- **Connecter…** ouvre le dialogue « Connecter un signal » : l’arbre de la scène, où choisir le nœud récepteur. Les nœuds sans script, les instances, les scripts partagés par plusieurs nœuds et les récepteurs déjà connectés sont grisés. **Connecter** ajoute `func _on_Émetteur_signal(arguments):` et `pass` à la fin du script et l’ouvre. Le nom de la fonction est imposé : c’est lui qui fait la connexion. Pour déconnecter, supprimer la fonction du script. Une seule annulation retire la fonction.

Dans Ascension, sélectionner Cle et ouvrir l’onglet **Nœud**. Le script cle.gbs est attaché à Cle, une Area2D.

```gdscript
extends Area2D
signal trouvee

func _on_Cle_body_entered():
    self.hide()
    trouvee.emit()
```

Le script de World reçoit le signal grâce au nom de la fonction. Voici un exemple minimal.

```gdscript
extends Node2D

func _on_Cle_trouvee():
    $Drapeau.show()
```

Déclarer les signaux avant les fonctions. La réception utilise le format `_on_NomDuNoeud_nomDuSignal`. Ctrl+Espace propose les signaux déclarés dans la scène. Les signaux sont locaux à une scène. Plusieurs scripts peuvent écouter le même signal. La livraison a lieu à l’image de jeu suivante, après une éventuelle pause de dialogue. Plusieurs émissions identiques dans une image déclenchent un seul appel par récepteur. Les suffixes timeout, finished, body_entered, picked, hurt et collected sont réservés aux événements intégrés.

### Transmettre des valeurs

Un signal personnalisé accepte jusqu’à quatre arguments numériques. Les arguments sont transmis par position. Si plusieurs émissions se produisent pendant la même image, la dernière fournit les valeurs reçues. Les signaux intégrés gardent leur signature sans argument.

```gdscript
extends Node2D
signal butin(total, vies)

func _on_Hero_picked():
    butin.emit($Hero.score, $Hero.health)

func _on_World_butin(total, vies):
    $Or.value = total
    $Vie.value = vies
```

Dans l’onglet **Nœud** de l’émetteur, cliquez sur **Connecter…** à côté du signal, choisissez le nœud récepteur, puis remplacez le bloc `pass` par votre traitement et vérifiez avec F4. Ctrl + Espace complète les noms de variables exportées, les chemins et les signatures.

### Groupes

L’onglet **Nœud › Groupes** range le nœud dans des groupes, comme dans Godot : saisir un nom puis Entrée ou **Ajouter**, ou cliquer sur un groupe existant de la scène. La croix retire le nœud d’un groupe. Chaque groupe indique son nombre de membres. Un nom de groupe suit les règles des noms de nœuds ; un nœud appartient à 8 groupes au plus. Les groupes sont enregistrés dans la clé facultative `groups` du nœud, absente quand il n’en a aucun.

```gdscript
func _on_Hero_hurt():
    get_tree().call_group("decor", "hide")
    if $Garde.is_in_group("ennemis"):
        $Alerte.show()
```

Une scène GBA ne crée pas de nœuds en cours de jeu : les groupes sont résolus à la compilation. `is_in_group("g")`, sur `self`, sur `$Nœud` ou sans receveur, devient vrai ou faux. `get_tree().call_group("g", "méthode", arguments…)`, seul sur sa ligne, devient un appel par membre, dans l’ordre de l’arbre ; un groupe vide ne fait rien. Les erreurs gardent le numéro de ligne du script.

## Jouer à Sommet

Créer un projet **Plateforme** depuis le menu des projets, en saisissant un nom. Chaque projet possède sa propre ROM.

1. Appuyer sur F5 et cliquer dans mGBA.
2. Maintenir la flèche droite. À chaque obstacle, appuyer brièvement sur X pour sauter. Le robot peut sauter même s’il est déjà arrêté contre le bloc.
3. Rejoindre le drapeau. X fait avancer le dialogue page par page. Après la victoire, Entrée recommence.

## Créer un niveau de plateforme

- Ajouter un **Platformer2D**, lui associer un sprite et régler Vitesse et Saut. La vitesse horizontale va de 1 à 16 pixels par image. L’impulsion initiale de saut va de 2 à 8, avec une gravité fixe. Le bouton A de la console correspond à X. Pour savoir si le joueur touche le sol, utiliser `$Hero.is_on_floor()`.
- Ajouter **Camera2D comme enfant du joueur**. Elle suit la position horizontale de son parent, décalée de son X local. Une caméra étend le terrain à 30 × 10 tuiles, soit 480 × 160 pixels. La vue démarre au centre X = 0 et se déplace jusqu’à X = 240. Les textes et les dialogues restent fixes à l’écran.
- Sélectionner la **TileMap** et utiliser le curseur sous la vue 2D pour parcourir les deux écrans. Activer Solide pour le sol et les obstacles. La rangée inférieure de sol accueille un personnage de rayon 8 à Y = 56. Commencer sans trou pour tester les sauts.
- Une chute dans le vide ne relance pas automatiquement le niveau. Pour le faire depuis un script de la scène crete, ajouter dans `_process(delta)` une condition `if $Hero.position.y > 88:` puis `change_scene("crete")` au niveau d’indentation suivant.
- Par défaut, le défilement est horizontal. Une scène accepte une caméra, une carte et une boîte de dialogue. Si la moitié droite de la carte est peinte, l’effacer avant de retirer la caméra.

## Dialogues et événements

Créer une **DialogBox** appelée Guide sous World. Décocher Visible et régler Y sur -42. Saisir par exemple `Bravo !|X pour continuer`. Une boîte accepte huit pages de 26 caractères ASCII imprimables maximum chacune. Quand elle est affichée, les déplacements, les animations, les minuteries et les scripts de jeu sont suspendus. La musique continue. A passe à la page suivante puis ferme la boîte.

Dans le script de World, ces noms de fonctions relient automatiquement les événements aux nœuds de la scène. Les majuscules des noms comptent.

```gdscript
extends Node2D

func _on_Arrivee_body_entered():
    $Bip.play()
    $Guide.show()

func _on_Guide_finished():
    change_scene("bravo")
```

- `_on_Arrivee_body_entered` se déclenche quand la zone Arrivee passe de zéro joueur à au moins un joueur présent. Elle peut se déclencher de nouveau après la sortie de tous les joueurs.
- `_on_Guide_finished` se déclenche à la reprise du jeu après la dernière page. La propriété `$Guide.finished` est vraie pendant cette image.
- `_on_Horloge_timeout` se déclenche à chaque échéance du Timer Horloge.

Dans un script attaché, taper `$Hero.` puis **Ctrl+Espace** pour proposer ses propriétés et méthodes. Taper `func _on_` puis Ctrl+Espace pour les événements disponibles. Choisir avec les flèches et valider avec Entrée. Échap ferme la liste.

## Jouer à la démo Orbite

Cliquer sur le triangle vert ou appuyer sur F5. Donner le focus à la console mGBA en cliquant dessus. Aller à droite pour récupérer l’étoile, puis à gauche pour la reprendre. Deux fusées apparaissent autour du trophée. Entrée relance la partie. X joue le son du laser.

## Manipuler une scène en 2D

**Vue infinie** — Comme dans Godot, la vue montre le monde entier et non plus seulement l’écran de la console. La grille continue dans toutes les directions et son pas double quand on dézoome. L’axe X est rouge, l’axe Y vert ; ils se croisent à l’origine (0, 0), marquée d’un point. Le rectangle violet **Écran GBA · 240 × 160** est la caméra : ce que montre l’écran au lancement de la scène, centré sur la Camera2D. Les textes, boîtes de dialogue et barres de vie restent collés à ce rectangle, comme dans le jeu. Tout se sélectionne, se déplace et se peint aussi hors du rectangle.

**Navigation** — La molette zoome de 10 % à 1600 % autour du pointeur. Glissez avec le bouton central pour déplacer la vue. Comme dans Godot, la barre de la vue commence par cinq modes :

| Mode | Touche | Effet du glisser |
|---|---|---|
| ↖ Sélection | Q | Sélectionne, encadre et déplace les nœuds |
| ✥ Déplacer | W | Déplace la sélection, même en partant du vide |
| ⟳ Tourner | E | Tourne les sprites sélectionnés autour de leur centre ; un cercle et une poignée montrent l’angle |
| ⤡ Échelle | S | Agrandit ou réduit selon la distance au centre ; Ctrl, un axe à la fois ; les axes X (rouge) et Y (vert) suivent la rotation |
| ✋ Vue | G | Déplace la vue avec le bouton gauche |

En modes Tourner et Échelle, sélectionnez d’abord le sprite, puis glissez n’importe où. Le menu **Aimantation** (icône de grille) règle le pas de rotation (15° par défaut) et d’échelle (10 % par défaut) ; Maj pendant le geste supprime l’aimantation. Les touches agissent après un clic dans la vue. Les boutons **−** et **+** zooment autour du centre ; cliquez sur le pourcentage entre eux pour recadrer la caméra à 100 %. Le bouton jouer de la vue a rejoint la barre supérieure (F6). Le viseur replace la caméra sur la Camera2D et la cadre. **F** centre la vue sur le nœud sélectionné sans changer le zoom. Le zoom et le panoramique ne modifient pas le jeu.

**Règles et guides** — Des règles graduées en pixels du monde bordent la vue. Tirez depuis la règle du haut pour poser un guide horizontal, depuis celle de gauche pour un guide vertical ; un guide se reprend en le glissant dans le vide et disparaît relâché sur sa règle. Un nœud déplacé s’aimante à un guide à moins de 6 pixels d’écran. Le menu Aimantation masque règles et guides, coupe l’aimantation aux guides ou les efface tous. Les guides sont enregistrés sur la racine de la scène (`editor_guides`), sans effet sur le jeu.

**Rotation, échelle et miroir** — Les sprites (Sprite2D, AnimatedSprite2D, personnages, ennemis, Pickup2D) ont, dans la section Transformation, **Rotation °** (sens horaire, comme Godot), **Échelle X %** et **Échelle Y %** (10 à 790 %), **Miroir H** et **Miroir V**. La vue et le jeu les affichent de la même façon. Dans un script : `$Hero.rotation_degrees += 5`, `$Hero.scale.x = 2`, `$Piece.flip_h = true`. Sur la GBA, une rotation ou une échelle utilise une des 32 matrices affines ; au-delà, le sprite reste droit. Le miroir seul n’en utilise pas. La rotation et l’échelle sont propres au nœud : ses enfants ne tournent pas avec lui, et le rayon de collision ne change pas.

**Sélection multiple** — Tracez un rectangle en partant du fond de la scène. Les objets visibles dont le cadre touche le rectangle sont sélectionnés. Maj + clic ajoute un objet ou le retire du groupe. Un clic simple sur un objet l’isole. L’inspecteur montre le nœud principal et le nombre d’autres objets. Les propriétés, la suppression et la duplication concernent le nœud principal.

**Déplacement groupé** — Glissez un membre du groupe ou utilisez Maj + glisser. La grille s’applique au premier nœud mobile et les autres gardent leur écart. Un enfant sélectionné avec son parent le suit une seule fois. Les nœuds verrouillés conservent leurs coordonnées locales. Annuler rétablit toutes les positions en une fois.

### Édition individuelle

- Cliquez sur un sprite, un texte ou une zone dans la vue 2D. Le cadre bleu indique la sélection. Glissez pour déplacer l’objet. En cas de superposition, le dernier objet dessiné est sélectionné.
- Pour déplacer un nœud sans représentation graphique, sélectionnez-le dans l’arbre puis maintenez **Maj** en glissant sur la vue. Quand une TileMap est sélectionnée, les gestes restent réservés à la peinture. Choisissez un autre nœud pour quitter la peinture.
- Le menu **Libre** propose un pas de 4, 8 ou 16 pixels. La grille suit l’origine du parent. L’inspecteur accepte toujours les coordonnées exactes.
- Filtrez l’arbre par nom, type ou script. Les ancêtres des résultats restent visibles. Effacez le filtre pour retrouver les branches repliées.
- Le bouton de copie à côté de **+** duplique le nœud et ses descendants. La copie est décalée de 16 pixels sur X. Les scripts et ressources restent partagés. Les références explicites comme `$Hero` dans les scripts gardent leur cible d’origine. La flèche Annuler retire la copie entière.
- La racine, les branches contenant une Camera2D, une TileMap ou une DialogBox et les copies qui dépasseraient 64 nœuds sont exclues.

## Réorganiser l’arbre de scène

Dans **Nœuds**, faites glisser le nom d’un nœud sur une autre ligne. La branche entière se déplace.

- Au centre de la ligne, le nœud devient le dernier enfant de la cible.
- Au bord supérieur ou inférieur, le trait bleu indique une insertion avant ou après la cible, avec le même parent que celle-ci.
- Dans l’inspecteur, **Parent** permet également de rattacher une branche.

La position globale est conservée en recalculant X et Y. La branche suivra ensuite les déplacements et la visibilité du nouveau parent. Le déplacement est refusé pour la racine, en cas de cycle ou si les coordonnées locales sortent des limites. Utilisez les flèches Annuler et Rétablir pour revenir sur une opération.

**L’œil** change la visibilité dans la scène et dans le jeu. Les descendants d’un parent masqué apparaissent grisés. **Le cadenas** bloque la modification de la position locale et du parent dans l’éditeur. Il ne bloque ni les scripts du jeu, ni les mouvements hérités du parent, ni la peinture sur une TileMap. Cliquez de nouveau pour déverrouiller.

## Construire une scène

1. Dans Projet, cliquer sur + à droite de Scènes. Saisir `prairie` et valider. Chaque scène contient sa propre racine World. Cliquer sur **Scène initiale** pour démarrer dans cette scène à la prochaine compilation.
2. Sélectionner World, cliquer sur + à côté de Nœuds, choisir Player2D, saisir `Hero` puis ajouter. Choisir la ressource fusee. Les flèches fonctionnent déjà. Ajuster la vitesse en pixels par image.
3. Sélectionner Hero, ajouter un AudioPlayer nommé `Bip` et choisir laser. Les enfants suivent le parent. Pour déplacer un élément, le faire glisser dans la vue 2D ou régler X et Y. La position est locale au parent. L’origine de la scène est au centre de l’écran, X augmente vers la droite et Y vers le bas.
4. Dans Projet, créer un script `controle` avec le bouton + du groupe Scripts. Remplacer son contenu par le code suivant.
5. Retourner à prairie.scene, sélectionner Hero et choisir controle dans le champ Script. Le crayon ouvre la ressource liée. F5 compile le projet.

```gdscript
extends Player2D
var sons = 0

func _ready():
    position.x = -60

func _process(delta):
    if Input.is_action_just_pressed("a"):
        $Bip.play()
        sons += 1
    if sons >= 3:
        change_scene("niveau")
```

La dernière ligne utilise la scène de démonstration niveau. Adapter son nom si nécessaire. Pour déplacer un nœud dans l’arbre, sélectionner un autre parent dans l’inspecteur. Les descendants sont exclus de ce choix pour éviter les cycles. Seuls les nœuds sans enfants peuvent être supprimés, sauf la racine qui reste en place.

## Nœuds

| Type | Rôle |
|---|---|
| Node2D | Regroupe les enfants et transmet position et visibilité. |
| Platformer2D | Marche, saut et gravité. |
| Camera2D | Suit son parent sur deux ou quatre écrans. |
| DialogBox | Dialogue à pages avec pause du jeu. |
| Player2D | Sprite contrôlé par les flèches, limité à l’écran. |
| Sprite2D | Affiche une ressource graphique, de 8 × 8 à 256 × 256 pixels. |
| AnimatedSprite2D | Anime une suite de sprites en boucle. |
| TileMap | Arrière-plan de 15 × 10, 30 × 10 ou 30 × 20 tuiles de 16 pixels avec cases solides. |
| StaticBody2D | Obstacle carré invisible qui bloque les contrôles du Player2D. |
| Label | Texte centré, avec option compteur numérique. |
| Enemy2D | Patrouille et dégâts. |
| Pickup2D | Objet à ramasser. |
| Particles2D | Rafale de sprites. |
| Area2D | Zone carrée de détection. Le rayon est la demi-largeur en pixels. |
| Timer | Décompte cyclique en images. La propriété timeout est vraie pendant une image à chaque échéance. |
| AudioPlayer | Joue un effet WAV avec play(). |
| MusicPlayer | Lance une musique, un module XM du tracker, avec play(). |

### Hiérarchie des classes

Comme dans Godot, chaque type hérite d’une classe parente jusqu’à **Node** :

```
Node
├─ Timer · AudioPlayer · MusicPlayer · RpgBattle
└─ CanvasItem
   ├─ Node2D
   │  ├─ Camera2D · Marker2D · Path2D · Particles2D · TileMap · StaticBody2D
   │  ├─ Sprite2D ── AnimatedSprite2D
   │  ├─ Area2D ── Portal2D · Pickup2D
   │  └─ CharacterBody2D ── Player2D · Platformer2D · ActionHero2D · RpgParty · Enemy2D · ActionEnemy2D
   └─ Control ── Label · DialogBox · ChoiceMenu · HealthBar
```

Node, CanvasItem, CharacterBody2D et Control sont **abstraites** : elles rangent les types mais ne se créent pas.

- **Créer un nœud** (+ ou Ctrl+Maj+A) présente les types en arbre. La recherche et la catégorie gardent les classes parentes des résultats, en grisé. Le panneau de droite indique la chaîne d’héritage. Échap ferme le dialogue, même depuis la recherche.
- **Inspecteur** : sous le nom du nœud, la chaîne d’héritage (`Sprite2D ‹ Node2D ‹ CanvasItem ‹ Node`). Les sections sont rangées sous un bandeau par classe, de la plus précise à Node : comportement, ressources et options sous la classe du nœud, **Transformation** sous Node2D, **Visibilité** sous CanvasItem, parent et suppression sous Node. Un Timer ou un lecteur audio, qui n’hérite pas de CanvasItem, n’affiche pas de position tant qu’elle vaut (0, 0).
- **Changer le type…** (clic droit dans l’arbre) ouvre le même dialogue. Le nom, le parent, les enfants, la position, la visibilité et le script sont conservés. La ressource est gardée si le nouveau type utilise le même genre, sinon la première du projet est proposée. Le changement est refusé pour une instance, une TileMap, ou si le script attaché ne compile plus. Une seule annulation le défait.
- **Scripts** : `extends` accepte le type du nœud ou l’une de ses classes parentes, comme GDScript (`extends Sprite2D` sur un AnimatedSprite2D, `extends CharacterBody2D` sur un Platformer2D).

Un même sprite ou script peut être utilisé par plusieurs nœuds. Chaque scène accepte jusqu’à 64 nœuds, avec des noms uniques dans la scène et sensibles à la casse. Les noms utilisent les lettres ASCII, les chiffres et le soulignement et commencent par une lettre. Limite de 24 caractères. Les noms de ressources et de scènes utilisent des minuscules. Un sprite, une musique ou un son ne peut pas porter un mot réservé du C++, comme `switch`, `new` ou `double`.

## Réutiliser une scène

Dans le menu des projets, choisissez un nom libre puis **Patrouille**. Ouvrez jardin et sélectionnez Garde, Veilleur ou Sentinelle. Ces trois instances de la scène ennemi ont des vitesses différentes. Chacune possède sa propre minuterie et ses propres variables GBS.

1. Pour créer votre propre source, sélectionnez un nœud sous la racine. Dans la barre du panneau Nœuds, cliquez sur l’icône de lien à gauche de **+**. Saisissez un nom de scène et cliquez sur **Extraire et lier la scène**.
2. La branche devient une scène autonome dont la racine est à l’origine. Une instance la remplace à sa position initiale. Annuler restaure la branche et conserve le nouveau fichier logique dans le projet.
3. Pour ajouter une autre instance, sélectionnez son parent, cliquez sur le lien, choisissez la scène source, nommez l’instance puis cliquez sur **Instancier la scène**. Déplacez-la depuis la vue 2D.
4. Cliquez sur **↗** dans l’inspecteur pour ouvrir la source. Une modification du sprite source apparaît dans toutes les instances. Dans la scène hôte, les propriétés locales de la racine dépendent du type de nœud. **Rétablir les valeurs héritées** retire les réglages locaux de jeu et conserve la position et la visibilité locales.

**Enfants modifiables** — Comme dans Godot, cochez **Enfants modifiables** dans l’inspecteur d’une instance, ou dans le menu clic droit de l’arbre. Ses enfants apparaissent sous elle dans l’arbre, précédés de ◦. Sélectionnez-en un pour surcharger, dans cette scène seulement, sa position, sa visibilité, sa rotation, son échelle et ses miroirs. Une valeur surchargée est marquée ● ; la flèche ↶ rétablit celle de la source. Les champs disponibles dépendent du type de l’enfant. Les scripts de la scène hôte peuvent viser ces enfants par leur nom, par exemple `$Robot.hide()`, si ce nom n’est pas déjà pris.

**Rendre local** — Ce bouton de l’inspecteur d’une instance, aussi présent dans le menu clic droit, remplace l’instance par une copie de ses nœuds, surcharges comprises. La copie ne suit plus la source. Ctrl+Z revient à l’instance.

**Scènes héritées** — Clic droit sur une scène du Système de fichiers, puis **Nouvelle scène héritée…**. La nouvelle scène a pour racine une instance de la base, enfants modifiables. Ajoutez-y vos nœuds, surchargez les valeurs des enfants : chaque changement de la base s’y retrouve. Une scène héritée peut servir de base à une autre scène ou être instanciée. Les propriétés locales priment sur celles de la base immédiate. Les enfants exposés permettent aussi de modifier les textes, les ressources, les scripts, les groupes et les variables exportées selon leur type. Pour changer la structure ou les animations, ouvrez la source ou rendez l’instance locale.

Les scripts de la branche doivent fonctionner dans la scène extraite. Pour communiquer avec une instance depuis la scène hôte, utilisez son nom, par exemple `$Garde.hide()`. Les enfants internes se modifient dans la source. F4 contrôle les cycles et les limites après expansion, dont les 64 nœuds par scène. Un lien circulaire ou une source absente empêche la compilation.

## Peindre un niveau

1. Dans la scène niveau d’Orbite, sélectionner Carte. Pour une nouvelle scène, ajouter un TileMap à World. Garder sa position à 0,0 pour remplir l’écran.
2. Choisir le sprite roche dans la palette illustrée de l’inspecteur. Sélectionner Solide pour les nouvelles cases qui doivent bloquer le joueur. Peindre dans la grille, effacer avec le clic droit. Les contours orange indiquent les cases solides lorsque la carte est sélectionnée.
3. Pour ajouter un obstacle indépendant, créer un StaticBody2D puis régler son rayon. Placer un Sprite2D comme enfant pour le rendre visible. Les collisions bloquent le déplacement automatique du Player2D. Les déplacements manuels par script ne sont pas corrigés par un moteur physique.
4. Appuyer sur F6 pour tester. Une seule carte est acceptée par scène.

### Outils de carte

- **Pinceau** pose une tuile. **Remplir** remplace les cases voisines identiques, sans franchir une différence de sprite ou de collision.
- **Rectangle** remplit la surface délimitée par le glissement.
- **Copier** capture un rectangle avec les cases vides et les collisions, puis sélectionne **Coller**. Le clic place le coin supérieur gauche du motif. Le collage est limité aux bords de la carte.
- Le clic droit efface. Annuler revient sur le geste complet. Le bouton **◇** dans la barre 2D montre les collisions sans sélectionner la carte. Les contours orange indiquent les solides et les traits verts les plateformes traversables.

## Créer les graphismes et les animations

### Taille des sprites

Un sprite mesure de 8 à 256 pixels de côté, en multiples de 8. Un nouveau sprite mesure 16 × 16. Dans l’éditeur, saisir la largeur et la hauteur à côté de **Taille**, puis cliquer **Appliquer** : le dessin reste centré, rogné ou entouré de transparent, jamais étiré. La rotation échange largeur et hauteur. La ligne au-dessus de la grille indique la taille, le nombre de sprites matériels et la mémoire vidéo du sprite.

La GBA affiche des sprites matériels de 8 × 8 à 64 × 64 pixels. Un sprite plus grand, ou d’une forme que la GBA ne connaît pas comme 24 × 16, est découpé à l’export en morceaux identiques, recollés en jeu autour du centre du nœud. Les lignes roses de la grille montrent ces coupes. Toutes les images d’un nœud, séquence et animations comprises, ont la même taille. Les tuiles d’une TileMap restent en 16 × 16 et une particule tient dans un seul sprite matériel.

L’arbre de scène affiche en tête **Sprites matériels n / 128** et **VRAM des sprites n / 32 Ko**, instances comprises. Il passe en rouge en cas de dépassement. Au-delà de 128 sprites matériels, F4 et la compilation refusent la scène. Au-delà de 32 Ko d’images, le panneau Problèmes avertit : les images d’une animation ne sont pas toutes chargées en même temps, la ROM peut encore fonctionner.

### Importer une planche PNG

Le bouton image à côté du **＋** du groupe Sprites, dans le panneau Projet, découpe une planche PNG en plusieurs sprites, par exemple les six images d’une marche. La planche mesure au plus 4 096 pixels de côté.

1. Choisir le fichier. La fenêtre propose une taille de case qui divise la planche, 16 × 16 par défaut.
2. Régler **Case** (multiples de 8, de 8 à 256), **Marge** avant la première colonne et la première ligne, et **Espacement** entre les cases. L’aperçu encadre et numérote chaque case retenue dans l’ordre de lecture : de gauche à droite, puis de haut en bas.
3. Les cases entièrement transparentes sont grisées et ignorées. Un clic sur une case l’exclut, un second clic la reprend.
4. La ligne **Couleurs** compte les couleurs d’origine, celles qui existent exactement dans la palette, la part de pixels qui changent et le plus grand écart. Elle passe en rouge quand l’écart dépasse 48 ou que des pixels semi-transparents sont arrondis : opaques à partir d’un alpha de 128, transparents en dessous.
5. Choisir le **Nom de base**. Les sprites s’appellent `base_1`, `base_2`… et sont rangés par défaut dans le dossier virtuel `Planches/base`. Un nom déjà pris bloque l’import.

Dans **Créer**, choisissez la destination. Maj+clic isole une ligne et Ctrl+clic une colonne. **Sens inverse** renverse la lecture de l’animation et son aperçu. L’ordre reste celui de la grille.

- **Sprites seuls** ouvre le premier sprite dans le dessin.
- **Animation du nœud sélectionné** ajoute 1 à 16 images au sprite ou au personnage local. Un Sprite2D devient AnimatedSprite2D. Nommez le clip et réglez la boucle et la cadence. La durée est arrondie en trames entières à 60 Hz. Cliquez sur l’aperçu pour rejouer. Le panneau Animation permet ensuite de réordonner les images et d’ajuster leurs durées.
- **Tileset** regroupe les cases de 16 × 16 dans une palette partagée et l’associe à la TileMap sélectionnée, le cas échéant.
- **Tileset + terrain à 16 ou 47 raccords** accepte 16 cases pour les côtés ou 47 avec les coins. Les 16 premières correspondent aux masques de 0 à 15. Le nord vaut 1, l’est 2, le sud 4 et l’ouest 8. Par exemple, la septième image correspond au masque 6, avec des voisins à l’est et au sud.

Dans **TileMap → Tuiles**, choisissez la palette et ouvrez **Terrains…** pour modifier les correspondances ou créer le terrain d’un tileset simple. Une tuile peut servir à plusieurs formes. Sélectionnez **Raccord** et peignez. Le pinceau recalcule les voisins à la peinture et à l’effacement. **Côtés et coins** ajoute 31 formes. Un coin ne compte que si les deux côtés adjacents sont reliés. Les diagonales NE, SE, SO et NO valent respectivement 16, 32, 64 et 128. Les formes sont classées par somme croissante des directions valides. Les schémas indiquent le centre en jaune et les voisins en bleu.

**+ Terrain** ajoute un terrain nommé à partir des tuiles encore libres du tileset. Chaque sprite appartient à un seul terrain de cette palette. Pour peindre plusieurs terrains, importez leurs tuiles ensemble en mode **Tileset**, puis configurez les terrains dans l’ordre souhaité. Le sélecteur de terrain active **Raccord**. Le pinceau utilise les associations enregistrées dans le tileset, quel que soit le nom des sprites.

Ctrl+Alt+Z annule l’import complet ou la configuration du terrain. Ctrl+S enregistre le projet.

### Importer et dessiner

L’éditeur de sprites importe des PNG fixes dont les côtés sont des multiples de 8, de 8 à 256 pixels ; le sprite prend la taille du PNG. Les couleurs sont rapprochées des 15 couleurs opaques disponibles, les pixels dont l’alpha est inférieur à 128 deviennent transparents. Le bouton de centrage déplace les pixels opaques au centre du cadre sans modifier les dimensions du sprite. Le dessin propose aussi les miroirs, la rotation, le remplissage et l’export PNG. Les flèches d’annulation et de rétablissement conservent jusqu’à 50 états par onglet de scène ou de ressource graphique et sonore. Fermer l’onglet efface cet historique.

Dans un nouveau projet **Plateforme**, ouvrez crete, sélectionnez Hero puis ouvrez le panneau **Animation**, à côté de l’Inspecteur. Le bouton **repos ▸** de l’en-tête de l’inspecteur l’ouvre aussi. Les types compatibles sont AnimatedSprite2D, Player2D et Platformer2D.

1. Choisissez l’animation dans la liste, ou créez-en une avec **＋**. Donnez-lui un nom, par exemple `marche`. Cochez **Copier l’animation affichée** pour partir d’une séquence existante.
2. La ligne de temps affiche une vignette par image, avec son numéro et sa durée. Cliquez sur une vignette pour la sélectionner. Faites-la glisser sur une autre pour la déplacer.
3. Sous la ligne de temps, changez le sprite et la durée de l’image sélectionnée. Les boutons la déplacent à gauche ou à droite, la dupliquent, ajoutent une image après elle ou la suppriment. Chaque durée va de 1 à 3 600 trames. Une animation comporte de 1 à 16 images.
4. **Boucle** répète la séquence. Sinon la dernière image reste affichée. **Au démarrage** définit la séquence initiale. La corbeille de l’en-tête supprime l’animation affichée.
5. Les flèches du panneau annulent et rétablissent les modifications, comme celles de l’arbre de nœuds. Enregistrez le projet avec Ctrl+S. F4 vérifie les ressources et les appels GBS. Après suppression d’une animation, adaptez les scripts qui l’utilisaient.

L’aperçu lit l’animation à la cadence de la GBA, environ 59,73 trames par seconde, quelle que soit la fréquence de l’écran. Le compteur indique l’image, la trame et le temps écoulé. Utilisez lecture et pause, retour au début et l’avance trame par trame. **◐** superpose l’image précédente en transparence.

Dans le script de World, `$Hero.play("marche")` lance la séquence et `$Hero.stop()` la suspend. Appeler play sur une animation déjà en cours la laisse avancer. La vue 2D montre la séquence initiale. F6 permet de voir le changement d’état piloté par le script.

Pour les anciennes scènes sans animation nommée, la séquence simple reste disponible. Sur un AnimatedSprite2D ou un Player2D, la ressource liée est la première image. Dans **Suite**, saisir les noms des autres sprites séparés par des espaces, sans extension, pour un maximum de 16 images en tout. Utiliser **Durée** pour le nombre d’images vidéo avant de passer au sprite suivant. Dans Orbite, Joueur alterne entre fusee et flamme toutes les huit images. La prévisualisation dépend de la cadence d’affichage du bureau. La ROM fait référence pour le rythme réel.

## Ajouter un score

Ajouter un Label appelé Score, saisir ETOILES et activer Compteur. Le texte accepte 1 à 26 caractères ASCII imprimables. Le placer vers Y = -68. Le rendu de police dans la vue 2D est approximatif. La ROM utilise la police 8 × 8 de Butano.

## Renommer et vérifier les références

Sélectionnez un nœud et cliquez sur le crayon à côté de son nom dans **Inspecteur**. Le nouveau nom doit être unique dans la scène et comporter au maximum 24 lettres ASCII, chiffres ou traits de soulignement. Commencez par une lettre.

Le dialogue montre les lignes concernées des scripts attachés. Par exemple, renommer Hero en Pilote remplace `$Hero.score` par `$Pilote.score` et `_on_Hero_picked()` par `_on_Pilote_picked()`. Les commentaires et les chaînes de caractères sont conservés. Une fois la modification appliquée, les flèches du panneau Nœuds annulent ou rétablissent ensemble les changements de scène et de scripts. Ctrl+S enregistre le projet.

- Un déplacement qui modifie un chemin propose une mise à jour avant application. Si la cible devient un ancêtre, l’éditeur peut utiliser son nom global.
- Une suppression reste bloquée si un autre nœud référence la cible. Corrigez les lignes indiquées avant de recommencer.
- Si une modification impose de réécrire un script partagé, créez un nouveau script, copiez le contenu et attachez cette copie au nœud concerné. Les scripts non attachés ne sont pas mis à jour.
- L’historique refuse d’écraser un script retouché depuis le renommage. Rétablissez son contenu précédent avant d’annuler dans le panneau Nœuds.

### Chemins relatifs et validation

Pour une scène où World contient Hero et Guide, avec Bip sous Hero, ces expressions sont équivalentes dans un script de World.

```gdscript
$Bip.play()
$./Hero/Bip.play()
```

Depuis Hero, utilisez `$./Bip.play()` pour son enfant et `$../Guide.show()` pour son voisin. Chaque `../` remonte d’un parent. Ctrl + Espace complète les chemins. **F4** vérifie les scripts attachés. Si l’erreur contient un numéro de ligne, cliquez sur **Ouvrir** dans Compilation pour rejoindre le code.

## Langage GBS

GBS est un langage propre à Atelier GBA, inspiré de GDScript. Le compilateur Rust génère du C++ pour Butano. Les fichiers .gd, les scènes .tscn et les bibliothèques Godot ne sont pas importés.

- Un script par nœud. Les scripts non attachés restent dans le projet et ne sont pas exécutés. Chaque instance conserve ses propres variables.
- `extends Node2D` convient à tous les nœuds. Un type plus précis impose une correspondance avec le nœud.
- Déclarer les variables du script avec `var` avant les fonctions. Nombres en virgule fixe, entiers ou décimaux comme `1.5`, de -32000 à 32000, ou booléens true et false. Les grandes valeurs peuvent déborder. Les décimales sont exactes au 1/4096 près, mais `*` entre deux nombres décimaux arrondit chaque facteur au 1/64, comme la multiplication rapide de Butano : `0.6 * 100` donne environ 59,4. Les calculs de Vector2 se font sur 64 bits et n’ont pas cette perte. Les chaînes entre guillemets doubles servent aux touches, aux scènes et à `print`.
- Les annotations de GDScript sont acceptées : `var vies: int = 3`, `var vitesse := 1.5`, `var actif: bool`, `func soin(n: int) -> int:` et `func _process(delta: float) -> void:`. `int` et `float` désignent tous deux un nombre en virgule fixe ; `int(x)` en garde la partie entière.
- `var` dans une fonction déclare une variable locale, visible jusqu’à la fin de son bloc et recréée à chaque appel ou à chaque image.
- `const VITESSE = 2` déclare une constante. `enum {REPOS, MARCHE}` et `enum Etat {REPOS, MARCHE = 5, SAUT}` déclarent des constantes numérotées, utilisables sous la forme `REPOS` ou `Etat.REPOS`.
- `@save(3) var cle = false` déclare une donnée persistante rangée dans la case 3 de la sauvegarde, parmi les 32 cases de `Save.get` et `Save.set`. Elle se lit et s’écrit comme une variable. Elle reprend sa valeur enregistrée au démarrage et à chaque entrée dans une scène. `Save.checkpoint()` l’enregistre dans la SRAM. La valeur initiale est toujours 0 ou false, celle d’une case jamais enregistrée. Les nombres sont des entiers ramenés entre 0 et 32000. Plusieurs scripts partagent une donnée en déclarant la même case sous le même nom. F4 refuse deux noms pour une case, deux cases pour un nom et `Save.set` sur une case déclarée. En cas de réussite, il indique le nombre de cases utilisées. `Save.clear_progress()` vide les cases ; les variables gardent leur valeur jusqu’au prochain changement de scène.
- `func _ready():` s’exécute une fois à l’entrée. `func _process(delta):` s’exécute une fois par image après les déplacements automatiques et les minuteries. delta vaut environ 1/60 de seconde. Un changement de scène recrée les nœuds et réinitialise leurs variables.
- Indenter de quatre espaces. Tab insère quatre espaces. Utiliser # pour les commentaires, pass pour un bloc vide, if, elif et else pour les conditions.
- Opérateurs disponibles : `=`, `+=`, `-=`, `*=`, `/=`, `%=`, `+`, `-`, `*`, `/`, `%`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `and`, `or`, `not`, `&&`, `||`, `!` et parenthèses. Entourer `and`, `or` et `not` d’espaces. Une division ou un reste par zéro donne 0 au lieu de bloquer la console.
- `valeur if condition else autre` choisit entre deux valeurs du même type.
- Fonctions intégrées : `abs`, `sign`, `min`, `max`, `clamp`, `floor`, `ceil`, `round`, `int`, `float`, `lerp`, `randi_range(a, b)` (bornes comprises) et `randf()` (de 0 à 1). Le générateur aléatoire avance à chaque image : les tirages dépendent du moment où le joueur agit. `randomize()` est accepté et n’a pas d’effet.
- `print("vie", vie)` écrit une ligne `script.gbs:N print vie · 3` dans le journal F7, y compris depuis `_ready()`. Avec un texte, un Vector2 ou plusieurs valeurs, `print("Bonjour ", nom, " n=", n)` met tout bout à bout comme en GDScript : `script.gbs:N print Bonjour Ari n=4`. La ligne du journal garde 63 caractères. `print` ne produit rien dans les ROM F5, F6 et F8.
- `self` représente le nœud courant. `$Nom` cible un nœud par nom dans toute la scène. Un chemin contenant une barre oblique part du nœud qui porte le script.
- `position.x`, `position.y`, `visible`, `$Nom.show()`, `$Nom.hide()`. Un parent caché masque ses descendants.
- `$Zone.overlaps($Hero)` teste à chaque image le chevauchement de deux carrés visibles. Ce test ne bloque pas les déplacements. Pour ne compter qu’une seule collecte, masquer ou déplacer la zone.
- `Input.is_action_pressed("droite")` teste une touche maintenue. `Input.is_action_just_pressed("a")` détecte le début de la pression. Touches disponibles : gauche, droite, haut, bas, a, b, l, r, start, select. Dans mGBA intégré : flèches, X pour A, Z pour B, Q pour L, S pour R, Entrée pour Start et Maj gauche pour Select.
- **Actions de jeu.** Menu Lancer › **Actions de jeu…** associe un nom à une, deux, trois ou quatre touches, par exemple `sauter` à a et haut. `Input.is_action_pressed("sauter")` est vrai si l’une d’elles est maintenue, `Input.is_action_just_pressed("sauter")` si l’une d’elles vient d’être pressée. Changer les touches d’une action ne demande aucune modification des scripts. Un nom d’action ne peut pas reprendre un nom de touche. La complétion propose les actions avant les touches, et F4 signale une action inconnue. Les déplacements automatiques des nœuds Player2D, Platformer2D et ActionHero2D gardent leurs touches.
- `change_scene("victoire")` demande la transition en fin d’image. Le reste des instructions de l’image s’exécute encore.
- `change_scene("vallee", "Entree")` place en plus le premier Player2D ou Platformer2D de la scène vallee sur le nœud Entree, avant `_ready()`. Le point d’arrivée peut être n’importe quel nœud de la scène cible, sauf un nœud interne à une instance. F4 signale une scène ou un point d’arrivée absent.
- `fade_to_scene("vallee")` et `fade_to_scene("vallee", "Entree")` font la même transition avec un fondu au noir de 16 trames, puis un retour à la lumière de 16 trames. Pendant le fondu au noir, la scène quittée n’exécute plus ses scripts ni ses déplacements, ce qui évite tout événement en double. La scène suivante joue normalement pendant le retour à la lumière.
- Les fonctions personnalisées acceptent jusqu’à quatre paramètres. Un paramètre est un nombre, sauf s’il est annoté `: bool`. `return valeur` renvoie un nombre ou un booléen, et `return` seul quitte la fonction. Tous les `return` d’une fonction renvoient le même type. Une fonction qui atteint sa fin sans `return` renvoie 0 ou false. Les définir après les variables, dans n’importe quel ordre. `return` ne s’utilise pas dans `_ready` ni `_process`.
- Une boucle `for i in range(5):` parcourt les valeurs de 0 à 4. `range(2, 8)` et `range(10, 0, -2)` fixent le début, la fin exclue et un pas entier non nul. Les bornes peuvent être calculées. `for i in 5:` équivaut à `range(5)` et `for score in scores:` parcourt les valeurs d’un tableau. Les boucles s’imbriquent.
- `while condition:` répète un bloc. `break` quitte la boucle for ou while la plus proche, `continue` passe au tour suivant. Une boucle sans fin bloque le jeu, comme dans Godot.
- `match valeur:` compare une valeur à des motifs : `1:`, `REPOS, MARCHE:` ou `_:` pour tous les autres cas, placé en dernier. Seul le premier motif qui correspond s’exécute.
- Un tableau a une taille fixe de 1 à 128 éléments, tous nombres ou tous booléens. Le déclarer avec `var scores = [0, 5, 10]` ou `var vus = [false] * 32`. Lire et modifier un élément avec `scores[i]`, `scores[i] = 3` et `scores[i] += 1`. Le premier indice vaut 0. Un indice négatif désigne le premier élément, et un indice trop grand le dernier. `scores.size()` donne la taille. Un tableau ne s’exporte pas dans l’inspecteur.
- `$Score.value = score` met à jour le nombre affiché par un Label en mode compteur. `$Horloge.restart()` réinitialise et relance un Timer. `$Horloge.running = false` le suspend. La même propriété suspend une animation, y compris celle du Player2D sans bloquer son déplacement. `$Theme.stop()` arrête la musique.
- Un tableau typé `var sac: Array[int] = [3, 1]`, ou `var sac = []`, change de taille, jusqu’à 32 éléments. `Array[float]` et `Array[bool]` existent aussi. Il se déclare en tête du script ou dans une fonction, et accepte `append(v)`, `push_front(v)`, `insert(i, v)`, `pop_back()`, `pop_front()`, `remove_at(i)`, `erase(v)`, `clear()`, `front()`, `back()`, `has(v)`, `find(v)`, `is_empty()`, `size()` et `v in sac`. Un ajout au-delà de 32 éléments est ignoré, et retirer d’un tableau vide donne 0 ou false. Comme en GDScript, `sac[-1]` désigne le dernier élément ; un indice trop grand désigne aussi le dernier.
- Une fonction reçoit un tableau, de taille fixe ou variable, avec un paramètre annoté : `func total(liste: Array[int]) -> int:`. La fonction travaille sur le tableau lui-même, pas sur une copie.
- Un texte se déclare avec `var nom = "ARI"` ou `var nom: String`. Il contient 40 caractères ASCII au plus : au-delà, il est tronqué. `+` et `+=` mettent des textes bout à bout, `str(3.5)` écrit un nombre ou un booléen, `len(nom)` donne sa longueur, `==` et `!=` comparent. Un texte se passe en paramètre, se renvoie avec `-> String` et se compare dans `match`.
- `"Score %03d · %s" % [score, nom]` formate un texte, comme en GDScript. Le format est écrit entre guillemets ; il est découpé à la compilation.
  - `%d` écrit la partie entière, `%s` un nombre, un booléen, un texte ou un Vector2, `%f` un nombre à trois décimales, `%.2f` avec 0 à 3 décimales, et `%%` le signe %.
  - `%5d` complète à gauche avec des espaces, `%05d` avec des zéros.
  - Une seule valeur s’écrit sans crochets : `"%d pts" % score`. Le nombre de valeurs doit correspondre au format.
- Méthodes d’un texte : `length()`, `is_empty()`, `to_upper()`, `to_lower()`, `strip_edges()`, `substr(début, longueur)`, `left(n)`, `right(n)`, `begins_with(t)`, `ends_with(t)`, `contains(t)`, `find(t)` (-1 si absent), `count(t)`, `replace(a, b)` et `repeat(n)`. `"jour" in phrase` teste aussi la présence d’un morceau.
  - `nom[0]` donne un caractère, `nom[-1]` le dernier, et un texte vide hors limites.
  - `"12".to_int()` et `"-3.5".to_float()` lisent un nombre ; `is_valid_int()` et `is_valid_float()` vérifient le texte d’abord. `str("x=", 3)` met plusieurs valeurs bout à bout.
- `$Titre.text = "Vies " + str(vies)` change le texte d’un Label ; un Label avec compteur garde sa valeur à la suite du texte. `$Titre.text` se lit aussi.
- Un dictionnaire a des clés fixes, connues à la compilation : `var stats = {"vie": 3, "nom": "ARI"}` en tête du script. Lire et modifier une entrée avec `stats["vie"]` ou `stats.vie`, tester une clé avec `stats.has("vie")` ou `"vie" in stats`. Les clés ne s’ajoutent ni ne se retirent pendant le jeu.
- `texte.split(",")` découpe un texte dans un `Array[String]` : `var mots = csv.split(",")`, `mots = ligne.split(" ")`, ou `for mot in csv.split(","):`. `split(",", false)` écarte les morceaux vides. Au-delà de 32 morceaux, la fin est ignorée. `" / ".join(mots)` les réunit.
- `@onready var hero = $Hero`, `var hero = get_node("Hero")` ou `const HERO = $Hero` donnent un nom à un nœud. `get_node("Hero/Arme")` et `$"Hero/Arme"` acceptent un chemin constant, et `get_parent()` désigne le parent du nœud. Si le nom n’est jamais réaffecté, il garde tout ce que permet le type du nœud, par exemple `hero.health` pour un Player2D.
- Une référence réaffectée, `var cible: Node2D = $Piece1` puis `cible = $Piece2`, un paramètre `func toucher(n: Node2D):`, une valeur de retour `-> Node2D` et un élément de `Array[Node2D]` ne donnent accès qu’à ce que tous les nœuds ont en commun : `x`, `y`, `position.x`, `position.y`, `visible`, `value`, `running`, `show()`, `hide()`, `queue_free()`, `overlaps(autre)`, `==` et `!=`. `null` désigne l’absence de nœud.
- `queue_free()` retire un nœud du jeu : il est caché, arrêté et ne touche plus rien. `is_instance_valid(n)` vaut false ensuite. Le nœud occupe toujours sa place en mémoire, et `show()` le réafficherait.
- `$Horloge.timeout.connect(fin)` relie un signal à une fonction pendant le jeu, et `disconnect` la délie. Cela vaut pour les signaux du script, comme `fini.connect(compter)`, et pour timeout, collected, picked, hurt, finished et body_entered. La fonction reçoit les valeurs du signal ; les fonctions `_on_…` restent reliées d’office.
- `const Balle = preload("balle")` prépare des exemplaires de la scène balle, et `var b = Balle.instantiate()` en prend un libre. La GBA ne crée pas de nœuds pendant le jeu : la compilation place quatre exemplaires cachés sous la racine de la scène, `@pool(8) const Balle = preload("balle")` en demande de 1 à 16. Un exemplaire repart de la position 0, 0 et de ses valeurs de départ, exécute `_ready()` après le code qui l’a instancié, puis `_process` à chaque image jusqu’à `queue_free()`, qui le rend disponible. Sans exemplaire libre, `instantiate()` renvoie `null`. `add_child(b)` est accepté et n’a pas d’effet. `preload` s’emploie dans les scripts des nœuds de la scène elle-même, et les exemplaires comptent dans la limite de 64 nœuds.
- Un paramètre peut avoir une valeur par défaut, placée en fin de liste : `func soin(vie: int, bonus: int = 2, double := false):`. L’appel `soin(3)` vaut alors `soin(3, 2, false)`. La valeur par défaut est une constante du type du paramètre.
- Une fonction peut s’appeler elle-même, par exemple `return n * fact(n - 1)`. Son type de retour doit être connu au moment de l’appel : l’annoncer avec `-> int`, ou placer un `return` avant. La récursion est limitée à 64 appels imbriqués pour protéger la pile de la GBA : au-delà, l’appel renvoie 0, false, un texte vide ou `null` sans exécuter la fonction.
- Une fonction peut appeler une fonction définie plus bas, et deux fonctions peuvent s’appeler l’une l’autre, comme `est_pair` et `est_impair`. Une fonction définie plus bas dont on utilise la valeur doit annoncer son retour, par exemple `func est_impair(n: int) -> bool:`. Un tableau ne se passe qu’à une fonction définie plus haut. Cette récursion croisée est aussi limitée à 64 appels imbriqués.
- `await` suspend `_ready()` jusqu’à un événement, puis reprend la suite à une image ultérieure, pendant que `_process` continue. Il s’écrit au premier niveau de `_ready()`, d’un récepteur de signal comme `_on_Porte_body_entered()` ou `_on_World_points(valeur)`, ou d’une fonction qu’ils appellent, pas dans un `if` ni une boucle. Il attend :
  - `await $Horloge.timeout`, ou un autre signal intégré d’un nœud : collected, picked, hurt, finished, body_entered ;
  - `await fini` ou `await $Garde.alerte` pour un signal déclaré par un script, émis à l’image précédente ou plus tard ;
  - `await get_tree().create_timer(1.5).timeout` pour une durée, à raison de 60 images par seconde ;
  - `await get_tree().process_frame` pour l’image suivante.

  Dans un récepteur, la partie qui suit le premier `await` reprend aux images suivantes, pendant que le jeu continue. Ses paramètres numériques (quatre au maximum) sont conservés jusqu’à la fin du récepteur, y compris lorsqu’il appelle une fonction qui attend. Le même signal, reçu pendant l’attente, est ignoré sans remplacer ces valeurs. Chaque récepteur conserve ses propres paramètres. Ses variables locales du premier niveau restent visibles d’un `await` à l’autre, et `return` n’est plus permis après le premier `await`.
  Une fonction qui contient `await`, comme `func cinematique(duree):`, s’appelle seule sur une ligne au premier niveau de `_ready()`, d’un récepteur ou d’une autre fonction de ce genre : `cinematique(2.0)`. Son corps est recopié à cet endroit à la compilation, ses paramètres et ses variables locales renommés. Elle ne renvoie pas de valeur, ne contient pas de `return` et ne s’appelle pas elle-même. Les erreurs et le journal F7 indiquent les lignes de la fonction.
  Les variables locales du premier niveau restent visibles jusqu’à la fin de `_ready()`, de part et d’autre des `await`. Celles déclarées dans un `if` ou une boucle s’arrêtent à la fin de leur bloc. Un changement de scène abandonne l’attente, et une scène préchargée par `preload` ne peut pas employer `await`.

```gdscript
func _ready():
    $Titre.show()
    await get_tree().create_timer(2.0).timeout
    $Titre.hide()
    await $Hero.picked
    $Bravo.show()
```
- `Vector2` regroupe deux nombres : `var vitesse := Vector2(3, 4)`, `var depart: Vector2`, ou les constantes `Vector2.ZERO`, `ONE`, `LEFT`, `RIGHT`, `UP` et `DOWN`.
  - `v.x` et `v.y` se lisent et se modifient.
  - Les opérations sont `+`, `-`, `==`, `!=`, `v * n`, `n * v`, `v / n` (une division par zéro donne `Vector2.ZERO`) et `-v`.
  - Les méthodes sont `length()`, `length_squared()`, `normalized()`, `distance_to(w)`, `dot(w)`, `lerp(w, t)`, `move_toward(w, pas)` et `abs()`, et `str(v)` donne `(1.5, -2)`.
  - Un Vector2 se passe en paramètre, se renvoie avec `-> Vector2` et se range dans `Array[Vector2]` ou un dictionnaire.
- `position` est un Vector2 : `position = Vector2(10, 20)`, `position += vitesse * delta`, `$Hero.position = Vector2.ZERO`, et aussi sur une référence comme `cible.position`. `global_position` donne la position dans la scène, en lecture seule. `position.x` et `position.y` restent utilisables.
- `Input.get_axis("gauche", "droite")` vaut -1, 0 ou 1. `Input.get_vector("gauche", "droite", "haut", "bas")` renvoie une direction dont la diagonale a une longueur de 1. Les noms d’actions de Godot `ui_left`, `ui_right`, `ui_up`, `ui_down`, `ui_accept` (A) et `ui_cancel` (B) sont reconnus partout où une action est attendue.
- `Array[String]` range jusqu’à 32 textes, avec les mêmes méthodes que les autres tableaux. Chaque texte occupe 41 octets en mémoire.
- Un dictionnaire dont toutes les valeurs ont le même type se lit et se modifie avec une clé calculée : `stats[cle] += 5`. Une clé inconnue désigne une valeur neutre, sans erreur. `cle in stats` teste une clé calculée. `for cle in stats:` ou `stats.keys()` parcourt les clés dans l’ordre de déclaration, et `for v in stats.values():` les valeurs.
- Les classes, les lambdas, `await` dans `_process`, dans un `if` ou une boucle, l’ajout de clés à un dictionnaire et le moteur physique de Godot ne sont pas implémentés. `x` et `y` seuls désignent la position du nœud et ne peuvent pas servir de noms de variables.

```gdscript
extends Node2D
const BASE: int = 3
enum Etat {REPOS, MARCHE, SAUT}
var notes = [4, 8, 15, 16]

func moyenne() -> int:
    var total := 0
    for n in notes:
        total += n
    return total / notes.size()

func classer(e: int) -> int:
    match e:
        Etat.REPOS:
            return 1
        Etat.MARCHE, Etat.SAUT:
            return 2
        _:
            return 3

func _ready() -> void:
    var tirage = randi_range(1, 6)
    print("moyenne", moyenne())
    $Score.value = clamp(tirage + BASE, 0, 9) if classer(Etat.SAUT) == 2 else 0
```

### Aide à l’écriture

- Le script est vérifié pendant la saisie, une demi-seconde après la dernière touche, pour chaque nœud qui le porte. Une erreur souligne la ligne et s’affiche sous l’éditeur avec la scène et le nœud concernés. Un script non attaché n’est vérifié qu’une fois porté par un nœud.
- Dans un appel, la ligne sous l’éditeur rappelle les paramètres attendus, avec le paramètre en cours en gras. C’est le cas pour les fonctions du script, les signaux avec `.emit(` et les fonctions intégrées comme `change_scene(`.
- **F12** sur un nom place le curseur sur sa définition : fonction, variable ou signal du script. **Maj + F12** surligne toutes ses occurrences et indique leurs lignes dans la barre d’état. Les commentaires et les chaînes sont ignorés.

### Raccourcis de l’éditeur

| Touche | Effet |
|---|---|
| Tab · Maj + Tab | Indente ou désindente la ligne ou les lignes sélectionnées. Sans sélection, Tab insère des espaces jusqu’au niveau suivant. |
| Retour arrière | Dans l’indentation, efface un niveau entier. |
| Entrée | Garde l’indentation, ajoute un niveau après `:` et en retire un après `pass` ou `return`. |
| Ctrl + / ou Ctrl + : | Commente ou décommente les lignes avec `#`. |
| Ctrl + D | Duplique la ligne ou les lignes sélectionnées. |
| Alt + ↑ · Alt + ↓ | Déplace la ligne ou les lignes sélectionnées. |
| ( [ " | Ferment automatiquement la paire devant une fin de ligne ou une espace, ou entourent la sélection. Taper le fermant passe par-dessus. |
| Ctrl + F | Recherche dans le script, sans tenir compte de la casse. Entrée passe au résultat suivant, Maj + Entrée au précédent, Échap ferme. |
| Ctrl + G | Va à une ligne : taper son numéro après les deux-points, puis Entrée. |
| Ctrl + Z | Annule la dernière modification. |
| Ctrl + molette · Ctrl + + · Ctrl + − | Agrandit ou réduit le texte des scripts, de 10 à 30 px. Ctrl + 0 revient à la taille du système. Le réglage est enregistré comme dans les options. |

L’éditeur utilise GtkSourceView : numéros de ligne, ligne du curseur surlignée, parenthèse correspondante mise en évidence et schéma clair ou sombre selon le thème. Les couleurs GBS restent réglables dans les préférences. Les espaces de début de ligne sont pointillés pour lire les niveaux d’indentation, et une mini-carte du script, à droite, permet de s’y déplacer d’un clic.

**Complétion.** Ctrl + Espace ouvre les suggestions selon le contexte : nœuds et leurs propriétés, signaux, fonctions, variables, paramètres et variables de boucle de la fonction courante, récepteurs `func _on_…` à écrire, mots-clés. La liste s’ouvre aussi d’elle-même après `$`, après un `.` et à l’ouverture d’une chaîne : dans `change_scene("`, elle propose les scènes, dans `Input.is_action_pressed("` les touches, dans `$Hero.play("` les animations du nœud.

- La liste reste ouverte et se filtre pendant la frappe. Les initiales suffisent : `$Hero.iof` trouve `$Hero.is_on_floor()`.
- ↑ et ↓ choisissent, Entrée ou Tab insère, Échap ferme. La nature de chaque proposition est indiquée à droite, et sa déclaration ou une aide courte s’affiche en bas.
- Une fonction s’insère avec ses parenthèses, le curseur entre les deux. Les arguments d’un `emit` et le nombre de `range(3)` sont sélectionnés, prêts à être remplacés.
- Les propositions choisies récemment passent en tête.

Hors de cette liste, pendant la saisie, une seconde liste propose les mots de trois lettres ou plus déjà présents dans le script.

Une erreur de compilation est soulignée et marquée d’une icône dans la marge. Au survol de la ligne, une infobulle donne le message. Au survol d’un mot, elle montre aussi la déclaration d’une fonction, d’une variable ou d’un signal du script avec sa ligne, ou une aide courte pour un mot de GBS comme `change_scene`, `Input`, `overlaps` ou `delta`. Un point d’arrêt apparaît comme un rond dans la marge, à gauche des numéros ; cliquer dans cette marge le place ou le retire.

### Une fonction réutilisable

Dans la démo Orbite, ce script peut remplacer depart pour tester le compteur avec X et le remettre à zéro avec Z. Il ne change pas de scène.

```gdscript
extends Node2D
var points = 0

func ajouter():
    for i in range(3):
        points += 1
    $Laser.play()

func _process(delta):
    if Input.is_action_just_pressed("a"):
        ajouter()
    elif Input.is_action_just_pressed("b"):
        points = 0
    $Score.value = points
```

### Paramètres, résultat et tableau

Ce script de World garde les trois derniers gains dans un tableau et affiche leur somme dans le Label Score. X ajoute un gain, doublé à partir de trois pièces. Les variables sont déclarées en tête du script, avant les fonctions.

```gdscript
extends Node2D
var gains = [0] * 3
var suivant = 0
var total = 0

func gain(pieces, double: bool):
    if double:
        return pieces * 2
    return pieces

func somme():
    total = 0
    for i in range(gains.size()):
        total += gains[i]
    return total

func _process(delta):
    if Input.is_action_just_pressed("a"):
        gains[suivant] = gain($Hero.score, $Hero.score >= 3)
        suivant += 1
        if suivant >= gains.size():
            suivant = 0
    $Score.value = somme()
```

### Déplacement manuel sur un Sprite2D

```gdscript
extends Sprite2D
var vitesse = 60

func _process(delta):
    if Input.is_action_pressed("droite"):
        position.x += vitesse * delta
    if Input.is_action_pressed("gauche"):
        position.x -= vitesse * delta
```

### Rendre un sprite clignotant

Ajouter un Timer nommé Horloge et régler Images sur 30. Attacher ce script au Sprite2D.

```gdscript
extends Sprite2D

func _process(delta):
    if $Horloge.timeout:
        visible = not visible
```
