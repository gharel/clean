# Clean

**Ce qui remplit le disque, et ce qui se vide.** Clean analyse en quelques secondes ce qui occupe le disque d'un PC Windows (modèles d'IA, caches Hugging Face, npm, pip et uv, dossiers de build, caches des applis et des navigateurs, fichiers temporaires) et met à la corbeille ce que vous choisissez.

Windows 11 x64. Licence MIT. Présentation : [gharel.github.io/clean](https://gharel.github.io/clean/).

## Ce que fait Clean

- **Ce qui se vide** : 69 emplacements connus, mesurés en quelques secondes et rangés par famille (IA, développement, jeux, système, navigateurs et applis, synchronisation) et par niveau :
  - **Se recrée seul** : caches et builds, que l'outil concerné recrée quand il en a besoin ;
  - **À vérifier** : modèles, navigateurs de test, fichiers d'applis, à vous de juger ;
  - **Information** : géré par Windows ou par une autre appli, Clean explique sans y toucher.
- **Emplacement par emplacement** : chaque projet, modèle ou appli se coche à part ; les projets que vous n'avez pas touchés depuis 90 jours sont signalés « dormants ».
- **Aperçu avant tout** : la liste exacte de ce qui part et le total, avant chaque action.
- **Journal et corbeille** : ce qui a été mis à la corbeille, et quand.

## Ce que Clean ne fait jamais

- **Supprimer sans passer par la corbeille.** Tout ce que Clean retire se restaure depuis la corbeille de Windows. Si elle est trop petite, Clean le dit au lieu de laisser Windows supprimer en silence. Le seul geste définitif, « Vider la corbeille », se confirme à part.
- **Toucher aux dossiers de synchronisation** : Google Drive, OneDrive et Dropbox sont montrés, jamais vidés (un fichier pas encore envoyé serait perdu).
- **Toucher aux jeux, au système ou à vos documents** : un jeu se désinstalle avec son lanceur (Clean ouvre Steam pour vous) ; `Windows`, `Program Files` et vos dossiers personnels sont interdits, vérifiés juste avant chaque déplacement.
- **Envoyer quoi que ce soit** : aucune connexion réseau, aucune télémétrie. Le journal reste dans `%LOCALAPPDATA%\Clean`.
- **Fermer un programme de force** : les fichiers en cours d'utilisation sont laissés en place, et comptés.

## Installer

Téléchargez la dernière version sur la page [Releases](https://github.com/gharel/clean/releases) :

- `Clean_<version>_x64-setup.exe` : l'installateur, pour votre compte seulement, sans droits administrateur ;
- `Clean_<version>_x64.exe` : l'exécutable portable, sans installation.

**Vérifier le fichier** : comparez son empreinte à celle des notes de la version.

```powershell
Get-FileHash .\Clean_0.1.0_x64-setup.exe -Algorithm SHA256
```

**Premier lancement** : Clean n'est pas encore signé, Windows SmartScreen affiche donc « Windows a protégé votre ordinateur ». Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.

**Désinstaller** : Paramètres de Windows, Applications, Clean. Le journal est gardé, sauf si vous cochez « Supprimer les données de l'application ».

## Ligne de commande

`clean.exe` est joint à chaque Release depuis la version 0.3 : posez-le dans un dossier de votre `PATH`. `clean --help` décrit chaque commande.

```powershell
clean caches [--json]               # mesure les emplacements connus (lecture seule)
clean vider npm                     # montre l'aperçu de ce qui partirait
clean vider npm --oui               # met à la corbeille, après l'aperçu
clean disque C: [--profondeur N]    # arbre du disque entier, sans droits (--rapide : terminal administrateur)
clean gros C: [--nombre N] [--json] # les N plus gros fichiers (100 par défaut)
clean doublons C: [--seuil Mo] [--json] # fichiers de plus de 100 Mo en plusieurs copies identiques
```

Seule `clean vider … --oui` modifie quelque chose ; tout le reste ne fait que lire. Pour un script :

- **Codes de sortie** : `0` fait, `1` commande mal écrite (rien n'a été fait), `2` refusé (cible interdite ou introuvable, programme ouvert, droits manquants), `3` alerte (Windows a supprimé un fichier sans passer par la corbeille).
- **JSON** : `--json` écrit un seul objet sur la sortie standard ; celui de `gros` et `doublons` porte un champ `format` (aujourd'hui `1`), qui ne change qu'en cas de rupture. Tailles en octets, dates en secondes depuis 1970.

## Pour contribuer

- Le produit et ses étapes : [docs/PLAN.md](docs/PLAN.md) ; les outils existants et les mesures de départ : [docs/BENCHMARK.md](docs/BENCHMARK.md)
- Les décisions : [docs/adr/](docs/adr/) ; les spécifications : [docs/specs/](docs/specs/) ; les versions : [CHANGELOG.md](CHANGELOG.md)
- Les consignes de travail et les commandes : [AGENTS.md](AGENTS.md)

Tauri 2 et Rust, interface en TypeScript sans framework. Les versions sont construites et contrôlées par l'intégration continue (tests de la vraie corbeille, recherche de données personnelles dans les fichiers publiés, installation et désinstallation réelles), puis publiées à la main.

## Licence

MIT, voir [LICENSE](LICENSE).
