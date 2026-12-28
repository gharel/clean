# Commandes de mesure et de lecture

Les autres commandes et les interdits sont dans `AGENTS.md`.

| Commande | Rôle |
| --- | --- |
| `cargo run --release -p clean-cli -- caches` | Mesure du catalogue sur ce PC (lecture seule) |
| `cargo run --release -p clean-core --example chrono -- <dossier>…` | Chronomètre la mesure exacte de dossiers |
| `cargo run --release -p clean-core --example chrono_catalogue` | Chronomètre chaque règle du catalogue (mesure rapide) |
| `cargo run --release -p clean-cli -- disque C: [--profondeur N]` | Arbre du disque entier, sans droits (lecture seule) |
| `cargo run --release -p clean-core --example chrono_disque -- C:` | Chronomètre le parcours du disque et la mémoire de crête |
| `cargo run --release -p clean-cli -- disque C: --rapide` | Scan rapide par la MFT, dans un terminal administrateur (lecture seule) |
| `cargo run --release -p clean-cli -- gros C:` | Les 100 plus gros fichiers (lecture seule) |
| `cargo run --release -p clean-cli -- doublons C:` | Doublons de plus de 100 Mo (lecture seule ; écrit le cache `%LOCALAPPDATA%\Clean\empreintes.json`) |
| `cargo run --release -p clean-cli -- depots [dossier]` / `secrets` | Copies de travail et branches git, secrets laissés en clair (lecture seule ; jamais la valeur d'un secret) |
| `cargo run --release -p clean-cli -- programmes` / `demarrage` | Programmes installés, programmes au démarrage (lecture seule) |
| `cargo run --release -p clean-cli -- vitesse [--json]` | Points de vitesse mesurés (lecture seule, une dizaine de secondes ; aucun réglage changé, aucun geste) |
| `cargo run --release -p clean-cli -- logiciels` / `pilotes` | Mises à jour proposées par winget, pilotes de Windows Update (lecture seule ; winget et Windows Update se connectent à Internet) |
