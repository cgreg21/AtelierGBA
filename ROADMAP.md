> **Mise à jour** : les anciens projets (`projets/`, `projet.json`) et leurs scripts `tests/*.sh` ont été supprimés, ainsi que les formats anciens. Les mentions de ces projets et scripts ci-dessous décrivent l’état historique.

# Atelier GBA — Feuille de route et validation 1.0

Version actuelle 1.0.0. [Feuille de route vers la version 2.0](ROADMAP-V2.md)

**Objectif de la 1.0** — Créer un jeu de plateforme de deux niveaux dans l’EDI, réutiliser un ennemi scripté, dessiner et sonoriser le jeu, sauvegarder la progression et distribuer une ROM Butano vérifiée dans mGBA.

La 0.11 fournit déjà les panneaux ancrables, les onglets, l’arbre de scène, l’inspecteur, la vue 2D, les éditeurs de ressources, GBS et mGBA. Voir le [guide des fonctions disponibles](GUIDE.md). 

## 0.12 — Manipuler plusieurs objets en 2D · livré

- [x] Ajouter le zoom centré sur le pointeur, le panoramique au bouton central et un bouton de cadrage.
- [x] Utiliser la même conversion de coordonnées pour le dessin, la sélection, la grille et la peinture TileMap.
- [x] Sélectionner par rectangle ou avec Maj + clic. Préserver Maj + glisser pour déplacer la sélection.
- [x] Déplacer un groupe en conservant les écarts. Ignorer les descendants déjà entraînés par leur parent, respecter les verrous et annuler en une opération.

**Validation** — Dans une copie d’Ascension, cadrer le deuxième écran, déplacer deux objets au pas de 8 pixels, annuler puis peindre une tuile au même niveau de zoom. Vérifier la concordance avec F6.

## 0.13 — Fiabiliser les références entre nœuds · livré

- [x] Ajouter les chemins relatifs aux références GBS et conserver la syntaxe existante `$Nom`.
- [x] Prévisualiser les références affectées par un renommage, une suppression ou un changement de parent. Signaler les conflits dans les scripts partagés avant modification.
- [x] Rendre les diagnostics F4 cliquables pour ouvrir le script et la ligne concernés.

**Validation** — Renommer un enfant utilisé par un script, annuler, puis vérifier les deux états avec F4. Un script partagé ne doit jamais être réécrit silencieusement.

## 0.14 — Réutiliser des scènes · livré

- [x] Extraire une branche en scène et insérer plusieurs instances liées.
- [x] Donner à chaque instance son propre état et permettre des réglages locaux dans l’inspecteur.
- [x] Détecter les inclusions circulaires et vérifier les limites après expansion, avant la génération du C++.

**Validation** — Placer trois ennemis issus de la même scène. Modifier le sprite source, conserver leurs vitesses individuelles et vérifier que toucher un ennemi laisse les autres intacts.

## 0.15 — Dessiner et animer · livré

- [x] Ajouter une palette visuelle de tuiles, le remplissage et la sélection rectangulaire.
- [x] Créer des animations nommées avec aperçu, durée des images et boucle.
- [x] Afficher les collisions et signaler les ressources incompatibles avec l’export.

**Validation** — Construire un niveau jouable avec les animations repos, marche et saut, puis comparer la vue 2D et la ROM.

## 0.16 — Programmer et diagnostiquer · livré

- [x] Exposer des variables GBS dans l’inspecteur et transmettre des arguments aux signaux.
- [x] Proposer les chemins de nœuds dans la complétion et relier les signaux aux méthodes.
- [x] Ajouter en mode diagnostic un journal d’événements et une vue des collisions, désactivés pour la distribution.

**Validation** — Régler la vitesse d’un ennemi sans modifier son script, suivre une collecte dans le journal et vérifier sa valeur dans le HUD.

## 0.17 — Son et progression · livré

- [x] Organiser plusieurs motifs musicaux, éditer les enveloppes des effets et comparer la préécoute au rendu mGBA.
- [x] Étendre la sauvegarde SRAM au niveau atteint et aux objets collectés. Préserver les anciens records et les sauvegardes inconnues.

**Validation** — Quitter puis relancer le jeu au deuxième niveau. Retrouver la progression et tester séparément la lecture d’un ancien record.

## 0.18 — Exporter et distribuer · livré

- [x] Séparer les ROM de test F6 et de distribution. Construire la ROM finale depuis la scène initiale, même après un test isolé.
- [x] Afficher la taille de la ROM, les erreurs de ressources et les mesures de performance disponibles en distinguant estimations et mesures.
- [x] Vérifier les dépendances au démarrage et préparer une installation Linux reproductible.

**Validation** — Tester le deuxième niveau avec F6, exporter puis ouvrir la ROM distribuée dans une nouvelle session mGBA. Elle doit démarrer sur la scène initiale.

## 1.0 — Stabilisation

- [x] Créer et compiler un projet neuf, le lancer dans mGBA, récupérer le projet et réexporter les sources.
- [x] Vérifier sur des copies les projets locaux Orbite, Luciole, Ascension, Sommet et Initiation.
- [x] Livrer [Relais et son tutoriel](RELAIS.md), la [ROM](exemples/relais.gba) et la récupération dans un projet distinct.
- [ ] Confirmer la compatibilité avec une archive identifiée 0.11. Les projets locaux ne portent pas de numéro de version.
- [ ] Vérifier sur une console GBA physique lorsque le matériel sera disponible.

### Bilan des essais

Configuration vérifiée sous Fedora 45, GTK 4.24.2, Rust 1.100.0 et libretro-mGBA. La compilation utilise Butano et Podman avec l’image devkitARM de devkitarm.lock. Les essais GTK utilisent Xvfb et le moteur de rendu Cairo.

Les 46 tests Rust passent avec les ROM de test fournies aux essais mGBA. Le test Relais franchit les deux niveaux, relance la ROM au second, vérifie les collectes, rejoue après la victoire et contrôle le record. La ROM mesure 180 160 octets. Le scénario Aventure utilise les deux ROM produites par tests/distribution.sh.

Le script tests/stabilite.sh compile un jeu neuf. Pour les cinq projets existants, il réexporte leurs sources et ouvre des copies de leurs ROM déjà compilées sous GTK. Il vérifie que le JSON reste identique. Un essai sous Xvfb a signalé une rupture du flux audio aplay. L’écoute continue sur matériel réel reste à vérifier.

## Règles de validation proposées

À chaque version, exécuter les tests Rust et les essais GTK concernés. Pour tout changement du format de projet, prévoir une sauvegarde avant migration et tester la réouverture. Pour tout changement du compilateur ou du moteur, compiler une ROM de démonstration et la vérifier dans mGBA.

La priorité est le flux de création 2D sur GBA. GBS reste un langage dédié. La compatibilité avec les fichiers Godot et un débogueur pas à pas complet restent hors du périmètre proposé pour la 1.0.
