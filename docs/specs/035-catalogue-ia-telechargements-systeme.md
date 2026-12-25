# 035 : catalogue, conversations des IA, installateurs, Playwright, WSL et système

- Statut : codée le 8 décembre 2026 (proposée le même jour). Écarts : voir les notes de livraison.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 003 (catalogue), spec 021 (anciennes versions), spec 028 (`explication`), ADR 0004 (catalogue en données), spec 034 (secrets dans les conversations)

## Contexte

Huit nouvelles règles, demandées le 8 décembre 2026. Les conversations des outils d'IA pèsent (3,2 Go pour Claude Code et 215 Mo pour Codex sur le PC de référence, mesurés le même jour) et peuvent contenir des secrets collés. Les installateurs téléchargés, les anciennes versions des navigateurs de Playwright et les distributions WSL oubliées s'accumulent. `Windows.old` et les vidages mémoire du système sont montrés, en information.

## Règles

| Identifiant | Famille | Niveau | Emplacements | Ce qui est proposé |
|---|---|---|---|---|
| `claude-conversations` | ia | à vérifier | `%USERPROFILE%\.claude\projects` | Conversations (`*.jsonl` et leur dossier de même nom) plus vieilles que la durée de conservation |
| `codex-conversations` | ia | à vérifier | `%CODEX_HOME%\sessions`, `%CODEX_HOME%\archived_sessions`, sinon `%USERPROFILE%\.codex\…` | Fichiers `rollout-*.jsonl` plus vieux que la durée de conservation |
| `claude-scratch` | ia | à vérifier | `%APPDATA%\Claude\scratch-workspaces` | Espaces de travail temporaires non touchés depuis 30 jours |
| `installateurs-telechargements` | systeme | à vérifier | Dossier Téléchargements (dossier connu `FOLDERID_Downloads`, où qu'il soit) | Fichiers `.exe`, `.msi`, `.msix`, `.msixbundle`, `.appx` de plus de 90 jours, au premier niveau |
| `playwright-anciennes` | dev | à vérifier | Ceux de `playwright` | Pour chaque navigateur (`chromium`, `chromium_headless_shell`, `firefox`, `webkit`, `ffmpeg`, `winldd`), toutes les révisions sauf la plus récente |
| `wsl-distributions` | dev | information | Distributions de `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss` | Chaque distribution, avec la taille de son disque `ext4.vhdx` et sa dernière utilisation ; « Inutilisée » au-delà de 90 jours |
| `windows-old` | systeme | information | `C:\Windows.old` | Taille, date de la mise à niveau |
| `vidages-systeme` | systeme | information | `C:\Windows\MEMORY.DMP`, `C:\Windows\Minidump`, `C:\Windows\LiveKernelReports` | Taille et date |

## Critères d'acceptation

### Conversations des outils d'IA

- [ ] Un réglage « Garder les conversations des IA », choix fermés 7, 30 (par défaut), 90, 180 jours ou « Toujours » (`conservation_conversations_jours` dans `reglages.json`) ; « Toujours » masque les deux règles.
- [ ] L'âge est celui de la dernière modification du fichier (une conversation reprise rajeunit). Les conversations des 24 dernières heures ne sont jamais proposées, quel que soit le réglage.
- [ ] `explication` : « Historique de vos conversations avec Claude Code (ou Codex) : elles prennent de la place et peuvent contenir des secrets collés (clés, mots de passe). » `consequence` : « Une conversation retirée ne peut plus être reprise (`/resume`, `codex resume`). » Pour Claude Code, la conséquence cite le réglage `cleanupPeriodDays` de `~/.claude/settings.json`, qui fait déjà ce ménage.
- [ ] `programmes` : `claude.exe`, `codex.exe` (une conversation ouverte est laissée de côté, spec 031).
- [ ] Les conversations qui contiennent un secret (spec 034) portent un badge « Contient un secret » dans l'aperçu, sans le montrer.
- [ ] Jamais coché d'office, même si « Se recrée seul » l'est.

### Installateurs dans Téléchargements

- [ ] Âge : la plus récente des dates de création et de modification. Seulement le premier niveau du dossier, jamais un sous-dossier.
- [ ] L'interdit « dossiers connus » (Téléchargements) vise le dossier lui-même ; ses fichiers sont permis pour cette règle seulement (test qui le prouve, et test que le dossier n'est jamais déplacé).
- [ ] `consequence` : « Il faudra retélécharger l'installateur pour réinstaller ce programme. »

### Anciennes versions de Playwright

- [ ] Source `playwright` (comme `nvm`) : regroupe les dossiers `<navigateur>-<révision>`, garde la plus grande révision de chaque navigateur ; un nom qui ne suit pas ce format n'est jamais proposé.
- [ ] `consequence` : « Un projet resté sur une ancienne version de Playwright retéléchargera son navigateur au prochain `npx playwright install`. »

### Distributions WSL (information)

- [ ] Nom, version de WSL, distribution par défaut, taille du disque, date de dernière modification du disque. Les distributions de Docker Desktop (`docker-desktop`, `docker-desktop-data`) sont exclues (spec 008).
- [ ] Pour une distribution inutilisée : commandes à copier, `wsl --export <Nom> "%USERPROFILE%\Desktop\<Nom>.tar"` puis `wsl --unregister <Nom>`, avec « Définitif : tout ce qui est dans cette distribution est perdu, sauf l'export. » Clean ne lance ni l'une ni l'autre.
- [ ] Le compactage reste la règle `wsl` (spec 008).

### Windows.old et vidages mémoire du système (information)

- [ ] Taille mesurée sans droits ; si des dossiers sont refusés, la taille est dite « au moins ».
- [ ] `explication` de `windows-old` : « Copie de l'ancienne version de Windows, gardée après une mise à niveau pour pouvoir revenir en arrière ; Windows la retire seul au bout de quelques jours. »
- [ ] Bouton « Ouvrir Fichiers temporaires » : `ms-settings:storagesense` ajouté à la liste fermée de `outils.rs`. Clean ne retire rien dans `C:\Windows`.

### Commun

- [ ] Chaque règle a son test sur une arborescence factice (dates réglées par le test), et une ligne dans le faux cœur.
- [ ] `clean caches` montre les nouvelles règles ; `clean vider claude-conversations` fait l'aperçu.

## Garde-fous

- Jamais un fichier de Téléchargements autre que les extensions listées, jamais un sous-dossier, jamais le dossier.
- Jamais la révision la plus récente d'un navigateur de Playwright.
- Jamais `wsl --unregister`, `wsl --export` ni `--shutdown` lancés par Clean (test qui lit les sources).
- Jamais un chemin sous `C:\Windows` proposé à la corbeille par ces règles (interdits inchangés).
- Les conversations de moins de 24 heures ne sont jamais proposées (test).

## Vérification

- `cargo test` : les huit règles sur arborescences factices ; `chrono_catalogue` : budget de 2 s tenu avec les nouvelles règles.
- À la main avec l'utilisateur : aperçu des conversations relu avant tout vidage ; liste des distributions WSL comparée à `wsl -l -v`.

## Hors périmètre

- Conversations d'autres outils (Cursor, Copilot, Gemini) : une règle chacune plus tard, si besoin.
- Retrait de `Windows.old` ou des vidages du système par Clean (droits administrateur).
- Export ou désinscription d'une distribution WSL par Clean.

## Notes de livraison

- Moteur : `Decouper` gagne `motifs` (noms simples, une `*` au plus), `recursif` et `conservation` (âge pris dans le réglage, jamais moins d'un jour : les conversations des 24 dernières heures ne sont jamais proposées) ; `Emplacement` gagne `utilise_le` et `commandes`. Âge d'un fichier : la plus récente des dates de création et de modification.
- Le réglage s'appelle `conversations_jours` dans `reglages.json` (choix fermés `CONSERVATIONS` : 7, 30, 90, 180, 0 pour « Toujours ») ; « Toujours » laisse les deux règles vides, donc masquées.
- `playwright` garde désormais la plus récente révision de chaque navigateur, `playwright-anciennes` les autres : rien n'est compté deux fois.
- Les commandes des distributions WSL sont écrites pour PowerShell (`$env:USERPROFILE`, pas `%USERPROFILE%`). Elles sont construites dans `montrees.rs`, module qui ne lance rien (test qui lit la source), et copiées par le bouton commun « Copier » (`src/copier.ts`).
- Le lien de `windows-old` et `vidages-systeme` est `ms-settings:storagesense` (« Ouvrir Stockage »), déjà permis par `lien_permis` : `outils.rs` n'a pas changé.
- Le badge « Contient un secret » des conversations vient avec la spec 034.
  (26 décembre 2026 : non codé à ce jour, voir la spec 034.)
- Restent avec l'utilisateur : l'aperçu des conversations relu avant tout vidage, la liste des distributions comparée à `wsl -l -v`, et `chrono_catalogue` sur ce PC.
