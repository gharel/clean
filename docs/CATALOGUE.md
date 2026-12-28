# Catalogue et budgets de vitesse

## Vitesse (budgets, vérifiés par les bancs)

- Emplacements du catalogue : moins de 2 s (sans droits, 4,5 à 6 s mesurés : le plafond est l'ouverture des dossiers par Windows ; la liste utilise la mesure rapide et s'affiche au fil de l'eau, l'aperçu utilise la mesure exacte). Disque entier par la MFT : moins de 5 s pour un million de fichiers sur SSD NVMe. Disque entier sans droits : moins de 30 s pour un million de fichiers (référence mesurée : 3,1 millions de fichiers en 60 s avec un parcours C# parallèle).
- Mémoire : moins de 250 Mo pour deux millions de fichiers (nœuds indexés dans un tableau, noms dans un seul tampon).
- L'interface ne reçoit que le niveau affiché, jamais l'arbre entier ; la carte de l'espace est dessinée en `canvas`, les listes sont virtualisées.

## Catalogue

- Une règle TOML par cible dans `catalogue/` : identifiant, famille, nom affiché, emplacements (avec variables d'environnement et emplacements configurés : `HF_HOME`, `OLLAMA_MODELS`, `npm config get cache`, bibliothèques Steam), niveau (`se-recree`, `a-verifier`, `information`), conséquence en une phrase, méthode, programmes à fermer ; `sert_aux_projets` pour un outil que les projets partagent (jamais coché en groupe tant que l'un d'eux est en cours, spec 042).
- Règles génériques d'abord (caches Electron et Chromium, dossiers `*-updater`, copies de PyTorch, dossiers de build des projets) ; une règle dédiée seulement pour ce que le générique ne voit pas.
- Chaque règle a un test sur une arborescence factice.
