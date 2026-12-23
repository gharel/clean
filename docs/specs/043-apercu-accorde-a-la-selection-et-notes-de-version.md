# 043 : aperçu accordé à la sélection, gestes toujours en vue, notes de version

- Statut : codée le 24 décembre 2026 (version 0.18.0, complétée par la 0.18.1)
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : specs 008 (Docker), 025 (Activités), 039 (« Tout vérifier »), 041 (aperçu dans l'écran), audit UX du 23 décembre 2026, dont l'utilisateur a accepté tous les points

## Contexte

Depuis que l'aperçu s'ouvre dans l'écran (spec 041), les cases restent accessibles à côté de lui. Décocher un élément ne changeait pourtant pas l'aperçu déjà ouvert : « Mettre à la corbeille » emportait encore ce qui venait d'être décoché. Ses deux boutons étaient aussi au bout d'une longue liste, sous la barre de sélection restée visible.

## Critères d'acceptation

- [x] Une case change dans le Nettoyage ou les Doublons : l'aperçu ouvert se referme, et la ligne cliquée ne bouge pas à l'écran. Changer d'écran ou de filtre le laisse ouvert.
- [x] Même règle dans Mises à jour (case, barre, « Ne plus proposer », nouvelle recherche) et, au Démarrage, pour un lot quand un interrupteur change (0.18.1). Dépôts git met son aperçu à jour à chaque case ; les fichiers laissés par un programme se choisissent dans une fenêtre fermée avant l'aperçu ; Sécurité n'a pas d'aperçu.
- [x] Une réponse du cœur arrivée après la fermeture est ignorée.
- [x] Un aperçu resté ouvert dans un autre écran laisse la place au nouveau.
- [x] Pendant l'aperçu, son pied reste en vue et remplace la barre de sélection.
- [x] Après un nettoyage, le résultat dit que la place sera libérée au vidage de la corbeille, avec « Vider la corbeille » (même confirmation que partout).
- [x] La confirmation nomme les deux gestes définitifs : vider la corbeille et retirer les données inutilisées de Docker.
- [x] « Tout vérifier » compte les secrets à surveiller ; « Rien à signaler » seulement s'il n'y en a aucun.
- [x] De 320 à 390 px : les textes du Démarrage gardent la largeur, les plus gros fichiers montrent leur nom et leur chemin. À 1200 × 820, le menu tient sans défiler.
- [x] « 0 octet » et « 1 octet » au singulier, dans la fenêtre comme en ligne de commande.
- [x] Réglages : « Notes de version », la plus récente en tête ; un test compare la première à la version du projet.
- [x] Page de présentation : plus de numéro de version dans le texte, bas de page qui suit son contenu, section Dépôts git et Sécurité. README : 91 emplacements, comparés au catalogue par un test.

## Garde-fous

- Le cœur ne change pas : il exécute l'aperçu qu'on lui désigne, et la fenêtre ne garde jamais un aperçu qui ne correspond plus aux cases.
- Aucun nettoyage réel sur ce PC : faux cœur et bac à sable.

## Vérification

- Playwright : `tests-ui/retours-ux.spec.ts`. Vitest : `src/notes-version.test.ts`, `src/format.test.ts`, `scripts/site.test.mjs`.
- Reste avec l'utilisateur : un vrai nettoyage, une case décochée pendant l'aperçu.
