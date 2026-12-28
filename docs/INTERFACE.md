# Interface

## Comportements à garder

- L'aperçu se referme dès qu'une case change (`accorderApercu` de `src/vider.ts` et de `src/majs.ts`), aussi pour les lots du Démarrage ; Dépôts git refait le sien à chaque case (spec 043).
- Gestes par lot sans fenêtre bloquante : aperçu dans l'écran, geste suivi dans « Activités », confirmation dans la ligne (specs 038 à 041). Gardent une fenêtre : vider la corbeille, désinstaller, disques virtuels, gestes de Vitesse, question sur la mise à jour de Clean, notes de version et menu « Plus ».
- Un refus n'arrête pas un lot : le reste continue, « Corbeille vidée en partie » et « Réessayer » (spec 040). La relance automatique de `agir()` ne porte que sur un sous-ensemble de l'aperçu validé, 3 fois au plus ; le cœur ne nomme pas encore d'élément fautif (`cle` toujours vide : seuls l'aperçu expiré et le faux cœur la déclenchent) et elle n'est pas notée au journal (spec 031).

## Apparence, textes et visuels

- **Socle** : règles dans `../perso/design.md` (rayons compris). Marque olive : `--marque: oklch(0.5 0.118 120)`, `--marque-sombre: oklch(0.8 0.14 120)`.
- **Écart au socle** : retouches des badges et pastilles faites ici dans `socle-shadcn.css` (commits `a343cc3` et `1b32448`), pas encore reportées dans le maître : ne pas les écraser en recopiant.
- **Couleurs de données** : une par famille (`--f-ia`, `--f-dev`, `--f-jeux`, `--f-systeme`, `--f-nav`, `--f-sync`), en jetons, définies en clair et en sombre, jamais seules porteuses d'information (nom ou icône à côté). Jamais de violet.
- Barre latérale dès 900 px, onglets en bas en fenêtre étroite ; un seul bouton principal par zone ; thème commun (`skazy-outils:theme`, bouton `#bouton-theme` à trois états).
- **Pas d'emoji** : icônes Lucide au trait, décoratives (`aria-hidden`).
- **Textes** : français, vouvoiement, titres qui nomment la chose, boutons « verbe + objet ».
- Aucun titre, bouton, lien, onglet ni badge ne commence par « Ce qui » ou « Ce que » : on nomme la chose (« Nettoyage », « Fichiers laissés par… », « Voir l’aperçu ») ; glossaire dans la spec 016, test Playwright.
- Typographie : ’, « », espace insécable avant `: ; ! ? » %` et entre un nombre et son unité (« 39,1 Go »), décimales à virgule ; dans le code, la séquence `\u00a0`, jamais le caractère invisible.
- **Icônes des programmes** (spec 018, ADR 0008 ; spec 019) : lues par le cœur dans des fichiers locaux filtrés, jamais téléchargées ; la fenêtre ne demande que des clés opaques. À défaut, l'icône de la catégorie, au trait, d'une seule teinte. Le faux cœur ne rend aucune icône par défaut (`?scenario=icones` : formes synthétiques), jamais le logo d'une marque. Les règles de catégorie ne citent que des logiciels connus du grand public.
- **Visuels** (spec 017) : par `src/graphiques.ts`. Un visuel ne montre qu'une mesure (jamais une note ni un score) et dit ses chiffres dans son nom accessible ; marques fines (8 px dans les listes), 2 px entre segments, une légende ou un nom à côté de chaque couleur, le texte en jetons de texte.
- **Accessibilité** : WCAG 2.2 AA, clavier, focus visible, `prefers-reduced-motion`, une seule `h1` par écran.
