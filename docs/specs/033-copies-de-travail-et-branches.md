# 033 : copies de travail et branches git

- Statut : proposée le 8 décembre 2026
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

(à remplir)
