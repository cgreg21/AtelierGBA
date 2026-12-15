# Créer un jeu avec Atelier GBA

**Nouveautés de la 2.0 alpha** — Consultez le [tutoriel Les Trois Balises](BALISES.md) pour les grandes cartes, les trois calques, les portails, les menus, les sauvegardes, le mixage et les profils de distribution. Les exemples ci-dessous décrivent aussi les anciens modes de carte à un, deux et quatre écrans.

Dans le modèle RPG, `RpgParty.value` passe à 1 après le nombre configuré de trames de déplacement. `RpgBattle.value` vaut zéro en attente, puis présente le numéro du prochain membre disponible, de 1 à 4. Le script remet cette valeur à zéro après la commande. Le modèle utilise trois membres et une réserve de points commune pour les deux adversaires.

Dans le modèle action, `ActionHero2D` contrôle les déplacements, l’impulsion lumineuse sur A et la protection sur B. `ActionEnemy2D` suit une patrouille ou se rapproche du héros. La poursuite est directe et ne contourne pas les obstacles. Les modèles et leurs scripts sont modifiables depuis l’EDI.

[Créer un jeu avec Relais et récupérer une version précédente](RELAIS.md) · [ROM de démonstration](exemples/relais.gba)

## Organiser son espace de travail
 
Dans **Outils**, cochez **Transparence et flou** pour rendre les panneaux translucides. Le bureau doit prendre en charge le flou d’arrière-plan. Le réglage est conservé par projet dans `.atelier-apparence`.

La barre de gauche affiche ou masque Projet, Nœuds, Éditeur, Inspecteur, mGBA, Compilation et Animation. Nœuds, Inspecteur et Animation suivent la scène active. Une disposition enregistrée avant l’arrivée du panneau Animation le reçoit en onglet à côté de l’Inspecteur. Les onglets de l’éditeur peuvent changer d’ordre et restent ensemble quand on déplace l’éditeur.

- Faites glisser le titre d’un panneau au centre d’un autre pour les regrouper en onglets. Vous pouvez aussi choisir **⋮ → Ajouter comme onglet…** puis le panneau cible.
- Faites glisser un onglet dans la rangée pour changer l’ordre. Sa croix masque le panneau. Cliquez sur son icône dans la barre de gauche pour le retrouver. L’ordre et la sélection sont conservés par projet.
- Pour sortir un panneau du groupe, faites glisser son titre sous les onglets vers un bord ou utilisez le menu ⋮. Les bords divisent la zone. Pour échanger deux panneaux, décalez le pointeur à gauche ou à droite du centre jusqu’à voir **Échanger**.
- Faites glisser un séparateur pour régler les dimensions. Le menu ⋮ permet aussi de placer le panneau sur un bord de la fenêtre ou de le masquer.
- Cliquez sur l’icône de fenêtre à côté du menu pour détacher un panneau. Fermez la fenêtre flottante pour le réinsérer.
- F11 permet de se concentrer sur l’éditeur. Sous 990 pixels de largeur ou 620 pixels de hauteur, la zone principale affiche un panneau à la fois. Utilisez la barre de gauche pour changer de panneau. Agrandissez la fenêtre pour retrouver les panneaux côte à côte.
- Le dernier bouton en bas à gauche rétablit la disposition initiale. Chaque projet conserve sa disposition dans `.atelier-disposition.json`. Le bureau gère la position des fenêtres flottantes.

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

## Choisir un projet

Ouvrir le menu à côté d’Atelier GBA. Choisir **Orbite** pour voir les deux scènes de démonstration ou **initiation** pour partir d’une fusée contrôlable. Pour conserver l’original, entrer un nom en minuscules et cliquer sur **Dupliquer**. **Nouveau** crée un projet minimal avec les contrôles et les ressources de base.

| Touche | Effet |
|---|---|
| Ctrl+S | Enregistrer les ressources du projet |
| F4 | Valider les scènes et les scripts attachés, et ouvrir **Problèmes** s’il y a des erreurs |
| F5 | Compiler depuis la scène initiale et jouer |
| F6 | Compiler et jouer depuis l’onglet de scène sélectionné |
| F7 | Lancer le diagnostic |
| F8 | Construire la ROM de distribution |
| Ctrl+Échap | Annuler la compilation en cours |

## Ranger et retrouver les ressources

Le champ **Rechercher** en haut du panneau Projet filtre les scènes, scripts, sprites, musiques et effets sonores par nom ou par dossier, sans tenir compte de la casse. Plusieurs mots doivent tous être trouvés : `robot héros` garde les ressources dont le nom ou le dossier contient les deux. Chaque groupe affiche alors son nombre de résultats et tous les dossiers sont ouverts. Échap efface la recherche.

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

Un renommage ou une suppression qui rendrait invalide un projet jusque-là valide est refusé, avec l’erreur de F4. Les onglets de la ressource et des scènes ou scripts modifiés sont fermés puis rouverts : leur historique d’annulation repart de zéro. Le changement n’est écrit sur le disque qu’avec Ctrl+S.

Les dossiers sont enregistrés dans la clé facultative `dossiers` de `projet.json`. Ils ne modifient ni les noms des ressources, ni le C++ généré, ni la ROM. Une version précédente de l’EDI ouvre le projet et conserve la clé.

## Format de projet et migration

Chaque `projet.json` déclare son format avec la clé `format`. Un projet sans cette clé, créé avant la 1.2, est au format 1 ; cette version de l’EDI écrit le format 3.

- **Évolution compatible** : l’EDI met le projet à jour à l’ouverture et l’écrit au prochain enregistrement. L’ancienne version de l’EDI sait encore l’ouvrir. C’est le cas du passage au format 2, qui ne fait que numéroter le format, puis au format 3, qui accepte les sprites de taille libre sans toucher aux sprites 16 × 16.
- **Évolution incompatible** : l’EDI ne modifie jamais le projet sur place. Une fenêtre présente le rapport de migration et propose de créer une copie migrée, `nom_f3` par exemple, puis de l’ouvrir. L’original reste intact. La copie contient `migration.txt`, qui liste les étapes appliquées et les références non résolues : script, ressource ou scène source absents, scène initiale inconnue, destination ou point d’arrivée de `change_scene` absents.
- **Projet plus récent que l’EDI** : il est refusé avec un message qui indique son format, au lieu d’être lu de travers.

`./atelier-gba --project nom --migrer` crée la copie migrée et affiche le rapport, même pour une évolution compatible. Les commandes sans fenêtre (`--export`, `--build`, `--scene`, `--release`) travaillent sur une migration en mémoire et ne modifient pas le fichier.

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

Ouvrir **luciole**, lancer avec F5 et cliquer dans la console. Aller à droite pour récupérer les deux premières pièces, éviter la patrouille verticale puis monter chercher la troisième. Entrée relance la partie après une victoire ou une défaite. Le bouton Luciole du menu des projets crée une copie du modèle avec son propre record.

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

Les projets utilisant ces commandes acceptent jusqu’à 32 scènes, instances sources comprises. F6 ignore la progression et désactive ces deux commandes pendant le test. F7 utilise sa propre sauvegarde. Si vous modifiez les noms, types ou l’ordre des nœuds ou des scènes, la ROM peut ignorer la progression devenue incompatible et bloquer ses mises à jour. Pour repartir de zéro, fermez le jeu puis archivez le fichier .sav du projet sous un autre nom.

## Composer et régler un effet

Ouvrez **orbite.mod** dans Aventure. Les chevrons parcourent les motifs, **+** insère 16 pas vides, **Copier** duplique le motif courant, les flèches changent son ordre et **−** le supprime. Il reste toujours entre 1 et 16 motifs. Cliquez pour placer ou retirer une note. **Écouter** joue le morceau depuis le premier motif. La ROM le joue en boucle à 125 BPM. La préécoute synthétise les notes et le mixage de mGBA peut différer.

Ouvrez **laser.wav** et cliquez sur **Volume**. Les huit colonnes règlent le volume de 0 à 8 par intervalles de 40 ms. Le clic droit met un point à zéro. Le volume évolue progressivement entre deux points et finit à zéro. Cliquez de nouveau sur **Volume** pour éditer les notes. Les anciens effets gardent leur volume constant jusqu’à la première modification de l’enveloppe. La préécoute et l’export produisent le même WAV.

## Jouer à Ascension

Ouvrir **ascension** puis appuyer sur F5. Pour expérimenter sans modifier cette démo, saisir un nom dans le menu des projets et cliquer sur **Ascension**.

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
- Sous la barre de mGBA, une ligne indique la scène en cours, le numéro de trame et la position dans le monde du nœud sélectionné dans l’éditeur, s’il existe dans cette scène. Les variables GBS de ce nœud suivent, par exemple `Hero 40, 56 · points 12 · actif oui`. Les tableaux ne sont pas affichés, et le suivi est limité à 128 variables par scène.
- **Points d’arrêt** · dans un script, F9 ou un clic dans la marge place un point d’arrêt, marqué ●, sur la ligne du curseur. C’est possible sur une ligne `func _on_…`, un `emit`, un `change_scene`, un `fade_to_scene` ou un appel à `Save`. Pendant F7, le jeu se met en pause à la fin de la trame où cet événement se produit, et le script s’ouvre sur la ligne. La barre d’état indique l’événement et la trame. › avance d’une trame et ▶ reprend. Les points d’arrêt durent jusqu’à la fermeture de l’EDI. Un point d’arrêt qui ne tombe plus sur une ligne possible après une modification est retiré.
- Le bouton pause fige le jeu. Le bouton **›** à sa droite avance d’une trame et met en pause si le jeu tournait. Le journal, les contours et la position du nœud sont mis à jour à chaque pas.
- La ROM `diagnostic/diagnostic.gba` et sa sauvegarde sont séparées de `jeu/jeu.gba` et de la sauvegarde normale. F5 produit la ROM de distribution sans instrumentation.

## Signaux personnalisés

Dans Ascension, sélectionner Cle et ouvrir **Signaux**. Le menu montre les fonctions de réception et permet d’ouvrir les scripts associés. Le script cle.gbs est attaché à Cle, une Area2D.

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

Dans l’inspecteur de l’émetteur, ouvrez **Signaux**, choisissez un script attaché et cliquez sur **Créer la méthode**. Remplacez le bloc `pass` par votre traitement, puis vérifiez avec F4. Les scripts partagés sont exclus de la création automatique. Un récepteur existant peut être ouvert depuis ce menu. Ctrl + Espace complète les noms de variables exportées, les chemins et les signatures.

## Jouer à Sommet

Ouvrir **sommet** depuis le menu des projets. Pour créer sa propre copie du modèle d’origine, saisir un nom puis cliquer sur **Plateforme**. Chaque copie possède sa propre ROM.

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

**Navigation** — La molette zoome de 50 % à 800 % autour du pointeur. Glissez avec le bouton central pour déplacer la vue. Cliquez sur le pourcentage pour recadrer l’écran GBA. Le viseur recadre et revient à la caméra. Sur une carte de plusieurs écrans, les curseurs horizontal et vertical changent la partie du niveau affichée. Le zoom et le panoramique ne modifient pas le jeu.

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
| MusicPlayer | Lance une musique MOD avec play(). |

Un même sprite ou script peut être utilisé par plusieurs nœuds. Chaque scène accepte jusqu’à 64 nœuds, avec des noms uniques dans la scène et sensibles à la casse. Les noms utilisent les lettres ASCII, les chiffres et le soulignement et commencent par une lettre. Limite de 24 caractères. Les noms de ressources et de scènes utilisent des minuscules.

## Réutiliser une scène

Dans le menu des projets, choisissez un nom libre puis **Patrouille**. Ouvrez jardin et sélectionnez Garde, Veilleur ou Sentinelle. Ces trois instances de la scène ennemi ont des vitesses différentes. Chacune possède sa propre minuterie et ses propres variables GBS.

1. Pour créer votre propre source, sélectionnez un nœud sous la racine. Dans la barre du panneau Nœuds, cliquez sur l’icône de lien à gauche de **+**. Saisissez un nom de scène et cliquez sur **Extraire et lier la scène**.
2. La branche devient une scène autonome dont la racine est à l’origine. Une instance la remplace à sa position initiale. Annuler restaure la branche et conserve le nouveau fichier logique dans le projet.
3. Pour ajouter une autre instance, sélectionnez son parent, cliquez sur le lien, choisissez la scène source, nommez l’instance puis cliquez sur **Instancier la scène**. Déplacez-la depuis la vue 2D.
4. Cliquez sur **↗** dans l’inspecteur pour ouvrir la source. Une modification du sprite source apparaît dans toutes les instances. Dans la scène hôte, les propriétés locales de la racine dépendent du type de nœud. **Rétablir les valeurs héritées** retire les réglages locaux de jeu et conserve la position et la visibilité locales.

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

**Importer** ajoute les sprites et ouvre le premier. Ctrl+S enregistre le projet. Une suite ou une animation peut ensuite les enchaîner.

### Importer et dessiner

L’éditeur de sprites importe des PNG fixes dont les côtés sont des multiples de 8, de 8 à 256 pixels ; le sprite prend la taille du PNG. Les couleurs sont rapprochées des 15 couleurs opaques disponibles, les pixels dont l’alpha est inférieur à 128 deviennent transparents. Utiliser les boutons de miroir, de rotation, de remplissage et d’export PNG. Les flèches d’annulation et de rétablissement conservent jusqu’à 50 états par onglet de scène ou de ressource graphique et sonore. Fermer l’onglet efface cet historique.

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
- Déclarer les variables avec `var` avant les fonctions. Nombres en virgule fixe avec littéraux entiers de -32000 à 32000, ou booléens true et false. Les grandes valeurs peuvent déborder. Les chaînes entre guillemets doubles servent aux touches et aux scènes.
- `func _ready():` s’exécute une fois à l’entrée. `func _process(delta):` s’exécute une fois par image après les déplacements automatiques et les minuteries. delta vaut environ 1/60 de seconde. Un changement de scène recrée les nœuds et réinitialise leurs variables.
- Indenter de quatre espaces. Tab insère quatre espaces. Utiliser # pour les commentaires, pass pour un bloc vide, if, elif et else pour les conditions.
- Opérateurs disponibles : `=`, `+=`, `-=`, `+`, `-`, `*`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `and`, `or`, `not` et parenthèses. Entourer les opérateurs logiques d’espaces.
- `self` représente le nœud courant. `$Nom` cible un nœud par nom dans toute la scène. Un chemin contenant une barre oblique part du nœud qui porte le script.
- `position.x`, `position.y`, `visible`, `$Nom.show()`, `$Nom.hide()`. Un parent caché masque ses descendants.
- `$Zone.overlaps($Hero)` teste à chaque image le chevauchement de deux carrés visibles. Ce test ne bloque pas les déplacements. Pour ne compter qu’une seule collecte, masquer ou déplacer la zone.
- `Input.is_action_pressed("droite")` teste une touche maintenue. `Input.is_action_just_pressed("a")` détecte le début de la pression. Touches disponibles : gauche, droite, haut, bas, a, b, start, select.
- `change_scene("victoire")` demande la transition en fin d’image. Le reste des instructions de l’image s’exécute encore.
- `change_scene("vallee", "Entree")` place en plus le premier Player2D ou Platformer2D de la scène vallee sur le nœud Entree, avant `_ready()`. Le point d’arrivée peut être n’importe quel nœud de la scène cible, sauf un nœud interne à une instance. F4 signale une scène ou un point d’arrivée absent.
- `fade_to_scene("vallee")` et `fade_to_scene("vallee", "Entree")` font la même transition avec un fondu au noir de 16 trames, puis un retour à la lumière de 16 trames. Pendant le fondu au noir, la scène quittée n’exécute plus ses scripts ni ses déplacements, ce qui évite tout événement en double. La scène suivante joue normalement pendant le retour à la lumière.
- Les fonctions personnalisées acceptent jusqu’à quatre paramètres. Un paramètre est un nombre, sauf s’il est annoté `: bool`. `return valeur` renvoie un nombre ou un booléen, et `return` seul quitte la fonction. Tous les `return` d’une fonction renvoient le même type. Une fonction qui atteint sa fin sans `return` renvoie 0 ou false. Les définir après les variables et avant leur premier appel. Pas de récursion. `return` ne s’utilise pas dans `_ready` ni `_process`.
- Une boucle `for i in range(5):` parcourt les valeurs de 0 à 4. La borne est un entier littéral de 1 à 128 ou la taille d’un tableau, `range(scores.size())`. Les boucles imbriquées sont exclues.
- Un tableau a une taille fixe de 1 à 128 éléments, tous nombres ou tous booléens. Le déclarer avec `var scores = [0, 5, 10]` ou `var vus = [false] * 32`. Lire et modifier un élément avec `scores[i]`, `scores[i] = 3` et `scores[i] += 1`. Le premier indice vaut 0. Un indice négatif désigne le premier élément, et un indice trop grand le dernier. `scores.size()` donne la taille. Un tableau ne se transmet pas en paramètre et ne s’exporte pas dans l’inspecteur.
- `$Score.value = score` met à jour le nombre affiché par un Label en mode compteur. `$Horloge.restart()` réinitialise et relance un Timer. `$Horloge.running = false` le suspend. La même propriété suspend une animation, y compris celle du Player2D sans bloquer son déplacement. `$Theme.stop()` arrête la musique.
- Les tableaux de taille variable, les dictionnaires, les boucles while et le moteur physique de Godot ne sont pas implémentés.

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
