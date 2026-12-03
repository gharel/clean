# Journal des versions

Ce qui change pour vous, version par version. Les versions sont publiées sur la page [Releases](https://github.com/gharel/clean/releases) du dépôt.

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
