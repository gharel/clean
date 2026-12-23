# 042 : projets en cours jamais cochés en groupe, corbeille qui déborde annoncée

- Statut : codée le 23 décembre 2026 (version 0.17.1)
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : specs 007 (projets dormants, corbeille à agrandir), 026 (sélection retenue), 028 (« Se recrée seul » coché d'office), 040 et 041 (cases par famille, barre commune), audit du 23 décembre 2026

## Contexte

« Tout cocher », la case d'une catégorie, celle d'une règle et « Préparer le nettoyage » (Bilan) cochaient aussi les dossiers des projets en cours : le `node_modules` d'un projet et les navigateurs de test ont ainsi été vidés pour de vrai. Seul l'office de l'ouverture les laissait. La sélection retenue les recochait ensuite à chaque lancement.

Par ailleurs, une corbeille presque pleine reçoit le lot, mais Windows supprime alors définitivement ses éléments les plus anciens : l'aperçu le montrait par une barre, sans le dire, et seulement pour le disque de Windows.

## Critères d'acceptation

### Projets en cours

- [x] Aucun choix de groupe ne coche un projet en cours (modifié depuis moins longtemps que le délai des Réglages) : « Tout cocher », case d'une catégorie, case d'une règle, « Préparer le nettoyage », « Cocher ce qui se recrée seul », « Réinitialiser », sélection retenue d'un lancement à l'autre.
- [x] Les navigateurs de Playwright et de Puppeteer servent à tous les projets (`sert_aux_projets` dans leur règle) : ils suivent la même règle tant qu'un projet est en cours.
- [x] Ces emplacements se cochent un par un, avec la mention « Projet en cours » ou « Sert à vos projets en cours » ; la ligne de la règle dit combien sont laissés.
- [x] Le cœur l'impose aussi : une règle entière laisse les projets en cours et les annonce dans les éléments écartés ; un projet coché quand il dormait, et qui a repris depuis l'analyse, est écarté.
- [x] Un sous-dossier d'un dépôt git où vous travaillez n'est plus dit dormant : la date du dépôt compte aussi.
- [x] `clean vider <cible>` laisse les projets en cours et donne la commande qui vide chacun d'eux (`clean vider <cible>/<clé>`).

### Corbeille qui déborde

- [x] L'aperçu regarde la corbeille de chaque disque concerné, et non plus du seul disque de Windows.
- [x] Lot plus grand que la corbeille, ou corbeille désactivée : bloqué, comme avant.
- [x] Lot qui tient, mais qui ferait sortir d'anciens éléments : « Suppression définitive à prévoir », avec la quantité et « Agrandir la corbeille à… ».
- [x] Taille illisible : l'aperçu bloque et le dit. Taille absente du registre : dite estimée (5 % du disque), jamais affirmée.
- [x] Dépôts git montre le même avertissement avant de retirer des copies.
- [x] Une relance automatique (spec 031) s'arrête si un débordement apparaît entre-temps.

### Page de présentation

- [x] Le nombre d'emplacements annoncé est celui du catalogue, et un test le compare (`scripts/site.test.mjs`).
- [x] Politique de sécurité (CSP) : rien d'extérieur, les deux scripts écrits dans la page autorisés par leur empreinte, vérifiée par le même test.

## Garde-fous

- Dans le doute (projets pas encore mesurés), un emplacement partagé par les projets est traité comme utilisé.
- La place demandée à la corbeille est la plus grande des deux tailles, sur le disque ou apparente : Windows compte la seconde.
- Aucun nettoyage réel sur ce PC : tests en bac à sable et corbeille factice.

## Vérification

- `cargo test --workspace` : `un_projet_en_cours_ne_part_que_choisi_seul`, `les_navigateurs_de_test_suivent_les_projets`, `la_corbeille_qui_deborde_est_annoncee`, `un_paquet_d_un_depot_actif_n_est_pas_dormant`, `une_cible_entiere_laisse_les_projets_en_cours`, `la_corbeille_qui_deborde_se_dit_avant`, `prevoir_dit_ce_que_windows_supprimerait`.
- Playwright : « Projets en cours et corbeille qui déborde (spec 042) », avec `?scenario=corbeille-deborde` et `?scenario=corbeille-illisible`.
- Reste avec l'utilisateur : un vrai nettoyage avec un projet en cours et une corbeille presque pleine.
