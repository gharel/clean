# Journal des versions

Ce qui change pour vous, version par version. Les versions sont publiées sur la page [Releases](https://github.com/gharel/clean/releases) du dépôt.

## 0.18.3 (27 décembre 2026)

- **Historique** : le total compte les nettoyages, plus les emplacements. Un seul nettoyage de huit emplacements ne s’annonce plus « en 8 fois ».
- **Clean n’envoie rien** : le bas du menu et la page de présentation disent aussi que Clean demande à GitHub, à l’ouverture et si vous l’avez accepté, s’il existe une nouvelle version.
- **Textes** : apostrophes typographiques dans toute l’application, y compris dans les conseils de Vitesse, du Démarrage et des ports.
- **Page de présentation** : page « introuvable » en français.
- **Socle à jour** : Clean passe à Tauri 2.13, qui remplace une bibliothèque où une faille avait été trouvée (`glib`, utilisée sous Linux seulement : Clean sous Windows n'était pas touché).

## 0.18.2 (24 décembre 2026)

Remplace la 0.18.1, jamais publiée, et en reprend toutes les nouveautés.

- **« Tout vérifier » dit ce qu'il n'a pas pu vérifier** : une recherche de secrets ou une lecture des ports en échec ou arrêtée donne « Vérification incomplète », jamais « Rien à signaler ». Les tuiles de l'écran Sécurité ne passent plus au vert dans ce cas.
- **Rien n'est passé sous silence** : les fichiers non lus (trop gros, en ligne seulement, refusés par Windows) et les exclusions de Defender pas encore lues sont annoncés ; les exclusions larges comptent dans le résultat.
- **Tout analyser** : une recherche de secrets ou une lecture des ports qui n'aboutit pas est comptée comme telle.
- `clean secrets` annonce les fichiers refusés par Windows.

## 0.18.1 (24 décembre 2026)

Remplace la 0.18.0, jamais publiée, et en reprend toutes les nouveautés.

- **Mises à jour** : l'aperçu se referme lui aussi dès que la sélection change (une case, « Tout cocher », « Ne plus proposer »). Clean ne lance plus la mise à jour d'un programme que vous venez de décocher.
- **Démarrage** : l'aperçu de « Désactiver les entrées conseillées » et de « Tout réactiver » se referme quand vous changez un interrupteur. Le lot ne règle plus une entrée absente de la liste affichée.
- **Venu de la 0.18.0** : même règle dans le Nettoyage et les Doublons, boutons de l'aperçu toujours visibles, rappel de vider la corbeille, notes de version dans les Réglages.
- **Venu de la 0.17.1** : vos projets en cours ne sont plus cochés en groupe, l'aperçu prévient quand la corbeille déborderait, et le module de mise à jour ne contient plus un composant qui avait une faille.

## 0.18.0 (24 décembre 2026)

- **L'aperçu suit toujours vos cases** : dès qu'une case change, dans le Nettoyage comme dans les Doublons, l'aperçu ouvert se referme. Clean ne peut plus mettre à la corbeille un élément que vous venez de décocher.
- **Boutons toujours visibles** : pendant l'aperçu, « Modifier la sélection » et « Mettre à la corbeille » restent au bas de l'écran, à la place de la barre de sélection.
- **Après le nettoyage** : le résultat rappelle que la place sera libérée quand vous viderez la corbeille, avec un bouton « Vider la corbeille » qui ouvre la confirmation habituelle.
- **Sécurité** : « Tout vérifier » compte aussi les secrets à surveiller ; « Rien à signaler » n'apparaît que s'il n'y en a aucun.
- **Gestes définitifs** : la confirmation de la corbeille dit que deux gestes de Clean ne s'annulent pas, celui-ci et le retrait des données inutilisées de Docker.
- **Fenêtre étroite** : les textes du Démarrage gardent toute la largeur, et les plus gros fichiers montrent leur nom et leur chemin en entier. À la taille d'ouverture, le menu de gauche tient sans défiler.
- **Notes de version** : une fenêtre dans les Réglages, les dernières nouveautés en premier. « 0 octet » s'écrit au singulier.
- **Venu de la 0.17.1, jamais publiée** : vos projets en cours ne sont plus cochés en groupe, l'aperçu prévient quand la corbeille déborderait, et le module de mise à jour ne contient plus un composant qui avait une faille (détail ci-dessous).

## 0.17.1 (23 décembre 2026)

- **Vos projets en cours ne sont plus jamais cochés en groupe** : « Tout cocher », la case d'une catégorie ou d'une règle, « Préparer le nettoyage » et la sélection retenue laissent leurs dossiers (`node_modules`, `target`…) et les navigateurs de test qu'ils utilisent. Vous pouvez toujours les cocher un par un ; la mention « Projet en cours » les signale. Même règle pour `clean vider`.
- Un dossier d'un dépôt git où vous travaillez n'est plus pris pour un projet dormant.
- **Corbeille presque pleine** : l'aperçu prévient quand Windows supprimerait définitivement d'anciens éléments pour faire de la place, et propose d'agrandir la corbeille. Chaque disque est regardé, Dépôts git prévient aussi, et Clean le dit quand la taille de la corbeille est estimée ou illisible.
- **Sécurité** : le module de mise à jour ne contient plus le lecteur d’archives `zip`, qui avait une faille et ne servait pas.

La 0.17.0 n’a pas été publiée.

## 0.16.1 (16 décembre 2026)

- **Programmes** : l'emplacement s'affiche aussi pour les applis du Store (le dossier de leur paquet). Pas de bouton « Ouvrir le dossier » pour elles : Windows en réserve l'accès.

## 0.16.0 (16 décembre 2026)

- **Programmes** : l'emplacement de chaque programme s'affiche en clair sur sa ligne, en plus du bouton « Ouvrir le dossier ». Rien pour une appli du Store, ni quand Windows ne connaît pas le dossier.

## 0.15.1 (11 décembre 2026)

- Les actions des en-têtes d'écran sont centrées en hauteur : la note « Sans réseau ni invite de Windows » s'aligne sur le bouton « Tout analyser ».

## 0.15.0 (10 décembre 2026)

- **Plus aucune fenêtre bloquante pour les gestes par lot** : l'aperçu du Nettoyage, des Doublons, des fichiers laissés et des mises à jour s'ouvre dans l'écran, sous l'en-tête, et vous pouvez naviguer pendant ce temps ; « Modifier la sélection » ou Échap le ferme (spec 041).
- **Barre de sélection commune** pour le Nettoyage (toujours là, « Tout cocher » reste accessible) et les Doublons, avec une case par groupe de doublons qui garde toujours une copie ; « Tout cocher » et « Réinitialiser » pour les fichiers laissés d'un programme.
- Les deux recherches des Mises à jour se distinguent à l'œil : « … des logiciels » et « … des pilotes ».

## 0.14.0 (10 décembre 2026)

- **Progression dans la navigation** : pendant une analyse, une recherche ou un geste (nettoyage, vidage de la corbeille, retrait de dépôts…), le compteur de l'écran montre où il en est (« 6/13 », « 42 % »), puis reprend le compte.
- **Tout analyser** : un bouton du Bilan lance toutes les analyses locales d'un coup, en parallèle quand elles ne se gênent pas (Nettoyage, Programmes, Démarrage, Dépôts git, secrets, ports), puis la Vitesse seule, puis l'Espace disque et les doublons. Sans réseau ni invite de Windows : les mises à jour et les exclusions de Defender restent à leur bouton.

## 0.13.0 (10 décembre 2026)

- **Compteurs dans la navigation** : chaque écran montre combien d'éléments l'attendent (emplacements à nettoyer, dépôts, doublons, anciennes versions, points de vitesse, entrées de démarrage, mises à jour, points de sécurité), dès que le compte est connu.

- **Une case par catégorie** : dans le Nettoyage, chaque famille (IA, développement, jeux…) a sa case pour tout cocher ou tout décocher d'un clic ; même case pour chaque dépôt dans Dépôts git.
- **Un refus n'arrête plus tout** : un fichier ouvert ou refusé est laissé de côté et le reste part, à la mise à la corbeille comme au vidage de la corbeille (« Corbeille vidée en partie », puis « Réessayer »). Même chose pour Dépôts git, Mises à jour, fichiers laissés et le lot du Démarrage.
- **Mises à jour** : « Tout cocher », « Tout décocher » et « Réinitialiser », comme dans les autres écrans. **Sécurité** : un seul bouton principal, « Tout vérifier ».

## 0.12.1 (9 décembre 2026)

- **Libellés sur une ligne** : les filtres en pastilles et les badges ne se coupent plus au milieu d'un mot quand il y a de la place ; faute de place, c'est la pastille entière qui passe à la ligne.

## 0.12.0 (9 décembre 2026)

- **Plus de fenêtre qui bloque** : dans Dépôts git et Démarrage, l'aperçu s'affiche dans l'écran lui-même, avec ses étapes ; vous pouvez changer d'écran et revenir, il est toujours là. Le geste validé se suit dans « Activités ». Retirer une entrée de démarrage se confirme dans sa ligne.
- **Boutons plus clairs** : « Voir l'aperçu » devient le geste de l'écran, avec son icône : « Lancer le nettoyage », « Retirer les doublons », « Retirer les fichiers laissés », « Retirer les copies et branches ».
- **Dépôts git** : une barre de sélection collée en bas (« Tout cocher », « Tout décocher », « Réinitialiser », le compte et la place), les branches fusionnées cochées d'office comme les copies, « Cocher ce dépôt », des filtres (copies de travail, branches) et une recherche. Ce qui n'est pas proposé est replié avec sa raison, les dépôts sans rien à faire sont réunis. Vos choix sont retenus d'une lecture à l'autre.
- **Sécurité** : un résumé en tête et « Tout vérifier » (secrets et ports d'un clic). Des lignes courtes, le détail sous « Que faire ». Des filtres avec leur compte et « Masquer ce qui est normal ». Cochez des secrets ou des exclusions de Defender, puis « Copier les commandes cochées » en un seul script : Clean ne le lance jamais. « Ne plus signaler » tait ce que vous savez attendu, à rétablir depuis « Signalements masqués ». Les ports sont réunis par programme.

## 0.11.0 (8 décembre 2026)

- **Démarrage** : toutes les entrées se règlent désormais, plus seulement celles de votre compte. Les tâches planifiées de votre compte s'activent et se désactivent sans droits ; les entrées de tout le PC et les autres tâches passent par l'invite de Windows, annoncée avant le clic. « Désactiver les entrées conseillées » et « Tout réactiver » règlent tout d'un coup, avec la liste avant de valider et une seule invite. Les tâches de Windows et quelques entrées utiles (antivirus, son, pavé tactile, stockage) restent intouchables, avec un cadenas. Rien n'est jamais retiré, chaque changement est noté au journal. « Ouvrir le Planificateur de tâches » rejoint « Ouvrir le Gestionnaire des tâches ».
- **Sécurité, ports en écoute** : chaque écoute a un avis, « Normal », « Attendu » ou « À vérifier », avec ce que c'est (partage de fichiers, Bureau à distance, Steam, serveur de développement…), les services de Windows concernés, l'éditeur du programme et quoi faire : couper le Bureau à distance, limiter une base de données à ce PC, désinstaller un programme inconnu depuis Programmes, ou l'arrêter tout de suite dans le Gestionnaire des tâches. Des boutons mènent au programme dans Programmes, à son entrée dans Démarrage et aux Services de Windows. Ce qui est normal est replié.

## 0.10.1 (8 décembre 2026)

- **Dépôts git** : l'icône du dossier est alignée sur le nom du dépôt, en tête de chaque carte.

## 0.10.0 (8 décembre 2026)

- **Sécurité** : un nouvel écran, en lecture seule. « Chercher les secrets » repère les clés privées sans phrase de passe, les jetons d'API (GitHub, Anthropic, OpenAI, AWS, Slack, GitLab, Google, Stripe, npm, Hugging Face) et les mots de passe laissés en clair dans les fichiers d'identifiants connus, l'historique de PowerShell, les conversations des outils d'IA et vos dossiers de projets. Clean ne montre jamais la valeur : le type, le fichier et la ligne. Chaque trouvaille est rangée « À protéger » (fichier suivi par git, dossier synchronisé, fichier lisible par d'autres comptes, clé sans phrase de passe), « À surveiller » ou « Attendu », avec la commande à lancer vous-même et, pour un secret envoyé avec un dépôt, le conseil de le changer chez son fournisseur. La carte Microsoft Defender montre son état, et « Lire les exclusions… » (invite de Windows, lecture seule) classe chaque exclusion : large, chemin absent ou ciblée, avec la commande pour la retirer. « Lister les ports » montre les programmes qui écoutent le réseau, ceux hors du système en tête, avec le Gestionnaire des tâches et le Pare-feu Windows à un clic. Le Bilan reprend les comptes. `clean secrets` donne la même liste.
- **Dépôts git** : un nouvel écran trouve, dans vos dossiers de projets, les copies de travail et les branches laissées par les outils d'IA ou par vous. Seules les copies fusionnées, sans fichier modifié ni travail récent, sont proposées : leur dossier va à la corbeille, puis git retire leur inscription. Une branche fusionnée est notée au journal avec son dernier commit avant d'être retirée, et « Remettre la branche » la recrée. Ce qui n'est pas proposé dit pourquoi (fichiers modifiés, commits absents de la branche par défaut, touchée il y a 2 jours). Clean utilise votre git, sans jamais se connecter au réseau. Le Bilan reprend la place à rendre. `clean depots` donne la même liste.
- **Démarrage** : une entrée de votre compte dont le programme a disparu se retire (« Retirer l'entrée… »), après avoir vérifié juste avant que le programme n'est pas revenu ; Clean garde de quoi la remettre à l'identique. Un programme sur un disque débranché, en réseau ou synchronisé n'est jamais dit disparu. Pour les entrées de tout le PC et les tâches planifiées, la commande est à copier, avec une sauvegarde sur le Bureau.
- **Nettoyage** : les conversations de Claude Code et de Codex (avec une durée de conservation dans les Réglages), les dossiers de travail temporaires des outils d'IA, les installateurs restés dans Téléchargements, les anciennes versions des navigateurs de Playwright, les distributions WSL (en information, avec la commande pour en retirer une vous-même), `Windows.old` et les vidages mémoire du système. Les copies de travail de Claude Code passent en information et renvoient à l'écran Dépôts git.

## 0.9.3 (8 décembre 2026)

- **Espace disque** : le classement s'intitule « Les plus gros dossiers de C: ».
- **Programmes** : le graphique des installations par mois se lit mieux. Il commence au premier mois connu (6 mois au moins) au lieu de 24 mois presque vides, les colonnes sont plus larges, et le sommet ne porte plus que le nombre, sans déborder de la carte ; le détail reste au survol.

## 0.9.0 (6 décembre 2026)

- **Usage des logiciels** : l'écran Programmes commence par une vue d'ensemble (nombre de programmes et d'applis du Store, place mesurée, place par catégorie, installations par mois sur deux ans, les 10 plus gros). Chaque programme dit quand il a été lancé pour la dernière fois et combien de fois, d'après l'historique du menu Démarrer de Windows (ou, pour une appli du Store, la date de son dossier, dite approximative) ; une date inconnue n'est jamais devinée. Un tri « Dernière utilisation » et un filtre « Pas utilisés depuis 3 mois, 6 mois, 1 an » ou « Avec un conseil ». Des conseils, jamais une note : préinstallé et souvent inutile, fait doublon avec un autre programme du même rôle (deux outils de compression, deux lecteurs PDF…), pas utilisé depuis plus de 6 mois ; un composant dont d'autres programmes ont besoin est dit « Utile à d'autres programmes ». Le Bilan compte les programmes pas utilisés depuis 6 mois. Un antivirus désinstallé qui reste inscrit dans Sécurité Windows est signalé, avec la commande à lancer vous-même en administrateur si l'outil de son éditeur n'a pas suffi : Clean ne la lance jamais. `clean programmes --stats` donne les mêmes chiffres.
- **Journal par minute** : les entrées d'une même minute tiennent sur une ligne (« 15 emplacements mis à la corbeille », « 5 logiciels mis à jour, 1 échec ») avec la place retirée, et se déplient au clic ou au clavier ; un intertitre par jour (« Aujourd'hui », « Hier », puis la date), « Tout déplier » et « Tout replier », les 50 minutes les plus récentes puis « Voir les plus anciens ». Un échec reste visible replié.
- **Un élément en échec n'arrête plus le nettoyage** : un emplacement disparu depuis l'analyse est écarté et nommé en tête de l'aperçu, les autres continuent. Un programme rouvert entre l'aperçu et le clic ne bloque plus tout : ce qu'il utilise reste, le reste part. Un groupe de doublons qui a changé est écarté seul. Un aperçu de plus de dix minutes est refait de lui-même et la mise à la corbeille repart sans redemander s'il ne contient rien de nouveau (sinon l'aperçu se rouvre), au plus trois fois. Le bilan range ce qui est parti, laissé de côté, écarté et refusé par Windows, et ne dit « Rien n'a été déplacé » que si rien n'est parti. Les éléments écartés restent cochés pour la prochaine fois.

## 0.8.0 (6 décembre 2026)

- **Retours d'usage n° 5** : ce qui se recrée seul est de nouveau coché d'office (sauf les builds d'un projet actif et ce que vous avez décoché), avec un interrupteur « Cocher ce qui se recrée seul » retenu d'un lancement à l'autre. Chaque élément du Nettoyage dit en une phrase ce qu'il est, et une icône ouvre son dossier dans l'Explorateur. Un programme qui tourne sans fenêtre, en arrière-plan (un navigateur qui reste actif une fois fermé, par exemple), est expliqué avec la façon de le quitter (réglage d'arrière-plan du navigateur, relance à l'ouverture de session, Gestionnaire des tâches à un clic), et « Vérifier à nouveau » relit les programmes sans remesurer. Chaque refus de la corbeille dit pourquoi et quoi faire. Nouveaux caches : Electron, outils de Tauri, Antigravity, ChatGPT et Codex, images générées par Invoke (jamais cochées d'office), OpenCode, Open Design, caches du client Steam (et, si Steam est dans Program Files, son propre outil pour vider le cache de téléchargement), documents et médias reçus par Hermes (jamais cochés d'office, avec un avertissement) ; pnpm, Invoke (dossier lu dans ses réglages), Hermes (journaux, navigateur de travail) et Unsloth couvrent plus d'emplacements. Le compactage de WSL dit en clair quand WSL a désactivé le mode creux ou quand fstrim manque dans la distribution, le compactage classique ayant pris le relais. Le dossier des clés de signature de Tauri n'est jamais touché.

## 0.7.1 (6 décembre 2026)

- **Retours d'usage n° 4** : dans le journal, le long détail d'une mise à jour ou d'une désinstallation passe sous le nom ; la colonne « Résultat » ne dit plus qu'un mot ou une taille (« Échec », « Désinstallé », « 11,5 Go ») et reste visible. La carte de l'Espace disque se colore par famille (IA, développement, jeux, système, applis, synchronisation), d'après le catalogue et des noms connus (`node_modules`, `steamapps`, `Windows`, fichiers `.gguf`…), sans ouvrir aucun fichier ; une légende, la bulle et la liste nomment chaque famille avec sa taille. Le Bilan range ses cartes en colonnes, sans trou sous une carte courte.

## 0.7.0 (6 décembre 2026)

- **Retours d'usage n° 3** : le Nettoyage retient vos cases cochées d'un lancement à l'autre, pour nettoyer la même chose la fois suivante ; « Tout cocher » et « Tout décocher » agissent sur ce qui est affiché, « Réinitialiser » reprend la sélection de l'ouverture. Un interrupteur masque les éléments vides (0 octet), activé par défaut. Les doublons ont leur écran, dans la section Nettoyer : sans analyse du disque depuis l'ouverture, Clean l'analyse d'abord, puis compare. Chaque analyse et chaque recherche dit sa date de la même façon (« il y a 3 minutes », « il y a 4 jours », puis la date), retenue d'un lancement à l'autre et reprise au Bilan, où une barre suit l'analyse en cours. Le panneau des activités a les marges des autres blocs, et les libellés suivent une seule règle (« Chercher les mises à jour » pour les logiciels comme pour les pilotes, « Relancer l'analyse », « Arrêter l'analyse »).

## 0.6.0 (6 décembre 2026)

- **Mises à jour de Clean** : au premier lancement, Clean demande s'il doit vérifier ses mises à jour à chaque ouverture. Si vous acceptez, il demande à GitHub s'il existe une nouvelle version et la propose dans un bandeau qui ne bloque rien, avec ses nouveautés. « Mettre à jour et relancer » télécharge l'installateur, vérifie sa signature, l'installe et relance Clean ; rien ne s'installe sans votre clic. Les Réglages ont l'interrupteur et « Vérifier maintenant ». La version portable ouvre la page de la version. Aucune donnée de Clean n'est envoyée.
- **Retours d'usage n° 2** : un panneau « Activités », visible sur tous les écrans, suit la mise à la corbeille, le vidage de la corbeille et la file des mises à jour, sans bloquer la navigation : action en cours, pourcentage, temps écoulé et restant, étapes faites et à venir à déplier, puis le bilan. Les recherches (mesure du Nettoyage, Espace disque, doublons, mises à jour, préparation de l'aperçu) disent aussi leur temps écoulé et restant. « Laisser ces éléments de côté » ne remesure plus rien. Les fichiers refusés par Windows sont regroupés par raison et expliqués (un fichier ouvert par un programme partira une fois ce programme fermé) ; un fichier déjà supprimé par son programme n'est plus compté comme refusé. L'Espace disque ne compte plus `$BadClus` pour la taille du disque entier, et range les fichiers internes dans « Métadonnées de NTFS », hors des plus gros fichiers. winget 0x80073D28 (paquet du Store qui exige l'administrateur) est dit en clair, avec la solution.

## 0.5.0 (5 décembre 2026)

- **Retours d'usage** : la préparation de l'aperçu montre une barre, un pourcentage et les fichiers déjà mesurés. Quand des programmes ouverts bloquent, l'aperçu dit ce que chacun retient et propose de les fermer (Clean leur demande de se fermer, comme un clic sur leur croix, sans jamais forcer) ou de laisser de côté ce qu'ils utilisent. Le scan rapide lit les MFT très fragmentées et dit la cause précise d'un échec. Programmes ouvre le dossier d'un programme dans l'Explorateur. Les mises à jour se suivent dans l'écran, sans dialogue bloquant : barre globale, programme en cours, état de chaque ligne, pastille « 2/5 » dans la navigation ; le reste de Clean reste utilisable. Le README, la page et les notes de version disent quoi faire si Microsoft Defender prend Clean pour un cheval de Troie.
- **Interface plus claire** (relecture de l'UX et de l'UI) : dans l'aperçu et tous les dialogues, les boutons restent visibles et seul le contenu défile ; un blocage s'affiche en tête de l'aperçu et sa raison à côté du bouton grisé. Vitesse dit « Mesure impossible » quand Windows n'a rien communiqué, au lieu de « Aucun point à régler », et réunit les points en ordre dans une pastille. Démarrage montre le retour d'un réglage dans la ligne touchée, avec « Annuler », et écrit l'état à côté de chaque interrupteur. Un scan rapide refusé à l'invite de Windows le dit et propose l'analyse sans droits. La désinstallation rappelle l'éditeur, la version et la taille, et dit que Clean cherchera ensuite les fichiers laissés. Le Bilan et le Nettoyage comptent « À vérifier » de la même façon (les disques virtuels à part). Et aussi : colonnes stables dans Programmes et Espace disque, cartes du Bilan à leur hauteur, barre de sélection d'une ligne et niveaux côte à côte en fenêtre étroite, les 20 plus gros fichiers puis « Voir les 100 », « Corbeille vide » au Journal, la commande de TRIM repliée, un lien « Aller au contenu » et le focus sur le titre de l'écran ouvert.
- **Anciennes versions** : l'écran Programmes propose, dans une carte en tête, les programmes installés à côté d'une version plus récente du même programme et du même éditeur, chacun avec la version qui le remplace et un conseil ; ils se désinstallent par l'assistant de leur éditeur. Le Bilan les compte. Le Nettoyage propose aussi les dossiers laissés par les anciennes versions : applis mises à jour par Squirrel, moteurs de LM Studio (sauf celui que vous avez choisi), réglages des anciennes versions de JetBrains, distributions de Gradle, versions de Node.js installées par nvm (sauf l'active), et anciennes extensions de VS Code, Cursor, Windsurf et VSCodium (l'extension utilisée est celle que l'éditeur cite). Runtimes, redistribuables, .NET, Java et pilotes ne sont jamais proposés.
- **Vitesse, toutes les solutions** : 19 points mesurés au lieu de 9. Nouveaux : plantages et blocages des programmes, écrans bleus et arrêts inattendus ; bridage du processeur ; mémoire installée, barrettes et date du BIOS ; pilote d'affichage de base et écran sous sa fréquence ; périphériques en erreur ; erreurs des disques ; temps passé dans le BIOS, fichier d'échange effacé à l'arrêt, lecteurs réseau injoignables ; activité des pilotes (DPC), des disques et du processeur graphique ; Mode Jeu et enregistrement de la Game Bar ; câble Ethernet bridé et proxy. La mémoire, l'alimentation (plan qui bride le processeur, économiseur d'énergie), TRIM et Microsoft Defender sont mesurés plus finement. Toujours sans note : chaque point a son seuil écrit.
- **Durée du démarrage** : au clic, avec les droits administrateur et en lecture seule, Clean lit ce que Windows chronomètre : le dernier démarrage, la médiane, les dix derniers en colonnes, le dernier arrêt et ce qui les a ralentis (programme, pilote, service, périphérique).
- **Trois gestes**, proposés seulement quand la mesure les justifie, après une confirmation, et notés au journal : revenir au plan Équilibré quand le plan actif bride le processeur, réactiver TRIM (invite UAC), lancer une analyse rapide de Microsoft Defender. Rien d'autre n'est changé.
- **Conseils et refus** : une carte de conseils (matériel et BIOS, Dev Drive et WSL, navigateurs, réparer Windows, démarrage minimal, graphismes), 18 outils de Windows de plus, et 14 pratiques refusées de plus avec leur raison (boosters, debloat, ReadyBoost, « Performances ultimes », réglages réseau miracles…).
- **Icônes des programmes** : Programmes, Démarrage et Mises à jour montrent l'icône de chaque programme, lue dans Windows sur ce PC (rien n'est téléchargé, aucun code tiers n'est lancé) ; à défaut, l'icône de sa catégorie (vidéo, photo et dessin, bureautique, navigateur, jeux, développement, sécurité…), d'après des règles fixes livrées avec Clean. Programmes écrit aussi le nom de la catégorie. Les pilotes ont l'icône de leur classe (affichage, son, réseau…), et la carte « Mises à jour » du Bilan aligne les icônes des logiciels à mettre à jour.
- **Versions en retard** : la partie de la version qui change est surlignée (« 24.07 → 24.**08** ») ; les pilotes comparés sont comptés en tête de liste (plus récents, de même date, plus anciens).
- **Repères** : chaque badge d'état porte une icône à côté de ses mots, les titres de cartes une tuile d'icône, et les listes vides une icône (« Tout est à jour pour winget. »).

## 0.4.1 (4 décembre 2026)

- **Moins de texte, plus de visuels** : le Bilan montre le disque C: en une barre (se recrée seul, à vérifier, autres fichiers, libre), les mises à jour en deux chiffres et les points de vitesse en pastilles ; sur l'écran Vitesse, chaque pastille mène à son point ; Vitesse dessine la mémoire, le disque et le fichier d'échange en jauges avec le seuil de Clean, et les programmes en barres ; Nettoyage et Programmes comparent les tailles par des barres fines ; Démarrage s'ouvre sur une barre des programmes lancés, par groupe, à côté des entrées déjà désactivées, et replie les commandes ; Mises à jour montre en schéma qui se connecte à Internet, et chaque passage de version (la flèche d'un pilote seulement vers un pilote plus récent) ; le Journal montre la place retirée par jour sur 30 jours ; l'aperçu et la désinstallation suivent une frise d'étapes. Ni note ni score : chaque visuel ne montre qu'une mesure, et dit ses chiffres aux lecteurs d'écran.

## 0.4.0 (4 décembre 2026)

Clean entretient aussi le PC. Neuf écrans, rangés en sections : Bilan ; Nettoyer (Nettoyage, Espace disque, Programmes) ; Accélérer (Vitesse, Démarrage) ; Mettre à jour (Mises à jour) ; Journal et corbeille ; Réglages.

- **Bilan**, le nouvel écran d'accueil : la place libre et l'état de chaque disque tel que Windows le rapporte, la place à récupérer d'après la dernière mesure, les points de vitesse à régler, les mises à jour (cherchées seulement quand vous cliquez), les programmes lancés au démarrage et le nombre de programmes installés. Ni note globale ni pourcentage de « santé » : chaque chiffre vient d'une mesure ou de Windows.
- **Programmes** : les programmes installés et les applis du Store, triables par nom, taille mesurée ou date. « Désinstaller… » ouvre l'assistant de l'éditeur (jamais de désinstallation silencieuse) ; Clean attend qu'il finisse, puis montre les fichiers laissés dans votre profil. Seul l'ancien dossier d'installation est coché d'office ; un dossier qui contient vos données est signalé ; tout passe par l'aperçu et la corbeille. Clean, son runtime WebView2 et le Microsoft Store n'ont pas de bouton ; un programme partagé (redistribuable, runtime) demande une case de plus.
- **Vitesse** : les points mesurés qui ralentissent un PC (redémarrage en attente, mémoire, processeur sur 3 secondes, place et type du disque de Windows, optimisation des disques, mode d'alimentation, fichier d'échange, antivirus, démarrage), chacun « À régler », « À vous de voir », « Non lu » ou « En ordre », avec son seuil écrit en clair et les programmes qui occupent la mémoire ou le processeur. Clean ne change aucun réglage : chaque point ouvre l'outil de Windows où le faire (Gestionnaire des tâches, Optimiser les lecteurs, Options de performances, Alimentation, Sécurité Windows…). Ni note ni score ; une valeur que Windows ne donne pas est « Non lu », jamais « En ordre ».
- **Démarrage** : les programmes lancés à l'ouverture de session (registre, dossier Démarrage, tâches planifiées), avec un conseil par entrée : « Désactivables », « À vous de voir », « À laisser actifs ». Les entrées de votre compte ont un interrupteur, qui fait exactement ce que fait le Gestionnaire des tâches (rien n'est supprimé, réactivable en un clic) ; celles de la machine et les tâches se règlent dans les outils de Windows, que Clean ouvre. Une entrée réactivée toute seule par son programme est signalée.
- **Mises à jour des logiciels** : winget, l'outil de Windows, cherche les mises à jour ; Clean compare les versions par des règles fixes, sans IA ni service en ligne. Les mises à jour se font une à une, après un aperçu et l'acceptation des licences ; un programme ouvert, un pilote, un VPN ou un runtime n'est jamais coché d'office ; « Ne plus proposer » écarte un programme (et se défait dans les Réglages).
- **Pilotes** : ceux que Windows Update propose, comparés à ceux installés (« Plus récent », « Même date », « Plus ancien : inutile »), avec un avertissement pour un micrologiciel. Clean les montre seulement : l'installation se fait dans Windows Update.
- **Pratiques refusées**, et pourquoi : une section des Réglages (nettoyer le registre, « optimiser » la mémoire ou vider le Prefetch, couper des services, réglages cachés « pour accélérer », nettoyer le stockage en ligne, installer des pilotes d'autres sources, effacer l'historique, défragmenter).
- **Vocabulaire** : les écrans et les boutons nomment la chose. « Ce qui se vide » devient « Nettoyage », « Tout le disque » « Espace disque », « Voir ce qui part » « Voir l'aperçu », les restes d'un programme « Fichiers laissés par… », « À garder » « À laisser actifs », « Ce que Clean ne fait pas » « Pratiques refusées ».
- **Journal** : il note aussi les désinstallations, les réglages du démarrage et les mises à jour. Le total s'appelle désormais « Retiré avec Clean depuis le début » : il compte les fichiers mis à la corbeille, le compactage et les données retirées par Docker.
- **Ligne de commande** : `clean programmes`, `clean demarrage`, `clean vitesse`, `clean logiciels` et `clean pilotes` (lecture seule, `--json` numéroté) ; code de sortie `4` quand winget manque.

**Confidentialité, dite juste** : Clean n'envoie rien. Pour chercher des mises à jour, il demande à Windows (winget, Windows Update), qui se connecte à Internet, seulement quand vous cliquez. Rien n'est cherché à l'ouverture.

## 0.3.0 (4 décembre 2026)

- **Doublons** : les fichiers de plus de 100 Mo présents en plusieurs copies identiques (même empreinte SHA-256), triés par place récupérable. Vous cochez les copies à retirer, elles passent par l'aperçu puis la corbeille. La copie d'un cache, qui se retélécharge seule, est proposée d'office ; celles des dossiers synchronisés et des jeux ne le sont jamais, et la dernière copie reste toujours. La lecture se fait en arrière-plan, s'arrête quand vous voulez, et les empreintes sont gardées pour aller plus vite la fois suivante.
- **Les 100 plus gros fichiers** du disque, sous la carte de « Tout le disque » : un fichier couvert par le catalogue mène à sa ligne dans « Ce qui se vide ».
- **Rappel quand le disque dépasse 90 %** (désactivé par défaut, dans les Réglages) : une fois par jour, une notification de Windows dit ce qui peut se vider d'après la dernière mesure, et ouvre Clean au clic. C'est une tâche planifiée de votre compte, sans droits ; la désactiver ou désinstaller Clean la retire.
- **Ligne de commande publiée** : `clean.exe` est joint à la Release. Nouvelles commandes `clean gros` et `clean doublons`, codes de sortie documentés et sorties JSON numérotées pour les scripts.
- **Compacter WSL et Docker** : les disques virtuels de WSL et de Docker Desktop grossissent sans jamais rétrécir seuls. Clean montre leur taille, l'espace utilisé à l'intérieur quand il peut le lire sans rien démarrer, et les compacte sans retirer aucune donnée, après un aperçu qui dit tout ce qui sera arrêté. Si Docker Desktop tourne, Clean demande de le quitter.
- **Docker : retirer ce qui ne sert plus** : images sans nom, conteneurs arrêtés et cache de construction, marqués « Définitif ». Les volumes, qui contiennent des données, n'en font jamais partie.

## 0.2.0 (4 décembre 2026)

- **Tout le disque** : la carte de tout ce qui occupe un disque, dossier par dossier, avec le classement des plus gros. Sans droits administrateur, Clean lit la liste de chaque dossier sans rien ouvrir ni modifier ; un dossier du catalogue y est reconnu et mène à « Ce qui se vide ».
- **Scan rapide** : sur un disque NTFS, Clean lit directement la table des fichiers. Windows demande l'autorisation à chaque scan, et seule une petite aide, qui ne fait que lire, tourne avec ces droits, le temps du scan.
- **Réglages** : vos dossiers de projets (en plus du profil), le délai avant qu'un projet soit « dormant » (30 jours, 90 jours, 6 mois ou 1 an), les dossiers à ne jamais analyser, le scan rapide à l'ouverture, le thème. Les dossiers se choisissent avec le sélecteur de Windows.
- **Projets dormants cochés d'office** : leurs dossiers de build sont cochés à l'ouverture (et seulement eux) ; décochés à la main, ils le restent.
- **Agrandir la corbeille** : depuis les Réglages ou depuis l'aperçu quand tout ne tient pas (48, 100 ou 250 Go, jamais plus de 30 % du disque ni moins que ce qu'elle contient). Une corbeille plus grande ne réserve aucune place.
- **Ligne de commande** : `clean disque C:` (et `--rapide` dans un terminal administrateur) donne l'arbre du disque.

## 0.1.0 (4 décembre 2026)

Première version.

- **Ce qui se vide** : Clean mesure en quelques secondes 69 emplacements connus (modèles d'IA, caches Hugging Face, npm, pip, uv, Cargo, dossiers de build Rust et JavaScript, caches des applis et des navigateurs, fichiers temporaires…), rangés par famille et par niveau : « Se recrée seul », « À vérifier », « Information ».
- **Emplacement par emplacement** : chaque projet, modèle ou appli se coche à part. Les projets que vous n'avez pas touchés depuis 90 jours sont signalés « dormants ».
- **Aperçu avant tout** : la liste exacte de ce qui part et le total, avant chaque mise à la corbeille. Les programmes à fermer d'abord sont nommés.
- **Tout passe par la corbeille** : rien n'est supprimé directement. Si la corbeille est trop petite, Clean le dit au lieu de laisser Windows supprimer en silence.
- **Jamais touchés** : Google Drive, OneDrive et Dropbox (un fichier pas encore envoyé serait perdu), les jeux (désinstallés par leur lanceur : le bouton « Désinstaller avec Steam » l'ouvre), les dossiers système et vos documents.
- **Journal et corbeille** : ce qui a été mis à la corbeille, et le bouton pour vider la corbeille, confirmé à part.
- **Ligne de commande** : `clean caches` mesure, `clean vider <cible>` montre l'aperçu.

Aucune connexion réseau, aucune télémétrie.
