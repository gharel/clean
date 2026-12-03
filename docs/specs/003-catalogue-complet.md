# 003 : le catalogue complet de la V1

- Statut : proposée (4 décembre 2026)
- Étape : 1 (docs/PLAN.md § 6)

## Contexte

Le catalogue de la 001 compte 12 règles (Hugging Face, uv, pip, npm, npx, pnpm, Cargo, Temp, `Temp\claude`, Playwright, `target`, `node_modules`). Le plan (§ 2) en promet bien plus : applis d'IA, éditeurs, jeux, navigateurs, synchronisation. Sur ce PC, une bonne part de l'espace récupérable est dans ces familles encore muettes (machines virtuelles de Claude, Hermes, AnythingLLM, LM Studio, JetBrains, Chrome, Brave). Cette spec les ajoute, d'abord par des **règles génériques**, pour ne pas courir après chaque nouvelle appli.

## Critères d'acceptation

### Règles génériques

- [ ] **Caches Electron et Chromium** : dans n'importe quel dossier de `AppData\Local` et `AppData\Roaming` (profondeur 3), les sous-dossiers `Cache`, `Code Cache`, `GPUCache`, `DawnCache`, `DawnGraphiteCache`, `GrShaderCache`, `ShaderCache`, `Service Worker\CacheStorage` sont proposés « Se recrée seul », groupés par appli, nommée d'après son dossier (« Discord », « Claude », « Slack »). Jamais `Local Storage`, `IndexedDB`, `Cookies`, `Login Data`, `History` ni rien hors de cette liste.
- [ ] **Installateurs gardés** : les dossiers `*-updater` et `*-updater\pending` (installateurs déjà appliqués), « Se recrée seul ».
- [ ] **Copies de PyTorch** : les dossiers `torch` d'environnements Python embarqués dans les applis de `AppData` sont listés ensemble, en « Information », pour montrer les doublons (aucune suppression : l'appli ne démarrerait plus).
- [ ] **Projets dormants** : `target`, `node_modules`, `.venv`, `dist`, `build` (ces trois derniers seulement à côté d'un fichier de projet : `pyproject.toml`, `package.json`) avec la date de dernière modification du projet ; ceux d'un projet non modifié depuis 90 jours sont signalés « dormant ».

### Règles dédiées

| Famille | Règles | Niveau |
|---|---|---|
| IA : modèles | Ollama (modèle par modèle, couches partagées comptées une fois, manifeste et couches non partagées déplacés ensemble), LM Studio (fichier par fichier), PyTorch Hub, Triton, rembg | À vérifier |
| IA : applications | Claude (machines virtuelles `vm_bundles`, worktrees de Claude Code anciens de plus de 30 jours), Hermes, AnythingLLM, Unsloth Studio, ComfyUI, Invoke : seulement leurs caches, journaux et téléchargements, jamais leurs données ni leurs réglages | À vérifier |
| Développement | Yarn, Bun, Deno, Poetry, Conda (paquets), Go, Gradle, Maven, NuGet, Composer, node-gyp, Prisma, rustup (chaînes d'outils autres que celle par défaut), JetBrains (caches et index, et caches des anciennes versions), VS Code (caches, extensions des anciennes versions) | Se recrée seul, sauf rustup et Conda : à vérifier |
| Jeux | Steam, Epic, EA, Ubisoft, GOG : un jeu par ligne (nom, taille, dernière partie), lus dans les manifestes des lanceurs, y compris les bibliothèques sur d'autres disques ; caches de shaders (Steam, DirectX, NVIDIA) | Jeux : information (bouton « Désinstaller avec Steam » qui ouvre le lanceur) ; shaders : se recrée seul |
| Navigateurs | Brave, Chrome, Edge, Firefox, Opera, Vivaldi : caches seulement, profil par profil | Se recrée seul |
| Système | Vidages mémoire (`CrashDumps`, `*.dmp` de `LocalAppData`), rapports d'erreurs Windows de l'utilisateur, miniatures | Se recrée seul |
| Synchronisation | Google Drive (`DriveFS`), OneDrive, Dropbox : taille, avec le lien vers leurs réglages | Information |
| Virtualisation | Disques de WSL et Docker : taille, avec l'explication « ne rétrécit jamais seul » | Information (compactage : étape 3) |

- [ ] Chaque règle a son fichier TOML, un test sur une arborescence factice et, pour les règles dédiées, la source de l'emplacement (documentation de l'outil) en commentaire.
- [ ] Les emplacements configurés sont suivis : `OLLAMA_MODELS`, `HF_HOME`, `npm config get cache` (lu dans `.npmrc`), bibliothèques Steam (`libraryfolders.vdf`), `CARGO_HOME`, `RUSTUP_HOME`, `GOMODCACHE`, `GRADLE_USER_HOME`.
- [ ] Une même donnée n'est jamais comptée deux fois : une règle dédiée exclut ce qu'une générique trouverait dans son dossier (test : la somme des règles égale la mesure du dossier parent).
- [ ] `clean caches` reste sous 10 s sur ce PC avec le catalogue complet, affiché au fil de l'eau.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une donnée d'appli (conversation, réglage, session de navigateur) est proposée | Liste blanche des noms de sous-dossiers pour les règles génériques ; test : un faux profil avec `Local Storage`, `IndexedDB`, `Cookies`, `Login Data`, `Preferences` à côté des caches, aucun n'apparaît |
| Un jeu ou un modèle partagé disparaît à moitié | Ollama : test de couche partagée par deux modèles, restée en place quand un seul part ; jeux : aucune règle « Jeux » n'a de méthode de suppression |
| Une règle générique attrape un dossier de synchronisation ou un dossier interdit | Validation du catalogue de la 001, étendue aux résultats des recherches |

## Vérification

1. Tests du catalogue sur faux profils (un par famille), avec les pièges ci-dessus.
2. Mesure réelle sur ce PC, en lecture seule, comparée au benchmark (§ 4) famille par famille ; écarts expliqués dans les notes.
3. Un vidage réel avec vous par famille nouvelle (une petite cible), comme pour le cache npm.

## Hors périmètre

- Commandes officielles définitives (`pnpm store prune`, `docker system prune`, `conda clean`) : spec à part, avec l'aperçu « Définitif ».
- Compactage des disques virtuels WSL et Docker, doublons Hugging Face (étape 3).
- Désinstallation des anciennes versions d'applis (Photoshop 2026 et 2027) : seulement signalées par leur propre outil, plus tard.

## Notes de livraison

(à remplir)
