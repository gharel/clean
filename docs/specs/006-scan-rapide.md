# 006 : « Scan rapide » par la MFT, droits au clic

- Statut : codée le 4 décembre 2026 (version 0.2.0)
- Étape : 2 (docs/PLAN.md § 6), seconde moitié

## Contexte

Le parcours sans droits de la 005 bute sur le coût d'ouverture de chaque dossier par Windows, de l'ordre de 90 µs, antivirus compris. La seule façon d'atteindre la vitesse de WizTree est de lire directement la table des fichiers de NTFS (MFT). Cela demande les droits administrateur, que Clean ne demande qu'au clic (ADR 0003). Cette spec tranche la forme de l'élévation, lit la MFT et produit **le même arbre compact** que la 005. L'écran « Tout le disque » reste inchangé, seule la vitesse change.

## Critères d'acceptation

### Forme de l'élévation (ADR 0005, écrit au début de la spec)

- [x] Clean ne demande jamais à tourner tout entier en administrateur. Un **petit processus d'aide élevé** lit la MFT et renvoie l'arbre. Il est lancé par l'invite UAC de Windows (`ShellExecuteExW`, verbe `runas`) au clic sur « Scan rapide ». Il fait un seul scan, puis s'arrête.
- [x] L'aide est le même exécutable (`clean-app.exe`), lancé avec un seul argument d'entrée (`--mft C:`) plus le nom du canal de réponse. Il n'y a pas de second fichier à installer.
- [x] L'arbre revient par un tube nommé au nom aléatoire. Ses droits sont limités à l'utilisateur courant et il n'accepte qu'un seul client. Le processus principal vérifie que l'autre bout du tube est bien le processus qu'il a lancé, par son identifiant.
- [x] L'ADR compare cette forme aux deux autres (relancer toute l'appli élevée, ou un service Windows) et note les mesures qui ont décidé.

### Lecture de la MFT

- [x] L'aide ouvre le volume (`\\.\C:`) **en lecture seule**, lit les plages de `$MFT` (`FSCTL_GET_NTFS_VOLUME_DATA`, puis la liste des extents de `$MFT`) par gros blocs, et analyse les enregistrements de fichier.
- [x] L'analyseur est en Rust sûr, sur des tranches d'octets, hors de `win/`. Il applique les corrections de secteur (fixups), suit les listes d'attributs (`$ATTRIBUTE_LIST`) des fichiers fragmentés et ignore les enregistrements libres ou invalides sans s'arrêter.
- [x] Les tailles suivent les mêmes règles que la 005 :
  - taille sur le disque : la taille allouée de tous les flux `$DATA`, ou la taille compressée pour un fichier compressé ou creux ;
  - un fichier à plusieurs liens physiques compté une seule fois ;
  - les fichiers « en ligne seulement » comptent zéro ;
  - les points d'analyse sont montrés comme tels, sans être suivis ;
  - les métadonnées NTFS (`$MFT`, `$LogFile`…) forment une entrée « Système de fichiers » (« Métadonnées de NTFS » depuis la spec 025).
- [ ] Vitesse : **moins de 5 s pour un million de fichiers** sur ce PC, de la réponse à l'invite UAC jusqu'à l'arbre affiché. Mémoire : moins de 250 Mo pour deux millions de fichiers, dans chacun des deux processus.
- [x] Progression au moins 4 fois par seconde : la part de la MFT lue, et le nombre de fichiers vus.
- [x] Annulable : le processus principal ferme le tube et l'aide s'arrête d'elle-même dans la seconde.

### Écran et ligne de commande

- [x] « Tout le disque » propose **« Scan rapide »** avec l'icône du bouclier. Le texte dit : « Windows vous demandera l'autorisation. Clean ne fera que lire le disque. »
- [x] Si l'invite est refusée, rien ne se passe, en silence : le scan standard reste affiché et le bouton reste disponible. Si le volume n'est pas en NTFS (ReFS, FAT), le bouton est désactivé avec sa raison.
- [x] Le résultat d'un scan rapide est daté et marqué « rapide ». Il remplace l'arbre du scan standard pour la session.
- [x] `clean disque C: --rapide` fait la même chose depuis un terminal déjà en administrateur. Sans droits, la commande le dit et suggère le scan standard.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| L'aide écrit sur le disque ou sur le volume | Le seul appel d'ouverture du volume demande `GENERIC_READ` (test qui lit le code de `win/`). Aucun appel d'écriture ni de déplacement n'est atteignable depuis le chemin `--mft` (test qui lit le code). L'empreinte d'un bac à sable est identique avant et après un scan rapide (intégration continue, en administrateur). |
| L'aide élevée obéit à autre chose qu'une lettre de volume | Tout argument autre que `--mft X:` et un nom de canal valide est refusé avant toute ouverture : chemins, `\\?\`, volumes réseau, `subst` et lettres absentes (tests unitaires de l'analyse des arguments). |
| Un autre programme lit l'arbre ou se fait passer pour l'aide | Les droits du tube réservent l'accès à l'utilisateur courant. Le principal vérifie l'identifiant du processus client, et un client inattendu est rejeté (test). |
| Un enregistrement corrompu fait planter l'aide ou fausse les totaux sans le dire | Test à données aléatoires (`proptest`) sur l'analyseur : jamais de panique, jamais d'indice hors bornes. Les enregistrements rejetés sont comptés et annoncés. |
| La fenêtre déclenche une élévation sur un chemin de son choix | La commande Tauri prend une lettre tirée de la liste des volumes que renvoie le cœur, jamais un chemin (même test qui lit le code que la 002). |
| Clean reste élevé après le scan | L'aide s'arrête après un scan, une annulation ou 2 minutes sans lecteur au bout du tube (test). |

## Vérification

1. **Analyseur** :
   - tests sur des enregistrements MFT de référence, générés sur un volume de test sans aucune donnée personnelle : fichier résident, non résident, fragmenté avec liste d'attributs, compressé, creux, liens physiques, flux nommés, jonction, fichier en ligne seulement ;
   - test à données aléatoires.
2. **Égalité des deux scans** : dans l'intégration continue, qui tourne en administrateur, un disque virtuel VHDX de test est créé puis rempli par le bac à sable de la 005. Le scan standard et le scan MFT y produisent le même arbre, nœud par nœud, avec des tailles égales hors métadonnées NTFS.
3. **Banc** sur ce PC, avec vous pour accepter l'invite UAC :
   - temps et mémoire des deux processus ;
   - total comparé à WizTree (écart de moins de 1 %) et au scan standard.
4. **À la main** : invite refusée, invite acceptée, annulation pendant la lecture. On vérifie aussi que plus aucun processus Clean élevé ne reste dans le Gestionnaire des tâches.

## Hors périmètre

- Mise à jour continue par le journal USN (scan instantané à la deuxième ouverture) : plus tard, si le besoin se confirme.
- Le réglage « Scan rapide à chaque ouverture » : il viendra avec l'écran Réglages.
- Suppression depuis la carte, ReFS et autres systèmes de fichiers, lecture de la MFT d'autres disques que les disques fixes NTFS.

## Notes de livraison

Codée le 4 décembre 2026. Décision de forme : ADR 0005 (aide élevée d'un seul scan, même exécutable, tube réservé à l'utilisateur).

- **Analyseur** (`crates/clean-core/src/mft.rs`, Rust sûr) : corrections de secteur, attributs bornés un par un, plages de clusters, noms DOS ignorés, liens physiques, flux nommés, fichiers compressés ou creux (taille réellement allouée), points d'analyse. Les enregistrements d'extension (ceux d'une `$ATTRIBUTE_LIST`) sont rattachés à leur enregistrement de base par sa référence, dans n'importe quel ordre ; la `$ATTRIBUTE_LIST` de la MFT elle-même est suivie pour trouver toutes ses plages. Lecture par blocs de 8 Mo dans un fil, analyse dans un autre. L'arbre est bâti en largeur depuis la racine avec le même `Batisseur` que le parcours standard ; chaque dossier n'est déplié qu'une fois (pas de boucle possible), les métadonnées vont dans « Système de fichiers ».
- **Aide élevée** (`crates/clean-core/src/eleve.rs`, appels Windows dans `win/eleve.rs` et `win/volume.rs`) : arguments vérifiés avant toute ouverture, volume ouvert avec `GENERIC_READ` seulement, avancée cinq fois par seconde, arbre envoyé puis arrêt ; annulation par fermeture du tube ; chien de garde de deux minutes. Le principal vérifie le PID du client et relit l'arbre en vérifiant toutes ses bornes.
- **Application** : bouton « Scan rapide » (bouclier) à côté de « Analyser », texte « Windows vous demandera l'autorisation. Clean ne fera que lire le disque. » ; invite refusée : rien ne change, en silence ; volume non NTFS : bouton désactivé avec la raison. Résultat marqué « par le scan rapide, à HH:MM », qui remplace l'arbre de la session. Commande Tauri `scan_rapide(volume)`, volume revérifié par le cœur.
- **Ligne de commande** : `clean disque C: --rapide` dans un terminal administrateur ; sans droits, la commande le dit et propose l'analyse standard.
- **Tests** : analyseur sur enregistrements fabriqués (résident, non résident, compressé, creux, flux nommé, extension, lien physique, jonction, lien symbolique, en ligne seulement, supprimé, orphelin, corrompu) ; données aléatoires (`proptest`, 3 000 enregistrements au hasard et 3 000 abîmés, volumes au hasard) : jamais de panique, sommes justes ; arbre reçu abîmé octet par octet : refusé ou cohérent ; arguments de l'aide ; client du tube inattendu rejeté ; code de l'aide lu (une seule ouverture du volume, en lecture ; aucun appel d'écriture ni de corbeille) ; aide lancée pour de vrai sans invite (sans droits : refus dit par le tube) ; Playwright (scan rapide, invite refusée, volume non NTFS).
- **Égalité des deux scans** : dans l'intégration continue (administrateur), un VHDX de 1 Go formaté en NTFS (`diskpart`) reçoit un bac à sable (2 000 fichiers, liens physiques, 200 noms pour forcer une liste d'attributs, compressé, creux, jonction, lien symbolique, Unicode) ; scan standard et MFT comparés nœud par nœud, empreinte du bac identique avant et après.

Vérifié dans l'intégration continue (4 décembre 2026) : égalité nœud par nœud des deux scans sur le VHDX ; lecture complète de la MFT du disque C: de la machine ; l'aide lancée pour de vrai renvoie l'arbre du VHDX par le tube. Sur ces machines, aucun indicateur du jeton ne dit « administrateur » alors que le volume s'ouvre : le scan rapide se décide donc en ouvrant le volume (`peut_lire_la_mft`), pas d'après le jeton. Vérifié sur ce PC (sans droits) : toute la chaîne jusqu'au refus des droits par le tube. Pas vérifié sur ce PC : la lecture réelle de la MFT, sa vitesse et sa mémoire (il faut accepter l'invite UAC) ; la comparaison avec WizTree.

Reste à faire avec l'utilisateur : le banc sur ce PC (temps de l'invite à l'arbre, mémoire des deux processus, total comparé à WizTree et au scan standard), l'invite refusée et acceptée, l'annulation pendant la lecture, et vérifier qu'aucun processus Clean élevé ne reste dans le Gestionnaire des tâches.
