# 003 : le catalogue complet de la V1

- Statut : codée le 4 décembre 2026 (vidage réel par famille à faire avec l'utilisateur)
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

Codée le 4 décembre 2026. **69 règles** (12 de la 001), une par fichier TOML, intégrées à la compilation (`crates/clean-core/build.rs` lit `catalogue/*.toml`).

Ce qui a été fait :

- **Modèle du catalogue** : recherches par nom (`noms`, `voisins`, `parent`, `profondeur`, `ignorer`, `projet`), jokers `*` dans un segment, sources lues dans les lanceurs et les outils (`source = "ollama"`, `steam`, `epic`, `gog`, `ubisoft`, `anciennes-versions`, `rustup`), découpage d'un dossier en éléments (`[decouper]`, avec âge minimal), règles `generique` qui cèdent la place aux règles dédiées, liens vers les lanceurs limités à une liste blanche de schémas (`steam://`, `com.epicgames.launcher://`, `uplay://`, `goggalaxy://`, `eadesktop://`, `ms-settings:`).
- **Choix emplacement par emplacement** : chaque emplacement porte une clé opaque (empreinte FNV-1a du chemin) ; la fenêtre envoie `regle` ou `regle/cle`, jamais un chemin. Les emplacements d'une même appli (Cache, Code Cache, GPUCache…) sont regroupés en une ligne dans la fenêtre. `clean vider <regle>/<cle>` fait de même en ligne de commande.
- **Ollama** : un emplacement par modèle (manifeste et couches qu'il est seul à utiliser), les couches partagées en information, les couches orphelines proposées seulement si tous les manifestes ont été lus.
- **Jeux** : lus dans `libraryfolders.vdf` et les `appmanifest_*.acf` (Steam, toutes bibliothèques), les `*.item` (Epic), le registre (GOG, Ubisoft) ; un jeu par ligne avec sa dernière partie, toujours en information, bouton « Désinstaller avec Steam » (`steam://uninstall/<id>`) ou « Ouvrir … » pour les autres lanceurs.
- **Projets dormants** : date du projet = la plus récente des entrées de premier niveau du projet (hors dossiers de build) ; seuil de 90 jours (réglable en 007).
- **Emplacements configurés** : `OLLAMA_MODELS`, `HF_HOME`, `cache=` du `.npmrc`, bibliothèques Steam, `CARGO_HOME`, `RUSTUP_HOME`, `GOMODCACHE`, `GRADLE_USER_HOME`.
- **Rien n'est compté deux fois** : une règle générique ignore ce qu'une règle dédiée couvre ; test `aucune_regle_dediee_n_en_chevauche_une_autre` et test de somme (règles = dossier parent).

Vérifié :

- 12 tests du catalogue complet sur faux profils (`tests/catalogue_complet.rs`), dont les pièges de la spec (`Local Storage`, `IndexedDB`, `Cookies`, `Login Data`, `Preferences` jamais proposés ; couche Ollama partagée restée en place ; jeu refusé au retrait) ; tests du service (une seule clé, liens venus du catalogue) ; 19 tests Playwright (choix d'un seul projet, jeux sans case, couches partagées, lanceur qui refuse, 320 à 1440 px, clair et sombre, axe-core).
- **Mesure réelle sur ce PC, en lecture seule** : `clean caches` mesure les 69 règles en **6,7 s** (budget 10 s), 375,7 Go au total. Par famille : développement 172,7 Go (dont 142,3 Go « se recrée seul »), IA 93,4 Go, synchronisation 92,3 Go (information), système 14,5 Go, navigateurs et applis 2,8 Go.

Écarts avec le benchmark (§ 4), expliqués :

- **LM Studio** : 0,6 Go de modèles, pas 8,4 Go : les 7,4 Go restants sont les moteurs d'exécution (`extensions`), que la règle ne vise pas (une appli qui ne démarre plus serait pire qu'un disque plein). Les modèles sont proposés fichier par fichier (`.gguf`, profondeur 3).
- **Copies de PyTorch** : 2,6 Go de dossiers `torch`, pas 13,8 Go : le benchmark comptait les environnements entiers, la règle ne montre que les copies de PyTorch, en information.
- **Shaders de Steam** : seul `%STEAM_PATH%\steamapps\shadercache` est visé ; le dossier dans `Program Files (x86)` reste interdit.
- **Temp** : 11,4 Go, contre 41,2 Go au benchmark, car `Temp\claude` (31,7 Go) a sa règle à part.

Reste à faire avec l'utilisateur : un vidage réel par famille nouvelle (une petite cible), comme pour le cache npm de la 001.
