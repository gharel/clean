# 017 : moins de texte, plus de visuels

- Statut : proposée le 4 décembre 2026, après un audit UX/UI et une relecture indépendante du même jour ; codée le même jour ; reste la relecture à l'œil avec l'utilisateur
- Étape : 4 (docs/PLAN.md § 6), clôture de la 0.4

## Contexte

Vous trouvez l'appli trop bavarde : chaque carte porte un titre, une phrase, une sous-phrase et un bouton, et les rares visuels (barre du disque, carte de l'espace) sont sous-employés. L'audit (captures des neuf écrans à 1440 et 390 px, relues par un relecteur indépendant) relève surtout : des chiffres noyés dans des phrases (Bilan, Nettoyage), des seuils écrits en toutes lettres sans repère visuel (Vitesse), des tailles sans barre de comparaison (Nettoyage, Programmes), des chemins complets affichés par défaut (Démarrage), le même paragraphe de confidentialité à quatre endroits, et des parcours (désinstaller, nettoyer) expliqués en prose.

Cette spec remplace du texte par des visuels **qui ne montrent que des mesures déjà présentes** : jauges avec repère de seuil, barres de comparaison, barres segmentées, colonnes, frises d'étapes et un schéma de flux. Aucun score, aucune note, aucune donnée inventée.

## Critères d'acceptation

### Socle

- [ ] Un module `src/graphiques.ts` fournit des visuels en HTML et CSS, sans dépendance : jauge (avec repère de seuil), barre de comparaison, barre segmentée (fine ou haute, avec légende), colonnes, frise d'étapes, schéma de flux, passage de version (« 1.2 → 1.3 »). Chaque visuel a un nom accessible qui dit les chiffres (`role="img"` et `aria-label`), le texte garde les jetons de texte (jamais la couleur des données), et l'identité ne tient jamais à la couleur seule (légende, nom ou icône à côté).
- [ ] Marques fines (barres de 8 px au plus dans les listes, 24 px pour les colonnes), extrémités arrondies, 2 px d'écart entre segments, repère de seuil en trait plein. Couleurs : la marque olive pour une série seule, les jetons de famille pour les familles, les jetons d'état (avec icône et libellé) pour un verdict. Clair et sombre, de 320 à 1440 px, `prefers-reduced-motion` respecté.

### Par écran

- [ ] **Bilan** : la carte « Nettoyage » montre une barre segmentée haute du disque C: (« Se recrée seul », « À vérifier », « Autres fichiers », « Libre ») sous le chiffre à récupérer, au lieu de la phrase. La carte « Disques » dit l'état par une icône et un mot ; « Cela ne remplace pas une sauvegarde » n'apparaît qu'une fois. La carte « Vitesse » montre une rangée de pastilles, une par point mesuré (icône et nom, verdict au survol et dans le nom accessible). La carte « Mises à jour » montre deux chiffres (logiciels, pilotes) au lieu d'une phrase.
- [ ] **Nettoyage** : chaque emplacement a une barre fine de comparaison (sa taille rapportée au plus gros de l'écran), à la couleur de sa famille. Les trois cartes de niveau perdent leur phrase d'explication au profit d'une barre fine de leur part ; l'explication passe dans le titre de la carte (`title`) et reste dans l'aide des badges.
- [ ] **Programmes** : chaque programme dont la taille est connue a une barre de comparaison ; le tri par taille se lit d'un coup d'œil.
- [ ] **Vitesse** : le cœur ajoute à chaque point mesuré une jauge (`part` et `seuil`, en fractions de 0 à 1) quand un nombre existe : mémoire (utilisée sur totale, seuil à 85 %), disque de Windows (occupé sur total, seuil là où la place libre passe sous le minimum), fichier d'échange de taille fixe (pic sur taille, seuil à 90 %). L'écran dessine la jauge avec son repère de seuil. Les programmes qui occupent la mémoire ou le processeur passent en barres horizontales. Un résumé en pastilles (une par point, icône et verdict) remplace la phrase de résumé. La liste « Outils de Windows » devient une rangée de boutons.
- [ ] **Démarrage** : une barre segmentée des trois groupes (désactivables, à vous de voir, à laisser actifs) ouvre l'écran ; la commande lancée passe dans un détail replié (« Commande »).
- [ ] **Mises à jour** : un schéma de flux (Clean → winget et Windows Update → serveurs de Microsoft et des éditeurs, et « rien depuis Clean ») remplace le paragraphe de confidentialité de l'écran ; chaque logiciel montre son passage de version ; chaque pilote montre « installé → proposé » avec ses dates.
- [ ] **Journal et corbeille** : la corbeille devient une jauge épaisse (occupée sur maximum) ; des colonnes montrent la place retirée par jour sur les 30 derniers jours (mis à la corbeille, compacté, retiré par Docker), à partir de deux jours actifs ; la liste de l'historique reste la vue en tableau.
- [ ] **Dialogues** : l'aperçu montre la frise « Cocher → Aperçu → Corbeille → Vider la corbeille » (étape courante marquée) et une jauge de la corbeille (déjà occupée, ce lot, maximum) ; la désinstallation montre la frise « Assistant de l'éditeur → Vérification → Fichiers laissés → Corbeille », qui remplace la phrase d'explication.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Un visuel qui invente un chiffre | Les jauges viennent de champs numériques du cœur ou des types existants ; tests du cœur sur `part` et `seuil` (bornes, valeur absente = pas de jauge) ; une jauge absente quand la mesure manque |
| Une note ou un score déguisé | Aucune jauge globale ; Playwright : ni « score », ni « note », ni « % optimisé » |
| La couleur seule porteuse d'information | Chaque visuel a un nom accessible avec les chiffres ; légende ou nom à côté de chaque couleur ; axe-core sans violation |
| Un débordement ou un texte rogné | Playwright à 320, 390, 820 et 1440 px, clair et sombre : aucun débordement horizontal |
| Une animation imposée | `prefers-reduced-motion` : aucune transition sur les visuels |

## Vérification

1. Tests unitaires de `graphiques.ts` (Vitest) : parts bornées entre 0 et 1, total nul, noms accessibles, échappement des noms.
2. Tests du cœur : jauges de la mémoire, du disque et du fichier d'échange aux bornes ; aucune jauge sans mesure.
3. Playwright : chaque écran montre ses visuels avec un nom accessible qui contient les chiffres ; axe-core ; 4 largeurs, 2 thèmes ; aucun mot interdit.
4. Captures relues à l'œil (collisions, rognage), puis page de présentation mise à jour.

## Hors périmètre

- Colorer la carte de l'espace par famille au premier niveau : le cœur n'envoie la famille que pour les dossiers du catalogue ; il faudrait agréger les familles dans l'arbre (spec à part).
- Une évolution du disque dans le temps : Clean ne garde qu'une mesure.
- Une jauge de « santé » d'un disque ou du PC : l'état de Windows est qualitatif, et une note globale est refusée.
- Des illustrations décoratives d'état vide.

## Relecture du 4 décembre 2026

Retenu de l'audit indépendant : barre du disque dans le Bilan, barres de comparaison (Nettoyage, Programmes), jauges à repère de seuil avec des champs numériques du cœur (plutôt que lire du texte), commandes du démarrage repliées, schéma de flux à la place du paragraphe répété, passage de version des pilotes, jauge de la corbeille, colonnes du journal à partir de quelques entrées. Écarté : un anneau de santé, un « % optimisé », un camembert, des couleurs vert-orange-rouge seules pour les verdicts, des illustrations décoratives.

## Notes de livraison

Codée le 4 décembre 2026, après la version 0.4.0 (son brouillon a été construit sans ces visuels) ; livrée dans la version 0.4.1.

- **Socle** : `src/graphiques.ts` (jauge, barre, légende, barre segmentée, colonnes, frise, schéma de flux, passage de version), styles `g-*` dans `app.css` (clair et sombre, `prefers-reduced-motion`, couleurs forcées), icônes Lucide ajoutées à `icones.ts`. Le cœur ajoute `jauge` (`part`, `seuil`) aux points de vitesse (`vitesse.rs`), avec ses tests.
- **Écrans** : comme les critères, avec ces écarts :
  - Bilan, carte « Vitesse » : la ligne « 1 point à régler : … » reste au-dessus des pastilles ; les points en ordre sont réunis en une seule pastille (« 4 points en ordre »).
  - Bilan, carte « Nettoyage » : la barre du disque C: prend la place à récupérer de toute la dernière mesure, bornée à la place occupée de C: ; un emplacement du catalogue sur un autre disque (une bibliothèque de jeux) y serait compté.
  - Vitesse : le résumé en une ligne reste au-dessus des pastilles ; les « Outils de Windows » sont des tuiles (icône, nom, une ligne d'explication), sur une ou plusieurs rangées selon la largeur.
  - Mises à jour : « rien depuis Clean » est dit par la phrase d'en-tête (« Clean n'envoie rien. ») plutôt que par un nœud du schéma.
  - Démarrage : la commande des entrées « À vous de voir » reste dépliée, puisque leur conseil invite à la lire.
- **Vu en passant** : huit fichiers de `src/` contenaient des espaces insécables littéraux, remplacés par `\u00a0` ; le tableau de l'historique, qui défile en fenêtre étroite, devient une région focalisable (axe-core) ; à 390 px, le bouton « Ne plus proposer » passe sous le nom du logiciel.
- **Vérifié** : Vitest sur `graphiques.ts` (bornes, total nul, noms accessibles, échappement), tests du cœur sur les jauges, Playwright « Visuels (spec 017) » (chaque écran, noms accessibles avec les chiffres, 320 et 1440 px, axe-core) et toute la suite (109 tests), avec le scénario `journal-rempli` du faux cœur ; captures relues à 1440 et 390 px, en clair et en sombre ; captures de la page de présentation refaites.
- **Reste** : la relecture à l'œil dans la vraie fenêtre, avec l'utilisateur.

## Relecture après livraison

Un sous-agent a relu le code livré le même jour, sans voir nos conclusions. Corrigé :

- **Démarrage** : la barre comptait toutes les entrées (9) quand la phrase au-dessus parle de ce qui se lance (8, dont 3 désactivables). Elle ne compte plus que les entrées actives, ajoute « Déjà désactivées » en hachures (et « État inconnu » s'il y en a), et suit chaque réglage. Une commande dépliée ou repliée le reste après un réglage.
- **Vitesse** : le ton de la jauge suit le verdict du cœur au lieu de le recalculer (la mémoire n'est « à régler » qu'à 85 % **et** sous 3 Go libres) ; « Non lu » a sa propre icône (un point d'interrogation, plus celle de « À vous de voir ») ; une pastille mène à son point, et ouvre au besoin le groupe « en ordre ».
- **Mises à jour** : la flèche entre les dates d'un pilote n'apparaît que vers un pilote plus récent ; sinon « Installé le … · proposé le … ». Les dates s'écrivent en clair (« 10 juin 2024 »), plus en chiffres à chasse fixe.
- **Aperçu** : la frise ne coche pas « Corbeille » quand Windows a supprimé sans passer par elle.
- **Programmes** : les barres se redessinent aussi quand la mesure des tailles s'arrête en route.
- **Journal** : une corbeille presque pleine (90 % et plus) le dit en mots, pas seulement en orange.
- **Légendes** : les pastilles claires (« Libre ») sont mieux cernées.
- **Tests** : le calcul des colonnes du journal passe dans `src/journal-jours.ts`, testé par Vitest (bord des 30 jours, moins de deux jours actifs, compactage et Docker comptés, entretien du PC ignoré) ; Playwright vérifie la barre du Démarrage contre la phrase et après un réglage, le ton d'une jauge en ordre, la pastille qui mène à son point, et la flèche des pilotes.
