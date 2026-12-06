# 031 : un élément en échec n'arrête plus tout le nettoyage

- Statut : codée le 6 décembre 2026 (rédigée le même jour, à votre demande). Écarts : le cœur ne nomme pas encore d'élément fautif dans une erreur (`cle` vide, seul le faux cœur le fait) ; la relance est dite dans l'activité, pas encore au journal.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 001 (aperçu et corbeille), spec 003 (choix par clé), spec 023 (programmes qui bloquent), spec 025 (activités, refus regroupés), spec 028 (refus expliqués, « Vérifier à nouveau »).

## Contexte

Votre demande : ne pas faire échouer tout un nettoyage si un seul des éléments ne fonctionne pas ; sinon, relancer tout sans cet élément.

Aujourd'hui, à l'intérieur de la mise à la corbeille, une règle en échec est déjà isolée : son erreur est notée dans le rapport et les autres continuent (`Service::executer`, boucle sur les règles). Mais plusieurs contrôles faits **avant** de déplacer quoi que ce soit refusent l'ensemble pour un seul élément :

| Où | Refus actuel | Effet |
|---|---|---|
| `Service::choisir` (préparation) | « X : cet emplacement n'existe plus. Relancez l'analyse. », règle inconnue, emplacement « montré seulement » | Aucun aperçu, pour tout ce qui était coché |
| `Service::executer` | « Rien n'a été déplacé : fermez d'abord X. » (programme rouvert entre l'aperçu et le clic) | Rien ne part, même ce que X n'utilise pas |
| `Service::executer` | Contrôle des doublons échoué (`controle.verifier()`) : « Rien n'a été déplacé. … » | Rien ne part |
| `Service::executer` | Aperçu de plus de dix minutes | Rien ne part, il faut tout refaire à la main |
| Fenêtre (`src/vider.ts`, `agir()`) | Toute erreur de `api.executer` | Activité en échec, sans reprise |

Résultat visé : ce qui peut partir part ; ce qui pose problème est laissé de côté, nommé, avec sa raison et son geste (spec 028) ; et quand un refus global ne peut pas être évité avant de déplacer, Clean relance de lui-même le nettoyage sans l'élément en cause.

## Principes (inchangés)

- **Rien ne part sans aperçu** : seul ce qui a été montré dans l'aperçu peut partir. Une relance ne peut **que retirer** des éléments, jamais en ajouter.
- **Garde-fous intacts** : chemins interdits, liens et jonctions, volumes, revérification au dernier moment (ADR 0002). Un élément refusé par un garde-fou reste refusé ; on ne contourne rien, on continue sans lui.
- **Arrêt immédiat conservé** quand Windows supprime sans corbeille (`definitifs`) : c'est le seul cas où tout s'arrête, par sécurité.
- **Jamais de fermeture forcée** d'un programme (ADR 0011).

## Décisions

### 1. Préparation : écarter, ne plus refuser

- `choisir` ne renvoie plus `Err` pour un élément : il rend la liste des éléments retenus **et** la liste des écartés (`Ecarte { regle, nom, cle, raison }`). Raisons : « n'existe plus depuis l'analyse », « montré seulement », « règle inconnue ».
- L'aperçu se prépare avec les éléments retenus ; les écartés s'affichent en tête de l'aperçu, dans une note repliée « 2 éléments écartés » avec leur raison et le geste « Relancer l'analyse ».
- `Err` seulement si **plus rien** ne reste (« Aucun des éléments cochés n'est encore là : relancez l'analyse. »).

### 2. Mise à la corbeille : laisser de côté, continuer

- **Programme rouvert** entre l'aperçu et le clic : au lieu de « Rien n'a été déplacé », les éléments que ce programme retient sont laissés de côté (même mécanisme que « Laisser ces éléments de côté », spec 023, sans remesurer), et le reste part. Le rapport dit « Laissé de côté : X s'est rouvert » pour chacun.
- **Contrôle des doublons** en échec : seul le groupe de copies concerné est écarté (« ce fichier a changé depuis la recherche »), les autres groupes partent.
- **Erreur d'une règle** pendant le déplacement (déjà isolée) : elle reste notée, mais le rapport la range avec les refus regroupés (spec 025), avec son explication (spec 028), au lieu d'une alerte « Incident » séparée.

### 3. Relance automatique sans l'élément en cause

Quand un refus global reste inévitable avant tout déplacement (aperçu expiré, état incohérent, erreur inattendue du cœur sur un élément précis) :

1. Le cœur renvoie une erreur **typée** qui nomme l'élément fautif quand il le connaît (`ErreurNettoyage::Element { cle, raison }`), sinon une erreur générale.
2. La fenêtre retire cet élément de la sélection de cette exécution (pas des cases retenues : il reste coché pour la prochaine fois, sauf choix contraire), puis **prépare un nouvel aperçu** avec le reste.
3. Si ce nouvel aperçu est un **sous-ensemble** de celui que vous avez validé (mêmes éléments ou moins, aucun nouveau chemin, taille inférieure ou égale), la mise à la corbeille repart **sans redemander**, et l'activité le dit : « Relancé sans Cache X (raison) ». Sinon (quelque chose de nouveau est apparu), l'aperçu se rouvre pour validation.
4. **Au plus 3 relances** par nettoyage ; au-delà, l'activité s'arrête en échec avec la liste des éléments écartés et « Revoir l'aperçu ».
5. Aperçu de plus de dix minutes : refait automatiquement de la même façon (sous-ensemble : repart ; sinon : se rouvre).

### 4. Rapport et journal

- Le rapport final distingue : mis à la corbeille, laissés de côté (programme, doublon changé), écartés à la préparation, refusés par Windows ; chaque groupe avec sa raison et son geste (spec 028).
- Une relance est notée dans l'activité (étapes) et au journal (détail de l'entrée : « relancé sans 1 élément »).
- Le résumé de l'activité ne dit « Échec » que si **rien** n'est parti ; sinon « 12 éléments mis à la corbeille, 2 laissés de côté ».

## Hors champ

- Réessayer en boucle un fichier verrouillé : il est laissé de côté avec « fichier en cours d'utilisation » (spec 028), jamais réessayé en silence.
- Forcer un fichier refusé par Windows (droits, chemin trop long) : jamais.
- Les disques virtuels (compactage, spec 008) et les mises à jour (spec 012) gardent leurs propres reprises.

## Critères d'acceptation

### Cœur et service

- [ ] `choisir` rend retenus et écartés ; un emplacement disparu n'empêche plus l'aperçu des autres (test : 3 règles cochées, 1 emplacement supprimé entre la mesure et l'aperçu → aperçu de 2, 1 écarté nommé).
- [ ] `executer` avec un programme rouvert : les éléments qu'il retient sont laissés de côté, les autres partent (test avec le faux `en_cours`).
- [ ] Un groupe de doublons modifié est écarté seul ; les autres groupes partent.
- [ ] `definitifs` arrête toujours tout aussitôt (test inchangé).
- [ ] Aucun élément absent de l'aperçu validé ne peut partir lors d'une relance (test : la relance ne contient que des clés de l'aperçu d'origine).
- [ ] Les erreurs du service sont typées (`ErreurNettoyage`), sérialisées pour la fenêtre avec `cle` quand elle est connue.

### Fenêtre

- [ ] Relance automatique sans l'élément fautif, au plus 3 fois, annoncée dans l'activité ; l'aperçu se rouvre si le nouvel aperçu n'est pas un sous-ensemble.
- [ ] Les cases retenues (spec 026) ne sont pas modifiées par une relance.
- [ ] Le rapport montre les quatre groupes (mis à la corbeille, laissés de côté, écartés, refusés) avec raisons et gestes ; « Échec » seulement si rien n'est parti.
- [ ] Faux cœur : scénarios `emplacement-disparu`, `programme-rouvert`, `apercu-expire`, `erreur-element` ; tests Playwright pour chacun, de 320 à 1440 px, axe sans violation.
- [ ] Aucun titre, bouton ni badge ne commence par « Ce qui », « Ce que » ou « Ce qu’ ».

## Fichiers touchés (prévus)

- `src-tauri/src/service.rs` (`choisir`, `preparer`, `executer`, `ErreurNettoyage`), `src-tauri/src/lib.rs` (sérialisation de l'erreur), `src-tauri/src/vue_doublons.rs` (contrôle par groupe)
- `crates/clean-core/src/apercu.rs` (laisser de côté au moment d'exécuter)
- `src/vider.ts` (`agir()` : relance, sous-ensemble, compteur), `src/activite.ts`, `src/activite-calcul.ts`, `src/types.ts`, `src/api-simulee.ts`
- Tests : `src-tauri/tests/service.rs`, `tests-ui/fenetre.spec.ts`, `src/activite-calcul.test.ts`
- `CHANGELOG.md`, `AGENTS.md`

## Vérification

- `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace` (jamais `--include-ignored` en local), `npm test`, Playwright sur le faux cœur.
- Sur ce PC, avec vous : un vrai nettoyage où un programme se rouvre pendant l'aperçu, pour voir le reste partir.
