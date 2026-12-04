# 019 : icônes de catégorie

- Statut : codée le 4 décembre 2026, à votre demande (« les icônes des logiciels sont bizarres, retirez-les ou améliorez-les ; proposez plutôt des icônes de catégorie comme vidéo, photo, productivité »). **Amendée le même jour** : les icônes lues dans Windows reviennent (« si tu peux lire les vrais icônes Windows des logiciels, je préfère ») ; la catégorie est leur secours et reste écrite dans Programmes.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 018 (repères visuels), ADR 0004 (catalogue écrit en données), ADR 0008 (icônes lues dans Windows)

## Contexte

La spec 018 montrait l'icône de chaque programme, lue dans Windows. À l'œil, la liste devenait disparate : des icônes de styles, de tailles et de couleurs différentes, et des initiales pour celles qui manquaient. Une icône de catégorie (vidéo, photo, bureautique…) dessinée dans le même trait que le reste de Clean donne une liste homogène, et dit en plus à quoi sert le programme.

## Critères d'acceptation

- [x] Le cœur range chaque programme, chaque logiciel proposé par winget et chaque entrée de démarrage dans une catégorie, par des règles écrites en données (`catalogue/programmes/categories.toml`) : des mots cherchés, en mots entiers et sans tenir compte de la casse, dans le nom, l'éditeur et l'identifiant (clé du registre, paquet du Store, identifiant winget, exécutable lancé). La première règle qui répond l'emporte ; un programme d'un lanceur de jeux est un jeu ; sinon « Autre ».
- [x] Seize catégories : Pilote et matériel, Composant de Windows, Navigateur, Vidéo, Musique et son, Photo et dessin, 3D et plans, Bureautique, Communication, Jeux, Développement, IA, Sécurité, Stockage en ligne, Utilitaire, Autre.
- [x] La vignette de 32 px devant chaque programme, logiciel et entrée de démarrage porte l'icône lue dans Windows quand le cœur l'a (spec 018), sinon l'icône de sa catégorie (trait Lucide, teinte de la marque adoucie, la même pour toutes : la couleur ne distingue pas les catégories). Elle est décorative ; dans Programmes, le nom de la catégorie ouvre la ligne de détails (« Vidéo · VideoLAN · 3.0.20 · … »).
- [x] La carte « Mises à jour » du Bilan aligne les vignettes des logiciels à mettre à jour (six au plus, puis « +N »).
- [x] ~~Les icônes lues dans Windows sont retirées.~~ Rétablies le même jour à votre demande : la catégorie remplace l'initiale, pas l'icône.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une catégorie fausse par un mot pris dans un autre (« edge » dans « knowledge ») | Tests du cœur : mots entiers, exemples connus par catégorie, ordre des règles (« Microsoft Edge WebView2 Runtime » : Composant de Windows, pas Navigateur) |
| Une règle mal écrite qui passe inaperçue | Test du cœur : le fichier se lit, chaque catégorie existe, aucun mot vide ni en double |
| La couleur seule porteuse d'information | Une seule teinte ; nom de la catégorie écrit dans Programmes ; axe-core sans violation |
| Une liste de vos logiciels dans le dépôt public | Les règles ne citent que des logiciels connus du grand public ; le faux cœur garde ses programmes d'exemple |
| Un débordement | Playwright à 320, 390, 820 et 1440 px, clair et sombre |

## Vérification

1. Cœur : catégories des exemples connus, mots entiers, ordre, lanceurs de jeux, « Autre » par défaut ; lecture du fichier de règles.
2. Service : la catégorie arrive dans les vues des programmes, des logiciels et du démarrage.
3. Vitest : icône et nom de chaque catégorie.
4. Playwright : une vignette par ligne dans Programmes, Mises à jour et Démarrage, à l'icône de catégorie sans icône de Windows (faux cœur par défaut et `?scenario=icones-muettes`), à l'image sinon (`?scenario=icones`) ; nom de la catégorie dans Programmes ; pile du Bilan ; axe-core ; 4 largeurs, 2 thèmes.

## Hors périmètre

- Deviner la catégorie d'un programme inconnu par une IA ou un service en ligne (ADR 0006) : il reste « Autre ».
- Une couleur par catégorie : un arc-en-ciel sans légende.
- Filtrer ou trier Programmes par catégorie : possible plus tard, sur demande.
