# 022 : améliorations de l'UX et de l'UI

- Statut : codée le 5 décembre 2026, à votre demande (« analyse l'UX et l'UI, et propose des points d'amélioration que tu corrigeras ensuite »).
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : specs 016 (vocabulaire), 017 (visuels), 018 et 019 (repères), audit du 5 décembre 2026 sur le faux cœur. Les 9 écrans et les dialogues ont été capturés à 1440 et 390 px, en clair et en sombre, avec les scénarios d'erreur.

## Contexte

L'audit n'a trouvé ni débordement de 320 à 1440 px, ni erreur dans la console, ni focus invisible. Il a trouvé des défauts de parcours : un bouton hors écran, un résumé qui rassure à tort, un retour d'action loin du geste, des chiffres qui diffèrent d'un écran à l'autre. Il a aussi trouvé des défauts de mise en page : colonnes qui se décalent, cartes étirées, barre d'action trop haute à 390 px. Cette spec retient les points vérifiés et les corrige sans toucher aux choix du projet : ni note, ni action silencieuse, tout par l'aperçu et la corbeille.

## Critères d'acceptation

### Parcours

- [x] **Aperçu avant la corbeille**, et tous les dialogues :
  - le pied (Annuler, Mettre à la corbeille) reste visible, et seul le corps défile ;
  - une alerte qui bloque l'action est en tête, sous la frise ;
  - la raison du blocage est redite dans le pied, à côté du bouton grisé.
- [x] **Vitesse, rien de lu** :
  - le résumé dit « Mesure impossible », jamais « Aucun point à régler » ;
  - une seule alerte, avec « Mesurer de nouveau », remplace 19 cartes « Non lu », qui restent repliées dessous ;
  - une carte « Non lu » ne répète plus son titre dans sa phrase.
- [x] **Vitesse, pastilles** : comme au Bilan, les points en ordre tiennent dans une seule pastille (« 14 points en ordre »). Les cartes des points en ordre restent repliées, même quand tout est en ordre.
- [x] **Démarrage** :
  - le retour d'un réglage s'affiche dans la ligne touchée, avec « Annuler » ;
  - le compte du groupe « Désactivables » est celui du résumé.
- [x] **Espace disque** : un scan rapide refusé à l'invite UAC le dit, et propose l'analyse sans droits.
- [x] **Désinstallation** :
  - le dialogue donne l'éditeur, la version et la taille ;
  - il dit que Clean cherchera ensuite les fichiers laissés ;
  - un assistant fermé sans désinstaller le dit au vouvoiement.
- [x] **Geste TRIM** : une seule phrase sur l'invite UAC, et la commande dans un détail replié.
- [x] **Chiffres** :
  - le Bilan et le Nettoyage comptent « À vérifier » de la même façon : les disques virtuels, qui se compactent sans passer par la corbeille, sont comptés à part ;
  - le chiffre du lien Nettoyage dit ce qu'il compte (« se recrée seul »).
- [x] **Nettoyage** : quand un emplacement est coché d'office (projet dormant), la barre d'action le dit.
- [x] **Clavier** : un lien « Aller au contenu » en tête de page, et le focus va au titre de l'écran ouvert.

### Mise en page

- [x] **Programmes** : la taille, sa barre et le bouton gardent leur colonne, avec ou sans bouton « Désinstaller… ».
- [x] **Bilan** :
  - chaque carte garde sa hauteur ;
  - les disques ont tous le même gabarit ;
  - le lien d'une alerte est aligné sur son texte.
- [x] **Nettoyage à 390 px** :
  - la barre d'action tient sur une ligne, avec le chiffre et « Voir l'aperçu » ;
  - « Tout décocher » est un lien ;
  - les trois niveaux sont côte à côte, en petit.
- [x] **Mises à jour** :
  - un seul bouton principal par carte : « Chercher les mises à jour » passe en bouton secondaire une fois la liste là ;
  - « Ne plus proposer » est un lien ;
  - un pilote plus ancien ne dit plus deux fois « inutile », et pas en orange.
- [x] **Corbeille** :
  - le bouton d'en-tête disparaît quand la barre latérale montre déjà la corbeille ;
  - le Journal écrit « Corbeille vide » au lieu d'un bouton grisé.
- [x] **Mises à jour** : « Clean n'envoie rien » n'est dit qu'une fois sur l'écran (le schéma le montre).
- [x] **Réglages** : la taille de corbeille en vigueur est marquée (`aria-pressed`). Déjà en place et testée : rien à changer.
- [x] **Espace disque** :
  - plus de « C: : » ;
  - les 100 plus gros fichiers ne défilent plus dans un cadre : 20 sont affichés, puis « Voir les 100 » ;
  - les barres sont alignées.
- [x] **Cibles** : les interrupteurs et les `summary` font au moins 24 px de haut. À 390 px, l'interrupteur du Démarrage reste à droite de la ligne, avec son état écrit.
- [x] **Texte du seuil** de Vitesse : 12 px au moins, en gris lisible.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Un bouton d'action hors de l'écran dans un dialogue | Playwright : pied visible sans défiler, à 1440 et 390 px |
| « Aucun point à régler » quand rien n'est lu | Playwright, scénario `vitesse-illisible` |
| Deux chiffres différents pour « À vérifier » | Playwright : Bilan et Nettoyage |
| Une action faite sans geste ni aperçu, ou annulée sans le dire | Tests existants inchangés ; « Annuler » du Démarrage refait le réglage inverse, noté au journal |
| Un débordement, une violation d'axe | Playwright à 320, 390, 820 et 1440 px, clair et sombre |

## Hors périmètre

- Les deux colonnes des Réglages sur grand écran : la largeur de lecture des formulaires reste de 720 px.
- Les « Pratiques refusées » restent dépliées : des liens du Bilan et de Vitesse y mènent.
- Le titre « Vitesse du PC », plus précis que le lien « Vitesse ».
- L'écart des points en ordre entre le Bilan et Vitesse à la première ouverture : voir les notes de livraison.

## Notes de livraison

Captures de l'audit et des corrections : faux cœur seulement, données fictives.

- **Dialogues** : `dialog.dialogue[open]` en colonne, `.dialogue__corps` défile, `.dialogue__pied` reste en bas. L'aperçu a une zone `#apercu-blocages` sous la frise et `#apercu-raison` dans le pied (première phrase du blocage). Un corps qui défile sans élément focusable reçoit `tabindex="0"` (axe : `scrollable-region-focusable`), d'après un `ResizeObserver` : un `MutationObserver` sur tout le document figeait la page.
- **Vitesse** : quand tous les points sont « Non lu », le résumé dit « Mesure impossible », une alerte porte un second bouton `data-action="mesurer-vitesse"` (tous les boutons de mesure sont grisés ensemble), et les cartes sont dans un `<details>` replié. La pastille du groupe « en ordre » est un bouton qui ouvre ce groupe. Le Bilan dit aussi « Mesure impossible ».
- **Gestes** : le cœur ajoute `GesteVue.commande` (TRIM, Defender ; aucune pour le plan d'alimentation), montrée repliée sous « Commande exécutée ». La confirmation de TRIM ne parle plus des droits : la fenêtre le dit une fois. Test du cœur : aucune confirmation ne cite « droits administrateur » ni `fsutil`.
- **Démarrage** : le retour (`.entree__retour`) prend toute la largeur de la ligne, avec « Annuler » qui refait le réglage inverse par `regler_demarrage` (noté au journal). Le titre de groupe compte les entrées qui se lancent, comme le résumé ; les entrées coupées ou d'état inconnu sont dites dans la description.
- **Espace disque** : un scan rapide sans résultat et sans arrêt demandé est une invite refusée ; l'alerte propose `data-action="scanner-sans-droits"`. Les plus gros fichiers ne sont plus virtualisés (100 lignes au plus) : 20, puis « Voir les 100 ».
- **Chiffres** : `tailleProposee` (Nettoyage) compte comme `vue_rappel::recuperable` (Bilan) : sans les règles à compacter ni les emplacements en information ou virtuels. Les disques virtuels sont dits sous les niveaux. Le lien Nettoyage porte un `title` et un texte pour les lecteurs d'écran (« se recréent seuls »).
- **Corbeille** : `#bouton-corbeille` masqué dès 900 px (la barre latérale montre la corbeille) ; au Journal, `#corbeille-vide` remplace le bouton grisé.
- **Clavier** : `a.evitement` en tête de page (sans changer l'adresse, qui sert à la navigation) ; `aller()` donne le focus au `h1` de l'écran, sauf au lancement.
- **Écart des points en ordre** (hors périmètre) : le Bilan mesure sans le processeur, Vitesse avec ; à la première ouverture, le Bilan peut compter 12 points en ordre et Vitesse 14. Ce sont deux mesures, chacune juste.
- **Vérifié** : `cargo test --workspace`, clippy, fmt, Vitest (37), Playwright (122, dont le clavier, l'aperçu à 390 px, Vitesse illisible, l'annulation du Démarrage, l'invite refusée de l'Espace disque, la corbeille vide). **Non vérifié** : la fenêtre réelle (`npm run tauri dev`) et un lecteur d'écran.
