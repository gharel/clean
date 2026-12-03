# 009 : doublons, plus gros fichiers, rappel du disque plein, version 0.3

- Statut : validée le 4 décembre 2026
- Étape : 3 (docs/PLAN.md § 6), clôture

## Contexte

Il reste trois manques une fois « Tout le disque » en place :

- un même modèle d'IA de plusieurs Go est souvent présent en plusieurs copies (cache Hugging Face, LM Studio, ComfyUI, un dossier de projet), et aucun écran ne le montre ;
- les plus gros fichiers du disque se perdent dans la carte ;
- on ne pense à Clean qu'une fois le disque plein.

Cette spec ajoute les doublons, la liste des plus gros fichiers et un rappel facultatif. Elle publie aussi la ligne de commande avec la version 0.3.

## Critères d'acceptation

### Doublons

- [ ] Clean cherche les fichiers de **plus de 100 Mo** en double dans l'arbre de la 005 ou de la 006. Il les regroupe d'abord par taille, puis compare une empreinte du premier et du dernier Mo, puis une empreinte SHA-256 complète, calculée par Windows (CNG), sans nouvelle crate.
- [ ] Les blobs déjà nommés par leur empreinte, comme ceux de Hugging Face et d'Ollama, ne sont pas relus : leur nom fait foi, et c'est vérifié par un test sur arborescence factice.
- [ ] Un écran ou une section « Doublons » montre chaque groupe : la taille d'une copie, le nombre de copies, la place récupérable et l'emplacement de chaque copie avec sa règle du catalogue s'il y en a une. Les groupes sont triés par place récupérable.
- [ ] On coche les copies à retirer. Elles partent à la corbeille avec l'aperçu de la 002. La **copie qui se retélécharge seule**, celle d'un cache, est proposée en premier. Une copie dans un dossier de synchronisation ou de jeu n'est jamais proposée.
- [ ] La recherche est annulable et sa progression est affichée. Les empreintes calculées sont gardées dans `%LOCALAPPDATA%\Clean`, avec la taille et la date de chaque fichier pour les invalider, afin d'accélérer la recherche suivante.

### Plus gros fichiers

- [ ] La liste virtualisée des **100 plus gros fichiers** du disque entier vient de l'arbre de la 005 ou de la 006. Elle affiche le nom, le dossier, la taille, la date de modification et la règle du catalogue s'il y en a une, avec « Ouvrir dans l'Explorateur ».
- [ ] Il n'y a pas de suppression depuis cette liste. Un fichier couvert par le catalogue renvoie à sa ligne dans « Ce qui se vide ».

### Rappel quand le disque dépasse 90 %

- [ ] Le rappel est désactivé par défaut et se règle dans les Réglages de la 007.
- [ ] Une fois activé, Clean crée une **tâche planifiée de l'utilisateur**, sans droits. Elle lance `clean-app.exe --verifier` une fois par jour, et au plus une fois par jour.
- [ ] Sous 90 % d'occupation, la vérification se termine sans rien afficher. Au-delà, elle montre **une notification de Windows** (« C: est plein à 93 % : 41 Go peuvent se vider ») qui ouvre Clean au clic. Le chiffre vient de la dernière mesure enregistrée, avec sa date.
- [ ] Désactiver le rappel ou désinstaller Clean retire la tâche planifiée. Aucun processus ne reste en mémoire entre deux vérifications.

### Ligne de commande publiée et version 0.3

- [ ] `clean.exe` est joint à la Release, avec son empreinte. `clean --help` décrit chaque commande en français et le README a une section « Ligne de commande ».
- [ ] La ligne de commande gagne `clean doublons [--json]` et `clean gros [--nombre N] [--json]`. Leur sortie se lit dans un script : codes de sortie documentés et JSON stable, avec un numéro de format.
- [ ] Le `CHANGELOG.md` contient la 0.3 : compactage de la 008, doublons, plus gros fichiers, rappel, ligne de commande. Le tag `v0.3.0` passe par la chaîne de la 004.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| La dernière copie d'un fichier part à la corbeille | Le cœur refuse un aperçu qui retirerait toutes les copies d'un groupe, même si la fenêtre les a toutes cochées (test du service) |
| Deux fichiers différents pris pour des doublons | L'action exige l'empreinte complète. Test avec deux fichiers de même taille et mêmes premier et dernier Mo, mais un octet différent au milieu |
| Une copie dans Drive, OneDrive, Dropbox ou un jeu proposée au retrait | Test sur une arborescence factice : ces copies sont affichées mais n'ont pas de case à cocher |
| Le rappel tourne sans accord, reste après désinstallation ou demande des droits | La tâche n'est créée qu'à l'activation, au niveau de l'utilisateur. La désinstallation NSIS la retire. Tests d'intégration : création, retrait, aucune tâche après désinstallation |
| La recherche de doublons ralentit le PC sans fin | Lecture à faible priorité d'entrée-sortie, annulable. Le délai est mesuré et noté pour 100 Go de candidats |

## Vérification

1. Tests du cœur sur arborescences factices : groupes, empreintes, cache invalidé quand la taille ou la date d'un fichier change, copies protégées, dernière copie refusée.
2. Tests de la ligne de commande : sorties JSON figées, codes de sortie.
3. Playwright : écran Doublons et liste des plus gros fichiers (4 largeurs, 2 thèmes, axe-core, clavier).
4. **Sur ce PC, avec vous** :
   - recherche réelle des doublons, avec la durée et la place trouvée notées et anonymisées ;
   - activation du rappel, puis notification forcée avec un seuil d'essai et retrait de la tâche planifiée.
5. Version : vérification de la 004 sur un Windows 11 propre.

## Hors périmètre

- Remplacer un doublon par un lien physique : deux applis pourraient se gêner si l'une modifie le fichier sur place. Ce n'est pas fait ici.
- Doublons de photos ou de documents (images semblables, versions) : ce n'est pas le but de Clean.
- winget et Microsoft Store : plus tard (spec 004).

## Notes de livraison

(à remplir)
