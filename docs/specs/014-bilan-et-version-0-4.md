# 014 : bilan, navigation et version 0.4

- Statut : proposée le 4 décembre 2026, révisée après la relecture du même jour, codée le même jour ; reste la vérification à la main avec l'utilisateur
- Étape : 4 (docs/PLAN.md § 6), clôture

## Contexte

Avec les specs 010 à 013, Clean passe de quatre écrans à huit. Il faut un point d'entrée qui résume l'état du PC en une page, avec une action principale, comme le « bilan de santé » des outils d'entretien du commerce, mais sans note sur 100 ni alarme inventée. Il faut aussi ranger la navigation et dire clairement, dans l'appli, ce que Clean refuse de faire.

## Critères d'acceptation

### Écran « Bilan »

- [ ] Le nouvel écran « Bilan » est le premier de la navigation et s'ouvre au lancement. Ses cartes se remplissent au fil de l'eau, dans cet ordre :
  1. **Disques** : pour chaque volume fixe, l'occupation (barre et pourcentage, mesurés) et le type (SSD ou disque dur). L'état vient de Windows (`MSFT_PhysicalDisk.HealthStatus`, lu par un script PowerShell constant, sans droits) :
     - sain : « Windows ne signale aucun problème. Cela ne remplace pas une sauvegarde. », sans couleur d'alerte ;
     - avertissement ou défaillant : la carte passe en alerte, « Sauvegardez vos fichiers dès maintenant », et renvoie à la page Stockage des Paramètres ;
     - inconnu : « État non communiqué par Windows ».
  2. **Ce qui se vide** : le total récupérable de la mesure rapide et le contenu de la corbeille, avec **le seul bouton principal de l'écran**, « Voir ce qui peut partir » (il ouvre « Ce qui se vide » avec les emplacements qui se recréent seuls déjà cochés).
  3. **Mises à jour** : « Pas encore cherchées » et le bouton « Chercher les mises à jour », qui lance la 012 et la 013 (ADR 0006 : au clic seulement). Après la recherche : le nombre de logiciels et de pilotes, et la date.
  4. **Démarrage** : le nombre de programmes lancés à l'ouverture de session et le nombre de désactivables (011).
  5. **Programmes** : le nombre de programmes installés, en une ligne (010).
- [ ] Sous les cartes : « Libéré avec Clean depuis le début : N Go », tiré du journal, et le lien « Ce que Clean ne fait pas, et pourquoi ».
- [ ] Le bilan ne contient **ni note globale ni pourcentage de « santé »**. Un chiffre affiché vient d'une mesure ou de Windows.
- [ ] Rien n'est cherché sur le réseau à l'ouverture : la carte Mises à jour reste « Pas encore cherchées » tant qu'on n'a pas cliqué.

### Écran « Mises à jour »

- [ ] Deux sections distinctes, « Logiciels » (012) et « Pilotes » (013), chacune avec sa recherche, son avancée et son annulation : un pilote ne se traite pas comme un logiciel.

### Navigation

- [ ] La barre latérale regroupe les écrans sous des intitulés de section : **Bilan** ; **Nettoyer** (Ce qui se vide, Tout le disque, Programmes) ; **Accélérer** (Démarrage) ; **Mettre à jour** (Mises à jour) ; puis Journal et corbeille, et Réglages. Huit écrans en tout.
- [ ] En fenêtre étroite, les onglets du bas sont **Bilan, À vider, Programmes, Mises à jour et Plus** ; « Plus » ouvre la liste des autres écrans (Tout le disque, Démarrage, Journal, Réglages). Tout reste accessible au clavier, avec une seule `h1` par écran.

### Confidentialité, dite juste

- [ ] Partout où Clean disait « Rien ne quitte ce PC » ou « Clean ne se connecte jamais à Internet » (barre latérale, À propos, README, page de présentation), le texte devient : « **Clean n'envoie rien.** Pour chercher des mises à jour, il demande à Windows (winget, Windows Update), qui se connecte à Internet, seulement quand vous cliquez. » (ADR 0006).

### Ce que Clean ne fait pas, dans l'appli

- [ ] Une section des Réglages, « Ce que Clean ne fait pas », reprise dans le README, la page de présentation et `docs/PLAN.md`, dit en une phrase simple ce que Clean refuse et pourquoi :
  - **nettoyer le registre** : « Cela ne rend pas le PC plus rapide et peut le casser. » ;
  - **« optimiser » la mémoire ou mettre les applis en veille** : « Windows gère déjà la mémoire ; ces outils promettent un gain qu'ils ne mesurent pas. » ;
  - **nettoyer le stockage en ligne** (Drive, OneDrive, Dropbox) : « Un fichier pas encore envoyé serait perdu. » Avec l'alternative : ce que chaque service occupe sur le disque est montré dans « Ce qui se vide », et pour OneDrive, le lien vers « Libérer de l'espace » (`ms-settings:storagesense`) ;
  - **pilotes de sources tierces et installation de pilotes** : « Seulement Windows Update, qui connaît votre matériel ; l'installation se fait dans Windows Update. » ;
  - **effacer l'historique et les cookies** : « Ce sont vos données personnelles, et vous seriez déconnecté de tous vos sites ; votre navigateur le fait mieux (Ctrl+Maj+Suppr). » ;
  - **effacement sécurisé et défragmentation** : « Inutiles sur un SSD ; Windows optimise déjà les disques durs. »

### Version 0.4

- [ ] `docs/PLAN.md` gagne l'étape 4 « Entretien du PC » (programmes, démarrage, mises à jour, bilan), la règle 7 modifiée par l'ADR 0006, et passe au vouvoiement partout.
- [ ] Le `CHANGELOG.md` contient la 0.4 ; le README décrit les nouveaux écrans et les nouvelles commandes (`clean programmes`, `clean demarrage`, `clean logiciels`, `clean pilotes`).
- [ ] La page de présentation présente les nouveaux écrans (captures prises sur le faux cœur anonymisé).
- [ ] Le contrôle de publication refuse aussi les features réseau de la crate `windows` et les appels d'arrêt du système.
- [ ] Le tag `v0.4.0` passe par la chaîne de la 004 ; la Release reste en brouillon.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une recherche réseau à l'ouverture du bilan | Test du service : l'ouverture ne lance ni winget ni l'agent Windows Update ; Playwright vérifie « Pas encore cherchées » au lancement |
| Une alarme sans fondement, ou une fausse assurance | Pas de note ; « Sain » n'est jamais écrit seul ; tests des états `HealthStatus` (sain, avertissement, défaillant, absent) |
| Un écran inaccessible en fenêtre étroite | Playwright : chaque écran atteint au clavier par les onglets ou « Plus » à 320 et 390 px |
| Une promesse de confidentialité fausse | Recherche dans `index.html`, le README et `site/` : plus aucune « Rien ne quitte ce PC » ni « ne se connecte jamais » |

## Vérification

1. Tests du cœur : lecture du JSON de l'état des disques (valeurs factices), total libéré tiré du journal.
2. Playwright : Bilan (chargement progressif, sans recherche réseau, après recherche, disque en alerte), navigation groupée et menu « Plus », section « Ce que Clean ne fait pas », 4 largeurs, 2 thèmes, axe-core, clavier ; toute la suite existante reste verte.
3. Version : chaîne de la 004 sur un Windows 11 propre.
4. **Sur ce PC, avec vous** : ouvrir Clean, lire le bilan, lancer « Chercher les mises à jour », comparer avec winget et Windows Update.

## Hors périmètre

- Note de santé globale, comparaison avec d'autres PC.
- Surveillance continue, notifications de mises à jour.
- Scinder en deux versions (0.4 sans réseau, 0.5 avec) : proposé par la relecture produit, écarté parce que les mises à jour restent au clic, en lecture seule pour les pilotes, et que la promesse de confidentialité est réécrite partout dans la même version.

## Relecture du 4 décembre 2026

Retenu : ordre des cartes et un seul bouton principal, « Programmes » en une ligne (pas de « trois plus gros » qui pousserait à désinstaller ce qui sert), « Libéré depuis le début », formulation de l'état des disques, deux sections dans Mises à jour, onglets du bas revus, promesse de confidentialité réécrite, refus visibles dans l'appli avec des phrases simples et des alternatives, vouvoiement du plan, contrôle de publication renforcé.

## Notes de livraison

Codée le 4 décembre 2026 (version 0.4.0).

- **Bilan** : `src-tauri/src/vue_bilan.rs`, `crates/clean-core/src/sante.rs`, `src/bilan.ts`. L'écran d'accueil lit la place libre, la dernière mesure, la corbeille et le journal sans attendre, puis l'état des disques (`MSFT_PhysicalDisk`, quelques secondes) ; aucune recherche réseau à l'ouverture. Rechargé après chaque action.
- **Écarts** : le total s'appelle « Retiré avec Clean depuis le début » (et non « Libéré ») : il compte ce qui est parti à la corbeille, le compactage et Docker, pas une place rendue au disque tant que la corbeille n'est pas vidée. La carte « Ce qui se vide » ajoute « dont N Go qui se recréent seuls », le chiffre de la barre latérale, pour que les deux se recoupent. Dans la barre latérale, faute de place, la phrase est raccourcie : « **Clean n'envoie rien.** Windows cherche les mises à jour sur Internet, quand vous cliquez. » ; la phrase entière reste dans Mises à jour, À propos, le README et la page de présentation.
- **Navigation** : sections Nettoyer, Accélérer, Mettre à jour dans la barre latérale ; cinq onglets et un menu « Plus » sur une fenêtre étroite.
- **Ce que Clean ne fait pas** : section des Réglages, reprise dans le README, `docs/PLAN.md` et la page de présentation.
- **Page de présentation** : sections « Entretenir le PC avec les outils de Windows » (le Bilan, Programmes, Démarrage, Mises à jour) et « Ce que Clean ne fait pas, et pourquoi », captures prises sur le faux cœur anonymisé ; plus aucun « Rien ne quitte ce PC » ni « ne se connecte jamais » dans `index.html`, le README et `site/`.
- **Vérifié** : `npm test`, Playwright (Bilan, navigation, « Plus », 4 largeurs, 2 thèmes, axe-core, clavier ; toute la suite), tests Rust, clippy, `cargo fmt`, contrôle de publication `reseau` (aucune fonction réseau de Windows, ni arrêt du PC, ni `QuietUninstallString`).
- **Version 0.4.0** : `Cargo.toml`, CHANGELOG ; tag `v0.4.0` et brouillon de Release par la chaîne de la 004.
