# 026 : retours d'usage n° 3 (sélection retenue, doublons à part, dernière analyse)

- Statut : codée le 6 décembre 2026, à votre demande, après un usage réel de la version 0.6.0.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 002 (Nettoyage), spec 007 (projets dormants), spec 009 (doublons), spec 014 (Bilan), spec 016 (vocabulaire), spec 025 (activités, temps des recherches).

## Contexte

Vos retours :

1. Dans le Nettoyage, pouvoir masquer les éléments et dossiers à 0 octet.
2. Pour chaque analyse ou recherche (Nettoyage, Espace disque, doublons, mises à jour des logiciels et des pilotes, vitesse…), dire quand elle a eu lieu : « il y a 3 minutes », « il y a 4 jours », ou la date au-delà. Même logique partout, reprise au Bilan ; pendant une analyse, une barre ou un pourcentage dans la carte concernée du Bilan.
3. Les doublons dans une page à eux, dans la section Nettoyer.
4. Retenir les cases cochées du Nettoyage d'un lancement à l'autre ; proposer « Tout cocher », « Tout décocher » et « Réinitialiser » (la sélection retrouvée à l'ouverture).
5. Le panneau des activités n'a pas les mêmes écarts que les autres blocs.
6. Des libellés à harmoniser (« Chercher les mises à jour » puis « Chercher les pilotes », alors que ce sont aussi des mises à jour).

## Décisions

- **Mémoire de la fenêtre** : la sélection du Nettoyage, l'interrupteur des éléments vides et la date de chaque analyse sont gardés dans le stockage local de la fenêtre (comme le thème), pas dans `reglages.json` : ce sont des préférences d'affichage, sans effet sur ce que le cœur accepte. La mise à la corbeille repasse toujours par l'aperçu et ses contrôles.
- **Une seule façon de dater** (`quand()` dans `src/format.ts`) : « à l'instant » sous une minute, « il y a 3 minutes », « il y a 2 heures », « hier », « il y a 4 jours » jusqu'à 6 jours, puis « le 3 déc. » (avec l'année si ce n'est pas l'année en cours). Le texte se met à jour tout seul.
- **Deux mots seulement** : une *analyse* lit ce PC (Nettoyage, Espace disque, vitesse, programmes, démarrage) ; une *recherche* compare ou interroge (doublons, mises à jour des logiciels, mises à jour des pilotes). Boutons : « Analyser… », « Relancer l'analyse », « Arrêter l'analyse » ; « Chercher… », « Relancer la recherche », « Arrêter la recherche ».

## Critères d'acceptation

### Nettoyage

- [x] Un interrupteur « Masquer les éléments vides » cache les lignes à 0 octet (dont « Absent de ce PC ») et, dans une ligne dépliée, les emplacements à 0 octet. Il est activé par défaut et retenu.
- [x] Les cases cochées sont retenues d'un lancement à l'autre (avec les cases décochées à la main, pour les projets dormants). Une case qui ne correspond plus à rien de mesuré est gardée en mémoire sans être cochée.
- [x] « Tout cocher » et « Tout décocher » agissent sur les emplacements affichés (famille, niveau et interrupteur en cours). « Réinitialiser » reprend la sélection retrouvée à l'ouverture de Clean ; il est grisé tant qu'elle n'a pas changé.
- [x] Au premier lancement, rien n'est coché sauf les projets dormants (spec 007). « Préparer le nettoyage » du Bilan garde la sélection retenue ; si rien n'est coché, il coche les « Se recrée seul ».

### Dernière analyse

- [x] Chaque écran dit, sous son titre ou dans sa carte, la date de sa dernière analyse ou recherche (« Dernière analyse : il y a 3 minutes », « Jamais cherchées »), retenue d'un lancement à l'autre.
- [x] Le Bilan reprend ces dates : Nettoyage, Espace disque et doublons, mises à jour des logiciels et des pilotes, vitesse, programmes.
- [x] Pendant une analyse ou une recherche, la carte concernée du Bilan montre une barre, avec le pourcentage quand le total est connu (sinon une barre animée et le temps écoulé).

### Doublons

- [x] Un écran « Doublons » dans la section Nettoyer (et sous « Plus » en fenêtre étroite). Il garde la recherche, les copies cochées et l'aperçu de la spec 009.
- [x] Sans analyse de l'Espace disque dans cette session, « Chercher les doublons » analyse d'abord le disque (sans droits), puis cherche, avec la progression des deux.

### Panneau des activités

- [x] Le panneau a les écarts des autres blocs : même marge que l'espace entre les blocs d'un écran, même rayon et même remplissage que les cartes.

### Libellés

- [x] Mises à jour : « Chercher les mises à jour » dans les deux cartes (Logiciels, Pilotes), nom accessible complet (« … des logiciels », « … des pilotes ») ; Bilan : « Chercher les mises à jour ».
- [x] Relecture des boutons d'analyse et de recherche selon la règle des deux mots.

## Garde-fous

- Rien ne change dans ce que le cœur accepte : une sélection retenue n'est qu'une liste de clés opaques, remesurées et revérifiées par l'aperçu.
- Aucune analyse n'est lancée seule à l'ouverture qui ne l'était pas déjà ; aucune recherche réseau sans clic.

## Vérification

- Vitest : `quand()` (minutes, heures, hier, jours, date, année).
- Playwright : sélection retenue après rechargement, Tout cocher / Tout décocher / Réinitialiser, interrupteur des éléments vides, écran Doublons (analyse puis recherche), dates au Bilan et progression dans la carte, axe-core en clair et en sombre, 320 à 1440 px.

## Hors périmètre

- Garder les résultats des recherches (liste des mises à jour, doublons) d'un lancement à l'autre : seule leur date l'est.
