# 001 : mesurer et mettre à la corbeille sans rien casser

- Statut : livrée le 4 décembre 2026 (validée le 3 décembre 2026)
- Étape : 1 (docs/PLAN.md § 6), première moitié

## Contexte

Le lot 1 « Ce qui se vide » est découpé en deux specs pour que la partie dangereuse soit construite et éprouvée seule, avant toute interface :

- **001 (celle-ci)** : le cœur `clean-core` et la ligne de commande `clean-cli` : catalogue, mesure, aperçu, mise à la corbeille, journal. Aucune fenêtre.
- **002** : l'écran « Ce qui se vide » (Tauri), branché sur ce cœur déjà testé.

Tant que 001 n'est pas livrée, Clean ne peut rien déplacer.

## Critères d'acceptation

### Catalogue et mesure

- [x] Le catalogue est lu depuis `catalogue/*.toml` ; une règle invalide (champ manquant, niveau inconnu, chemin qui pointe dans un dossier de synchronisation ou interdit) fait échouer le chargement avec un message qui nomme le fichier.
- [x] Première série de règles : Hugging Face, uv, pip, npm, pnpm, Cargo, Temp, Claude Code (`Temp\claude`), navigateurs de Playwright, mises à jour NVIDIA, dossiers `target` et `node_modules` des projets ; chacune testée sur une arborescence factice.
- [x] `clean caches --json` mesure les emplacements du catalogue et donne pour chacun : taille sur le disque, nombre de fichiers, date de dernière modification, niveau, conséquence.
- [x] Taille sur le disque juste : fichier compressé NTFS et fichier creux comptés pour ce qu'ils occupent ; un fichier à deux liens physiques compté une fois ; un fichier « disponible en ligne seulement » compté zéro.
- [x] Sur ce PC, le total mesuré pour chaque emplacement est à moins de 1 % de la référence (PowerShell ou WizTree), en moins de 2 s pour tout le catalogue (écart accepté : 4,5 à 6 s sans droits, voir les notes de livraison).

### Aperçu puis corbeille

- [x] `clean vider <cible>` n'agit pas sans `--oui` : il affiche l'aperçu (liste exacte, total, programmes à fermer, place dans la corbeille) et s'arrête.
- [x] Avec `--oui`, ne part que ce que l'aperçu listait ; un fichier apparu entre l'aperçu et l'action reste en place.
- [x] Le déplacement passe par `IFileOperation` avec `FOFX_RECYCLEONDELETE` et `FOF_ALLOWUNDO`, **sans** `FOF_NOCONFIRMATION` sur un élément trop gros pour la corbeille : Windows ne doit jamais pouvoir le supprimer définitivement en silence.
- [x] Avant d'agir, Clean compare le total à la place libre de la corbeille du volume ; s'il ne tient pas, il refuse et dit de combien il faudrait l'agrandir.
- [x] Un volume sans corbeille (clé USB FAT32, lecteur réseau, lecteur `subst`) : refus, rien n'est touché.
- [x] Fichiers verrouillés : sautés, comptés, annoncés (« 312 Mo non retirés : fichiers en cours d'utilisation ») ; le reste part.
- [x] Le journal (`%LOCALAPPDATA%\Clean\journal.jsonl`) enregistre chaque action : date, cible, chemins, total, sautés ; il permet de retrouver les éléments dans la corbeille.

## Garde-fous

Chacun est prouvé par un test automatique ; aucun ne peut être désactivé par une option.

| Ne doit jamais arriver | Test |
|---|---|
| Une jonction ou un lien symbolique est traversé et son dossier cible vidé | Bac à sable avec, dans la cible, une jonction et un lien symbolique vers un dossier « précieux » ; empreinte SHA-256 de chaque fichier précieux avant et après : identiques |
| Un fichier lié physiquement hors de la cible disparaît | Lien physique entre la cible et un dossier précieux : le fichier précieux existe toujours, même contenu |
| Un dossier interdit est déplacé | Liste d'interdits essayée sous toutes ses formes : racine `C:\`, `C:\Windows`, `Program Files`, `ProgramData`, profil, Documents, Bureau, Images ; avec casse différente, barre finale, `..`, préfixe `\\?\`, nom court 8.3 (`C:\PROGRA~1`), jonction ou lecteur `subst` qui y mène : toujours refusé |
| La cible est remplacée par une jonction entre l'aperçu et l'action | Test qui fait l'échange entre les deux étapes : refus ; la vérification est refaite sur le chemin canonique juste avant chaque déplacement, poignée ouverte sans suivre les points d'analyse |
| Un dossier de synchronisation est touché | Règle de catalogue pointant dans `DriveFS`, `OneDrive` ou `Dropbox` : rejetée au chargement |
| Suppression définitive au lieu de la corbeille | Corbeille du volume de test réglée trop petite : refus avant l'action ; contrôle des drapeaux passés à `IFileOperation` |
| Le mode essai déplace quelque chose | Empreinte complète du bac à sable avant et après `clean vider` sans `--oui` : identiques |

Le chemin canonique et la liste d'interdits sont aussi testés par **propriétés** (`proptest`) : chemins générés au hasard, avec séparateurs, casse, `..` et préfixes mélangés ; aucun ne doit passer s'il désigne un interdit.

## Vérification

1. **Tests automatiques** (`cargo test --workspace`) : unitaires (catalogue, mesure, chemins, interdits), intégration en bac à sable (`%TEMP%\clean-essai-<uuid>`), avec toutes les situations piégées : jonction, lien symbolique, lien physique, fichier verrouillé, lecture seule, caché et système, chemin de plus de 260 caractères, noms Unicode (accents, idéogrammes, emoji), espaces et points en fin de nom.
2. **Double sécurité des tests** : le banc d'essai refuse de lancer un déplacement dont la cible n'est pas dans son bac à sable, même si le code testé le demande.
3. **Intégration continue** sur `windows-latest` : machine jetable, en administrateur (liens symboliques possibles), qui fait aussi un vrai passage par la corbeille et une restauration.
4. **Restauration** : après mise à la corbeille, restauration depuis la corbeille ; chaque fichier revient à son chemin, même empreinte.
5. **Vitesse** : `cargo bench` sur le catalogue (moins de 2 s) ; comparaison avec la référence du benchmark.
6. **Premier essai réel sur ce PC**, à la main et avec vous : une seule petite cible verte (cache npm, 3,2 Go), aperçu relu, mise à la corbeille, vérification dans la corbeille, restauration, puis nouveau passage et vidage de la corbeille. Rien de plus gros avant que ce cycle soit passé.

## Hors périmètre

- L'interface (spec 002), le scan du disque entier et la MFT (étape 2), le compactage WSL et Docker (étape 3).
- Les commandes officielles définitives (`pnpm store prune`, `docker system prune`) : pas dans 001.
- Les jeux : en information seulement dans 001.

## Notes de livraison

**Fait et vérifié le 3 décembre 2026** (59 tests, clippy sans avertissement, format vérifié) :

- Garde-fous : jonctions jamais traversées (y compris cachées dans un sous-dossier), lien physique vers un fichier précieux préservé, dossiers système refusés sous toutes leurs formes (casse, `/`, `..`, `\\?\`, nom court `PROGRA~1`, jonction, lecteur `subst`), échange par une jonction ou par un autre dossier entre l'aperçu et l'action, garde rappelée par Windows au dernier moment (`PreDeleteItem`), corbeille trop petite ou désactivée, mode essai : rien ne bouge. 2 000 déguisements de chemins protégés générés au hasard : tous refusés.
- **Un deuxième trou, trouvé par l'aperçu réel du cache npm et corrigé** : 18 programmes `node.exe` tournaient depuis `npm-cache\_npx` (outils lancés par npx, dont des serveurs MCP), sans que Clean le signale. Désormais l'aperçu repère tout programme dont l'exécutable ou la ligne de commande désigne un élément qui partirait, quel que soit son nom, et `--oui` refuse tant qu'il tourne (tests : exécutable copié dans la cible, script désigné par la ligne de commande). `_npx` a sa propre règle « À vérifier » (`npx`) ; la règle `npm` l'exclut.
- **Un vrai trou trouvé par les tests et corrigé** : sur ce PC, Documents et Bureau sont redirigés vers OneDrive ; les dossiers locaux `Documents`, `Desktop`… du profil n'étaient donc pas protégés. Ils le sont désormais par leur nom, en plus des dossiers connus de Windows.
- Vraie corbeille de Windows, sur ce PC : cycle complet (mise à la corbeille, emplacement `$R…` retrouvé, restauration à l'identique), fichier verrouillé sauté et annoncé, refus de la garde respecté. Aucun reste dans la corbeille après les essais.
- Mesure réelle de ce PC (`clean caches`, lecture seule) : 205,7 Go « se recrée seul » ou « à vérifier », cohérent avec le benchmark (206,5 Go) ; corbeille de C: lue à 48,2 Go, comme dans les réglages de Windows. Aperçu du cache npm : 3,6 Go en 6 éléments, rien déplacé.

**Écarts avec la spec :**

- **Vitesse : 4,5 à 6 s au lieu de 2 s** pour tout le catalogue (1,3 million de fichiers, 150 000 dossiers). Première version : 35 à 74 s, car chaque fichier était ouvert pour lire sa taille sur le disque et son nombre de liens physiques. Depuis : `clean caches` lit les tailles dans la liste de chaque dossier (`FileIdExtdDirectoryInfo`, aucun fichier ouvert, liens physiques internes comptés une fois par leur identifiant) et mesure les règles en parallèle ; un test prouve qu'elle donne les mêmes tailles que la mesure exacte (fichiers compressés, creux, en ligne, liés, chemins longs). La mesure exacte, qui seule sait ce qu'un vidage libérerait vraiment (liens physiques d'uv), reste celle de l'aperçu. Plancher constaté : l'ouverture d'un dossier coûte environ 90 µs de temps noyau (antivirus compris) et ne monte pas au-delà de 3 à 4 fils en parallèle ; ouvrir chaque dossier relativement à son parent (`NtOpenFile`) ne gagne rien. Moins de 2 s demandera la lecture de la MFT (étape 2, administrateur). En attendant, `clean caches` affiche chaque règle dès qu'elle est mesurée : 7 lignes sur 11 en moins de 1,5 s, les gros caches (npm, uv, `Temp\claude`) ensuite ; le total varie de 4,5 à 12 s selon la charge du PC. L'écran de la spec 002 montrera d'abord la dernière mesure, datée, pendant que la nouvelle tourne.
- **Mises à jour NVIDIA retirées de cette spec** : le dossier `ProgramData\NVIDIA Corporation\NVIDIA app\UpdateFramework` n'est modifiable qu'en administrateur ; il ira avec l'étape 2.
- **« Un fichier apparu entre l'aperçu et l'action reste en place »** vaut pour les entrées de premier niveau : un fichier créé *dans* un dossier listé part avec lui.
- Les liens symboliques ne peuvent pas être créés sur ce PC (ni mode développeur ni administrateur) : leurs tests tournent dans l'intégration continue. Le test « élément plus gros que la corbeille » modifie un réglage de la corbeille : il ne tourne que là aussi.

**Intégration continue (windows-latest, administrateur)** : tout passe, liens symboliques et corbeille réglée à 1 Mo compris. Constat en route : un élément confié directement à Windows alors qu'il dépasse la corbeille ouvre la fenêtre « Supprimer définitivement ? » (Windows demande, il ne détruit pas en silence) ; Clean refuse avant d'en arriver là, et le test vérifie ce refus.

**Premier vidage réel, fait avec l'utilisateur le 4 décembre 2026** (cache npm sans `_npx`, 926 Mo, 2 980 fichiers) : empreinte SHA-256 de chaque fichier relevée ; aperçu relu ; `clean vider npm --oui` : 5 éléments dans la corbeille, chacun avec son emplacement d'origine, `_npx` laissé en place ; restauration par la commande « Restaurer » de Windows : 2 980 fichiers revenus, empreintes identiques ; nouveau passage, puis corbeille vidée (elle ne contenait que ces 5 éléments).

**Écart de vitesse accepté par l'utilisateur le 4 décembre 2026** : 4,5 à 6 s sans droits ; moins de 2 s avec la lecture de la MFT (étape 2).
