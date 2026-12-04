# 018 : icônes et repères visuels

- Statut : codée le 4 décembre 2026 ; les icônes lues dans Windows, retirées un temps par la spec 019, sont **rétablies** : l'icône de catégorie (spec 019) remplace l'initiale quand Windows n'en donne pas. À votre demande (« ajoute des icônes et autres éléments graphiques pour les comparaisons de logiciels et les versions pas à jour : le but est d'avoir un logiciel graphique et joli »)
- Étape : 4 (docs/PLAN.md § 6), après la 0.4.1
- Contexte : spec 017 (visuels), ADR 0006 (Clean n'envoie rien), ADR 0007 (la fenêtre n'envoie que des identifiants), ADR 0008 (icônes lues dans Windows)

## Contexte

Après la 017, les listes restent des colonnes de texte. Programmes, Mises à jour et Démarrage alignent des noms sans visage ; un passage de version comme « 14.40.33810.0 → 14.42.34433.0 » ne dit pas d'un coup d'œil ce qui change ; les badges d'état ne se distinguent que par leur couleur et leurs mots. Les gestionnaires de programmes de Windows et les logiciels d'entretien montrent l'icône de chaque programme : c'est ce qui rend une liste lisible et agréable.

Cette spec ajoute des **icônes réelles lues dans Windows**, un **repère sur la partie de la version qui change** et des **icônes d'état**. Comme la 017 : aucune note, aucun chiffre inventé, et la couleur ne porte jamais seule une information.

## Critères d'acceptation

### Icônes des programmes (cœur, ADR 0008)

- [x] Le cœur lit l'icône de chaque programme dans Windows : la valeur `DisplayIcon` de sa clé de désinstallation pour un programme classique, le logo du paquet pour une appli du Store, l'exécutable lancé pour une entrée de démarrage (rien pour un hôte de Windows comme `rundll32` ou un interpréteur de scripts, dont l'icône serait la même pour dix entrées). Un logiciel proposé par winget prend l'icône du programme installé de même nom (même début quand winget l'a tronqué, même version quand plusieurs portent ce nom).
- [x] L'icône d'un programme de désinstallation (`unins000.exe`, `uninstall*.exe`) n'est pas prise : elle est la même pour tous ; l'initiale dit plus.
- [x] Extraction par `SHDefExtractIconW` (lecture des ressources du fichier, sans gestionnaire d'icônes tiers ni code de l'éditeur lancé), à 64 px, convertie en PNG par le cœur. Le logo d'une appli du Store est demandé à Windows (`AppListEntry.DisplayInfo.GetLogo`), 256 Ko au plus.
- [x] Seulement des fichiers locaux : forme `X:\…` exacte (jamais `\\serveur\…`, `\\?\…`, `\\.\…` ni `C:x`), sans `..`, sans flux NTFS, sans point ni espace final, extension `.exe`, `.dll` ou `.ico` (1 Mo au plus pour un `.ico`), sur un disque fixe, sans lien ni jonction sur le chemin. Rien d'autre n'est ouvert, et rien ne sort du PC.
- [x] La fenêtre ne demande que des clés opaques (`programme:<id>`, `logiciel:<id>`, `demarrage:<id>`), par lots de 64 au plus ; le cœur retrouve lui-même la source dans sa dernière liste. Une clé inconnue ne rend rien.
- [x] Les icônes arrivent après la liste et ne la retardent jamais, demandées quand la vignette approche de l'écran ; elles restent en mémoire pour la session (cœur et fenêtre), sans fichier écrit. Le cache du cœur tient compte de la date du fichier : un programme mis à jour reprend sa nouvelle icône.

### Vignettes (interface)

- [x] Une vignette carrée de 32 px devant chaque programme (Programmes), chaque logiciel (Mises à jour) et chaque entrée de démarrage : l'icône réelle sur une tuile claire (lisible dans les deux thèmes) quand le cœur l'a, sinon l'icône de la catégorie du programme (spec 019, à la place de l'initiale d'abord prévue). Vignette décorative (`aria-hidden`) : le nom est écrit à côté.
- [x] Chaque pilote a une vignette à l'icône de sa classe (affichage, son, réseau, Bluetooth, micrologiciel, caméra, imprimante, stockage, clavier, souris, batterie, USB, extension ; sinon une puce), de même forme.
- [x] Bilan, carte « Mises à jour » : après une recherche, une rangée des vignettes des logiciels à mettre à jour (six au plus, puis « +N »), nommée pour les lecteurs d'écran (« 6 logiciels à mettre à jour »).

### Versions en retard

- [x] Le passage de version surligne la partie qui change : à partir du premier nombre qui diffère, la nouvelle version porte un fond de la marque adoucie. « 24.07 → 24.08 » surligne « 08 ». Les nombres se comparent comme des nombres (« 08 » vaut « 8 »), une partie absente vaut 0 ; rien n'est surligné quand une des versions ne commence pas par un chiffre. Le texte lu par un lecteur d'écran ne change pas (« 24.07 vers 24.08 »).
- [x] Les pilotes comparés ont, en tête de liste, une rangée de chiffres avec icône (« 2 plus récents que les vôtres », « 1 de même date », « 1 plus ancien ») ; le badge de chaque pilote porte la même icône (flèche vers le haut, égal, flèche vers le bas, point d'interrogation).

### Badges, titres et états vides

- [x] Chaque badge d'état porte une icône à côté de ses mots : programme ouvert, à cocher vous-même, nécessaire à Clean, fait partie de Windows, partagé par d'autres programmes, bloqué par l'éditeur, réactivé tout seul, programme introuvable.
- [x] Les titres des cartes de Mises à jour (Logiciels, Pilotes), des trois groupes du Démarrage, du Journal (Corbeille, Historique) et du Bilan prennent une icône dans une tuile, comme les familles du Nettoyage.
- [x] Un état vide (« Tout est à jour pour winget. », aucun programme trouvé, aucun nettoyage) montre son icône dans un cercle doux, au lieu d'une ligne grise.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Clean ouvre un fichier sur le réseau pour une icône | Tests du cœur sur le filtre de chemins : `\\serveur\x.ico`, `\\?\UNC\…`, `\\.\…`, `C:x`, `..`, flux NTFS, point final, extension refusée, disque non fixe, lien sur le chemin |
| Du code tiers lancé pour une icône | `SHDefExtractIconW` seulement (ni `SHGetFileInfo`, ni `IExtractIcon`), réponse `S_OK` exigée ; relu dans `clean-core/src/win/icone.rs` |
| Une fuite d'objets GDI | Test Windows en lecture seule : cent extractions de l'icône du Bloc-notes, compte d'objets GDI inchangé |
| La fenêtre fait lire un chemin de son choix | La commande ne prend que des clés ; test du service : une clé qui contient un chemin, ou inconnue, ne rend rien ; lots plafonnés à 64 |
| Une liste ralentie par les icônes | Playwright (`?scenario=icones-muettes`) : la liste s'affiche avec ses icônes de catégorie quand le cœur ne répond jamais |
| Un écart de version inventé | Vitest sur l'écart : identiques, zéros en tête, longueurs différentes, versions non comparables |
| La couleur seule porteuse d'information | Vignettes décoratives à côté du nom ; badges avec mot et icône ; axe-core sans violation |
| Le logo d'une marque dans le dépôt public | Le faux cœur ne rend aucune icône par défaut (les captures montrent les icônes de catégorie) ; `?scenario=icones` rend des formes géométriques, jamais un logo |
| Un débordement | Playwright à 320, 390, 820 et 1440 px, clair et sombre |

## Vérification

1. Cœur : PNG valide et relu ; filtre de chemins ; lecture de `DisplayIcon` (`"C:\x.exe",0`, `%SystemRoot%\…`, index négatif, guillemets, désinstallateurs) ; correspondance d'un logiciel de winget avec le programme installé ; tests Windows en lecture seule : l'icône de `%SystemRoot%\System32\notepad.exe` est un PNG de 64 px non vide, sans fuite GDI ; logos des applis du Store.
2. Service : clés résolues depuis la dernière liste ; clé inconnue ou chemin refusés ; lots plafonnés.
3. Vitest : initiale, vignette, pile, écart de version, icône de classe de pilote, rangée de chiffres, badge.
4. Playwright : vignettes dans Programmes, Mises à jour, Démarrage, Pilotes et le Bilan ; chargement à l'approche de l'écran ; clés opaques seulement ; cœur muet ; partie surlignée ; rangée de chiffres ; badges et titres à icône ; axe-core ; 4 largeurs, 2 thèmes.
5. Captures relues à l'œil.

## Relecture avant le code

Une relecture critique a écarté deux idées de la proposition :

- **Le badge « Version majeure / mineure / Correctif »** : déduit du seul numéro, il ment pour les logiciels qui numérotent au calendrier ou montent le premier nombre chaque mois (un navigateur serait « Version majeure » douze fois par an). Seul reste le surlignage de la partie qui change, qui montre sans juger.
- **Les chiffres par ampleur en tête de la liste des logiciels**, pour la même raison.

Retenus de la relecture : 64 px plutôt que 48 (écrans à 150 %) ; la crate `png` plutôt qu'un encodeur maison ; `S_OK` exigé ; disque fixe et aucun lien sur le chemin ; le logo du Store demandé à Windows plutôt que cherché dans le dossier du paquet ; le cache qui suit la date du fichier ; pas d'icône de désinstallateur.

## Hors périmètre

- Télécharger une icône ou un logo sur Internet : jamais (ADR 0006).
- Une teinte par programme tirée de son nom : un arc-en-ciel sans signification ; les vignettes restent neutres.
- Des icônes pour les emplacements du Nettoyage (ils ont déjà l'icône de leur famille) ou dans la carte de l'espace disque.
- Écrire les icônes sur le disque pour les retrouver au prochain lancement.
