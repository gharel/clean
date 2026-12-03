# Plan de Clean

Version du 3 décembre 2026 ; décisions au § 7. Le benchmark qui le justifie est dans [BENCHMARK.md](BENCHMARK.md).

## 1. Ce que fait Clean

Clean répond en quelques secondes à « qu'est-ce qui remplit mon disque, et qu'est-ce que je peux vider sans rien casser ? », puis vide ce que tu choisis.

Trois vues, dans cet ordre :

1. **Ce qui se vide** (l'écran d'accueil) : les caches et dossiers connus, rangés par famille, chacun avec sa taille, sa dernière utilisation et ce qui se passe si on le vide. Résultat en moins de deux secondes, avant même le scan complet.
2. **Tout le disque** : la carte de l'espace (treemap) et l'arborescence, pour trouver ce que le catalogue ne connaît pas.
3. **Journal** : ce qui a été vidé, quand, et combien de place a été récupérée.

## 2. Le catalogue : ce que Clean sait reconnaître

Chaque cible est une règle écrite en données (fichiers TOML dans `catalogue/`), pas en code : en ajouter une ne demande pas de recompiler la logique.

| Famille | Cibles de la V1 |
|---|---|
| **IA : modèles** | Hugging Face (modèle par modèle, révisions en double), Ollama (modèle par modèle, couches partagées comptées une fois), LM Studio (fichier par fichier), PyTorch Hub, Triton, rembg |
| **IA : applications** | Claude (appli de bureau, Claude Code, ses machines virtuelles et worktrees), ChatGPT et Codex, Gemini CLI, Antigravity, Windsurf, Cline, GitHub Copilot, OpenCode, Open Design, Hermes, Unsloth Studio, Invoke, ComfyUI, AnythingLLM, Langflow, LTX Desktop, CrewAI, Devin, Wispr Flow, Handy : caches, journaux, mises à jour téléchargées, environnements Python embarqués, modèles propres à chaque appli |
| **Développement** | npm, pnpm, Yarn, Bun, Deno, pip, uv, Poetry, Conda, Cargo et rustup, Go, Gradle, Maven, NuGet, Composer, node-gyp, navigateurs de Playwright, Prisma, Android SDK et émulateurs ; éditeurs : VS Code, JetBrains (PhpStorm, WebStorm…, y compris les caches des anciennes versions), Visual Studio ; Docker et WSL ; dossiers de build et d'environnement des projets (`target`, `node_modules`, `.venv`, `dist`, `build`) avec leur date, ceux des projets non modifiés depuis 90 jours cochés d'office (le seul `target` d'un projet Rust pèse 92 Go sur ce PC) |
| **Jeux** | Steam, Epic Games, EA, Ubisoft Connect, GOG : nom du jeu, taille, dernière partie ; caches de shaders ; Unreal Engine (cache de données dérivées) |
| **Synchronisation** | Google Drive (`DriveFS`), OneDrive, Dropbox : **information seulement**, avec le lien vers leurs réglages (taille du cache, fichiers hors connexion) ; Clean n'y touche jamais, pour ne pas perdre un fichier en attente d'envoi |
| **Système** | Fichiers temporaires (détaillés par appli : `Temp\claude` pèse 30 Go ici), cache de Windows Update, Optimisation de la distribution, vidages mémoire, corbeille, `Windows.old`, caches de shaders DirectX et NVIDIA, mises à jour téléchargées de la NVIDIA app (8 Go ici) et d'Office, installateurs NVIDIA et AMD ; à titre d'information seulement : fichier d'hibernation, points de restauration |
| **Navigateurs et applis** | Caches de Brave, Chrome, Edge, Firefox, Opera, Vivaldi (jamais cookies, mots de passe ni historique), Discord, Teams, Slack, Spotify, Obsidian, Adobe (cache média), DaVinci Resolve ; installateurs gardés par les `*-updater` ; sauvegardes d'iPhone ; anciennes versions installées à côté des nouvelles (Photoshop et Illustrator 2026 et 2027 ici), à désinstaller par leur propre outil |

**Règles génériques**, pour ne pas courir après chaque nouvelle appli d'IA : la plupart sont bâties sur Electron ou Chromium et rangent leur cache dans les mêmes sous-dossiers (`Cache`, `Code Cache`, `GPUCache`, `DawnCache`, `Service Worker\CacheStorage`). Clean les reconnaît dans **n'importe quelle** appli de `AppData`, et nomme l'appli d'après son dossier. Même chose pour les dossiers `*-updater` qui gardent les anciens installateurs, et pour les **copies de PyTorch** embarquées dans chaque appli d'IA (5 Go chacune environ) : Clean les liste ensemble pour montrer les doublons. Une règle dédiée n'est écrite que pour ce que le générique ne voit pas (modèles, machines virtuelles, worktrees).

Chaque règle porte :

- les emplacements, avec leurs variantes (`HF_HOME`, `OLLAMA_MODELS`, `npm config get cache`, bibliothèques Steam sur d'autres disques…) ;
- un **niveau** : *se retélécharge seul* (vert), *à vérifier* (orange : modèles, jeux, Téléchargements), *information seulement* (gris : rien n'est supprimé par Clean) ;
- la **conséquence** en une phrase : « Le prochain `npm install` retéléchargera les paquets » ;
- la **méthode de nettoyage** (§ 4) et les programmes à fermer avant (Ollama, LM Studio, Steam…).

## 3. Le scan : trois vitesses

| Mode | Comment | Cible de temps | Droits |
|---|---|---|---|
| **Cibles connues** | Mesure en parallèle des seuls dossiers du catalogue | moins de 2 s | utilisateur |
| **Disque entier, rapide** | Lecture directe de la table des fichiers de NTFS (MFT), comme WizTree | moins de 5 s pour un million de fichiers sur SSD NVMe | administrateur, demandé au clic |
| **Disque entier, standard** | Parcours de dossiers en parallèle ; la taille est lue dans l'entrée de dossier, sans ouvrir chaque fichier | moins de 30 s pour un million de fichiers | utilisateur |

Règles d'exactitude :

- on affiche la **taille sur le disque** (ce que la suppression libère vraiment), pas la taille apparente ;
- un fichier à plusieurs liens physiques (`WinSxS`, magasin pnpm) n'est compté qu'une fois ;
- on ne suit jamais une jonction ni un lien symbolique ;
- les fichiers OneDrive « disponibles en ligne seulement » ne comptent pas : ils n'occupent rien.

Tenue en mémoire : un arbre compact (tableau de nœuds indexés, noms dans un seul tampon), moins de 250 Mo pour deux millions de fichiers. L'interface ne reçoit que le niveau affiché, jamais l'arbre entier.

## 4. Le nettoyage : sûr par construction

1. **Aperçu obligatoire** : la liste exacte de ce qui part et le total, puis un bouton « Mettre 42,3 Go à la corbeille ».
2. **Tout passe par la corbeille** (décision du 3 décembre 2026) : rien n'est perdu tant qu'elle n'est pas vidée. Sur un même disque, c'est un simple déplacement, donc instantané même pour 40 Go. Conséquences :
   - la place n'est récupérée qu'au vidage de la corbeille : Clean affiche en permanence « 42,3 Go dans la corbeille » avec un bouton **Vider la corbeille**, seul geste définitif, confirmé à part ;
   - la corbeille de Windows a une taille maximale par disque (48 Go pour C: sur ce PC, alors que le seul dossier `target` en pèse 92) : avant d'agir, Clean vérifie que tout y tient ; sinon il le dit et propose de l'agrandir (une case cochée dans l'aperçu ; cela ne prend aucune place, les fichiers restent où ils sont), au lieu de laisser Windows supprimer sans passer par la corbeille ;
   - Clean déplace lui-même les fichiers plutôt que de lancer la commande officielle (`ollama rm`, `hf cache delete` suppriment sans corbeille) ; il suit la structure de chaque outil pour ne rien casser (pour Ollama : le manifeste du modèle et ses couches non partagées) ;
   - quand seule la commande officielle est sûre (`pnpm store prune`, `docker system prune`, `conda clean`), l'aperçu l'annonce clairement : « Définitif : cette commande ne passe pas par la corbeille ».
3. **Jeux** : Clean ouvre la désinstallation du lanceur (Steam, Epic, EA, Ubisoft) et ne supprime jamais un dossier de jeu.
4. **Le contenu, pas le dossier** : pour un cache, Clean vide le contenu et garde le dossier et sa configuration.
5. **Garde-fous** : liste d'interdits codée en dur (racine d'un disque, `C:\Windows` hors cibles connues, `Program Files`, le profil lui-même) ; la suppression ne traverse jamais une jonction ; les fichiers verrouillés sont sautés et comptés (« 312 Mo non vidés : fichiers en cours d'utilisation »).
6. **Journal local** : chaque nettoyage est noté (date, cible, place récupérée) dans `%LOCALAPPDATA%\Clean\journal.jsonl`.
7. **Rien ne sort du PC** : aucune télémétrie, aucune connexion réseau.

## 5. Pile technique (validée le 3 décembre 2026)

**Tauri 2 : cœur en Rust, interface web (WebView2).**

- Rust pour la vitesse du scan (lecture de la MFT, parcours parallèle avec `rayon`, appels Windows directs) et pour la sûreté mémoire ;
- interface en Vite + TypeScript sans framework, comme Horizon, avec le **socle shadcn** des applis perso (`perso/socle/socle-shadcn.css`, Inter, une couleur de marque) ;
- carte de l'espace dessinée en `canvas` (pas un élément HTML par case), listes virtualisées ;
- installateur d'environ 5 à 10 Mo.

Horizon a quitté Tauri pour une appli web installable ; ici c'est impossible : un navigateur ne peut ni lire la MFT, ni parcourir tout un disque, ni lancer `ollama rm`.

Organisation du dépôt :

```
clean/
├── crates/
│   ├── clean-core/   scan (MFT et parcours), arbre, catalogue, nettoyage, journal
│   └── clean-cli/    clean scan, clean caches --json, clean vider <cible> --essai
├── src-tauri/        l'application : commandes, événements de progression
├── src/              l'interface (TypeScript, socle shadcn)
├── catalogue/        une règle TOML par cible
├── maquette/         maquette HTML autonome
└── docs/             benchmark, plan, décisions (ADR), recherche
```

Bonnes pratiques retenues : `cargo clippy` et `cargo fmt` sans avertissement, tests unitaires du catalogue et des garde-fous, tests de suppression sur un dossier temporaire avec jonctions et liens piégés, bancs de vitesse (`criterion`) comparés à WizTree, intégration continue GitHub Actions (actions épinglées par SHA), français prêt à traduire (Fluent, comme Horizon).

## 6. Étapes

| Étape | Contenu | Livrable |
|---|---|---|
| **0. Cadrage** (maintenant) | Benchmark, plan, maquette HTML, `AGENTS.md`, décisions | Validation |
| **1. Ce qui se vide** | Catalogue IA, développement, jeux, système, navigateurs ; mesure en parallèle ; aperçu et nettoyage ; journal | Première version utilisable, installateur sur GitHub Releases |
| **2. Tout le disque** | Scan MFT et scan standard, carte de l'espace, arborescence, plus gros fichiers, projets dormants | Version 0.2 |
| **3. Finitions** | Compactage des disques virtuels WSL et Docker (ils grossissent sans jamais rétrécir), doublons Hugging Face, ligne de commande publiée, rappel quand le disque dépasse 90 % | Version 0.3 |

Windows 11 seulement (x64). Pas de signature de code au départ : Windows SmartScreen avertira au premier lancement, comme pour Horizon.

## 7. Décisions du 3 décembre 2026

1. **Pile** : Tauri 2 et Rust.
2. **Mode administrateur** : demandé au clic sur « Scan rapide » ; Clean démarre sans droits.
3. **Suppression** : tout passe par la corbeille (§ 4).
4. **Périmètre de la V1** : les cinq familles, avec les applis d'IA, les éditeurs et les navigateurs ajoutés (§ 2).

5. **Couleur de marque** : olive, `oklch(0.5 0.118 120)` en clair (#5b6c02, texte blanc à 5,8:1) et `oklch(0.8 0.14 120)` en sombre ; choisie sur la maquette parmi ambre, moutarde et olive (planche `captures/planche-2-couleurs.png`).

Décisions détaillées : `docs/adr/`.
