# 033 : copies de travail et branches git

- Statut : codée le 8 décembre 2026 (proposée le même jour). Écarts : voir les notes de livraison.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 007 (dossiers de projets), règle `claude-worktrees`, ADR 0002, ADR 0014 (lire les dépôts par l'exécutable git)

## Contexte

Vous demandez un scan, dans l'application, des copies de travail et des branches à nettoyer. Les outils d'IA créent une copie de travail et une branche par tâche (`.claude/worktrees`, branches `claude/…`, `codex/…`) ; une fois la tâche fusionnée, elles restent. Clean les repère d'après l'état réel de git, pas d'après leur âge seul.

## Critères d'acceptation

- [ ] Un nouvel écran **Dépôts git**, dans la section Nettoyage, liste les dépôts trouvés dans les dossiers de projets (spec 007), chacun avec sa place, ses copies de travail et ses branches locales.
- [ ] Chaque **copie de travail** (hors principale) porte un état, du plus sûr au moins sûr :
  - « Dossier disparu » : inscrite mais introuvable → geste `git worktree prune` seul ;
  - « Fusionnée, rien en cours » : pointe contenue dans la branche par défaut, `status` vide, aucun commit non poussé → proposée, **cochée d'office** ;
  - « Fusionnée, fichiers modifiés » ou « Commits non poussés » ou « En cours » (touchée depuis moins de 7 jours) → montrée, **jamais proposée**.
- [ ] Chaque **branche locale** (hors branche par défaut et branche courante de chaque copie) porte un état : « Fusionnée », « Branche distante disparue » (`[gone]`), « Non fusionnée ». Seules les fusionnées sont proposées.
- [ ] La branche par défaut est lue (`refs/remotes/origin/HEAD`, sinon `main`, sinon `master`) ; sans elle, rien n'est proposé dans ce dépôt.
- [ ] L'aperçu liste chaque copie de travail (chemin, branche, taille sur le disque) et chaque branche (nom, dernier commit, date), avec le total de place rendue.
- [ ] Copie de travail : dossier à la corbeille (mêmes garde-fous que le nettoyage : interdits, jonctions, programmes qui l'utilisent), puis `git worktree prune` dans le dépôt principal. Branche : `git branch -d <nom>` ; si git refuse, la ligne le dit et rien d'autre n'est tenté.
- [ ] Journal : une ligne par geste, avec le SHA de la branche ; « Remettre la branche » la recrée.
- [ ] Ce qui n'est pas proposé est expliqué : « 3 fichiers modifiés », « 2 commits non poussés vers origin », « touchée il y a 2 jours ».
- [ ] Le Bilan reprend la place des copies de travail fusionnées, avec un lien.
- [ ] `clean depots` liste la même chose (lecture seule) ; `--json`.
- [ ] Faux cœur : scénario `depots` (trois dépôts fictifs, toutes les sortes d'état) et `git-absent`.

## Garde-fous

- Jamais de copie de travail principale, jamais de copie avec fichiers modifiés, non suivis (hors ignorés) ou commits non poussés (test sur un vrai dépôt temporaire créé par le test).
- Jamais `branch -D`, `--force`, `reset`, `clean`, `fetch`, `push` (test qui lit les sources, ADR 0014).
- Jamais une branche distante, jamais la branche par défaut ni une branche extraite dans une copie.
- L'état est relu juste avant le geste ; s'il a changé depuis l'aperçu, la ligne est laissée de côté (spec 031, `MisDeCoteVue`).

## Vérification

- Cœur : lecture de `worktree list --porcelain -z` et `for-each-ref` sur des sorties enregistrées ; dépôts temporaires construits par les tests (fusionnée, modifiée, non poussée, `[gone]`, dossier disparu).
- Intégration continue : git est présent sur `windows-latest`, les dépôts de test sont réels.
- À la main avec l'utilisateur : une passe sur `www`, aperçu relu avant tout geste.

## Hors périmètre

- Dépôts hors des dossiers de projets ; sous-modules.
- Branches distantes, `git gc`, `git maintenance`, réécriture d'historique.
- Retrait de la règle `claude-worktrees` (elle passe en information, ADR 0014).

## Notes de livraison

- Cœur : `git.rs` lance le git de l'utilisateur (PATH, puis les dossiers d'installation de Git for Windows), avec `-c core.fsmonitor=false -c core.hooksPath=NUL --no-optional-locks` et `GIT_TERMINAL_PROMPT=0` ; sept lectures et trois gestes constants (`worktree prune`, `branch -d --end-of-options`, `branch --end-of-options <nom> <sha>` pour remettre), nom de branche et SHA validés avant ; test qui lit les sources (ni réseau, ni `-D`, ni `--force`, ni `reset`, ni `clean`). `commande::executer_avec` passe l'environnement.
- « Commits non poussés » n'est pas un état à part : une copie dont la pointe n'est pas contenue dans la branche par défaut est « Non fusionnée », jamais proposée. « Verrouillée » (`git worktree lock`) s'ajoute aux états.
- Les dépôts sont cherchés dans les dossiers de projets des Réglages (spec 007), sinon dans le profil de l'utilisateur, sur 4 niveaux, sans traverser ni lien ni jonction, sans les dossiers cachés, `AppData`, `node_modules` ni les dossiers synchronisés.
- Les branches fusionnées sont proposées mais **pas cochées d'office** (une branche ne libère pas de place) ; les copies fusionnées et les inscriptions disparues le sont.
- Le Bilan ne reprend les dépôts qu'après une lecture faite dans la session (lire tous les dépôts à l'ouverture coûterait plusieurs secondes).
- « Remettre la branche » est dans l'écran Dépôts git (carte « Branches retirées par Clean »), d'après le journal ; il refuse si le nom est pris.
- La règle `claude-worktrees` passe en information et renvoie à l'écran.
- `clean depots [dossier] [--json]`, code de sortie 4 sans git.
- Faux cœur : `src/api-simulee-depots.ts`, scénarios `depots` et `git-absent`.
- Reste : une passe sur les vrais dossiers de projets de ce PC, aperçu relu avec l'utilisateur avant tout geste.
