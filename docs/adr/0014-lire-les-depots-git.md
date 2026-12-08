# ADR 0014 : lire les dépôts git par l'exécutable git

- Statut : **accepté** le 8 décembre 2026 (spec 033, codée le même jour)
- Contexte : ADR 0002 (tout passe par la corbeille), ADR 0007 (geste officiel), spec 007 (dossiers de projets), règle `claude-worktrees`

## Contexte

Les copies de travail (`git worktree`) et les branches locales s'accumulent : Claude Code, Codex et les outils d'IA en créent une par tâche. La règle `claude-worktrees` ne voit que l'âge d'un dossier ; elle ne sait pas si le travail est fusionné, poussé ou en cours. Pour le savoir, il faut lire l'état de git : fichiers de travail modifiés, commits non poussés, branche fusionnée, branche distante disparue.

## Décision

| Question | Décision | Écarté |
|---|---|---|
| Comment lire | L'**exécutable `git`** de l'utilisateur, trouvé dans le `PATH` ou à l'emplacement de Git for Windows, lancé sans fenêtre, avec des **arguments constants** pris dans une liste fermée (`git::LECTURES`) : `rev-parse`, `worktree list --porcelain -z`, `for-each-ref`, `status --porcelain=v2 -z`, `merge-base --is-ancestor`, `log -1 --format=%ct`. Chaque appel passe `-c core.fsmonitor=false -c core.hooksPath=NUL --no-optional-locks` et `GIT_TERMINAL_PROMPT=0` | Une crate git (`gix`, `git2`) : dépendance lourde pour une lecture ponctuelle, et deux implémentations de git peuvent diverger ; lire `.git` à la main |
| Réseau | **Aucun** : jamais `fetch`, `pull`, `push` ni `ls-remote`. L'état distant est celui du dernier `fetch` de l'utilisateur, et l'écran le dit (« d'après la dernière synchronisation, le … ») | Un `fetch` au clic : Clean n'envoie rien (ADR 0006) |
| Ce que Clean change | Deux gestes, au clic, après aperçu : retirer une copie de travail (son dossier à la corbeille, puis `git worktree prune`), et retirer une branche locale fusionnée (`git branch -d`, qui refuse d'elle-même une branche non fusionnée) | `git worktree remove --force`, `git branch -D`, toute branche distante |
| Retour en arrière | Copie de travail : la corbeille, puis `git worktree add <chemin> <branche>` affiché. Branche : le SHA de sa pointe est noté au journal **avant** ; « Remettre la branche » lance `git branch <nom> <sha>` | Aucun geste sans retour |
| Où chercher | Seulement dans les dossiers de projets des Réglages (spec 007), sans traverser jonction ni lien, sans entrer dans les dossiers de synchronisation | Tout le disque |

Si `git` est introuvable, l'écran le dit et ne propose rien ; Clean n'installe pas git.

## Conséquences

- Un programme externe de plus est lancé par Clean ; ses arguments sont constants et testés comme les scripts PowerShell (`powershell::VERBES_INTERDITS`) : un test lit les sources et refuse `fetch`, `push`, `pull`, `reset`, `clean`, `gc`, `-D`, `--force`.
- `core.hooksPath=NUL` empêche qu'un crochet du dépôt s'exécute pendant les gestes de Clean.
- La règle `claude-worktrees` passe en information et renvoie vers l'écran : une copie de travail n'est plus retirée sur son seul âge.
