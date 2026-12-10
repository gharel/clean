# 005 : « Tout le disque », sans droits

- Statut : codée le 4 décembre 2026 (version 0.2.0)
- Étape : 2 (docs/PLAN.md § 6), première moitié

## Contexte

Le catalogue ne voit que ce qu'il connaît. Pour trouver le reste (un vieux projet, un export vidéo, un dossier oublié), il faut la carte du disque entier, comme WizTree. Cette spec fait le **parcours standard, sans droits** (ADR 0003, deuxième vitesse) et l'écran « Tout le disque ». La lecture de la MFT en administrateur, beaucoup plus rapide, viendra dans la 006 et produira le même arbre.

## Critères d'acceptation

### Parcours

- [x] `clean-core` parcourt un volume entier en parallèle avec la mesure rapide de la 001 (liste de chaque dossier, aucun fichier ouvert) et construit un **arbre compact** : nœuds dans un tableau indexé, noms dans un seul tampon, tailles agrégées par dossier.
- [x] Mêmes règles d'exactitude que la 001 : taille sur le disque, lien physique compté une fois, jonctions et liens symboliques ni suivis ni comptés (mais affichés comme tels), fichiers en ligne seulement comptés zéro, dossiers illisibles comptés et signalés.
- [x] Vitesse : moins de 30 s pour un million de fichiers sans droits sur ce PC (référence : 3,1 millions en 60 s avec un parcours C# parallèle) ; progression envoyée à l'interface au moins 4 fois par seconde (fichiers vus, taille vue, dossier en cours).
- [x] Mémoire : moins de 250 Mo pour deux millions de fichiers.
- [x] Annulable à tout moment ; l'arbre partiel reste consultable.
- [x] `clean disque C: [--json] [--profondeur N]` donne le même résultat en ligne de commande.

### Écran « Tout le disque »

- [x] Carte de l'espace (treemap carré) dessinée en `canvas`, couleur par famille quand le dossier appartient au catalogue, gris sinon ; clic pour entrer dans un dossier, fil d'Ariane pour remonter ; survol et clavier donnent nom, taille, part du parent.
- [x] Classement « Les plus gros » du dossier affiché (liste virtualisée), dossiers et fichiers mêlés, avec la date de modification.
- [x] L'interface ne reçoit que le niveau affiché (et un niveau d'avance), jamais l'arbre entier.
- [x] Un dossier qui correspond à une règle du catalogue renvoie à sa ligne dans « Ce qui se vide » ; « Ouvrir dans l'Explorateur » sur tout élément.
- [x] Aucune suppression depuis cet écran dans cette spec.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Le parcours suit une jonction et compte deux fois (ou boucle) | Bac à sable avec jonction vers un parent (boucle) et vers un frère : fin du parcours, total juste |
| Le parcours lit un lecteur virtuel ou réseau | Refus des volumes non fixes ou non NTFS/ReFS, testé avec `subst` |
| L'interface se fige sur un gros disque | Test de charge : arbre synthétique de deux millions de nœuds, navigation sous 16 ms par image |

## Vérification

1. Tests de l'arbre (agrégation, liens, en ligne seulement, illisibles) sur bac à sable ; propriétés : la somme des enfants égale le parent.
2. Banc de vitesse et de mémoire sur ce PC, comparé à WizTree en mode standard (écart sur le total de moins de 1 %).
3. Interface : mêmes contrôles que la 002 (largeurs, thèmes, axe-core, clavier), plus le test de charge.

## Hors périmètre

- Lecture de la MFT et élévation au clic (spec 006), avec l'ADR sur la forme de l'élévation.
- Suppression depuis la carte, plus gros fichiers du disque entier en liste séparée, doublons : plus tard.
- Autres volumes que les disques fixes NTFS ou ReFS.

## Notes de livraison

Codée le 4 décembre 2026.

- **Arbre** (`crates/clean-core/src/disque.rs`) : nœuds de 32 octets rangés par blocs de 65 536, noms dans des tampons de 1 Mio, enfants contigus et toujours après leur parent (les tailles s'agrègent en une seule passe à rebours). Liens physiques dédupliqués par identifiant de fichier (64 ensembles partagés), jonctions et liens symboliques affichés comme « lien » sans être suivis, fichiers en ligne seulement à zéro, dossiers illisibles marqués. Parcours parallèle (`rayon`), annulable ; l'arbre partiel reste lisible (`complet` à faux).
- **Volumes** : seuls les disques fixes NTFS ou ReFS ; un lecteur `subst`, réseau, amovible ou virtuel est refusé avec la raison.
- **Mesures sur ce PC** (lecture seule, sans droits) : 3,1 millions de fichiers et 560 000 dossiers, 726 Go, lus en 21 s à froid et 11 s à chaud (budget : 30 s pour un million) ; mémoire de crête du processus 257 Mo pour 3,7 millions de nœuds, soit environ 140 Mo pour deux millions (budget : 250 Mo). `cargo run --release -p clean-core --example chrono_disque -- C:` refait la mesure.
- **Ligne de commande** : `clean disque C: [--json] [--profondeur N]` (vingt plus gros par niveau).
- **Application** : `src-tauri/src/vue_disque.rs` garde l'arbre côté Rust et ne rend que le niveau affiché (5 000 éléments au plus, le reste résumé) avec un niveau d'avance (40 sous-éléments par dossier) ; la progression arrive cinq fois par seconde. La fenêtre (`src/disque.ts`, `src/carte.ts`) dessine la carte carrée en `canvas` (tracés regroupés par couleur, contour du survol sur un calque à part), la liste est virtualisée, le fil d'Ariane remonte, « Montrer dans l'Explorateur » sélectionne l'élément (`explorer /select`), un dossier du catalogue renvoie à sa ligne dans « Ce qui se vide ». Aucune suppression depuis cet écran.
- **Tests** : arbre sur bac à sable (agrégation, jonction en boucle, liens physiques, en ligne seulement, annulation, progression), propriété « chaque dossier vaut la somme de ses enfants » sur des arborescences tirées au hasard, `subst` refusé (intégration continue), service niveau par niveau, Playwright (navigation, survol, arrêt, charge : 5 000 éléments dessinés en moins de 16 ms, liste virtualisée).

Écart : le test de charge porte sur le niveau affiché (5 000 éléments), pas sur un arbre de deux millions de nœuds envoyé à la fenêtre, puisque la fenêtre n'en reçoit jamais plus d'un niveau ; côté Rust, l'arbre réel de 3,7 millions de nœuds a été parcouru sur ce PC.

Reste à faire avec l'utilisateur : la comparaison avec WizTree en mode standard (écart sur le total de moins de 1 %) et un tour de l'écran sur ce PC.
