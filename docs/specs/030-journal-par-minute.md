# 030 : journal regroupé par minute

- Statut : à coder (rédigée le 6 décembre 2026, à votre demande, pour un développement futur ; regroupement à la minute plutôt qu'à l'heure, à votre demande).
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 013 (journal), spec 017 (colonnes par jour), spec 027 (résultat court, détail sous le nom).

## Contexte

Votre demande : regrouper les entrées du journal faites à la même minute, avec un système pour déplier le détail, pour le rendre plus digeste.

Aujourd'hui, `src/journal.ts` affiche une ligne par entrée (« Quand », « Quoi », « Résultat »). Un seul nettoyage écrit une entrée par règle : vider 15 caches donne 15 lignes à la même minute, et une file de mises à jour en donne autant que de logiciels. L'historique devient long et répétitif.

Résultat visé : une ligne par minute d'activité, qui dit en une phrase ce qui a été fait et combien, et qui se déplie pour montrer le détail actuel. Une minute rassemble les entrées d'une même action (un nettoyage, une file de mises à jour qui se termine) sans mêler des actions faites à des moments différents.

## Décisions

### Regroupement

- **Clé de groupe** : la minute locale de l'entrée (jour, heure et minute, par exemple « 6 déc., 14 h 32 »). Toutes les entrées de cette minute, quelle que soit leur action, vont dans le même groupe.
- **Tri** : groupes du plus récent au plus ancien ; dans un groupe, entrées du plus récent au plus ancien (ordre actuel).
- **Séparateurs de jour** : un intertitre par jour (« Aujourd'hui », « Hier », puis la date, comme `quand()` de la spec 026), au-dessus des groupes de ce jour.
- Le calcul est une fonction pure de `src/journal-jours.ts` (ou d'un nouveau `src/journal-groupes.ts`), sans DOM, testée par Vitest : `grouperParMinute(entrees, maintenant)`.
- La clé est l'horodatage arrondi à la minute (`Math.floor(horodatage / 60)`), le libellé en heure locale : le jour du recul de l'heure d'été, deux minutes « 2 h 15 » restent deux groupes distincts.
- Une action à cheval sur deux minutes (une mise à la corbeille qui démarre à 14 h 32 min 58 s et finit à 14 h 33) donne deux groupes : c'est accepté, la règle reste simple et prévisible.

### Ligne de groupe (repliée par défaut)

Une ligne par groupe, dans le tableau existant :

- **Quand** : « 14 h 32 ».
- **Quoi** : un résumé par type d'action, dans un ordre fixe, joint par des virgules :
  - corbeille : « 15 emplacements mis à la corbeille » ;
  - compactage : « 1 disque compacté » ;
  - Docker : « données Docker retirées » ;
  - désinstallation : « 2 programmes désinstallés » ;
  - démarrage : « 3 entrées du démarrage désactivées, 1 réactivée » ;
  - mises à jour : « 5 logiciels mis à jour, 1 échec » ;
  - gestes : « 1 geste de Vitesse ».
  Un groupe d'une seule entrée garde la ligne actuelle (nom et détail de la spec 027), sans résumé ni dépliage.
- **Résultat** : la place totale retirée du disque dans la minute (même calcul que `retire()` : corbeille, compactage, Docker), sinon le mot court de la spec 027 s'il n'y a qu'un type d'action, sinon « Fait ». « Échec » l'emporte s'il y a au moins un échec, avec le nombre (« 1 échec »).
- Un bouton de dépliage (chevron, `aria-expanded`, nom accessible « Voir le détail de 14 h 32 ») ouvre les entrées du groupe, chacune avec sa ligne actuelle (nom, détail, résultat), en retrait ; l'heure n'y est pas répétée.

### Comportements

- **Dépliage retenu pendant la session** (pas d'un lancement à l'autre) ; « Tout déplier » / « Tout replier » au-dessus du tableau.
- Les **colonnes par jour** (spec 017) restent au-dessus, inchangées.
- **Recherche** : hors champ de cette spec (le journal n'en a pas aujourd'hui).
- Le **nombre de groupes affichés** : les 50 plus récents, puis « Voir les plus anciens » (par 50), pour garder un rendu rapide sur un long historique.
- Le format du fichier journal (`%LOCALAPPDATA%\Clean`) ne change pas : le regroupement se fait à l'affichage seulement. `EntreeJournal` reste identique ; aucune migration.
- La ligne de commande (`clean journal`, si elle liste les entrées) reçoit `--par-minute`, sans changer la sortie par défaut.

## Critères d'acceptation

- [ ] `grouperParMinute` : entrées d'une même minute dans un groupe, deux minutes voisines jamais fusionnées ; ordre décroissant ; intertitres de jour corrects ; le jour du changement d'heure ne fusionne ni ne perd d'entrée (tests Vitest avec un fuseau fixé).
- [ ] Le résumé d'un groupe compte chaque type d'action, au singulier et au pluriel corrects ; un échec est toujours visible dans la ligne repliée.
- [ ] La place du groupe est la somme de `retire()` de ses entrées ; elle égale la somme des lignes dépliées.
- [ ] Un groupe d'une seule entrée s'affiche comme aujourd'hui, sans chevron.
- [ ] Dépliage au clavier (Entrée, Espace), `aria-expanded` à jour, focus gardé sur le bouton ; « Tout déplier » / « Tout replier » fonctionnent.
- [ ] De 320 à 1440 px, en clair et en sombre : aucune ligne ne déborde, « Résultat » reste visible (règle de la spec 027), axe sans violation.
- [ ] Faux cœur : un journal simulé avec un nettoyage de 15 règles, une file de 6 mises à jour dont 1 échec, et des entrées isolées sur plusieurs jours ; test Playwright sur ce journal.
- [ ] Aucun titre, bouton ni badge ne commence par « Ce qui », « Ce que » ou « Ce qu’ ».

## Fichiers touchés (prévus)

- `src/journal.ts` (rendu par groupes, dépliage), `src/journal-jours.ts` ou nouveau `src/journal-groupes.ts` (calcul pur) et son test Vitest
- `src/styles/app.css` (ligne de groupe, retrait des lignes dépliées, intertitres de jour)
- `src/api-simulee.ts` (journal simulé plus fourni)
- `tests-ui/fenetre.spec.ts`
- `crates/clean-cli` (`--par-minute`), si `clean journal` existe
- `CHANGELOG.md`, `AGENTS.md`

## Vérification

- `npm test`, Playwright sur le faux cœur (320 à 1440 px, axe), captures relues.
- Sur ce PC : ouvrir le journal réel dans `npm run tauri dev` et vérifier qu'un nettoyage complet tient sur une ligne.
