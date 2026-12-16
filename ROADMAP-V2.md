> **Mise à jour** : les anciens projets (`projets/`, `projet.json`) et leurs scripts `tests/*.sh` ont été supprimés, ainsi que les formats anciens. Les mentions de ces projets et scripts ci-dessous décrivent l’état historique.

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

1. Recenser les opérations déjà annulables dans chaque éditeur et celles qui modifient plusieurs ressources. *Fait :* scènes, sprites, sons et musiques ont chacun leur pile de 50 états (`tools::History`). Un renommage de nœud y entraîne les scripts. Les scripts passent par l’annulation de GtkSourceView. Les renommages et suppressions de ressources touchent plusieurs ressources et n’étaient pas annulables.
2. Faire d’un renommage avec mise à jour des références une seule opération annulable, même après un changement d’onglet. *Fait :* Ctrl+Alt+Z et Ctrl+Alt+Maj+Z, ainsi que la palette, annulent et rétablissent un renommage ou une suppression de ressource avec ses références, refusés si le projet a changé depuis. `tests/refs.sh` renomme `fin.gbs`, annule puis rétablit depuis l’éditeur de script et vérifie le projet enregistré à chaque étape.
3. Vérifier qu’une nouvelle modification après annulation efface la branche de rétablissement et que le retour au dernier enregistrement réinitialise l’indicateur de modification. *Fait :* l’indicateur « Modifié » disparaît quand le projet revient à l’état enregistré, et la copie de secours devenue inutile est effacée. Le rétablissement de projet est abandonné si le projet a divergé. `tests/refs.sh` vérifie les deux, l’indicateur par le journal `modifié …` du mode test.
4. Tester la récupération après interruption sur des copies des anciens projets et des Trois Balises. Vérifier l’empreinte des originaux avant et après chaque essai.

## État du développement

La [version alpha](BALISES.md) fournit le jeu de référence, deux modèles de genre et une archive de sources Linux. La publication stable reste ouverte.

| Étape | Résultat dans l’alpha | Vérification ou travail restant |
|---|---|---|
| 1.1 | Marche comparée sur 60 trames, fondu et retour testés | Tests des panneaux détachés |
| 1.2 | Migration d’une copie de Relais, import PNG et sprites 32 × 48 et 96 × 96 | Archive historique 0.11 |
| 1.3 | Forêt 2 048 × 1 024, trois calques au village, raccord, graphe et portails | Mesurer les cartes extrêmes, vérifier le masquage du héros |
| 1.4 | Coût F7 mesuré, pas par trame, double alerte retrouvée et corrigée dans mGBA | Pas à pas par instruction, hors validation |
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

- [x] Format 4 unique et validation stricte à l’ouverture, sans migration.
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

## 1.4 — Programmer et déboguer en GBS · livré

- [x] Ajouter navigation vers la définition, recherche des références, signature des fonctions et erreurs pendant la saisie.
- [x] Introduire des fonctions avec paramètres et valeur de retour, puis des tableaux de taille fixe. Documenter les limites avec de petits exemples.
- [x] Relier les événements F7 à la ligne GBS d’origine et inspecter les variables du nœud actif.
- [x] Ajouter les points d’arrêt F9 sur événements, avec suspension en fin de trame dans F7.
- [x] Mesurer le coût des traces sur le jeu de référence. Le diagnostic suit au plus 128 variables scalaires par scène. Les tableaux sont exclus.

**Prototype des points d’arrêt** — Les points d’arrêt reposent sur les traces `script.gbs:ligne` déjà produites par F7 : l’EDI lit le diagnostic après chaque trame et met mGBA en pause quand un événement correspond. Ils n’ajoutent aucune instruction à la ROM de diagnostic. L’arrêt a lieu en fin de trame, pas au milieu d’un script, et dépend de la limite de 32 événements tracés par trame. Le coût des traces elles-mêmes reste à mesurer dans mGBA avant d’envisager un pas à pas par instruction.

**Validation** — Détecter pourquoi un garde déclenche deux fois une alerte, rejoindre la ligne responsable et vérifier la correction. Contrôler que F8 exclut l’instrumentation de diagnostic.

**Bilan des essais 1.4** — `tests/alerte.sh` place dans une copie de Patrouille un script `garde.gbs` dont le verrou `vu` n’est posé que dans le second de deux `if`. La ROM F7 lancée dans mGBA trace `garde.gbs:12 alerte.emit` et `garde.gbs:15 alerte.emit` dans la même trame, et aucune autre alerte en 120 trames. Chaque ligne du journal ouvre bien le script à la ligne citée. Après suppression du premier bloc, une seule émission `garde.gbs:13` reste, à la même trame. La ROM F8 du script corrigé n’a pas de zone de diagnostic et ne contient aucune chaîne `.gbs:`. Le test mGBA est `guard_alert`.

## 1.5 — Composer les menus, les quêtes et les sauvegardes

- [x] Proposer des nœuds de menu, choix de dialogue et barre de vie avec navigation à la croix directionnelle.
- [x] Définir les actions de jeu et leurs boutons GBA, gâchettes L et R comprises, dans **Actions de jeu…** du menu Lancer. `tests/actions.sh` vérifie dans mGBA qu’une action regroupant B et L réagit aux deux, et pas à A.
- [ ] Rendre configurables les correspondances clavier et manette de mGBA intégré, et les touches des nœuds de déplacement.
- [x] Déclarer explicitement les données persistantes en GBS : `@save(N) var nom = 0` ou `= false` range la variable dans une case de l’inventaire. F4 signale les conflits entre scripts et indique les cases utilisées.
- [x] Ajouter trois emplacements de sauvegarde en GBS : `Save.load(n, "scène")` et `Save.slot_used(n)`. L’emplacement 0 garde la disposition de la 1.0. F4 indique les cases et emplacements utilisés.
- [ ] Ajouter des objectifs et un écran de choix d’emplacement dans les modèles.
- [ ] Prévoir des identifiants persistants pour qu’un renommage de nœud ne compromette plus la reprise. Protéger les anciens records et les sauvegardes inconnues.

**Essais des données persistantes** — Le test `saved_variables_live_in_slots` vérifie le C++ produit et les conflits refusés par F4. `tests/sauvegarde.sh` compile une ROM F8 dont le script compte ses démarrages avec `@save(3) var visites = 0`. Dans mGBA, la case 3 vaut 1 après la première partie et 2 après la seconde, et la case 4 garde `vu`. Le même script derrière un écran titre teste les emplacements dans `save_slots_in_mgba` : une nouvelle partie dans l’emplacement 1 laisse intacte celle de l’emplacement 0, chaque emplacement reprend son propre compteur, `Save.slot_used(1)` devient vrai et l’EDI reconnaît la sauvegarde. Sans `Save.load`, la ROM garde la même taille qu’avant l’ajout des emplacements, et les campagnes Relais, Trois Balises, RPG et action passent toujours.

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
- [x] **Inspecteur · organisation** (1.3) : sections repliables, filtre par libellé ou nom GBS, lignes numériques avec retour annulable aux valeurs par défaut. Les états de repli sont conservés pendant l’ouverture de la scène, y compris après une recherche. Les exports et les valeurs héritées des instances ont leurs sections.
- [x] **Disposition Édition 2D** : nœuds et projet à gauche, éditeur au centre, inspecteur à droite, Compilation/Animation/mGBA en onglets en bas. Accessible par le menu des panneaux et la palette de commandes, enregistrée par projet.
- [x] **Habitudes de Godot · barre et disposition** : boutons Jouer, Essayer la scène éditée et Arrêter dans la barre supérieure ; disposition de Godot par défaut, aussi rétablie par le bouton de réinitialisation ; en écran Script, arbre des nœuds et inspecteur gardent la scène éditée, et F6 la joue ; Ctrl+F1 et Ctrl+F3 reviennent à la dernière scène ou au dernier script. Pas de bascule 2D/Script dans la barre supérieure.
- [x] **Habitudes de Godot · barre de la vue 2D** : modes Sélection (Q) et Vue (G), zoom − 100 % + groupé, curseur main en mode Vue ; le libellé « 2D » et le bouton jouer, doublon de F6, quittent la vue.
- [x] **Habitudes de Godot · barre de l’arbre des nœuds** : créer, instancier, filtrer et attacher ou détacher un script sur une ligne ; graphe, duplication et historique en dessous.
- [x] **Habitudes de Godot · clic droit dans l’arbre** : menu contextuel du nœud (enfant, instance, renommer, dupliquer, copier `$Nom`, script, visibilité, suppression).
- [x] **Habitudes de Godot · raccourcis de l’arbre** : F2, Ctrl+D, Suppr, Ctrl+Maj+C et Ctrl+↑/↓ dans l’arbre et la vue 2D, rappelés dans le menu clic droit ; le focus reste sur le nœud après chaque action.
- [x] **Habitudes de Godot · Système de fichiers** : le panneau Projet prend le nom de Godot ; glisser une scène, un script ou une ressource sur un nœud de l’arbre l’instancie, l’attache ou l’affecte.
- [x] **Gestionnaire de projets et dossier source** : écran d’accueil comme Godot (récents, ouverture, création à l’emplacement choisi, import, conversion d’un ancien projet) ; projet = dossier de sources (`projet.atelier`, `.scene`, `.gbs`, sprites `.bmp`, `.musique`, `.son`, vrais sous-dossiers) ; compilations, journaux, disposition et secours dans le cache ; panneau en vue par genre ou par dossier, tri, filtre par genre et ressources inutilisées. Reste : relire les fichiers modifiés hors de l’atelier pendant qu’il est ouvert, importer PNG et WAV.
- [x] **Vue 2D infinie** : grille sans fin qui s’adapte au zoom, axes X et Y et origine, rectangle de caméra (écran GBA), zoom de 10 % à 1600 %, F pour centrer sur la sélection, sélection, déplacement et peinture hors de l’écran.
- [x] **Hiérarchie de classes** : Node › CanvasItem › Node2D / Control, CharacterBody2D (abstraite) pour les personnages, Area2D parente de Portal2D et Pickup2D, Sprite2D parente d’AnimatedSprite2D ; dialogue Créer un nœud en arbre ; inspecteur groupé par classe héritée avec chaîne d’héritage ; « Changer le type… » ; `extends` d’une classe parente.
- [x] **Dock Nœud · signaux et groupes** : onglets Inspecteur | Nœud ; signaux déclarés et intégrés rangés par classe, avec leurs récepteurs ; dialogue « Connecter un signal » sur l’arbre de la scène ; groupes par nœud (clé `groups`), `is_in_group` et `get_tree().call_group` résolus à la compilation.
- [x] **Outils de la vue 2D** : modes Sélection, Déplacer (W), Tourner (E), Échelle (S) et Vue, avec poignées ; rotation, échelle et miroirs des sprites dans l’inspecteur, la vue, le jeu (matrice affine Butano) et les scripts (`rotation_degrees`, `scale.x`, `flip_h`) ; aimantation de la rotation et de l’échelle ; règles et guides enregistrés dans la scène. Reste : rotation et échelle héritées par les enfants.
- [x] **Scènes héritées** : enfants modifiables d’une instance (position, visibilité, rotation, échelle, miroirs surchargés et marqués ●, rétablissables), « Rendre local », « Nouvelle scène héritée… » depuis le Système de fichiers ; compilées vers la GBA. Héritage sur plusieurs niveaux, instances de scènes dérivées et surcharges de ressources, textes, paramètres et exports. Les modifications structurelles et les animations restent dans la source ou la copie locale.
- [x] **Planches et terrains** — import PNG vers sprites, animation ou tileset, aperçu animé et réglage de la cadence, palette par TileMap, terrains multiples avec 16 ou 47 raccords configurables, sélection de lignes et colonnes, lecture inversée et centrage des sprites.
- [x] **Tracker multipiste** : morceaux de 1 à 16 pistes (limite de Butano) et jusqu’à 128 instruments échantillonnés ou synthétiques, motifs de 1 à 256 lignes, ordre des motifs, saisie au clavier piano, sélection, copier-coller, transposition, écoute à 16 kHz qui suit la lecture ; export XM joué par Maxmod ; import MOD, S3M, XM et IT ; conversion de l’ancien séquenceur. Reste : enveloppes et instruments à plusieurs échantillons, vibrato et panoramique à l’écoute.
- [ ] **Inspecteur · édition avancée** (1.3) : curseurs pour les valeurs bornées et modification de plusieurs nœuds à la fois.
- [x] **Panneau Problèmes** (1.4) : erreurs et avertissements de F4, de la compilation et de GBS réunis dans une liste filtrable. Chaque entrée ouvre la ligne, le nœud ou la ressource en cause.
- [x] **Commandes de lancement claires** (1.4) : un menu Lancer décrit F5, F6, F7 et F8 avec leur effet et leur ROM de sortie. La compilation tourne en arrière-plan avec progression et bouton d’annulation.
- [ ] **Infobulles et découverte** (1.5) : chaque bouton à icône reçoit une infobulle qui indique son raccourci. Les panneaux vides expliquent quoi faire, par exemple mGBA avant la première compilation. Une visite guidée facultative accompagne le premier lancement.
- [x] **Enregistrement automatique** (1.5) : copie de secours à intervalle régulier, proposée à la réouverture après une fermeture inattendue. Le titre de la fenêtre et les onglets signalent les modifications non enregistrées.
- [ ] **Accessibilité et confort** (1.7) : taille du texte réglable, prise en charge des écrans haute densité et contraste vérifié dans les deux thèmes. Tout est accessible au clavier, et l’interface est traduisible en commençant par l’anglais.

**Validation de l’inspecteur** — `tests/inspecteur.sh` vérifie dans GTK la modification d’une valeur, sa réinitialisation et l’annulation, la recherche par nom GBS, l’absence de résultat, la restauration des sections repliées et le passage à une instance. La capture montre la disposition Édition 2D. Le test d’animation avec enregistrement et réouverture reste passant.

**Validation** — Une personne qui découvre l’EDI crée un projet depuis l’accueil et dessine un sprite de 32 × 32 avec le pot de peinture et le miroir. Elle le place dans une scène par glisser-déposer, corrige une erreur depuis le panneau Problèmes et annule ses trois dernières actions. Elle lance enfin le jeu sans consulter le guide. Noter chaque hésitation et chaque blocage.

## 2.0 — Publier le jeu de référence et l’EDI

- [x] Livrer Les Trois Balises avec ses sources, sa ROM, un tutoriel progressif et une procédure de récupération.
- [ ] Tester le parcours complet sur une installation neuve. Vérifier le refus des anciens formats, l’annulation et la restauration.
- [ ] Vérifier les thèmes clair et sombre, le mode opaque sans flou, les fenêtres détachées, les petits écrans et la navigation au clavier.
- [x] Rejouer la campagne dans mGBA et publier le résultat. Essai sur GBA physique en attente de matériel.

**Critère de sortie** — Une autre personne peut installer l’EDI, suivre le tutoriel, modifier une scène et un script, récupérer une version précédente, terminer le jeu et produire une ROM autonome. Toute perte de données reproductible ou régression bloquant ce parcours suspend la publication.

## Vérifications à maintenir dès la 1.1

- Exécuter les tests Rust, les essais GTK concernés et un scénario mGBA à chaque modification du moteur. Conserver les tests de Relais, Aventure, Orbite, Luciole, Ascension et Sommet.
- Reproduire et examiner la coupure audio observée sous Xvfb. Vérifier le flou dans une session Wayland réelle et conserver le mode opaque.
- Reprendre le test de compatibilité 0.11 lorsqu’une archive identifiable sera disponible. Documenter la provenance des copies.
- Conserver les chemins séparés de F5, F6, F7 et F8. Vérifier qu’une compilation échouée préserve la dernière ROM distribuable.

## Rapprocher GBS de GDScript · livré

GBS reste compilé en C++ pour Butano, sans interpréteur. Chaque lot reprend une partie de la syntaxe de GDScript quand elle a un équivalent raisonnable sur GBA, et garde le C++ des projets existants à l’identique.

- [x] **Lot 1 · syntaxe courante** — variables locales, `const`, `enum`, annotations `: int`, `: float`, `: bool`, `:=` et `->`, nombres décimaux, `/`, `%`, `*=`, `/=`, `%=`, `&&`, `||`, `!`, expression `a if c else b`, `while`, `break`, `continue`, `for` imbriqués sur `range(début, fin, pas)` ou sur un tableau, `match`, fonctions `abs`, `sign`, `min`, `max`, `clamp`, `floor`, `ceil`, `round`, `int`, `float`, `lerp`, `randi_range`, `randf` et `print` dans F7.
- [x] **Lot 2 · données** — type `String` de 40 caractères (`+`, `str()`, `len()`, `==`, `match`, paramètres et retours) affiché par `$Label.text`, tableaux `Array[int]`, `Array[float]` et `Array[bool]` de 32 éléments au plus avec les méthodes courantes de GDScript, tableaux en paramètre, opérateur `in`, dictionnaires à clés constantes.
- [x] **Lot 3 · nœuds et signaux** — `@onready var hero = $Hero`, références réaffectables, nœuds en paramètre, en retour et dans `Array[Node2D]`, `null`, `get_node()` avec un chemin constant, `get_parent()`, `connect()` et `disconnect()`, `queue_free()`, `is_instance_valid()`, et `preload(...).instantiate()` sur un réservoir d’exemplaires créé à la compilation.
- [x] **Lot 4 · fonctions** — récursion bornée à 64 appels imbriqués, valeurs par défaut des paramètres, retour annoncé par `->` et vérifié, `await` au premier niveau de `_ready()` sur un signal intégré, un signal de script, une durée ou l’image suivante.

**Bilan du lot 1** — `tests/gdscript.gbs` réunit les nouveautés. `tests/gdscript.sh` le compile avec Butano en F8 et en F7. Dans mGBA, les neuf résultats rangés dans l’inventaire sont exacts, et le journal F7 affiche `partie.gbs:49 print compte · 5`. Les traces de `_ready()` étaient jusque-là effacées avant la première image, ce qui concernait aussi `Save.checkpoint()` : elles sont maintenant publiées avec la première image de la scène. Pour les neuf modèles, le C++ du jeu est identique à celui du commit 2.0.0-alpha.1 ; seules diffèrent les lignes du runtime liées aux emplacements de sauvegarde, sans effet sur la ROM sans `Save.load`.

**Bilan du lot 2** — `tests/donnees.gbs` exerce les trois types de données. `tests/donnees.sh` le compile avec Butano en F8 et en F7. Dans mGBA, les dix-huit résultats rangés dans l’inventaire sont exacts, le journal F7 affiche `partie.gbs:58 print sac · 2`, et une capture montre le Label `Or` avec le texte calculé `ARI-N12 1.25`. Les fonctions C++ des données (`src/data.hpp`) ne sont ajoutées qu’aux projets qui s’en servent : pour les neuf modèles, le code du jeu reste identique à celui du commit 2.0.0-alpha.1. Les tableaux de 128 éléments de taille fixe gardent leur comportement, avec un indice négatif ramené au premier élément.

**Bilan du lot 3** — `tests/noeuds.gbs` et `tests/projectile.gbs` exercent les références, les paramètres, `connect`, `disconnect`, `queue_free` et deux réservoirs, l’un de quatre exemplaires, l’autre de trois avec `@pool(3)`. `tests/noeuds.sh` compile le projet avec Butano en F8 et en F7. Dans mGBA, les dix résultats sont exacts : le second réservoir fournit trois exemplaires sur cinq demandes, les rend après trois images et les fournit de nouveau, et les huit vies de balles totalisent 24 images, preuve que chaque exemplaire réutilisé repart de ses valeurs de départ. Le journal F7 affiche `partie.gbs:65 print fin · 1` après un `disconnect`. Le nœud du runtime gagne deux champs, `freed` et `fresh` ; pour les neuf modèles, le code du jeu reste identique à celui du commit 2.0.0-alpha.1.

**Bilan du lot 4** — `tests/fonctions.gbs` calcule factorielle et Fibonacci par récursion, appelle une fonction sans fin, emploie des valeurs par défaut et enchaîne trois `await`. `tests/fonctions.sh` compile le projet avec Butano en F8 et en F7. Dans mGBA, les neuf résultats sont exacts : 720, 55, 64 pour la fonction sans fin arrêtée par la garde de profondeur, 5, 7 et 14 pour les valeurs par défaut, puis les reprises après l’image suivante, après une demi-seconde à l’image 29, et après un signal émis à l’image 40. Le journal F7 affiche `partie.gbs:41 print etape · 29` depuis une étape reprise. Une fonction non récursive garde exactement son C++ d’avant.

- [x] **Lot 5 · vecteurs et entrées** — type `Vector2` avec ses opérations et ses méthodes courantes, `position` et `global_position` en vecteur, `Input.get_axis` et `Input.get_vector`, noms d’actions `ui_*` de Godot, `Array[String]` et `Array[Vector2]`, dictionnaires à clé calculée, `in` et boucles sur `keys()` et `values()`.

**Bilan du lot 5** — `tests/vecteurs.gbs` exerce les vecteurs, la position des nœuds, les entrées, les tableaux de textes et de vecteurs et les clés calculées. `tests/vecteurs.sh` le compile avec Butano en F8 et en F7. Dans mGBA, avec droite et bas tenus, les dix-neuf résultats sont exacts. Le premier essai a révélé que la multiplication rapide de Butano arrondit chaque facteur au 1/64 : les fonctions de Vector2 calculent désormais sur 64 bits, et le guide signale cette limite de `*`. Pour les neuf modèles, le code du jeu reste identique à celui du commit 2.0.0-alpha.1.

- [x] **Lot 6 · textes** — formatage `"%03d · %s" % [a, b]` découpé à la compilation, méthodes de `String` (`length`, `to_upper`, `substr`, `find`, `replace`, `begins_with`…), `texte[i]`, `in` sur un texte, `to_int`, `to_float`, `is_valid_int` et `str` à plusieurs arguments.

**Bilan du lot 6** — `tests/textes.gbs` compare dix-neuf résultats de formatage et de méthodes à leur valeur attendue en GDScript, et `tests/textes.sh` les vérifie dans mGBA. Les nouvelles formes ne s’appliquent qu’à des écritures refusées jusque-là, et les fonctions de texte restent dans `data.hpp`, ajouté seulement aux jeux qui s’en servent.

- [x] **Lot 7 · découpage et journal** — `split` dans une déclaration, une affectation ou une boucle `for`, `join`, et `print` de textes, de vecteurs et de plusieurs valeurs dans le journal F7.

**Bilan du lot 7** — `tests/mots.gbs` vérifie huit résultats de découpage et trois lignes du journal F7 dans mGBA. Un `print` de texte passe par le nom de l’événement, déjà rempli pendant le jeu : la structure du journal en mémoire ne change pas, et la valeur `i32::MIN` signale l’absence de nombre. Les `print` d’un nombre gardent leur forme de la 1.0.

- [x] **Lot 8 · ordre libre des fonctions** — appel d’une fonction définie plus bas, depuis `_ready`, `_process` ou une autre fonction, et récursion croisée. L’appel passe par une référence C++ sans allocation (`atelier_ref`), liée une fois toutes les fonctions créées et protégée par la même garde de 64 appels.

**Bilan du lot 8** — `tests/croisee.gbs` exerce la parité mutuelle, les suites de Hofstadter, une procédure croisée, une récursion croisée sans fin arrêtée par la garde, une valeur par défaut appelée en avance et la récursion simple. Ses sept résultats sont exacts dans mGBA. Une fonction appelée avant sa définition et dont on utilise la valeur doit annoncer son retour avec `->` ; le message d’erreur le propose. Après les lots 6, 7 et 8, le code du jeu des neuf modèles reste identique à celui du commit 2.0.0-alpha.1.

- [x] **Lot 9 · await dans les fonctions** — une fonction qui contient `await` s’appelle seule sur une ligne de `_ready()`, ou d’une autre fonction de ce genre. Son corps est mis en ligne à la compilation, paramètres et locales renommés, chaque ligne gardant son numéro d’origine. Les locales du premier niveau de `_ready()` restent visibles après chaque `await`.

**Bilan du lot 9** — `tests/attente.gbs` enchaîne deux fonctions qui attendent, dont l’une en appelle une troisième, autour d’un `await` de `_ready()`. Ses quatre résultats sont exacts dans mGBA, et le journal F7 cite la ligne 28 de la fonction mise en ligne. L’ancienne limite des locales déclarées entre deux `await` disparaît : elles sont déclarées pour toute la scène. Le code du jeu des neuf modèles reste identique à celui du commit 2.0.0-alpha.1.

- [x] **Lot 10 · await dans les récepteurs** — un récepteur de signal sans paramètre peut attendre, directement ou par une fonction mise en ligne. Chaque récepteur a ses propres étapes, reprises par la boucle de jeu ; ses locales sont préfixées du nom du signal et déclarées pour toute la scène. Le même signal, reçu pendant l’attente, est ignoré.

**Bilan du lot 10** — `tests/reception.gbs` émet un signal dans `_ready()`, puis de nouveau pendant l’attente du récepteur, qui appelle une fonction avec un délai. Dans mGBA, les trois résultats sont exacts et le second signal est bien ignoré ; le journal F7 cite la ligne du récepteur. Le code du jeu des neuf modèles reste identique à celui du commit 2.0.0-alpha.1.

- [x] **Lot 11 · paramètres des récepteurs qui attendent** — les récepteurs de signaux conservent jusqu’à quatre paramètres numériques pendant leurs `await`, directs ou dans une fonction appelée. Chaque récepteur garde sa propre copie ; un signal reçu pendant l’attente est ignoré sans écraser ces valeurs. Un nouvel appel après la fin reçoit les nouveaux paramètres.

**Bilan du lot 11** — `tests/reception-parametres.gbs` fait attendre deux récepteurs à la fois, dont un avec quatre paramètres, puis les rappelle avec de nouvelles valeurs. `tests/reception.sh` compile les scénarios avec et sans paramètres en F8 et en F7. Dans mGBA, les dix valeurs du nouveau scénario sont exactes : les émissions pendant l’attente ne remplacent pas les paramètres, les appels suivants utilisent les nouvelles valeurs et le journal F7 conserve la ligne 37. Les 128 tests Rust passent, ainsi que l’essai GTK d’animation avec enregistrement et réouverture.

**Suites possibles** — `await` dans un `if` ou une boucle, multiplication exacte de `*` en option de projet, `split` dans une expression quelconque, tableaux passés à une fonction définie plus bas.

**Hors périmètre proposé** — 3D, import direct de projets Godot et moteur physique de Godot. GBS reste compilé pour la GBA.
