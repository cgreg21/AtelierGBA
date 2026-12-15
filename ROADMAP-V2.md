# Atelier GBA — Cap sur la 2.0

**Version de développement 2.0.0-alpha.1** · [Guide actuel](GUIDE.md) · [Bilan de la 1.0](ROADMAP.md)

**Objectif proposé** — Créer dans l’EDI un jeu d’aventure 2D complet pour GBA, du premier sprite à la ROM distribuable, sans modifier à la main le C++ généré. Conserver Rust, GTK4, Butano, GBS et mGBA intégré.

Le projet de référence, **Les Trois Balises**, sert de test de campagne. Le joueur quitte un village, traverse une forêt, trouve une clé dans des ruines et rallume trois balises. Après fermeture du jeu, il retrouve les balises activées, les objets acquis et le dernier point de reprise.

Les versions indiquent un ordre de travail proposé. Une case cochée correspond à un travail livré dans les sources. Les dates dépendront des essais sur GBA.

## De l’alpha 1 à la version stable

Ces jalons proposent un ordre de livraison. Les sections 1.1 à 1.10 ci-dessous restent le détail par domaine. Une case ouverte peut regrouper plusieurs fonctions déjà partiellement livrées.

| Jalon proposé | Priorité | Test de passage |
|---|---|---|
| **Alpha 2** | Historique commun, restauration et compatibilité des projets | Modifier une scène, un sprite et un script, annuler puis rétablir les trois opérations dans l’ordre. Simuler une interruption et récupérer une copie sans toucher à l’original. |
| **Alpha 3** | Accueil, panneaux ancrables, inspecteur, outils de dessin et mini-carte | Créer un jeu depuis un modèle, détacher puis regrouper deux panneaux et retrouver la disposition au redémarrage sur petit écran. |
| **Alpha 4** | Actions clavier et manette, sauvegardes multiples, progression RPG et action-aventure | Reprendre deux parties indépendantes après renommage, vérifier les objets et l’expérience, puis terminer les deux modèles dans mGBA. |
| **Alpha 5** | Catalogue GitHub, mises à jour de paquets, registre de nœuds et gestion des extensions | Installer puis mettre à jour un paquet sur une copie. Recompiler hors ligne. Ouvrir le projet sans son extension et conserver toutes les propriétés du nœud manquant. |
| **Bêta** | Compatibilité, budgets GBA, son et diagnostic | Rejouer les campagnes, vérifier les limites des cartes et les alertes mémoire, puis mesurer les coupures audio pendant une session prolongée. |
| **RC 1** | Installation Linux et validation indépendante | Sur un poste sans cache, suivre le tutoriel, récupérer une version précédente et exporter une ROM jouable. Vérifier les thèmes, le clavier et les fenêtres sous Wayland. |
| **2.0 stable** | Publication | Satisfaire le critère de sortie de la section 2.0 et publier les résultats mGBA et matériel séparément. |

### Premier chantier de l’alpha 2

1. Recenser les opérations déjà annulables dans chaque éditeur et celles qui modifient plusieurs ressources.
2. Faire d’un renommage avec mise à jour des références une seule opération annulable, même après un changement d’onglet.
3. Vérifier qu’une nouvelle modification après annulation efface la branche de rétablissement et que le retour au dernier enregistrement réinitialise l’indicateur de modification.
4. Tester la récupération après interruption sur des copies des anciens projets et des Trois Balises. Vérifier l’empreinte des originaux avant et après chaque essai.

## État du développement

La [version alpha](BALISES.md) fournit le jeu de référence, deux modèles de genre et une archive de sources Linux. La publication stable reste ouverte.

| Étape | Résultat dans l’alpha | Vérification ou travail restant |
|---|---|---|
| 1.1 | Marche comparée sur 60 trames, fondu et retour testés | Tests des panneaux détachés |
| 1.2 | Migration d’une copie de Relais, import PNG et sprites 32 × 48 et 96 × 96 | Archive historique 0.11 |
| 1.3 | Forêt 2 048 × 1 024, trois calques au village, raccord, graphe et portails | Mesurer les cartes extrêmes, vérifier le masquage du héros |
| 1.4 | Coût F7 mesuré, pas par trame | Enquête sur les doubles signaux |
| 1.5 | Menu, jauge, inventaire de 32 valeurs, reprise et secours automatiques | Emplacements multiples et actions reconfigurables |
| 1.6 | Trois pistes, trois instruments, tempo, boucle, import WAV et mixage | Écoute sur matériel et essais longs |
| 1.7 | Profil, budgets par scène, SHA-256 et archive source Linux | Profilage des ressources et installation sans cache |
| 1.8 | Deux modèles jouables, jauges et rencontres déterministes, patrouille et poursuite | Équipement, altérations, butin et interactions avancées |
| 1.9 | Import local, téléchargement épinglé, export et crédits | Essai distant réel, index, recherche, mise à jour et retrait |
| 1.10 | Panneaux natifs, activation individuelle au redémarrage | Registre extensible et plugins de nœuds |
| 2.0 | [Sources](templates/balises.json), [ROM](exemples/balises.gba), [tutoriel](BALISES.md) et [rapport](exemples/balises-rapport.json) | Recette indépendante, Wayland et matériel |

### Vérifications du 15 décembre 2026

Les 122 tests de l’application, dont neuf scénarios mGBA, et les six tests des bibliothèques de l’espace de travail passent. Deux exemples de documentation du SDK ne sont pas exécutés. Le test clavier `bash tests/palette.sh` ouvre la piste orbite et la forêt, puis lance F4. La palette couvre les commandes principales, les panneaux et les ressources. Le test de compilation depuis une archive extraite, avec Butano et les dépendances disponibles localement, a reproduit la ROM de distribution à l’octet près. Les projets locaux ont été préservés. Le modèle Ascension a été recompilé séparément, la racine du projet de travail ayant été déplacée. Le test GTK de stabilité a restauré un projet dont le JSON était illisible puis rouvert cinq copies. La coupure audio a été reproduite sous Xvfb avant la correction de cadence. Elle n’est pas réapparue lors de la nouvelle exécution.

Sur le village des Trois Balises, F8 produit 245 724 octets et F7 en produit 265 016, soit 19 292 octets supplémentaires. Le test `diagnostic_cost` a mesuré 52,755 ms en F8 et 55,778 ms en F7 pour 120 trames, médiane de cinq séries sous mGBA sur ce poste, lecture des diagnostics comprise. Ce chronométrage mesure le temps de l’émulateur sans synchronisation vidéo. Il ne donne pas la charge CPU de la console physique. Aucun essai sur GBA physique réalisé.

## 1.1 — Animer et relier les scènes · en validation

- [x] Transformer l’éditeur de séquences existant en panneau **Animation** ancrable. Afficher les vignettes sur une ligne de temps, avec déplacement, duplication, durée et annulation.
- [x] Ajouter lecture, pause, avance image par image et superposition facultative de l’image précédente.
- [x] Ajouter un point d’arrivée nommé et un fondu entre scènes. Préserver le comportement actuel de `change_scene()`.
- [x] Dans F7, permettre la pause et l’avance d’une image avec affichage de la scène et du nœud sélectionné.

**Validation** — Modifier la marche de Hero dans une copie de [Relais](RELAIS.md), annuler puis rétablir, enregistrer et rouvrir. Comparer les durées dans l’aperçu et dans mGBA. Passer de la crête à la vallée avec un fondu sans doubler les événements.

**Bilan historique des essais 1.1** — `tests/animation.sh` modifie la marche de Hero dans une copie de Relais, annule, rétablit, enregistre puis vérifie le fichier après réouverture. Le C++ généré pour Relais, Sommet, Aventure, Ascension, Luciole et Patrouille reste identique à celui de la 1.0, hors mode diagnostic. La ROM Relais recompilée est identique octet pour octet à `exemples/relais.gba` et le test de campagne passe. Le test mGBA `relay_fade` mesure un fondu de 16 trames vers le noir puis 16 trames de retour, et retrouve les mêmes valeurs de sauvegarde que la campagne de référence. Avec `ATELIER_DIAGNOSTIC_TEST`, `tests/refs.sh` vérifie la position du nœud sélectionné, la pause et l’avance de deux trames. L’aperçu est cadencé à 59,73 trames par seconde. La comparaison de la marche confirme le changement de sprite toutes les six trames. Les échecs actuels de `tests/dock-interactions.sh` sans option et avec `--scene` existent aussi avec la 1.0. Ils concernent un événement d’onglet et des noms de nœuds de Luciole.

## 1.2 — Organiser les ressources sans casser les projets · en validation

- [x] Versionner le format de projet avant sa première évolution incompatible. Proposer une migration sur copie avec rapport des références non résolues.
- [x] Lever la limite de 16 × 16 des sprites : largeur et hauteur libres, multiples de 8. Au-delà de 64 × 64, assembler automatiquement plusieurs sprites matériels à l’export. Afficher le nombre de sprites matériels et la mémoire vidéo utilisés, sur les 128 sprites et les 32 Ko disponibles. Les sprites 16 × 16 existants sont migrés sans changement.
- [x] Ajouter recherche, dossiers virtuels et liste des usages pour les sprites, sons, musiques, scripts et scènes.
- [x] Étendre l’aperçu de renommage aux ressources. Proposer un remplacement avant suppression.
- [x] Importer une planche PNG, choisir sa grille, prévisualiser le découpage et signaler les pertes de couleur.

**Validation** — Découper une marche de six images, renommer une image partagée et retrouver tous ses usages après réouverture. Vérifier que le fichier 1.0 d’origine reste intact. Dessiner un personnage de 32 × 48 et un boss de 96 × 96, puis vérifier leur affichage et leur coût dans mGBA.

## 1.3 — Construire un monde en 2D

- [x] Redimensionner les cartes entre 15 × 10 et 1 024 × 1 024 tuiles dans l’éditeur, avec suivi caméra et masque par blocs de 32 colonnes. La taille réellement exportable dépend de la mémoire, des tuiles distinctes et du budget de ROM.
- [ ] Ajouter des jeux de tuiles réutilisables, des règles de raccord automatique et une séparation décor, terrain, premier plan.
- [x] Créer les nœuds `Marker2D`, `Portal2D` et `Path2D`. Relier les portes aux points d’arrivée de la 1.1.
- [x] Afficher un graphe des scènes et signaler les destinations absentes dans F4.
- [ ] Prototyper les couches sur une ROM avant de fixer leur nombre. Afficher les limites prises en charge par l’exporteur.

**Validation** — Faire l’aller-retour village–forêt par deux portes distinctes. Vérifier la position de retour, les collisions et le passage derrière un arbre. Tester aussi les cartes monocouches existantes. Traverser une forêt de 2 048 × 1 024 pixels en vérifiant les collisions aux bords et la fluidité dans mGBA.

## 1.4 — Programmer et déboguer en GBS · en validation

- [x] Ajouter navigation vers la définition, recherche des références, signature des fonctions et erreurs pendant la saisie.
- [x] Introduire des fonctions avec paramètres et valeur de retour, puis des tableaux de taille fixe. Documenter les limites avec de petits exemples.
- [x] Relier les événements F7 à la ligne GBS d’origine et inspecter les variables du nœud actif.
- [x] Ajouter les points d’arrêt F9 sur événements, avec suspension en fin de trame dans F7.
- [x] Mesurer le coût des traces sur le jeu de référence. Le diagnostic suit au plus 128 variables scalaires par scène. Les tableaux sont exclus.

**Prototype des points d’arrêt** — Les points d’arrêt reposent sur les traces `script.gbs:ligne` déjà produites par F7 : l’EDI lit le diagnostic après chaque trame et met mGBA en pause quand un événement correspond. Ils n’ajoutent aucune instruction à la ROM de diagnostic. L’arrêt a lieu en fin de trame, pas au milieu d’un script, et dépend de la limite de 32 événements tracés par trame. Le coût des traces elles-mêmes reste à mesurer dans mGBA avant d’envisager un pas à pas par instruction.

**Validation** — Détecter pourquoi un garde déclenche deux fois une alerte, rejoindre la ligne responsable et vérifier la correction. Contrôler que F8 exclut l’instrumentation de diagnostic.

## 1.5 — Composer les menus, les quêtes et les sauvegardes

- [x] Proposer des nœuds de menu, choix de dialogue et barre de vie avec navigation à la croix directionnelle.
- [ ] Définir les actions de jeu et leurs correspondances clavier, manette et boutons GBA.
- [ ] Déclarer explicitement les données persistantes en GBS. Ajouter inventaire, objectifs et emplacements de sauvegarde avec indication de l’espace utilisé.
- [ ] Prévoir des identifiants persistants pour qu’un renommage de nœud ne compromette plus la reprise. Protéger les anciens records et les sauvegardes inconnues.

**Validation** — Trouver la clé, activer deux balises, quitter, puis reprendre au bon endroit. Vérifier qu’une nouvelle partie dans un autre emplacement conserve la première.

## 1.6 — Composer la bande-son

- [x] Étendre le séquenceur à plusieurs pistes avec instruments, tempo, boucle et ordre de lecture des motifs.
- [x] Importer un WAV avec préécoute de la conversion, ajustement du volume et estimation de la taille.
- [x] Ajouter des volumes distincts pour musique et effets, ainsi que des fondus pilotables en GBS.

**Validation** — Faire jouer un thème pendant un dialogue et une collecte. Comparer le tempo, la boucle et le volume des effets dans l’EDI puis dans mGBA.

## 1.7 — Mesurer et distribuer

**Existant** — Le menu Lancer indique la taille des ROM. Le journal rapporte les tailles traitées fournies par Butano. La cadence affichée est celle de mGBA sur l’ordinateur. Le regroupement de ces informations et les mesures sur console restent à faire.

- [ ] Regrouper dans un panneau les tailles de ROM et de ressources, les estimations de mémoire et les mesures obtenues sur la cible disponible. Indiquer la méthode de chaque mesure.
- [ ] Relier chaque dépassement détecté à la scène ou à la ressource concernée. Distinguer les limites de l’EDI des limites matérielles.
- [x] Ajouter un profil de distribution avec nom de fichier, version, rapport de compilation et empreinte de la ROM.
- [ ] Vérifier l’installation Linux depuis un environnement propre et préparer un paquet installable.

**Validation** — Provoquer un dépassement sur une carte de test, identifier sa cause et le corriger. Après F6, exporter avec F8 et démarrer la ROM distribuée dans une session mGBA sans sauvegarde.

## 1.8 — Nœuds de genre : RPG et action-aventure

Ces nœuds s’appuient sur les sprites de taille libre de la 1.2, les portails et grandes cartes de la 1.3, ainsi que sur les menus, l’inventaire et les sauvegardes de la 1.5. Ils sont paramétrables dans l’inspecteur, émettent des signaux GBS et fonctionnent avec des graphismes et données propres au projet.

- [ ] Nœud `RpgBattle` pour un RPG au tour par tour à jauge d’action, dans l’esprit de Final Fantasy VI. Il gère une équipe de 1 à 4 personnages et des jauges qui se remplissent selon la vitesse. Le menu de commandes comprend Attaque, Magie, Objet et Fuite. Le nœud gère aussi les groupes d’ennemis, les altérations d’état, l’expérience, les niveaux et le butin.
- [ ] Nœud `RpgParty` pour l’exploration. Il assure le déplacement du groupe sur la carte, les rencontres aléatoires par zone et le passage vers `RpgBattle` avec transition. Il sert aussi de point d’entrée vers le menu d’équipe, les statistiques et l’équipement.
- [ ] Nœud `ActionHero2D` pour une action-aventure vue de dessus, dans l’esprit de Zelda: The Minish Cap. Il prend en charge les déplacements en huit directions, l’épée avec zone de frappe, la roulade et le bouclier. Il gère aussi les cœurs, le recul et l’invulnérabilité temporaire. Deux objets sont assignables aux boutons A et B, et le héros peut pousser, soulever et ouvrir des coffres.
- [ ] Nœud `ActionEnemy2D` avec des comportements simples paramétrables : patrouille, poursuite, tir et fuite. Il comprend des points de vie, des dégâts au contact et une table de butin.
- [x] Modèles de projet **RPG** et **Action-aventure** dans le menu des projets, avec des ressources originales.

**Validation** — Avec le modèle RPG, mener un combat à trois héros contre deux ennemis. Vérifier l’ordre des tours selon la vitesse, gagner de l’expérience, puis sauvegarder et reprendre. Avec le modèle Action-aventure, vaincre les ennemis d’une salle à l’épée et pousser un bloc. Ouvrir un coffre, perdre puis regagner des cœurs, changer de salle et reprendre la partie après fermeture. Mesurer le budget de sprites et la fluidité dans mGBA.

## 1.9 — Store d’assets via des dépôts GitHub

Le store s’appuie sur le format versionné, les dossiers virtuels et la liste des usages de la 1.2. Il ne demande le réseau que pour parcourir et télécharger. L’EDI et la compilation restent utilisables hors ligne.

- [ ] Définir un paquet d’assets : un dépôt GitHub avec un manifeste `atelier-paquet.json` à la racine. Le manifeste indique le nom, la version, l’auteur, la licence, le contenu, les vignettes et la version minimale du format de projet. Un paquet peut contenir des sprites, des jeux de tuiles, des sons, des musiques, des scènes, des scripts GBS et des modèles de projet.
- [ ] Ajouter un index : un dépôt GitHub qui liste les paquets référencés. L’index officiel est configuré par défaut. On peut ajouter d’autres index ou un dépôt isolé par son adresse.
- [ ] Ajouter un panneau **Store** : recherche, filtres par type, genre et licence, vignettes et aperçu animé des sprites. Il permet aussi la préécoute des sons, avec la taille estimée dans la ROM avant l’installation.
- [ ] Installer un paquet dans un dossier virtuel du projet, épinglé sur une étiquette de version et l’empreinte de son commit. Résoudre les conflits de noms par renommage avec aperçu. Une installation reste annulable comme toute autre action.
- [ ] Gérer les mises à jour : signaler une nouvelle version, montrer les changements de ressources et les usages touchés, puis mettre à jour sur une copie. Supprimer un paquet propose un remplacement des ressources encore utilisées.
- [x] Afficher la licence de chaque paquet avant l’installation. Générer un fichier de crédits pour le jeu, inclus dans le profil de distribution de la 1.7.
- [ ] Sécuriser les paquets : ils ne contiennent que des données, et aucun script ne s’exécute sur la machine pendant l’installation. Les scripts GBS d’un paquet sont affichés et vérifiés par F4 avant d’être attachés à un nœud. Les téléchargements utilisent HTTPS et sont contrôlés par empreinte.
- [ ] Publier depuis l’EDI : exporter une sélection de ressources en paquet avec son manifeste. Un guide explique comment créer le dépôt et demander son ajout à l’index. L’EDI ne publie jamais rien sur un compte sans action de l’utilisateur.
- [x] Garder un cache local des paquets installés pour qu’un projet se recompile sans réseau. Le dossier du projet doit suffire à le reconstruire.

**Validation** — Installer depuis le store un jeu de tuiles et un ennemi animé dans une copie de Relais. Les placer dans une scène, compiler hors ligne, puis passer à une version plus récente du paquet sans casser la scène. Supprimer le paquet et vérifier qu’aucune référence ne reste. Exporter un paquet depuis Luciole et l’installer dans un autre projet à partir d’un dépôt local.

## 1.10 — Plugins de nœuds et de panneaux · en cours

**Existant** — La bibliothèque `atelier-plugin`, les commandes de création, d’installation et de liste, le mode `--sans-plugins` et [l’exemple de panneau](exemples/plugins/inutilises/) sont disponibles. Voir le [guide des plugins](README.md#plugins). Les plugins natifs s’exécutent avec les droits de l’EDI.

Aujourd’hui, chaque type de nœud est codé en dur et réparti entre `scene.rs`, `layers.rs`, `gameplay.rs`, `script.rs`, `completion.rs` et `animation.rs`. La première étape consiste à le décrire en un seul endroit. Les plugins sont distribués par le store de la 1.9. Ce sont des bibliothèques Rust natives chargées dans l’EDI. Elles s’exécutent avec les mêmes droits que l’EDI, sans bac à sable. Un plugin s’installe donc comme un logiciel : seulement si sa source est de confiance.

- [ ] **Registre des types de nœuds** : un descripteur unique par type, avec son nom, son icône, ses propriétés, leurs bornes, ses signaux, ses champs GBS et son code C++ pour la GBA. Les nœuds intégrés y sont migrés sans changer le C++ généré, ce que vérifient les tests de Relais, Sommet, Aventure, Ascension, Luciole et Patrouille.
- [ ] **Plugins de nœuds** : un dossier avec un manifeste, le descripteur, un fragment C++ Butano pour l’exécution sur GBA et des scripts GBS facultatifs. Le plugin fournit aussi le dessin du nœud dans la vue 2D et son inspecteur. Le nouveau type apparaît dans la création de nœuds, l’autocomplétion GBS, F4 et F7. Le C++ du plugin est compilé dans le conteneur Podman hors réseau, comme le reste de la ROM.
- [ ] **Plugins de panneaux** : des panneaux ancrables écrits en Rust et chargés comme bibliothèques dynamiques (`.so`) avec `libloading`. Ils construisent leur interface directement en GTK4 et reprennent le thème courant. Ils agissent sur le projet par l’API de l’EDI : lire, modifier via l’historique d’annulation, et réagir à la sélection, à l’enregistrement et à la compilation.
- [x] **Compatibilité binaire** — Contrôler la version de l’interface C au chargement et refuser les plugins incompatibles avec un message explicite.
- [ ] **Compilation depuis les sources** : le store distribue le code source des plugins, pas des binaires. L’EDI compile chaque plugin localement avec Cargo et la même chaîne Rust que lui-même, que l’installation Linux fournit déjà. On évite ainsi les problèmes de version et de plateforme, et le code reste lisible avant l’installation. Le dépôt et le commit sont épinglés, comme pour les paquets d’assets.
- [ ] **Confiance** : avant l’installation, l’EDI affiche l’auteur, le dépôt, les dépendances Cargo et les capacités déclarées (réseau, fichiers hors du projet, processus). Il rappelle que ces déclarations sont indicatives et non imposées. Le store distingue les plugins relus et signés de ceux qui ne le sont pas. Aucun plugin ne s’active sans accord explicite.
- [ ] **Gestionnaire de plugins** : activer, désactiver, mettre à jour et désinstaller. Les paniques d’un plugin sont interceptées à la frontière (`catch_unwind`) : le plugin est désactivé et son erreur apparaît dans le panneau Problèmes. Une erreur mémoire peut encore fermer l’EDI. L’enregistrement automatique protège alors le travail en cours, et un démarrage sans plugins reste possible avec `--sans-plugins`. Un projet qui utilise un nœud de plugin absent s’ouvre quand même, avec un nœud de remplacement qui conserve ses données.
- [ ] **Kit de développement** : une crate Rust `atelier-plugin` qui expose l’API de l’EDI, réexporte GTK4 dans la version utilisée par l’EDI et fournit les macros d’enregistrement des nœuds et des panneaux. La commande `./atelier-gba --plugin new` crée un projet Cargo prêt à compiler et `--plugin build` produit le paquet. Le kit fournit aussi un modèle de plugin de nœud et un modèle de plugin de panneau. La documentation de l’API est versionnée, avec une compatibilité déclarée par plugin et un rechargement à chaud pendant le développement. Les nœuds de la 1.8 sont réécrits comme plugins intégrés pour éprouver l’API.

**Validation** — Créer à partir du modèle un nœud `Lever2D` qui émet un signal GBS une fois activé. Le placer dans une copie de Relais, compiler avec F5 et vérifier le signal dans F7. Installer un panneau qui liste les sprites inutilisés et en supprime un, puis annuler la suppression. Retirer le plugin de nœud, rouvrir le projet et vérifier qu’aucune donnée n’est perdue. Compiler un plugin pour une ancienne version de l’API et vérifier qu’il est refusé proprement. Provoquer une panique dans le panneau et vérifier que l’EDI reste ouvert.

## Ergonomie de l’EDI · en parallèle des versions 1.2 à 1.10

Ces améliorations sont livrées au fil des versions. La version indiquée entre parenthèses est celle dont le travail en a le plus besoin.

- [ ] **Historique global** (1.2) : annuler et rétablir partout, dans les scènes, l’inspecteur, les sprites, les sons et les ressources, et plus seulement dans le script. Un panneau Historique liste les actions et permet de revenir à l’une d’elles.
- [ ] **Écran d’accueil** (1.2) : projets récents avec vignettes, création depuis un modèle et ouverture d’un dossier. Il remplace le menu des projets en haut à gauche comme point d’entrée.
- [ ] **Palette de commandes** (1.2) : Ctrl+Maj+P donne accès à toutes les actions, avec leur raccourci affiché. Ctrl+P ouvre n’importe quelle ressource. Les raccourcis sont modifiables dans les préférences.
- [ ] **Éditeur de sprites complet** (1.2) : crayon, pot de peinture, ligne, rectangle, sélection et déplacement, miroir et rotation. Il ajoute le zoom à la molette, une grille de tuiles 8 × 8, l’édition de la palette et une pipette. Il devient indispensable avec les sprites de taille libre.
- [ ] **Vue 2D** (1.3) : magnétisme à la grille et aux autres nœuds, guides d’alignement, règles et mini-carte pour les grandes scènes. Glisser un sprite ou une scène depuis le panneau Projet crée le nœud correspondant.
- [ ] **Inspecteur** (1.3) : propriétés regroupées en sections repliables, curseurs pour les valeurs bornées et bouton de retour à la valeur par défaut. Plusieurs nœuds sélectionnés peuvent être modifiés en même temps.
- [x] **Panneau Problèmes** (1.4) : erreurs et avertissements de F4, de la compilation et de GBS réunis dans une liste filtrable. Chaque entrée ouvre la ligne, le nœud ou la ressource en cause.
- [x] **Commandes de lancement claires** (1.4) : un menu Lancer décrit F5, F6, F7 et F8 avec leur effet et leur ROM de sortie. La compilation tourne en arrière-plan avec progression et bouton d’annulation.
- [ ] **Infobulles et découverte** (1.5) : chaque bouton à icône reçoit une infobulle qui indique son raccourci. Les panneaux vides expliquent quoi faire, par exemple mGBA avant la première compilation. Une visite guidée facultative accompagne le premier lancement.
- [x] **Enregistrement automatique** (1.5) : copie de secours à intervalle régulier, proposée à la réouverture après une fermeture inattendue. Le titre de la fenêtre et les onglets signalent les modifications non enregistrées.
- [ ] **Accessibilité et confort** (1.7) : taille du texte réglable, prise en charge des écrans haute densité et contraste vérifié dans les deux thèmes. Tout est accessible au clavier, et l’interface est traduisible en commençant par l’anglais.

**Validation** — Une personne qui découvre l’EDI crée un projet depuis l’accueil et dessine un sprite de 32 × 32 avec le pot de peinture et le miroir. Elle le place dans une scène par glisser-déposer, corrige une erreur depuis le panneau Problèmes et annule ses trois dernières actions. Elle lance enfin le jeu sans consulter le guide. Noter chaque hésitation et chaque blocage.

## 2.0 — Publier le jeu de référence et l’EDI

- [x] Livrer Les Trois Balises avec ses sources, sa ROM, un tutoriel progressif et une procédure de récupération.
- [ ] Tester le parcours complet sur une installation neuve, puis avec des copies des projets 1.0. Vérifier la migration, l’annulation et la restauration.
- [ ] Vérifier les thèmes clair et sombre, le mode opaque sans flou, les fenêtres détachées, les petits écrans et la navigation au clavier.
- [x] Rejouer la campagne dans mGBA et publier le résultat. Essai sur GBA physique en attente de matériel.

**Critère de sortie** — Une autre personne peut installer l’EDI, suivre le tutoriel, modifier une scène et un script, récupérer une version précédente, terminer le jeu et produire une ROM autonome. Toute perte de données reproductible ou régression bloquant ce parcours suspend la publication.

## Vérifications à maintenir dès la 1.1

- Exécuter les tests Rust, les essais GTK concernés et un scénario mGBA à chaque modification du moteur. Conserver les tests de Relais, Aventure, Orbite, Luciole, Ascension et Sommet.
- Reproduire et examiner la coupure audio observée sous Xvfb. Vérifier le flou dans une session Wayland réelle et conserver le mode opaque.
- Reprendre le test de compatibilité 0.11 lorsqu’une archive identifiable sera disponible. Documenter la provenance des copies.
- Conserver les chemins séparés de F5, F6, F7 et F8. Vérifier qu’une compilation échouée préserve la dernière ROM distribuable.

**Hors périmètre proposé** — 3D, import direct de projets Godot et exécution de GDScript complet. GBS reste un langage dédié à la GBA.
