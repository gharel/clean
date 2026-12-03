# ADR 0004 : catalogue écrit en données, règles génériques d'abord

- Statut : **accepté** le 3 décembre 2026
- Contexte : `docs/PLAN.md` § 2

## Contexte

Le PC de référence compte plus de vingt applis d'IA (Claude, ChatGPT et Codex, Antigravity, OpenCode, Open Design, Hermes, Unsloth Studio, Invoke, ComfyUI, AnythingLLM, LM Studio…), et il en arrive chaque mois. Écrire une règle en code pour chacune ne tiendrait pas.

## Décision

- Une règle par cible, en **TOML** dans `catalogue/`, chargée au démarrage et validée par un schéma (champ inconnu ou manquant = erreur claire, la règle est ignorée, les autres restent).
- **Règles génériques d'abord** : caches Electron et Chromium reconnus d'après leur structure (`Cache`, `Code Cache`, `GPUCache`, `DawnCache`, `Service Worker\CacheStorage`) dans n'importe quelle appli de `AppData`, dossiers `*-updater`, copies de PyTorch (`site-packages\torch`), dossiers de build des projets (`target`, `node_modules`, `.venv`, `dist`, `build`).
- Une règle dédiée seulement pour ce que le générique ne voit pas : modèles (Hugging Face, Ollama, LM Studio, Invoke), machines virtuelles, disques virtuels, données propres à une appli.

## Conséquences

- Ajouter une cible ne demande ni Rust ni recompilation de la logique ; chaque règle a un test sur une arborescence factice.
- Le catalogue est embarqué dans l'exécutable (pas de téléchargement : Clean ne se connecte jamais à Internet) ; une mise à jour du catalogue passe par une nouvelle version.
