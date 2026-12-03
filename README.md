# Clean

Analyse en quelques secondes ce qui remplit le disque d'un PC Windows (modèles d'IA, caches Hugging Face, npm, pip et uv, dossiers de build, jeux, fichiers temporaires) et vide ce que vous choisissez, en passant par la corbeille.

**État** : cadrage validé le 3 décembre 2026. Le cœur et la ligne de commande (spec 001) sont livrés : `clean caches` mesure, `clean vider <cible>` montre l’aperçu, `--oui` met à la corbeille. Pas encore d’interface ni de version publiée.

- Ce que fait Clean, étape par étape : [docs/PLAN.md](docs/PLAN.md)
- Les outils existants et les mesures de départ : [docs/BENCHMARK.md](docs/BENCHMARK.md)
- Les décisions : [docs/adr/](docs/adr/)
- La maquette interactive : ouvrir [maquette/index.html](maquette/index.html) dans un navigateur ; aperçu en image dans [docs/captures/](docs/captures/)

Windows 11 x64. Tauri 2 et Rust. Aucune connexion réseau, aucune télémétrie.

## Licence

MIT, voir [LICENSE](LICENSE).
