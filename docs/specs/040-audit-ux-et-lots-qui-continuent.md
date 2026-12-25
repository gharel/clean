# 040 : audit UX, cases par catégorie, lots qui continuent après un refus

- Statut : codée le 10 décembre 2026, versions 0.13.0 et 0.14.0 ; le reste de l'audit (« Suite ») est codé dans la spec 041 (version 0.15.0)
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : specs 022 (audit UX), 026 (sélection retenue), 031 (relances), 038 (barre commune, aperçu dans l'écran)

## Contexte

Demande du 10 décembre 2026 : « tout n'est pas homogène, il manque des cases à cocher par catégorie, et quand une suppression ou un vidage plante, il s'arrête et on doit recommencer ; il pourrait poursuivre avec le reste ». Audit des douze écrans sur le faux cœur (1440 et 320 px), puis lecture de chaque geste par lot dans le cœur et dans l'application.

## Audit

### Gestes par lot : ce qui arrêtait tout

| Geste | Avant | Après |
| --- | --- | --- |
| Mise à la corbeille (cœur) | Si Windows abandonne le reste d'un lot après un refus, les éléments non traités étaient annoncés « non traité (opération interrompue) ». Un `DeleteItem` refusé annulait le lot entier. Une erreur de la corbeille au 2ᵉ lot perdait le rapport des éléments déjà partis (ni journal, ni bilan). | Les non-traités repartent au lot suivant tant que chaque lot avance ; un `DeleteItem` refusé ne vaut que pour son élément ; une erreur après un début garde le rapport et annonce le reste. |
| Vider la corbeille | `SHEmptyRecycleBin` s'arrête au premier élément ouvert : « La corbeille n'a pas été vidée », tout à refaire. | Clean reprend le dossier `X:\$Recycle.Bin\<SID>` élément par élément (`$R…` puis son `$I…`, jamais une jonction traversée) ; ce qui résiste est compté, la place libérée est dite (« Corbeille vidée en partie »), et « Réessayer » relance d'un clic. |
| Dépôts git | Une clé inconnue (liste relue entre-temps) refusait tout le lot. | Elle est laissée de côté et dite ; le reste part. |
| Mises à jour | Une mise à jour inconnue refusait toute la file. | Elle est ignorée ; la file part avec les autres. |
| Fichiers laissés (Programmes) | Un reste inconnu ou interdit refusait tout l'aperçu. | Il est écarté, avec sa raison, dans l'aperçu ; les autres restent. |
| Démarrage, lot | Une aide élevée en échec faisait perdre les entrées déjà réglées sans droits. | Elles restent comptées ; les autres sont dites refusées, avec la raison. |

Déjà bon, inchangé : le Nettoyage continue règle par règle et regroupe les refus ; la file des mises à jour continue après un échec et propose « Réessayer ceux qui étaient ouverts » ; les relances automatiques de la spec 031.

### Sélection : cases et barres

1. **Pas de case par catégorie** dans le Nettoyage : « Tout cocher » agissait sur le filtre en cours, il fallait passer par l'onglet. → Case à trois états dans l'en-tête de chaque famille, avec « N sur M cochés ».
2. **Dépôts git** : « Cocher ce dépôt » et « Décocher ce dépôt » en liens, différents du Nettoyage. → Même case à trois états dans l'en-tête du dépôt.
3. **Mises à jour** : ni « Tout cocher » ni « Réinitialiser », barre à part. → Barre commune (`src/selection.ts`), comme Dépôts git et Sécurité.
4. Restent à faire (« Suite ») : le Nettoyage garde ses boutons en haut et sa barre fixe en bas au lieu de la barre commune ; Doublons et fichiers laissés n'ont ni « Tout cocher » ni barre commune. Les cases de Dépôts git, Sécurité et fichiers laissés avaient la couleur bleue du navigateur (`ui-checkbox` sans style) : elles prennent celle de Clean.

### Homogénéité

1. **Sécurité** : quatre boutons principaux sur un écran (« Tout vérifier » et un par carte). → Seul « Tout vérifier » reste principal ; les cartes passent en secondaire.
2. Restent à faire : aperçu en fenêtre bloquante pour le Nettoyage, les Doublons, les fichiers laissés et les mises à jour, alors que Dépôts git et Démarrage l'ont dans l'écran (spec 038) ; deux boutons « Chercher les mises à jour » identiques à l'œil dans Mises à jour (logiciels et pilotes) ; verbes de relance différents (« Relancer l'analyse », « Relire les dépôts », « Chercher… », « Lister… », « Lire… ») ; cartes vides de Sécurité très hautes avant la première lecture ; bouton principal tantôt dans l'en-tête de l'écran, tantôt dans la carte.

## Critères d'acceptation

- [x] Nettoyage : une case par famille coche ou décoche toutes ses lignes affichées (filtres respectés), partielle si une ligne diffère ; le focus reste sur elle ; pas de débordement à 320 px.
- [x] Dépôts git : une case par dépôt, à trois états, à la place des deux liens.
- [x] Mises à jour : barre commune avec « Tout cocher », « Tout décocher », « Réinitialiser » (cases d'office), le compte et « Mettre à jour N programmes ».
- [x] Mise à la corbeille : un élément refusé ou non traité n'arrête pas les autres ; le rapport des éléments déjà partis n'est jamais perdu.
- [x] Vider la corbeille : un élément ouvert n'empêche pas de vider le reste ; « Corbeille vidée en partie » et « Réessayer ».
- [x] Dépôts git, Mises à jour, fichiers laissés, lot du Démarrage : un élément en cause est laissé de côté et dit, le reste part.
- [x] Sécurité : un seul bouton principal.
- [x] Navigation (demande du 10 décembre 2026) : un compteur par écran (`src/nav-comptes.ts`), dans la barre latérale, les onglets du bas et le menu « Plus », seulement quand le compte est connu et non nul, nommé pour les lecteurs d'écran ; il remplace la taille « se recrée seul » du lien Nettoyage (redite dans son info-bulle). La file des mises à jour (« 2/5 ») garde la priorité.
- [x] Progression (version 0.14.0) : pendant une analyse (`analyses.ts`) ou un geste suivi dans « Activités » (`activite.ts`, écran où il a été lancé ; le vidage sur le Journal), le compteur montre « fait/total », ou un pourcentage pour des octets, ou « … » sans total, puis reprend le compte.
- [x] « Tout analyser » au Bilan (`src/tout-analyser.ts`) : vagues parallèles (Nettoyage, Programmes, Démarrage, Dépôts git, secrets, ports), puis la Vitesse seule (une charge fausserait sa mesure), puis l'Espace disque et les doublons ; une analyse en échec n'arrête pas les autres ; suivi dans « Activités ». Jamais winget, Windows Update ni l'invite des exclusions de Defender (test Playwright sur les commandes envoyées).

## Garde-fous

- Le vidage élément par élément ne touche qu'aux enfants directs `$R…` du dossier de la corbeille de l'utilisateur et à leur `$I…` ; une jonction est supprimée elle-même, jamais traversée (test avec une jonction vers un dossier « précieux »).
- Un élément non traité n'est retenté que si le lot a avancé (pas de boucle) ; les garde-fous sont revérifiés à chaque reprise.

## Vérification

- Cœur : `un_refus_n_arrete_pas_le_reste_du_lot` (corbeille d'essai qui s'arrête comme Windows), `vidage_element_par_element_continue_apres_un_refus`, `verrou_en_tete_du_lot_avec_la_vraie_corbeille` (vraie corbeille, bac à sable, restauration).
- Playwright (faux cœur) : case par catégorie, case par dépôt, barre des Mises à jour, `?scenario=vidage-partiel`, 320 px.
- Pas vérifié sur ce PC : le vidage élément par élément sur la vraie corbeille (il vide pour de bon) ; il ne tourne qu'en reprise d'un échec de Windows.

## Suite (codée dans la spec 041)

- Nettoyage sur la barre commune, collée en bas, avec ses outils ; aperçu du Nettoyage, des Doublons, des fichiers laissés et des mises à jour dans l'écran, comme la spec 038.
- Doublons et fichiers laissés : barre commune et case par groupe.
- Libellés : un seul verbe de relance par sorte de geste ; boutons de recherche des Mises à jour distincts à l'œil.
