# Journal des versions

Ce qui change pour vous, version par version. Les versions sont publiées sur la page [Releases](https://github.com/gharel/clean/releases) du dépôt.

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
