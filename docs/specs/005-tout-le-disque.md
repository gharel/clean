# 005 : « Tout le disque », sans droits

- Statut : validée le 4 décembre 2026
- Étape : 2 (docs/PLAN.md § 6), première moitié

## Contexte

Le catalogue ne voit que ce qu'il connaît. Pour trouver le reste (un vieux projet, un export vidéo, un dossier oublié), il faut la carte du disque entier, comme WizTree. Cette spec fait le **parcours standard, sans droits** (ADR 0003, deuxième vitesse) et l'écran « Tout le disque ». La lecture de la MFT en administrateur, beaucoup plus rapide, viendra dans la 006 et produira le même arbre.

## Critères d'acceptation

### Parcours

- [ ] `clean-core` parcourt un volume entier en parallèle avec la mesure rapide de la 001 (liste de chaque dossier, aucun fichier ouvert) et construit un **arbre compact** : nœuds dans un tableau indexé, noms dans un seul tampon, tailles agrégées par dossier.
- [ ] Mêmes règles d'exactitude que la 001 : taille sur le disque, lien physique compté une fois, jonctions et liens symboliques ni suivis ni comptés (mais affichés comme tels), fichiers en ligne seulement comptés zéro, dossiers illisibles comptés et signalés.
- [ ] Vitesse : moins de 30 s pour un million de fichiers sans droits sur ce PC (référence : 3,1 millions en 60 s avec un parcours C# parallèle) ; progression envoyée à l'interface au moins 4 fois par seconde (fichiers vus, taille vue, dossier en cours).
- [ ] Mémoire : moins de 250 Mo pour deux millions de fichiers.
- [ ] Annulable à tout moment ; l'arbre partiel reste consultable.
- [ ] `clean disque C: [--json] [--profondeur N]` donne le même résultat en ligne de commande.

### Écran « Tout le disque »

- [ ] Carte de l'espace (treemap carré) dessinée en `canvas`, couleur par famille quand le dossier appartient au catalogue, gris sinon ; clic pour entrer dans un dossier, fil d'Ariane pour remonter ; survol et clavier donnent nom, taille, part du parent.
- [ ] Classement « Les plus gros » du dossier affiché (liste virtualisée), dossiers et fichiers mêlés, avec la date de modification.
- [ ] L'interface ne reçoit que le niveau affiché (et un niveau d'avance), jamais l'arbre entier.
- [ ] Un dossier qui correspond à une règle du catalogue renvoie à sa ligne dans « Ce qui se vide » ; « Ouvrir dans l'Explorateur » sur tout élément.
- [ ] Aucune suppression depuis cet écran dans cette spec.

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

(à remplir)
