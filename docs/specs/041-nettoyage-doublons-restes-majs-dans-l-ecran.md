# 041 : barre commune et aperçu dans l'écran pour le Nettoyage, les Doublons, les fichiers laissés et les mises à jour

- Statut : codée le 10 décembre 2026 (version 0.15.0)
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 038 (barre de sélection commune, aperçu dans l'écran), spec 040 (audit UX, « Suite »), spec 025 (panneau « Activités »), spec 026 (Doublons), spec 016 (glossaire)

## Contexte

L'audit de la spec 040 a laissé quatre écrans en retrait de Dépôts git, Démarrage et Sécurité :

- **Nettoyage** : ses boutons de sélection sont en haut (`.selection` de `index.html`) et sa barre d'action fixe en bas (`#barre-action`), au lieu de la barre commune (`src/selection.ts`).
- **Aperçu modal** : le Nettoyage, les Doublons et les fichiers laissés (Programmes) partagent la fenêtre `dlg-apercu` ; les mises à jour des logiciels ont `dlg-maj`. Ces fenêtres bloquent la navigation, alors que Dépôts git et Démarrage montrent l'aperçu dans l'écran (`src/apercu-ecran.ts`).
- **Doublons et fichiers laissés** : ni « Tout cocher », ni barre commune, ni case par groupe.
- **Libellés** : plusieurs verbes pour relancer une lecture (« Relancer l'analyse », « Relire les dépôts », « Chercher… », « Lister… », « Lire… ») ; deux boutons « Chercher les mises à jour » identiques à l'œil dans Mises à jour (logiciels et pilotes) ; le bouton principal est tantôt dans l'en-tête de l'écran, tantôt dans la carte ; les cartes vides de Sécurité sont très hautes avant la première lecture.

Le but : un seul modèle pour tous les gestes par lot. On choisit dans la barre commune, on vérifie dans l'aperçu dans l'écran, on suit le geste dans « Activités ». Aucune fenêtre ne bloque.

## Critères d'acceptation

### Barre commune

- [x] **Nettoyage** : la barre commune remplace les boutons du haut et `#barre-action`. Elle reste collée au bas de l'écran, avec « Tout cocher », « Tout décocher », « Réinitialiser », le compte, la place à libérer et un seul bouton principal, « Lancer le nettoyage ».
  - « Tout cocher » agit sur ce qui est affiché (filtre et recherche), comme aujourd'hui.
  - Les cases par catégorie de la spec 040 restent.
  - La barre garde les outils propres au Nettoyage (niveau, « Laisser de côté ») dans une zone secondaire, sans second bouton principal.
- [x] **Doublons** : barre commune et bouton principal « Retirer les doublons ».
  - « Réinitialiser » reprend les copies cochées d'office, c'est-à-dire celles qui se retéléchargent, jamais la copie gardée.
  - Une case à trois états par groupe, avec « N sur M cochés ». Elle ne coche jamais toutes les copies d'un groupe : la copie gardée reste décochée et grisée, avec sa raison.
- [x] **Fichiers laissés** (Programmes) : « Tout cocher », « Tout décocher » et « Réinitialiser » de la barre commune dans la fenêtre de désinstallation, avec le compte ; le bouton « Retirer les fichiers laissés » reste dans son pied (la fenêtre est un geste lourd, qui reste modale). L'aperçu qui suit est dans l'écran. Pas de case par programme : la liste est celle d'un seul programme.

### Aperçu dans l'écran

- [x] Le Nettoyage, les Doublons, les fichiers laissés et les mises à jour des logiciels ouvrent l'aperçu dans l'écran (`src/apercu-ecran.ts`), comme la spec 038 :
  - la frise « Choisir, Aperçu, En cours, Fait » ;
  - la liste exacte rendue par le cœur (`preparer…`) et le total ;
  - ce qui est écarté, avec sa raison (spec 040) ;
  - « Modifier la sélection » pour revenir sans rien perdre.
- [x] La navigation reste libre à chaque étape, et l'aperçu est toujours là au retour. Une relecture de la liste referme l'aperçu ouvert, avec un message.
- [x] Le geste validé se suit dans « Activités », avec la progression dans le compteur de la navigation (spec 040). L'écran montre aussi le résultat.
- [x] Mises à jour : l'aperçu annonce les conditions des sources et les licences à accepter, et ce qui demande l'invite de Windows. La file garde sa priorité dans le compteur (« 2/5 »).
- [x] Fenêtres `dlg-apercu` et `dlg-maj` retirées. `dlg-maj-clean` reste : elle sert à la mise à jour de Clean lui-même, qui redémarre la fenêtre.

### Libellés et mise en page

- [x] Un seul verbe par sorte de lecture (déjà celui des libellés en place, sauf les deux boutons ci-dessous) :
  - « Analyser » pour une mesure : Nettoyage, Espace disque, Vitesse ;
  - « Chercher » pour une recherche : doublons, secrets, mises à jour ;
  - « Relire » pour une liste déjà lue : dépôts, programmes, démarrage, ports, exclusions.
  - Après une première lecture, le bouton devient « Relancer l'analyse », « Relancer la recherche » ou « Relire ».
- [x] Mises à jour : « Chercher les mises à jour des logiciels » et « Chercher les mises à jour des pilotes », écrits en entier dans le texte visible et pas seulement dans `aria-label`. Sous 560 px, ils peuvent se raccourcir en « Logiciels » et « Pilotes », dans la carte titrée.
- [x] Le bouton principal d'un écran est toujours au même endroit : dans la barre commune quand il y a une sélection, sinon dans l'en-tête de l'écran (`ecran__actions`). Les boutons des cartes sont secondaires.
- [ ] Sécurité : une carte pas encore lue tient sur une ligne de texte et son bouton, sans hauteur réservée. Reporté (voir les notes).

## Garde-fous

- Rien ne change dans le cœur : les mêmes commandes `preparer…` et `executer…`, les mêmes clés opaques, la même relecture juste avant d'agir. Tout passe par la corbeille ; rien n'est supprimé sans aperçu.
- Un élément disparu ou changé entre l'aperçu et l'exécution n'est jamais envoyé ; il est dit « laissé de côté ».
- Doublons : il reste au moins une copie par groupe, quoi que fassent la case du groupe, « Tout cocher » ou les filtres. Le cœur refuse déjà un groupe sans copie gardée ; l'interface ne doit même pas le proposer.
- Mises à jour : aucune recherche ni installation sans le bouton. Les essais n'appellent jamais `winget upgrade` sur ce PC : seul le faux cœur est utilisé.
- `dlg-vider` (vider la corbeille, seul geste définitif) garde sa fenêtre de confirmation. `dlg-desinstaller` et `dlg-virtuel` aussi : ce sont des gestes lourds, hors des lots par la corbeille.

## Vérification

- Playwright, sur le faux cœur, muet (`--mute-audio`) :
  - barre commune des quatre écrans ;
  - cases par groupe et par programme, à trois états ;
  - « Réinitialiser » reprend les cases d'office ;
  - aucun groupe de doublons entièrement coché ;
  - aperçu dans l'écran, puis navigation vers un autre écran et retour avec l'aperçu intact ;
  - relecture qui referme l'aperçu ;
  - aucune `dialog` ouverte pendant ces gestes ;
  - suivi dans « Activités » et dans le compteur ;
  - libellés de relance ;
  - axe-core, à 320, 390, 820 et 1440 px, en clair et en sombre.
- Les tests existants qui passent par `dlg-apercu` ou `dlg-maj` sont réécrits sur l'aperçu dans l'écran, sans perte de cas.
- `cargo test --workspace` inchangé, puisque le cœur ne change pas.

## Hors périmètre

- Les fenêtres de confirmation des gestes définitifs ou lourds : vider la corbeille, désinstaller, compacter un disque virtuel. Le réglage de la Vitesse (`dlg-geste`) aussi : il ne retire rien et se fait un par un.
- Les mises à jour des pilotes : elles restent par Windows Update, sans file ni aperçu propre.
- Un aperçu commun à plusieurs écrans, par exemple « Tout nettoyer » après « Tout analyser » : spec à part si vous le voulez.

## Notes de livraison

- L'aperçu : `#dlg-apercu` n'est plus une `dialog` mais une section `.apercu-ecran` unique, que `ouvrirPanneau` (`src/vider.ts`) déplace sous l'en-tête de l'écran où le geste est lancé. Les ids internes (`apercu-titre`, `apercu-groupes`, `apercu-valider`…) et toute la logique du cœur (bloquants, « Fermer les programmes », agrandir la corbeille, relances de la spec 031) sont inchangés. « Modifier la sélection » le ferme ; Échap aussi quand le focus est dedans, et le focus revient au bouton qui l'avait ouvert. Les Doublons et les fichiers laissés passent par le même panneau.
- Mises à jour : `#dlg-maj` est un panneau de l'écran (mêmes ids) ; la case de licence et le bouton « Mettre à jour N programmes » du panneau lancent la file comme avant.
- Barre commune : `rendreBarre` rend le focus au bouton cliqué (la barre est recréée). Le Nettoyage garde la barre en permanence (« Tout cocher » reste accessible quand rien n'est coché ; le bouton principal est grisé). Quand un aperçu est ouvert dans un écran, la barre de cet écran retire son bouton principal : un seul bouton principal par zone (`apercuDans`, événement `apercu-etat`). Sous 560 px, la barre se compacte et se pose au-dessus de la navigation du bas.
- Doublons : `gardeeDe` choisit la copie qui reste (protégée, sinon la première qui ne se retélécharge pas, sinon la dernière) ; la case du groupe ne coche jamais cette copie ; « Tout cocher » non plus.
- Libellés : « Chercher les mises à jour des logiciels » et « …des pilotes » écrits en entier ; après une recherche : « Relancer la recherche des logiciels » ou « …des pilotes ».
- Pas fait : les cartes vides de Sécurité gardent leur hauteur actuelle ; « Lister les ports » et « Lire les exclusions… » gardent leurs verbes (ils ne changent pas de texte après la première lecture).
- Vérifié : Playwright 188 tests (dont 3 nouveaux : Doublons, Nettoyage, Mises à jour) et vitest 54/54 ; captures du Nettoyage à 390 et 1440 px en clair et en sombre. Rien de changé dans le cœur.
- Reste avec l'utilisateur : un vrai nettoyage et de vraies mises à jour, suivis dans « Activités ».
