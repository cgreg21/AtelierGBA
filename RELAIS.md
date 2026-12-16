# Relais — construire et publier un jeu de plateforme

Le but est de rejoindre deux drapeaux et de ramasser une pièce par niveau. La [ROM jouable](exemples/relais.gba) permet de découvrir le jeu avant de modifier le [projet source](templates/relais.json).

## 1. Créer une copie de travail

Lancez `./atelier-gba`. Dans le menu des projets, saisissez `mon_relais` et cliquez sur **Relais**. Vous pouvez aussi exécuter ces deux commandes depuis le dossier de l’EDI.

```sh
./atelier-gba --new mon_relais relais
./atelier-gba --project mon_relais
```

Utilisez un nouveau nom en minuscules. Toutes les modifications restent dans le dossier `projets/mon_relais/`. La scène initiale est `crete`. Appuyez sur **F4** avant la première compilation. Si le menu **Outils** affiche un avertissement, ouvrez-le pour identifier la dépendance manquante.

## 2. Jouer une première fois

Appuyez sur **F5**, puis cliquez dans mGBA. Maintenez la flèche droite. La première pièce vaut 10 points. Au pied de chaque obstacle, appuyez sur **X** en continuant vers la droite. Évitez le garde, qui se déplace verticalement et peut clignoter. À zéro vie, le niveau recommence.

Au drapeau, relâchez la flèche et appuyez deux fois sur **X** pour lire le dialogue puis passer dans la vallée. Le score est propre à chaque niveau. Après le deuxième drapeau, **Entrée** sur l’écran de victoire remet la progression à zéro et conserve le record.

## 3. Modifier un niveau

Ouvrez `vallee.scene`. Dans Nœuds, sélectionnez **Piece** et déplacez-la près du départ, par exemple à X = −48 et Y = 56. Utilisez **F6** pour vérifier sa nouvelle position. Ce test n’affecte pas la progression de F5.

Dans **Terrain**, choisissez une tuile et peignez près d’un obstacle. Testez le saut et vérifiez que le drapeau reste accessible. Si le personnage traverse un bloc, contrôlez son mode de collision. **Ctrl+S** enregistre toutes les ressources.

## 4. Dessiner et sonoriser

Ouvrez `piece.bmp`, choisissez une couleur puis dessinez un reflet sur la pièce. Le clic droit efface. Les deux niveaux partagent cette ressource. Dans `laser.wav`, cliquez sur **Volume**, réduisez les dernières colonnes et écoutez le résultat. Ouvrez `orbite.mod` et sélectionnez le second motif avec le chevron droit. Changez quelques notes puis utilisez **Écouter**. Relancez F6 pour comparer le rendu dans mGBA.

## 5. Réutiliser un ennemi

Ouvrez la scène `ennemi`. Sa racine Garde porte le script `patrouille.gbs` et son enfant Horloge est un Timer. Les deux niveaux contiennent chacun une instance de cette scène. Pour modifier le mouvement horizontal commun, changez la valeur de `@export var vitesse` dans le script. Pour varier la patrouille verticale d’un seul niveau, sélectionnez son instance Garde et modifiez sa vitesse dans l’inspecteur. F6 permet de comparer les niveaux séparément.

## 6. Comprendre la sauvegarde

Dans `course.gbs` et `descente.gbs`, la méthode de démarrage lance la musique et crée un point de reprise. Le signal de collecte joue le son, actualise la progression et propose le score comme nouveau record.

```gdscript
func _ready():
    $Theme.play()
    Save.checkpoint()

func _on_Hero_picked():
    $Bip.play()
    Save.checkpoint()
    Save.submit($Hero.score)
```

Modifiez les fonctions existantes sans les déclarer une seconde fois. Par exemple, retirez `$Bip.play()` de la collecte dans `descente.gbs` pour garder le son du drapeau uniquement dans cette scène. Appuyez sur F4. En cas d’erreur, utilisez le bouton proposé dans Compilation pour rejoindre la ligne concernée.

Avec F5, rejoignez la vallée et prenez la pièce. Relancez F5. Le personnage repart au début de la vallée avec 10 points et la pièce reste absente. La position et la vie reprennent leurs valeurs initiales. Le fichier `jeu/jeu.sav` contient cette progression. La fin de partie appelle `Save.clear_progress()` avant de revenir à la crête.

## 7. Publier

Appuyez sur **F8**. Quand le panneau Compilation annonce la réussite, copiez uniquement `distribution/distribution.gba` du dossier de compilation, décrit dans la section F8 du GUIDE. Ouvrez cette copie dans mGBA dans un dossier sans sauvegarde associée. La crête doit apparaître, même si le dernier test F6 portait sur la vallée.

## Récupérer une modification

Après la première modification enregistrée, l’EDI conserve l’état précédent du projet dans le dossier de travail hors du projet, à côté des compilations. Un nouvel enregistrement différent remplace cette copie. Enregistrer plusieurs fois sans changement la conserve. C’est une seule version de secours, qui peut contenir un script inachevé.

- **Projet ouvert** — Dans le menu des projets, entrez un nom libre comme `relais_secours`, puis cliquez sur **Récupérer**. L’EDI ouvre la version précédente dans un nouveau projet. Utilisez **Dupliquer** si vous souhaitez plutôt copier l’état courant de l’éditeur.
- **Projet illisible** — Fermez la fenêtre concernée et copiez d’abord le dossier du projet en lieu sûr. Les commandes ci-dessous lisent la version précédente même si le dossier source est illisible.
- **Sauvegarde du joueur** — La récupération du projet inclut les scènes, scripts et ressources. Les fichiers .sav restent dans le projet d’origine. Conservez-les séparément. Évitez de transférer une sauvegarde entre deux hiérarchies de scènes différentes.

```sh
./atelier-gba --project mon_relais --recover relais_secours
./atelier-gba --project relais_secours
```

Si le nom de destination existe, choisissez-en un autre. Sans version précédente valide, récupérez une copie externe du projet. Les sources générées par Butano ne suffisent pas à reconstituer l’éditeur de scènes.
