# AGENTS.md : Clean (analyse et nettoyage du disque, entretien du PC)

Consignes pour les agents de code (Claude Code, Codex, Copilot…) et pour les humains qui travaillent sur ce dépôt. Le produit est décrit dans `docs/PLAN.md`, l'analyse des outils existants et les mesures de départ dans `docs/BENCHMARK.md`, les décisions dans `docs/adr/`.

## État du projet

Dépôt public `gharel/clean` (licence MIT), Tauri 2 et Rust (ADR 0001), Windows 11 x64 seulement, tout passe par la corbeille (ADR 0002), scan rapide en administrateur demandé au clic (ADR 0003), catalogue écrit en données (ADR 0004). La maquette de référence est `maquette/index.html`. Page de présentation : [gharel.github.io/clean](https://gharel.github.io/clean/) (`site/`). Version : `Cargo.toml` ; nouveautés : `CHANGELOG.md` ; statut des specs : `docs/specs/`.

Rien n'est supprimé sans aperçu ; tout passe par la corbeille ; Clean n'envoie rien (mises à jour cherchées par les outils de Windows, au clic, et comparées par des règles fixes, sans IA).

**Comportements à garder** (le reste est dans « Règles ») :

- Aucun choix de groupe ne coche un projet en cours (`projetEnCours` et `cocherRegle` de `src/etat.ts`, `choisir` de `service.rs`, `clean vider`), y compris les règles `sert_aux_projets` (spec 042). « Se recrée seul » est coché d'office, sauf les builds d'un projet actif (spec 028).
- Démarrage : tâches de Windows et entrées `verrou = true` intouchables, jamais de suppression (spec 036), sauf, à la demande, une entrée de votre compte dont le programme a disparu (« Retirer l'entrée… », ADR 0013). Commandes pour les autres comptes et inscriptions orphelines : montrées, jamais lancées (specs 029 et 032).
- Sécurité en lecture seule, jamais la valeur d'un secret (spec 034) ; « Tout vérifier » dit « Vérification incomplète » après un échec ou un arrêt, fichiers refusés par Windows comptés (spec 044).
- Docker : retrait définitif de ce qu'il n'utilise plus, jamais les volumes (spec 008).

Reste à vérifier avec l'utilisateur sur ce PC : `docs/ESSAIS.md`.

## Organisation

Avant d'ajouter ou de déplacer un module, lire `docs/ORGANISATION.md`.

- `crates/clean-core/` (bibliothèque sans interface ; `src/win/` : seuls appels Windows `unsafe`), `crates/clean-cli/`, `src-tauri/` (`src/service.rs` : logique testable sans fenêtre ; `lib.rs` : simple colle), `src/` (interface Vite + TypeScript sans framework).
- `catalogue/` : règles TOML ; `maquette/` : HTML autonome aux mesures anonymisées ; `site/` : page de présentation (`pages.yml`), son kit `assets/` est copié, ne pas le modifier.
- `src/api-simulee*.ts` : faux cœur anonymisé du mode « essai » (tests Playwright dans `tests-ui/`).
- Copies de `../perso/socle` : `src/notes.ts`, `src/styles/notes.css`, `src/styles/socle-shadcn.css` : ne pas les modifier ici ; toute évolution se fait là-bas, puis se recopie.

## Commandes

| Commande | Rôle |
| --- | --- |
| `cargo test --workspace` | Tests du cœur, du catalogue et des garde-fous (bac à sable, corbeille factice) |
| `cargo test --workspace -- --include-ignored --test-threads=1` | En plus : la vraie corbeille de Windows, avec restauration (l'intégration continue le fait toujours) |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lint, aucun avertissement accepté |
| `cargo fmt --all --check` | Mise en forme (`rustfmt.toml` : 120 colonnes) |
| `cargo run --release -p clean-cli -- vider <cible>` | Aperçu seulement ; `--oui` met à la corbeille : jamais sans l'accord de l'utilisateur |
| `cargo run --release -p clean-cli -- <commande>` | Mesures et lectures seules (`caches`, `disque`, `gros`, `doublons`, `programmes`, `vitesse`…) : `docs/COMMANDES.md` |
| `npm ci` puis `npm run tauri dev` | Développement de l'application (vraies mesures, lecture seule tant qu'on ne valide rien) |
| `npm run essai` | La fenêtre dans le navigateur avec le faux cœur (scénarios `?scenario=…` : `docs/ESSAIS.md`) |
| `npm test` puis `npm run test:ui` | Tests unitaires de l'interface, puis Playwright (axe-core, largeurs, thèmes) |
| `npm run tauri build -- --config src-tauri/tauri.essai.conf.json` | Installateur NSIS et exécutable portable, sans signature de mise à jour (`@tauri-apps/api` de la même version mineure que la crate `tauri`) ; seul le flux de version signe, avec la clé en secret GitHub |

- Les tests destructifs ne touchent que leur bac à sable (`%TEMP%\clean-essai\…`) : les corbeilles d'essai refusent tout autre chemin.
- Les tests qui touchent le vrai système (corbeille, compactage, tâche du rappel, désinstallation, démarrage, alimentation, TRIM, Defender, fermeture, réseau) ne tournent qu'avec leur variable `CLEAN_ESSAI_…` (détail : `docs/ESSAIS.md`), jamais activée sur un PC de développement ; jamais de fermeture de programmes réels sur un PC de développement.
- **Jamais sur ce PC** (seulement dans l'intégration continue, ou par l'utilisateur lui-même) : le test qui vide toute la vraie corbeille (`CLEAN_ESSAI_VIDER_CORBEILLE=1`, intégration continue seulement), `wsl --shutdown`, mode creux, `fstrim`, compactage, `docker … prune`, création de la tâche du rappel (`schtasks /Create`), désinstallation, désactivation d'une entrée de démarrage, `winget upgrade` ou `install`, changement du plan d'alimentation, `fsutil behavior set`, analyse lancée par `MpCmdRun`.

## Façon de travailler

1. **Une fonctionnalité = une spec courte** (`docs/specs/NNN-nom.md`, modèle dans `docs/specs/README.md`), validée par l'utilisateur, **livrée avec ses tests**.
2. **Une décision structurante** (dépendance, format, API Windows, droits, distribution) = un ADR dans `docs/adr/NNNN-titre.md`. Pas de nouvelle crate ni de paquet npm sans besoin concret.
3. Logique dans `clean-core` (testable sans Windows réel quand c'est possible), effets de bord aux bords.
4. **Sous-agents** seulement si l'utilisateur le demande ; leur attribuer des fichiers distincts.
5. Ne jamais annoncer une mesure de vitesse, une taille ou une suppression qui n'a pas été faite.

## Règles

### Ne rien casser (prioritaire sur tout le reste)

- **Aucune suppression directe** : Clean déplace vers la corbeille ; deux gestes sont définitifs, confirmés à part : « Vider la corbeille » (ADR 0002) et « Retirer les données Docker inutilisées » (spec 008). Une commande officielle qui supprime sans corbeille (`pnpm store prune`, `docker system prune`, `conda clean`) n'est lancée qu'après un aperçu qui dit « Définitif ».
- **Aperçu obligatoire** : la liste exacte des fichiers retirés et le total, toujours, y compris en ligne de commande (aperçu par défaut, `--oui` pour agir).
- **Jamais traverser une jonction ni un lien symbolique**, ni pendant le scan ni pendant le déplacement ; un point d'analyse est traité comme une entrée à part entière, jamais comme son dossier cible.
- **Liste d'interdits codée en dur**, vérifiée juste avant chaque déplacement, sur le chemin canonique : racine d'un disque, `C:\Windows` hors cibles du catalogue, `Program Files` et `Program Files (x86)`, `ProgramData` hors cibles, le profil utilisateur lui-même et ses dossiers connus (Documents, Images, Bureau…).
- **Synchronisation** : Google Drive (`DriveFS`), OneDrive et Dropbox sont en information seulement ; Clean n'y touche jamais (un fichier pas encore envoyé serait perdu). Les lecteurs virtuels (G: de Drive) ne sont jamais scannés.
- **Jeux** : désinstallation par le lanceur (Steam, Epic, EA, Ubisoft, GOG) ; Clean ne déplace jamais un dossier de jeu.
- **Programmes en cours** : l'aperçu liste ceux de la règle et tout programme lancé depuis les dossiers retirés (exécutable ou ligne de commande) ; `--oui` refuse tant qu'ils tournent. Sinon, l'aperçu laisse de côté ce qu'il utilise.
- **Jamais de fermeture forcée** (ni `TerminateProcess`, ni `taskkill`, test qui lit les sources) : à votre clic, Clean peut seulement demander à un programme à fenêtre noté par l'aperçu de se fermer, comme un clic sur sa croix (`WM_CLOSE`, ADR 0011), jamais à Clean, à l'Explorateur ni au bureau de Windows.
- **Fichiers verrouillés** : sautés, comptés et annoncés (« 312 Mo non retirés : fichiers en cours d'utilisation ») ; jamais de fermeture forcée d'un programme.
- **Corbeille trop petite** : vérifier sa capacité avant d'agir ; si tout n'y tient pas, le dire et proposer de l'agrandir, sans jamais laisser Windows supprimer en silence.
- Tout changement du code de déplacement ou des interdits s'accompagne de tests sur un dossier temporaire piégé (jonction vers un dossier « précieux », lien symbolique, fichier verrouillé, chemin de plus de 260 caractères, nom Unicode).

### Mesurer juste

- Afficher la **taille sur le disque** (ce que la suppression libère), pas la taille apparente.
- Un fichier à plusieurs liens physiques n'est compté qu'une fois ; les fichiers « disponibles en ligne seulement » ne comptent pas.
- Chaque taille affichée vient d'une mesure ; aucune estimation présentée comme une mesure.

Avant de toucher au catalogue, à la mesure ou à l'affichage de l'arbre, lire `docs/CATALOGUE.md` (règles TOML, budgets de temps et de mémoire).

### Droits et confidentialité

- Clean démarre sans droits. L'élévation n'est demandée qu'au clic, pour :
  - « Scan rapide » (ADR 0003) ;
  - « Lire la durée du démarrage… » (ADR 0009) et « Lire les exclusions… » de Defender (ADR 0015), où la partie élevée **ne fait que lire** ;
  - le réglage d'une entrée de démarrage de tout le PC ou d'une tâche d'un autre compte (ADR 0016 : l'aide ne reçoit que des identifiants, relit les entrées et ne change que leur état) ;
  - « Réactiver TRIM… » (ADR 0010, `fsutil` aux arguments fixes) ;
  - le compactage classique d'un disque virtuel (spec 008), où l'aide ne reçoit qu'un identifiant (`wsl:{GUID}` ou `docker`), relit elle-même le chemin et ne fait que compacter ce disque.
- Un assistant de désinstallation ou un installateur de winget demande ses droits lui-même, par Windows.
- **Clean n'envoie aucune donnée** (ADR 0006) : aucune télémétrie ; winget et Windows Update se connectent, au clic. Journal et réglages dans `%LOCALAPPDATA%\Clean`.
- Seul code réseau de Clean : le greffon de mise à jour (ADR 0012), qui lit l'adresse fixe du manifeste sur GitHub, à l'ouverture seulement avec votre accord (réglage `verifier_maj_clean`, revérifié par le cœur), et n'installe qu'un fichier signé par la clé de Clean ; la fenêtre n'a aucune permission du greffon. `scripts/verifier-publication.mjs reseau` refuse toute autre bibliothèque réseau ou adresse.
- **Agir sur le système par le geste officiel** (ADR 0007) : l'`UninstallString` déclaré (jamais `QuietUninstallString`), `StartupApproved` (jamais de suppression d'entrée, sauf une entrée orpheline de votre compte, qui peut se remettre : ADR 0013), winget une mise à jour à la fois ; la fenêtre n'envoie que des identifiants.
- Pour la vitesse (spec 015), Clean ouvre l'outil de Windows, pris dans la liste fermée de `outils.rs` ; il ne fait lui-même que les trois gestes de `gestes.rs` (spec 020, ADR 0010), seulement quand la dernière mesure les propose, après confirmation, notés au journal.
- **Dépôt public : aucune donnée personnelle** dans le code, les docs, les captures, les jeux de test ni les commits (nom d'utilisateur, noms de projets, de modèles ou de dossiers personnels). Une mesure réelle est anonymisée avant d'être publiée (`Users\Utilisateur`, `projet-b`, « Modèle 3D »…) ; relire les captures avant de les committer.

### Rust

- Édition 2024, `unsafe_code` refusé dans tout l'espace de travail (`forbid` dans `clean-cli`), sauf dans le module des appels Windows (`clean-core/src/win/`), où chaque bloc `unsafe` porte un commentaire `// SÛRETÉ :` qui dit pourquoi il l'est.
- Erreurs typées (`thiserror`) dans le cœur, `anyhow` seulement dans les exécutables ; pas d'`unwrap` ni d'`expect` hors des tests.
- Appels Windows par la crate `windows` (Microsoft), pas de crate non maintenue.

### Interface

Avant de toucher à l'interface (aperçus, lots, textes, icônes, visuels), lire `docs/INTERFACE.md`.

- Socle : `../perso/design.md`, marque olive (`docs/INTERFACE.md`). Jamais de violet, pas d'emoji. Aucun titre, bouton, lien, onglet ni badge ne commence par « Ce qui » ou « Ce que ».
- Jamais le logo d'une marque dans le faux cœur ; un visuel ne montre qu'une mesure, jamais une note ni un score.
- WCAG 2.2 AA, une seule `h1` par écran.
- **Français partout** : identifiants, commentaires, messages de commit (Conventional Commits : `feat(scan): …`, `fix(corbeille): …`). Exceptions : noms imposés par Windows, Rust ou les crates.

## Vérification

- Cœur : tests des règles du catalogue, des garde-fous de suppression (dossier piégé), de l'agrégation des tailles (liens physiques, fichiers en ligne seulement).
- Vitesse : les bancs `chrono`, `chrono_catalogue` et `chrono_disque` (voir Commandes), comparés à la référence du benchmark et, sur la machine de l'utilisateur, à WizTree (écart de moins de 1 % sur le total).
- Interface : clair et sombre, 320, 390, 820 et 1440 px de large, axe-core sans violation, aucune erreur dans la console, aucun débordement horizontal.
- Avant chaque version : un vrai cycle sur un compte de test (scan, mise à la corbeille, restauration, vidage), et l'installateur lancé sur un Windows 11 propre.

## Git et publication

**Changement poussé sans nouvelle version** : le noter dans une section « À venir » en tête de `CHANGELOG.md` (la créer si elle n'existe pas) ; à la version suivante, la reprendre dans sa section, puis la retirer.

**Publier une version** :

1. Changer `version` dans le `Cargo.toml` de l'espace de travail (seul endroit).
2. Écrire sa section dans `CHANGELOG.md` (`## X.Y.Z (date)`).
3. Ajouter son entrée en tête de `src/notes-version.ts` (notes montrées dans les Réglages, écrites pour l'utilisateur ; un test compare la version).
4. Committer, puis pousser le tag `vX.Y.Z`.

- Le flux `.github/workflows/version.yml` relance tous les tests, construit sans chemin de la machine (`--remap-path-prefix`), contrôle (`scripts/verifier-publication.mjs` : taille, droits, données personnelles, bibliothèques réseau), installe et désinstalle pour de vrai (`scripts/essai-installateur.ps1`, intégration continue seulement), puis crée une Release **en brouillon** : l'utilisateur la publie à la main.
- Jamais de version construite sur un PC personnel (les binaires contiendraient ses chemins).
- **Mise à jour de Clean** (spec 024) : le flux signe l'installateur avec la clé de mise à jour (secrets `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` ; sauvegarde gardée par l'utilisateur hors du dépôt, jamais committée) et joint `latest.json` (`scripts/manifeste-mise-a-jour.mjs`) ; les copies installées ne voient une version qu'une fois sa Release publiée. Clé locale dans `~/.tauri`, jamais dans le dépôt.

- Dépôt **public** `gharel/clean` (licence MIT), branche `main`. Versions publiées sur GitHub Releases (installateur NSIS par utilisateur, sans droits, et exécutable portable), sans signature de code au départ : SmartScreen avertira au premier lancement.
- Intégration continue GitHub Actions sur `windows-latest` (fmt, clippy, tests), actions épinglées par SHA.
- Ne pas committer `target/`, `node_modules/`, `dist/`, `.env`, identifiants ni réglages d'IDE.
- Fins de ligne LF (`.gitattributes`), même avec `core.autocrlf=true`.
- Pas de `push --force`, de `reset --hard` ni de réécriture d'historique sans demande explicite.
