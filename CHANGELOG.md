# Journal des versions

Ce qui change pour vous, version par version. Les versions sont publiées sur la page [Releases](https://github.com/gharel/clean/releases) du dépôt.

## À venir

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
