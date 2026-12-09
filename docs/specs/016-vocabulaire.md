# 016 : vocabulaire de l'interface

- Statut : proposée le 4 décembre 2026, révisée après la relecture du même jour, codée le même jour ; reste la vérification à la main avec l'utilisateur
- Étape : 4 (docs/PLAN.md § 6), clôture

## Contexte

Vous avez demandé de revoir les mots de l'appli pour éviter les tournures « ce qui reste », « ce qui se garde », « ce qui se vide ». Ces tournures nomment une chose par une phrase : elles sont longues dans la navigation, floues dans un bouton (« Voir ce qui part ») et se lisent mal à voix haute. Cette spec fixe un vocabulaire de noms simples, le même dans l'appli, le README et la page de présentation.

## Critères d'acceptation

### Glossaire

| Avant | Après |
|---|---|
| Écran « Ce qui se vide », onglet « À vider » | **Nettoyage** |
| Écran « Tout le disque » | **Espace disque** |
| « Ce qui occupe le disque » | **Occupation du disque** |
| « Voir tout ce qui occupe le disque » | **Occupation de tout le disque** (titre), **Analyser tout le disque** (bouton) |
| « Voir ce qui peut partir » (bilan) | **Préparer le nettoyage** |
| « Voir ce qui part », « Voir l'aperçu » (bouton qui ouvre l'aperçu) | Le geste de l'écran, verbe + objet, avec son icône : **Lancer le nettoyage** (Nettoyage), **Retirer les doublons**, **Retirer les fichiers laissés** (Programmes), **Retirer les copies et branches** (Dépôts git) ; spec 038 |
| « ce qui part », « ce qui partirait » | **les fichiers sélectionnés** |
| « Cocher tout ce qui se recrée seul » | **Cocher tous les « Se recrée seul »** |
| « restes » d'un programme | **fichiers laissés** (« Fichiers laissés par Programme A ») |
| « Ce qui reste dans votre profil » | **Fichiers laissés dans votre profil** |
| « Garder les restes » | **Laisser ces fichiers** |
| Démarrage : « À garder » | **À laisser actifs** |
| « Ce qui se lance à l'ouverture de session » | **Programmes lancés à l'ouverture de session** |
| « Ce qui sera lancé » (désinstallation) | **Commande de désinstallation** |
| « Ce qui sera arrêté » (compactage) | **Programmes arrêtés pendant le compactage** |
| « Retirer ce qui ne sert plus » (Docker) | **Retirer les données Docker inutilisées** |
| « Ce que Clean ne fait pas » | **Pratiques refusées** (« Pratiques refusées par Clean, et pourquoi ») |
| « Tout ce que winget connaît est à jour » | **Aucune mise à jour proposée par winget.** |

- [ ] « À vous de voir » reste, dans Démarrage comme dans Vitesse : ce n'est pas une tournure en « ce qui », et un même mot pour une même idée.
- [ ] Les niveaux du catalogue gardent leurs noms (« Se recrée seul », « À vérifier », « Information »).
- [ ] Les identifiants internes (`vider`, `restes`, `a-garder`…) et les commandes (`clean vider`, `clean caches`) ne changent pas : seuls les textes affichés changent, pour ne casser ni le journal, ni les réglages enregistrés, ni les scripts.
- [ ] Les autres phrases en « ce qui », « ce que » sont réécrites quand un nom simple dit la même chose (« Tout ce que Clean a mis à la corbeille » → « Les fichiers mis à la corbeille par Clean »).

### Règle

- [ ] Aucun titre, bouton, lien, onglet, badge ni libellé de l'appli ne commence par « Ce qui » ou « Ce que ». La règle est ajoutée à la section Interface d'`AGENTS.md`.

### Partout

- [ ] Appli (`index.html`, `src/`), messages du service et de la ligne de commande, README, `docs/PLAN.md`, `AGENTS.md`, page de présentation (`site/`) et ses captures. Les specs déjà livrées gardent leur texte : ce sont des archives.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Un ancien libellé qui reste dans un écran | Playwright : sur chaque écran et dans les dialogues, le texte visible et les noms accessibles ne contiennent aucun libellé de la colonne « Avant », et aucun titre, bouton, lien ni onglet ne commence par « Ce qui » ou « Ce que » |
| Un réglage ou un journal illisible après le changement | Les identifiants ne changent pas ; les tests du journal et des réglages restent verts |

## Vérification

1. Playwright : la recherche ci-dessus sur les neuf écrans et les dialogues (aperçu, désinstallation, compactage, Docker) ; toute la suite mise à jour aux nouveaux noms.
2. Relecture du README, de la page de présentation et de `clean --help`.

## Hors périmètre

- Réécrire les specs livrées et les ADR.
- Changer les identifiants internes ou les noms de commandes.

## Relecture du 4 décembre 2026

Retenu : « À laisser actifs » (et non « Recommandés », qui se lirait « recommandé de désactiver ») ; « À vous de voir » gardé partout ; « fichiers laissés » (plus concret que « fichiers résiduels ») et « Laisser ces fichiers » (et non « Ne rien retirer », qui se lirait « ne pas désinstaller ») ; « Pratiques refusées » (et non « Gestes refusés ») ; « Espace disque » (« Analyse » évoque l'antivirus) ; « les fichiers sélectionnés » ; données Docker nommées ; la liste des tournures oubliées ; un test sur des libellés exacts plutôt que sur toute tournure.

## Notes de livraison

Codée le 4 décembre 2026 (version 0.4.0).

- **Appli** : `index.html` et les modules de `src/` suivent le glossaire ; le faux cœur, les messages du service (`service.rs`, `vue_programmes.rs`, `vue_virtuels.rs`), la notification du rappel, `clean --help` et les conseils du catalogue aussi. Les identifiants (`a-garder`, `restes`, `vider`…) ne changent pas.
- **Documents** : README (titres « Fonctions », « Limites que Clean s'impose », « Pratiques refusées, et pourquoi »), `docs/PLAN.md`, `AGENTS.md` (la règle des titres est ajoutée à la section Interface), CHANGELOG, page de présentation et ses captures.
- **Vérifié** : un test Playwright parcourt les neuf écrans (avec une recherche winget) et cherche les libellés de la colonne « Avant » dans le texte, les `aria-label` et les `title`, puis les titres, boutons, liens, onglets, résumés et badges qui commencent par « Ce qui » ou « Ce que » ; les dialogues (aperçu, désinstallation, compactage, Docker) sont couverts par les tests qui les ouvrent sous leurs nouveaux noms. Toute la suite passe.
- **Écart** : les commentaires du code gardent parfois « restes » ou « ce qui » ; seule l'interface et les documents publics suivent le glossaire.
