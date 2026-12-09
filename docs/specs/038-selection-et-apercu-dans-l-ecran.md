# 038 : sélection simple et aperçu dans l'écran (Dépôts git, Démarrage)

- Statut : codée le 9 décembre 2026 (version 0.12.0)
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 033 (Dépôts git), spec 036 (régler toutes les entrées), spec 032 (entrées orphelines), spec 025 (panneau « Activités »)

## Contexte

Les derniers écrans demandent trop d'étapes et bloquent la fenêtre : les cases des Dépôts git sont dispersées dans une carte par dépôt, sans « Tout cocher » ; les branches fusionnées ne sont pas cochées d'office alors que les copies le sont ; ce qui n'est pas proposé se mêle à ce qui l'est. L'aperçu des Dépôts, le lot du Démarrage et le retrait d'une entrée orpheline s'ouvrent dans des fenêtres modales qui empêchent de naviguer. Vous voulez une sélection plus simple et plus aucune fenêtre bloquante, comme la mise à la corbeille du Nettoyage, suivie dans « Activités ».

## Critères d'acceptation

- [ ] Barre de sélection commune (`src/selection.ts`), collée au bas de l'écran : « Tout cocher », « Tout décocher », « Réinitialiser » (reprend les cases d'office), le compte et le total, un seul bouton principal.
- [ ] Aperçu dans l'écran (`src/apercu-ecran.ts`) : un panneau sous le résumé, avec la frise « Choisir, Aperçu, En cours, Fait », la liste exacte et le total, « Modifier la sélection » pour revenir sans rien perdre. Aucune fenêtre modale : la navigation reste libre à chaque étape, et l'aperçu est toujours là au retour.
- [ ] Le geste validé se suit dans « Activités » (titre, action, bilan) ; l'écran montre aussi le résultat.
- [ ] Dépôts git : copies et branches fusionnées cochées d'office ; « Cocher ce dépôt », « Décocher ce dépôt » ; ce qui n'est pas proposé replié sous « Non proposés (N) » avec sa raison ; les dépôts sans rien à faire réunis sous « Dépôts en ordre (N) » ; filtres « Tout », « Copies de travail », « Branches » et recherche par nom ; dépôts triés par place à rendre. Vos choix (case décochée ou cochée) sont retenus d'une lecture à l'autre, par chemin et nom de branche.
- [ ] « Remettre la branche » et « Retirer l'entrée… » se confirment dans leur ligne (« Confirmer », « Annuler »), sans fenêtre.
- [ ] Démarrage : « Désactiver les entrées conseillées », « Tout réactiver » et un interrupteur qui demande l'invite de Windows ouvrent l'aperçu dans l'écran (liste, invite annoncée), puis le geste se suit dans « Activités ».

## Garde-fous

- Rien ne change dans le cœur : les mêmes commandes, les mêmes clés opaques, la même relecture juste avant d'agir.
- L'aperçu est refermé si la liste a été relue entre-temps ; un élément disparu n'est jamais envoyé.

## Vérification

- Playwright (faux cœur) : barre de sélection, cases d'office, filtres, aperçu dans l'écran, navigation vers un autre écran pendant l'aperçu, retour avec l'aperçu intact, aucune `dialog` ouverte, confirmation dans la ligne, axe-core, 320 et 1440 px.

## Hors périmètre

- La fenêtre d'aperçu du Nettoyage (spec à part si vous la voulez dans l'écran).

## Notes de livraison

- `src/selection.ts` : barre commune (`rendreBarre`, `brancherBarre`) et filtres en pastilles (`pastilles`, boutons `aria-pressed`). `src/apercu-ecran.ts` : panneau d'aperçu dans l'écran, frise « Choisir, Aperçu, En cours, Fait », focus sur son titre à l'ouverture. Le Nettoyage garde sa barre et sa fenêtre d'aperçu.
- Dépôts git : copies et branches fusionnées cochées d'office ; choix retenus dans la mémoire de la fenêtre (`clean:depots-choix`, par chemin et nom de branche : les clés du cœur changent d'une lecture à l'autre) ; « Cocher ce dépôt » et « Décocher ce dépôt » ; « Non proposés (N) » et « Dépôts en ordre (N) » repliés ; filtres et recherche ; dépôts triés par place à rendre ; une case changée met l'aperçu à jour ; une relecture referme un aperçu ouvert. Fenêtre `dlg-depots` retirée.
- Démarrage : fenêtres `dlg-reglage` et `dlg-retrait` retirées ; lots et entrées de tous les comptes par l'aperçu dans l'écran, suivis dans « Activités » ; « Retirer l'entrée… » confirmé dans la ligne. « Remettre la branche » reste immédiat (le geste recrée, il ne retire rien).
- Libellés (demande du 9 décembre 2026) : « Voir l'aperçu » remplacé par le geste de l'écran avec son icône : « Lancer le nettoyage » (balai), « Retirer les doublons » et « Retirer les fichiers laissés » (corbeille), « Retirer les copies et branches » (branche) ; glossaire de la spec 016 mis à jour.
- Vérifié : Playwright (faux cœur) sur toute la fenêtre, dont la navigation pendant l'aperçu, l'absence de `dialog` ouverte, axe-core, 320 et 1440 px. Rien de changé dans le cœur.
- Reste avec l'utilisateur : un retrait de copies et de branches sur ses vrais dépôts, suivi dans « Activités ».
