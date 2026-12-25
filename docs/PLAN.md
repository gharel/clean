# Plan de Clean

Version du 3 décembre 2026, complétée le 4 décembre 2026 par l'entretien du PC (étape 4) ; décisions au § 7. Le benchmark qui le justifie est dans [BENCHMARK.md](BENCHMARK.md).

## 1. Ce que fait Clean

Clean répond en quelques secondes à « qu'est-ce qui remplit mon disque, et qu'est-ce que je peux vider sans rien casser ? », puis vide ce que vous choisissez. Depuis la version 0.4, il entretient aussi le PC : programmes installés, vitesse du PC, programmes lancés au démarrage, mises à jour des logiciels et des pilotes.

Douze écrans, rangés en sections dans la barre latérale :

1. **Bilan** (l'écran d'accueil) : l'état du PC en une page, d'après des mesures et les rapports de Windows (disques, place à récupérer, vitesse, mises à jour, démarrage, programmes). Ni note globale ni pourcentage de « santé ».
2. **Nettoyer** :
   - **Nettoyage** : les caches et dossiers connus, rangés par famille, chacun avec sa taille, sa dernière utilisation et la conséquence du vidage. Résultat en quelques secondes, avant même le scan complet ;
   - **Espace disque** : la carte de l'espace (treemap) et l'arborescence, pour trouver les dossiers que le catalogue ne connaît pas, les plus gros fichiers et les doublons ;
   - **Programmes** : les programmes installés, mesurés ; Clean ouvre l'assistant de désinstallation de l'éditeur, puis propose les fichiers laissés, qui passent par l'aperçu et la corbeille. Les anciennes versions installées à côté d'une plus récente sont proposées en tête (spec 021).
3. **Accélérer** : **Vitesse**, les points mesurés qui ralentissent un PC, chacun avec son seuil et l'outil de Windows où le régler, sans note (spec 015), la durée du démarrage, des conseils et trois gestes confirmés (spec 020) ; **Démarrage**, les programmes lancés à l'ouverture de session, avec un conseil par entrée et un interrupteur pour celles de votre compte.
4. **Mettre à jour** : **Mises à jour**, les logiciels que winget sait mettre à jour (une à une, après un aperçu) et les pilotes que Windows Update propose (montrés et comparés ; l'installation se fait dans Windows Update).
5. **Journal et corbeille** : les fichiers vidés, les programmes désinstallés, les réglages et les mises à jour, avec leur date et la place récupérée.
6. **Réglages**, avec la section « Pratiques refusées » (§ 4).

Ajoutés ensuite : **Doublons** (écran à part, sous Nettoyer), **Dépôts git** (spec 033) et **Sécurité** (spec 034).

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

1. **Aperçu obligatoire** : la liste exacte des fichiers retirés et le total, puis un bouton « Mettre 42,3 Go à la corbeille ».
2. **Tout passe par la corbeille** (décision du 3 décembre 2026) : rien n'est perdu tant qu'elle n'est pas vidée. Sur un même disque, c'est un simple déplacement, donc instantané même pour 40 Go. Conséquences :
   - la place n'est récupérée qu'au vidage de la corbeille : Clean affiche en permanence « 42,3 Go dans la corbeille » avec un bouton **Vider la corbeille**, seul geste définitif, confirmé à part ;
   - la corbeille de Windows a une taille maximale par disque (48 Go pour C: sur ce PC, alors que le seul dossier `target` en pèse 92) : avant d'agir, Clean vérifie que tout y tient ; sinon il le dit et propose de l'agrandir (une case cochée dans l'aperçu ; cela ne prend aucune place, les fichiers restent où ils sont), au lieu de laisser Windows supprimer sans passer par la corbeille ;
   - Clean déplace lui-même les fichiers plutôt que de lancer la commande officielle (`ollama rm`, `hf cache delete` suppriment sans corbeille) ; il suit la structure de chaque outil pour ne rien casser (pour Ollama : le manifeste du modèle et ses couches non partagées) ;
   - quand seule la commande officielle est sûre (`pnpm store prune`, `docker system prune`, `conda clean`), l'aperçu l'annonce clairement : « Définitif : cette commande ne passe pas par la corbeille ».
3. **Jeux** : Clean ouvre la désinstallation du lanceur (Steam, Epic, EA, Ubisoft) et ne supprime jamais un dossier de jeu.
4. **Le contenu, pas le dossier** : pour un cache, Clean vide le contenu et garde le dossier et sa configuration.
5. **Garde-fous** : liste d'interdits codée en dur (racine d'un disque, `C:\Windows` hors cibles connues, `Program Files`, le profil lui-même) ; la suppression ne traverse jamais une jonction ; les fichiers verrouillés sont sautés et comptés (« 312 Mo non vidés : fichiers en cours d'utilisation »).
6. **Journal local** : chaque nettoyage est noté (date, cible, place récupérée) dans `%LOCALAPPDATA%\Clean\journal.jsonl`.
7. **Clean n'envoie aucune donnée** (ADR 0006, ADR 0012) : aucune télémétrie. Pour chercher les mises à jour des logiciels, il demande à Windows (winget, Windows Update), qui se connecte à Internet, seulement quand vous cliquez ; les versions sont comparées par des règles fixes, sans IA ni service en ligne. Seul code réseau de Clean : le greffon de mise à jour, qui demande à GitHub, à l'ouverture et seulement si vous l'avez accepté, s'il existe une nouvelle version de Clean (spec 024).
8. **Agir sur le système, toujours par le geste officiel** (ADR 0007) : l'assistant de l'éditeur pour désinstaller, `StartupApproved` (comme le Gestionnaire des tâches) pour le démarrage, winget pour les logiciels. Clean ne supprime jamais une entrée de démarrage ni une clé du registre, à une exception près : une entrée de votre compte dont le programme a disparu se retire à votre demande, après vérification, et peut se remettre (ADR 0013). Pour la vitesse, il ouvre l'outil de Windows, pris dans une liste fermée (spec 015), et ne fait que trois gestes, proposés par la mesure et confirmés : revenir au plan Équilibré, réactiver TRIM, lancer une analyse rapide de Defender (spec 020, ADR 0010).

### Pratiques refusées

D'autres outils d'entretien les proposent ; Clean s'en abstient, et voici pourquoi (repris dans les Réglages et sur la page de présentation) :

- **nettoyer le registre** : cela ne rend pas le PC plus rapide et peut le casser ;
- **« optimiser » la mémoire, vider le Prefetch ou mettre les applis en veille** : Windows gère déjà la mémoire, et le Prefetch accélère le lancement des programmes ; ces outils promettent un gain qu'ils ne mesurent pas ;
- **couper des services de Windows** : un service coupé casse une fonction de Windows des semaines plus tard, pour un gain que personne ne mesure ;
- **réglages cachés du registre ou du réseau « pour accélérer »** : ils datent souvent d'anciennes versions de Windows ; au mieux, ils ne changent rien. L'écran Vitesse montre les points qui comptent, mesurés ;
- **nettoyer le stockage en ligne** (Drive, OneDrive, Dropbox) : un fichier pas encore envoyé serait perdu. La place de chaque service est montrée dans « Nettoyage » ; pour OneDrive, Windows sait libérer de l'espace (`ms-settings:storagesense`) ;
- **pilotes de sources tierces, installation de pilotes** : seulement Windows Update, qui connaît votre matériel ; l'installation se fait dans Windows Update ;
- **effacer l'historique et les cookies** : ce sont vos données personnelles, et vous seriez déconnecté de tous vos sites ; votre navigateur le fait mieux (Ctrl+Maj+Suppr) ;
- **effacement sécurisé et défragmentation** : inutiles sur un SSD ; Windows optimise déjà les disques durs.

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
│   └── clean-cli/    clean caches, vider, disque, gros, doublons, programmes, demarrage, logiciels, pilotes
├── src-tauri/        l'application : commandes, événements de progression
├── src/              l'interface (TypeScript, socle shadcn)
├── catalogue/        une règle TOML par cible
├── maquette/         maquette HTML autonome
└── docs/             benchmark, plan, décisions (ADR), recherche
```

Bonnes pratiques retenues : `cargo clippy` et `cargo fmt` sans avertissement, tests unitaires du catalogue et des garde-fous, tests de suppression sur un dossier temporaire avec jonctions et liens piégés, bancs de vitesse (`criterion`) comparés à WizTree, intégration continue GitHub Actions (actions épinglées par SHA), français prêt à traduire (Fluent, comme Horizon).

Note du 26 décembre 2026 : ni `criterion` ni Fluent ne sont utilisés ; les chronométrages sont des exemples (`crates/clean-core/examples/`) et les textes sont écrits en français dans le code.

## 6. Étapes

| Étape | Contenu | Livrable |
|---|---|---|
| **0. Cadrage** | Benchmark, plan, maquette HTML, `AGENTS.md`, décisions | Validation |
| **1. Nettoyage** | Catalogue IA, développement, jeux, système, navigateurs ; mesure en parallèle ; aperçu et nettoyage ; journal | Première version utilisable, installateur sur GitHub Releases |
| **2. Espace disque** | Scan MFT et scan standard, carte de l'espace, arborescence, plus gros fichiers, projets dormants | Version 0.2 |
| **3. Finitions** | Compactage des disques virtuels WSL et Docker (ils grossissent sans jamais rétrécir), doublons Hugging Face, ligne de commande publiée, rappel quand le disque dépasse 90 % | Version 0.3 |
| **4. Entretien du PC** | Programmes installés et fichiers laissés (spec 010), programmes au démarrage (011), mises à jour des logiciels par winget (012) et des pilotes par Windows Update (013), bilan et navigation en sections (014), vitesse du PC (015), vocabulaire de l'interface (016), visuels (017), icônes et repères (018), icônes de catégorie (019), vitesse : toutes les solutions (020), anciennes versions (021), UX et UI (022), retours d'usage (023), mise à jour de Clean par GitHub (024) | Version 0.4 |

Depuis la version 0.4 : specs 025 à 044 (`docs/specs/`), versions dans `CHANGELOG.md`.

Windows 11 seulement (x64). Pas de signature de code au départ : Windows SmartScreen avertira au premier lancement, comme pour Horizon, et Microsoft Defender peut prendre une nouvelle version pour un cheval de Troie (faux positif). Le README, la page de présentation et les notes de version disent comment vérifier l'empreinte, autoriser le fichier et signaler le faux positif, sans jamais couper l'antivirus (spec 023).

## 7. Décisions du 3 décembre 2026

1. **Pile** : Tauri 2 et Rust.
2. **Mode administrateur** : demandé au clic sur « Scan rapide » ; Clean démarre sans droits.
3. **Suppression** : tout passe par la corbeille (§ 4).
4. **Périmètre de la V1** : les cinq familles, avec les applis d'IA, les éditeurs et les navigateurs ajoutés (§ 2).

5. **Couleur de marque** : olive, `oklch(0.5 0.118 120)` en clair (#5b6c02, texte blanc à 5,8:1) et `oklch(0.8 0.14 120)` en sombre ; choisie sur la maquette parmi ambre, moutarde et olive (planche `captures/planche-2-couleurs.png`).

Le 4 décembre 2026 : l'entretien du PC (étape 4), avec les mises à jour cherchées au clic par les outils de Windows (ADR 0006) et les gestes officiels pour agir sur le système (ADR 0007).

Décisions détaillées : `docs/adr/`.
