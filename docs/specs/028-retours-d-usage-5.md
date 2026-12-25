# 028 : retours d'usage n° 5 (cases par défaut, refus expliqués, nouveaux caches, dossier)

- Statut : codée le 6 décembre 2026, à votre demande, après un usage réel de la version 0.7.1.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 002 (Nettoyage), spec 008 (disques virtuels), spec 023 (programmes qui bloquent, ADR 0011), spec 025 (refus regroupés), spec 026 (sélection retenue).

## Contexte

Retours après usage réel de Clean 0.7.1 :
1. Les éléments « Se recrée seul » ne sont plus cochés d'office. Depuis la spec 026, seules la sélection retenue et les projets dormants sont cochés.
2. Certains éléments de la liste du Nettoyage sont mal compris.
3. Quand Clean signale un programme à fermer, il faut pouvoir **vérifier à nouveau** une fois qu'on l'a fermé soi-même.
4. Brave est refusé alors qu'il est fermé. Constat : `brave.exe` continue de tourner **en arrière-plan, sans fenêtre** (mode « Continuer à exécuter les applications en arrière-plan »). Clean le voit donc « en cours » et ne peut pas le fermer poliment (`WM_CLOSE` n'a pas de fenêtre à qui s'adresser).
5. D'autres éléments ont été refusés, sans raison lisible.
6. Nouveaux caches à vider : pnpm, Deno, Bun, Electron, Tauri, Hermes, Antigravity, ChatGPT, Invoke (cache et sorties), Unsloth, OpenCode, Open Design, Steam.
7. Une icône dossier dans le Nettoyage, pour ouvrir l'emplacement dans l'Explorateur.
8. Compactage de WSL : les messages sont bruts. Le refus du mode creux et l'absence de `fstrim` dans la distribution apparaissent comme des erreurs, alors que le compactage classique a réussi.

Résultat visé : une sélection par défaut sûre, des refus qui disent pourquoi et quoi faire, plus de caches couverts, et un accès direct au dossier.

## Décisions et changements

### 1. Cocher d'office « Se recrée seul » (`src/etat.ts`)
- Dans `appliquerSelection()`, cocher aussi tout emplacement dont la règle est au niveau `se-recree`, **sauf** ce qui a été décoché à la main (`etat.decoches`, retenu depuis la spec 026). « À vérifier » n'est jamais coché d'office.
- (Amendée par la spec 042 : aucun choix, d'office ou en groupe, ne coche un projet en cours, ni les navigateurs qui servent aux projets.)
- Après une mise à la corbeille, rien n'est recoché pendant la session (`avecRetenues`, inchangé).
- « Réinitialiser » reprend cette règle.
- Tests Playwright : cases cochées au premier lancement ; une case décochée reste décochée au lancement suivant.

### 2. Mieux expliquer les éléments (`catalogue/*.toml`, `src/vider.ts`)
- Nouveau champ facultatif `explication` : « c'est quoi », en une phrase, distincte de `consequence` (« que se passe-t-il si je vide »). Affiché dans la ligne dépliée.
- Rédigé d'abord pour les règles génériques ou peu parlantes : `caches-applis`, `caches-service-worker`, `caches-shaders`, `*-updater` / `squirrel-anciennes`, `copies-pytorch`, `triton`, `rapports-erreurs`, `vidages-memoire`, `miniatures`, `installateurs-gardes`, `temp`, `claude-*`, et les nouvelles règles.
- Pour les règles génériques, chaque emplacement porte en plus le **nom de l'appli** à qui il appartient (dossier parent), par exemple « Antigravity : Code Cache » au lieu du seul chemin.
- Test du catalogue : `explication` est présente pour chaque règle générique.

### 3. et 4. Programmes qui bloquent : « Vérifier à nouveau » et l'arrière-plan
- Cœur (`crates/clean-core/src/apercu.rs`, `win/fenetres.rs`) : `Bloquant` reçoit `sans_fenetre: bool`, vrai si aucun exemplaire n'a de fenêtre visible. La fermeture polie (ADR 0011) est inchangée et reste réservée aux programmes à fenêtre.
- Interface (`src/vider.ts`, bloc des blocages de l'aperçu) :
  - Bouton **« Vérifier à nouveau »** : relance la détection des programmes (`en_cours`, `bloquants`) sur le même aperçu, sans remesurer. Si plus rien ne bloque, le bouton principal se débloque.
  - Pour un programme `sans_fenetre`, le texte explique : « Brave tourne encore en arrière-plan, sans fenêtre. Quittez-le depuis son icône près de l'horloge (clic droit, Quitter), ou désactivez “Continuer à exécuter les applications en arrière-plan” dans ses réglages, puis cliquez sur “Vérifier à nouveau”. » Le bouton « Fermer » n'apparaît pas pour un programme sans fenêtre.
- Toujours **aucune fermeture forcée** (test qui lit les sources, inchangé).
- Faux cœur : scénario `arriere-plan` (programme sans fenêtre, puis fermé au 2ᵉ « Vérifier à nouveau »).

### 5. Refus lisibles
- Après une mise à la corbeille, le panneau « Activités » et le journal listent chaque élément laissé, avec sa raison en clair et, quand il y en a un, son geste : « utilisé par X » → Vérifier à nouveau ; « fichier en cours d'utilisation » → réessayer plus tard ; « accès refusé » → ouvrir le dossier ; « protégé (jeu, synchronisation) » → passer par le lanceur ou l'appli.
- Les raisons brutes du cœur sont regroupées par `activite-calcul.ts` (refus regroupés, spec 025) ; les libellés manquants y sont ajoutés.
- Les éléments refusés lors de l'usage réel n'ont pas pu être retrouvés : à vérifier sur un prochain nettoyage.

### 6. Nouveaux caches (`catalogue/`, une règle par cible, chacune avec son test d'arborescence factice)

Les règles sont génériques et publiques : aucun nom ni chemin propre à ce PC.

| Cible | Règle | Emplacements ajoutés | Niveau |
|---|---|---|---|
| pnpm | `pnpm` (existe) | + `%LOCALAPPDATA%\pnpm-cache`, `%LOCALAPPDATA%\pnpm-state` (cache des métadonnées) | se-recree |
| Deno, Bun | existent | rien à ajouter (vides ici) ; seulement `explication` | se-recree |
| Electron | **nouvelle** `electron` | `%LOCALAPPDATA%\electron\Cache`, `%LOCALAPPDATA%\electron-builder\Cache` (binaires téléchargés par les builds) | se-recree |
| Tauri | **nouvelle** `tauri-outils` | `%LOCALAPPDATA%\tauri` (NSIS, WiX, téléchargés au build). **Jamais `%USERPROFILE%\.tauri`**, qui garde des clés de signature : chemin ajouté aux interdits | se-recree |
| Hermes | `hermes` (existe) | + `cache\*` en entier et `logs` | a-verifier |
| Antigravity | **nouvelle** `antigravity` | `%APPDATA%\Antigravity\CachedData`, `CachedExtensionVSIXs`, `logs`, `Crashpad` (ses caches Chromium sont déjà couverts par `caches-applis`) | se-recree |
| ChatGPT et Codex | **nouvelle** `openai-applis` | `%LOCALAPPDATA%\Packages\OpenAI.*\LocalCache` et `TempState` (applis du Store) | se-recree |
| Invoke (cache) | `invoke` (existe) | + racine lue dans `%APPDATA%\Invoke Community Edition\config.json` (`installDir`), en plus de `INVOKEAI_ROOT` et `%USERPROFILE%\invokeai` | a-verifier |
| Invoke (sorties) | **nouvelle** `invoke-sorties` | `<racine>\outputs` (images générées). **jamais cochée d'office**, conséquence claire (« vos images générées partent à la corbeille ; la galerie d'Invoke peut montrer des vignettes manquantes ») | a-verifier |
| Unsloth | `unsloth` (existe) | + `TORCHINDUCTOR_CACHE_DIR`, `compiled_cache`, `%LOCALAPPDATA%\ai.unsloth.studio\EBWebView` (cache de la fenêtre). Les anciens environnements `.venv_*` sont proposés en « À vérifier », sauf le plus récent | a-verifier |
| OpenCode | **nouvelle** `opencode` | `%USERPROFILE%\.cache\opencode`, `%USERPROFILE%\.local\share\opencode\log`, `snapshot`, `tool-output`, `%APPDATA%\ai.opencode.desktop\logs`, `compile-cache`. Jamais la base `opencode.db`, `auth.json` ni `storage` | a-verifier |
| Open Design | **nouvelle** `open-design` | `%APPDATA%\Open Design\namespaces\*\cache`, `logs`, `updates\downloads`, `updates\staging`. Jamais `data` ni `user-data` | a-verifier |
| Steam | **nouvelle** `steam-caches` (`steam` reste en information pour les jeux) | `%LOCALAPPDATA%\Steam\htmlcache`, `<Steam>\appcache\httpcache`, `<Steam>\depotcache`, `<Steam>\logs`, `<Steam>\dumps`. Programme à fermer : `steam.exe` ; jamais `steamapps` ni `userdata` | se-recree |

- Programmes à fermer (`programmes = [...]`) renseignés pour chacune : `Antigravity.exe`, `ChatGPT.exe`, `Codex.exe`, `opencode*.exe`, `Open Design.exe`, `steam.exe`, etc.
- Test : chaque nouvelle règle mesure son arborescence factice et ne voit jamais les dossiers exclus (`.tauri`, `opencode.db`, `data`, `userdata`…).

Écart constaté le 26 décembre 2026, non codé à ce jour : `catalogue/unsloth.toml` n'a ni `%LOCALAPPDATA%\ai.unsloth.studio\EBWebView` ni les anciens environnements `.venv_*` ; `catalogue/opencode.toml` ne prend que `%USERPROFILE%\.cache\opencode\packages`, et non tout `.cache\opencode`.

### 7. Icône dossier dans le Nettoyage
- Bouton icône « Ouvrir le dossier » (Lucide `folder-open`, nom accessible « Ouvrir le dossier de X ») sur chaque emplacement d'une ligne dépliée.
- Commande Tauri `ouvrir_emplacement(regle, cle)` : la fenêtre n'envoie que des identifiants. Le cœur retrouve le chemin dans la dernière mesure, vérifie qu'il existe et l'ouvre avec `explorer.exe`, comme `ouvrir_dossier_programme`. Garde des paramètres dans `src-tauri/tests/service.rs`.

### 8. Messages du compactage WSL (`src-tauri/src/vue_virtuels.rs`)
- Avant `fstrim`, vérifier qu'il existe dans la distribution (`wsl -d X -u root --exec sh -c "command -v fstrim"`). S'il manque, ne pas le lancer et le dire simplement : « fstrim n'est pas installé dans Ubuntu (paquet util-linux) : compactage classique. »
- Refus du mode creux, sans le texte brut de WSL : « WSL a désactivé le mode creux par prudence : compactage classique, aussi sûr. »
- Le résultat commence par ce qui a réussi (« Ubuntu compacté : X Go rendus à Windows ») ; ces notes passent en remarques, pas en erreurs.
- Tests avec le faux `Outils` (`tests/entretien.rs`) ; le réel dans l'intégration continue.
