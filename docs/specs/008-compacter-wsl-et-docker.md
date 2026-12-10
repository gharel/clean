# 008 : compacter les disques virtuels de WSL et Docker

- Statut : codée le 4 décembre 2026 (version 0.3.0)
- Étape : 3 (docs/PLAN.md § 6)

## Contexte

WSL 2 et Docker Desktop rangent leurs données dans un disque virtuel (`ext4.vhdx`, `docker_data.vhdx`). Ce disque grossit à chaque écriture et ne rétrécit jamais seul : supprimer 20 Go dans Linux ne rend rien à Windows. Sur ce PC, ces disques pèsent environ 11 Go chacun (mesure du 3 décembre 2026). Jusqu'ici, Clean les montre seulement à titre d'information. Cette spec les rend récupérables sans rien perdre : **compacter**, ce qui ne retire aucune donnée, et pour Docker **retirer ce qui ne sert plus**, ce qui est définitif.

## Critères d'acceptation

### Mesure

- [x] Le cœur trouve les disques virtuels :
  - pour WSL, ceux de chaque distribution, par le registre de l'utilisateur (`HKCU\…\Lxss\{id}\BasePath`) ;
  - pour Docker, celui de Docker Desktop, d'après ses réglages, avec repli sur l'emplacement par défaut.
- [x] Pour chaque disque, la ligne affiche la **taille du fichier**, qui est mesurée, et l'**espace utilisé à l'intérieur**. Ce dernier est lu dans la distribution (`df`) seulement si elle tourne déjà, sinon il est marqué « inconnu tant que la distribution est arrêtée ». La différence est présentée comme une **estimation** (« environ 8 Go récupérables »), jamais comme une mesure.
- [x] Les deux règles passent du niveau « information » à « à vérifier ».

### Compacter (aucune donnée retirée)

- [x] Si WSL le permet (version 2.0 ou plus), la méthode préférée est d'**activer le mode creux** sur la distribution (`wsl --manage <distribution> --set-sparse true`). Ensuite, `fstrim` lancé dans la distribution rend la place à Windows. Cela ne demande aucun droit et reste actif ensuite.
- [x] Sinon, Clean propose le **compactage classique** (`compact vdisk` de `diskpart`, en lecture seule après attachement). Il passe par l'aide élevée de la 006, avec un nouvel ordre `--compacter <identifiant>`. L'aide retrouve elle-même le chemin du disque à partir de l'identifiant : elle ne reçoit jamais de chemin.
- [x] L'aperçu dit tout :
  - ce qui va être arrêté (`wsl --shutdown` arrête **toutes** les distributions ; Docker Desktop doit être quitté), avec la liste des programmes Linux en cours quand on peut la lire ;
  - la durée probable ;
  - « aucune donnée n'est retirée ».
- [x] Clean n'arrête jamais rien sans ce clic. Si Docker Desktop tourne, Clean demande de le quitter : il ne le ferme jamais lui-même.
- [x] Le rapport donne la taille du fichier avant et après, mesurée. Le journal garde une ligne « compacté », distincte des mises à la corbeille.

### Docker : retirer ce qui ne sert plus (définitif)

- [x] Si Docker répond, l'aperçu reprend `docker system df` : images inutilisées, conteneurs arrêtés, cache de construction.
- [x] Clean lance seulement `docker system prune` (sans `--all` et **sans `--volumes`**) et `docker builder prune`. L'aperçu les marque **« Définitif »** (ADR 0002). Les volumes, qui contiennent des données, n'en font jamais partie.
- [x] La place ne revient à Windows qu'après un compactage. Le rapport le dit et propose de compacter ensuite.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Un disque virtuel compacté pendant qu'il est utilisé | Ouverture exclusive du fichier tentée juste avant : en cas d'échec, refus avec le nom du programme qui le tient. Testé avec un VHDX attaché dans l'intégration continue |
| L'aide élevée compacte un fichier de son choix | `--compacter` ne prend qu'un identifiant de distribution ou `docker`. Le chemin est relu dans le registre ou les réglages de Docker et doit finir par `.vhdx` sous `%LOCALAPPDATA%` ou dans le dossier de la distribution. Sinon refus (tests sur les arguments) |
| Un volume Docker supprimé | Aucune ligne de commande construite par Clean ne contient `--volumes` ni `volume rm`. Un test lit le code et vérifie les arguments |
| WSL ou Docker arrêté sans accord | `wsl --shutdown` n'est appelé qu'après la validation d'un aperçu qui l'annonce (test du service : préparer n'arrête rien) |
| Un disque abîmé par une coupure pendant le compactage | `compact vdisk` ne touche que l'espace libre. L'aperçu conseille de brancher un PC portable sur secteur. Le compactage n'est jamais lancé deux fois de suite sur le même disque |

## Vérification

1. Intégration continue (en administrateur) : création d'un VHDX de test, écriture puis suppression de fichiers, compactage par l'aide, puis taille avant et après. Les empreintes des fichiers restés dans le VHDX sont identiques.
2. Tests du service : aperçu, refus si le fichier est ouvert, arguments de l'aide, commandes Docker construites.
3. **Sur ce PC, avec vous** : compactage du disque WSL, puis vérification que la distribution démarre et que ses fichiers sont là. Retrait Docker si Docker Desktop est installé et que vous le voulez.

## Hors périmètre

- Compacter les disques de Hyper-V, VirtualBox ou VMware.
- Déplacer un disque virtuel sur un autre lecteur (`wsl --manage --move`) : plus tard, si le besoin se confirme.
- Supprimer une distribution WSL (`wsl --unregister`) : jamais depuis Clean, car c'est définitif et cela contient des données.

## Notes de livraison

Codée le 4 décembre 2026.

- **Trouver** : `crates/clean-core/src/virtuels.rs` lit `HKCU\…\Lxss` (nom, `BasePath` sans `\\?\`, `VhdFileName`, un simple nom en `.vhdx`), écarte les distributions de Docker Desktop, et cherche le disque de Docker dans `customWslDistroDir` (`settings-store.json` ou `settings.json`), puis dans `%LOCALAPPDATA%\Docker\wsl\disk\docker_data.vhdx` et `…\data\ext4.vhdx`, puis dans l'ancienne distribution `docker-desktop-data`. Sur ce PC (lecture seule) : Ubuntu 12,3 Go et Docker Desktop 11,9 Go trouvés.
- **Catalogue** : nouvelle méthode `compacter`, seulement avec `source = "wsl"` ou `"docker"` et au niveau « à vérifier » (validation). Ces règles n'ont pas de case : elles ne passent jamais par la corbeille, ni dans la fenêtre ni en ligne de commande (`clean vider wsl` refuse). L'aperçu du cœur refuse aussi ces emplacements (`Refus::Compacter`).
- **Mesure** : taille occupée du fichier (un disque creux occupe moins que sa longueur). L'espace utilisé n'est lu (`df -B1 --output=used /`) que si `wsl --list --running` montre la distribution ; pour Docker, `docker system df` seulement si Docker Desktop tourne. L'écart est affiché « environ N récupérables (estimation) ».
- **Compacter** : aperçu à usage unique, dix minutes. Mode creux (`wsl --manage <d> --set-sparse true`, jamais `--allow-unsafe`) puis `fstrim -av` si WSL 2 ou plus ; sinon, ou si WSL refuse le mode creux (c'est le cas des versions récentes, qui le désactivent par prudence), `fstrim` puis compactage classique par l'aide élevée `clean-app.exe --compacter <wsl:{GUID}|docker> --canal …`. L'aide relit le chemin dans le registre ou les réglages de Docker, tente une ouverture exclusive (refus nommant le programme par le Gestionnaire de redémarrage), puis attache le VHDX en lecture seule et sans lettre, le compacte (`CompactVirtualDisk`) et le détache. Une fois lancé, le compactage va jusqu'au bout même si la fenêtre se ferme.
- **Garde-fous** : préparer n'arrête rien (test du service avec de faux outils) ; Docker Desktop ouvert bloque et rien ne s'arrête ; jamais deux fois de suite (journal plus récent que la dernière écriture du disque) ; aucune commande ne contient `--volumes`, `volume rm`, `--all`, `--allow-unsafe` ni `--unregister` (test qui lit le code).
- **Docker** : `docker system prune --force` puis `docker builder prune --force`, marqués « Définitif » ; le rapport dit que la place ne revient à Windows qu'après un compactage et propose « Compacter Docker Desktop… ».
- **Journal** : lignes `compacte` (avant, après) et `definitif` (Docker), affichées à part des mises à la corbeille.
- **Vérifié dans l'intégration continue** (`CLEAN_ESSAI_COMPACTER=1`) : un VHDX NTFS extensible de 1 Go créé par diskpart, rempli en alternance de 14 fichiers de 64 Mo à jeter et 14 fichiers de 1 Mo gardés, les premiers supprimés, une distribution factice ajoutée au registre ; l'aide refuse pendant que le disque est attaché, puis le compacte ; le fichier perd plus de 150 Mo et les fichiers gardés sont identiques octet pour octet. L'alternance compte : des blocs libérés seulement en fin de disque sont déjà rendus par Windows au TRIM, et le compactage n'a alors plus rien à gagner.
- **Non vérifié sur ce PC** (rien n'y a été arrêté ni compacté) : le compactage du disque WSL, avec l'utilisateur.
