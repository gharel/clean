# 010 : programmes installés et désinstallation

- Statut : proposée le 4 décembre 2026, révisée après la relecture du même jour, codée le même jour ; reste la vérification à la main avec l'utilisateur
- Étape : 4 (docs/PLAN.md § 6), entretien du PC

## Contexte

Un programme oublié prend souvent plus de place que n'importe quel cache, et ses restes survivent à la désinstallation dans `AppData`. Les Paramètres de Windows listent les programmes, mais n'en mesurent pas la taille (ils affichent celle que l'éditeur déclare, souvent absente ou fausse) et ne montrent rien de ce qui reste après. Sur ce PC, le registre déclare 98 programmes visibles, et le Store 89 paquets de l'utilisateur (mesure du 4 décembre 2026).

Cette spec ajoute l'écran « Programmes » : la liste mesurée, la désinstallation par le programme officiel de l'éditeur (ADR 0007), puis les restes, à la corbeille.

## Critères d'acceptation

### Liste

- [ ] Le cœur lit les programmes déclarés dans les trois clés `Uninstall` (`HKLM`, `HKLM\…\WOW6432Node`, `HKCU`), valeurs `REG_EXPAND_SZ` développées, sans limite de longueur.
- [ ] Il lit aussi les applis du Store de l'utilisateur (`PackageManager.FindPackagesByUserSecurityIdWithPackageTypes`, paquets principaux), sans les paquets système, les infrastructures et les ressources.
- [ ] Il écarte ce que les Paramètres de Windows écartent : pas de `DisplayName`, `SystemComponent = 1`, `ParentKeyName` présent (mise à jour d'un autre programme), `ReleaseType` de correctif.
- [ ] Une même entrée vue dans deux clés n'apparaît qu'une fois, **seulement si son nom, sa version et sa commande de désinstallation sont identiques** : une clé de `HKCU`, que tout programme peut écrire sans droits, ne masque jamais celle de `HKLM`.
- [ ] Chaque ligne affiche le nom, l'éditeur, la version, la date d'installation (`InstallDate`, sinon la date de la clé, marquée « environ »), la portée (« pour vous » ou « tous les utilisateurs ») et la taille.
- [ ] **La taille est mesurée** :
  - celle du dossier `InstallLocation` quand il existe (mesure rapide, au fil de l'eau ; la liste s'affiche d'abord sans tailles) ;
  - pour une appli du Store, son dossier de données `%LOCALAPPDATA%\Packages\<famille>` seulement (les fichiers de `WindowsApps` sont partagés entre utilisateurs) ;
  - sinon, la taille déclarée par l'éditeur (`EstimatedSize`), **en gris, avec « selon l'éditeur »** ; sinon, rien.
  - Un `InstallLocation` trop large (racine d'un disque, `Program Files` lui-même, `AppData`, le profil) n'est pas mesuré. Deux programmes au même `InstallLocation`, ou l'un dans l'autre, ne sont pas additionnés dans les totaux.
- [ ] La liste se trie par taille (par défaut), par nom et par date ; un champ filtre par nom ou éditeur. Elle est virtualisée.
- [ ] Les jeux gérés par un lanceur (`UninstallString` en `steam://`, `com.epicgames.launcher://`…) sont marqués avec leur lanceur.

### Désinstaller

- [ ] « Désinstaller… » ouvre un aperçu :
  - le nom, la version, la taille ;
  - ce que Clean va lancer (« l'assistant de désinstallation de l'éditeur ») ;
  - les programmes de ce dossier qui tournent (« fermez-les avant ; Clean ne les ferme pas ») ;
  - pour une portée « tous les utilisateurs » : « Windows demandera sans doute les droits administrateur ».
- [ ] Le geste officiel est lancé au clic, **jamais en silence**, fenêtre visible :
  - paquet Windows Installer (`WindowsInstaller = 1` et clé au format `{GUID}`, ou `MsiExec /I{GUID}` dans la commande) : `%SystemRoot%\System32\msiexec.exe /x {GUID}` ;
  - sinon, l'`UninstallString` découpé en exécutable et arguments, puis lancé par `ShellExecuteExW`, pour que l'invite UAC de l'éditeur s'affiche s'il en demande une. Seuls des `.exe` sont acceptés ; sans guillemets, le **plus long** préfixe qui finit par `.exe` et existe, jamais un exécutable à la racine d'un disque ; un nom seul (`rundll32.exe`) n'est cherché que dans `System32`. Ce que Clean ne comprend pas renvoie aux Paramètres de Windows ;
  - jeu d'un lanceur : l'adresse du lanceur (`steam://uninstall/…`), qui ouvre sa propre désinstallation ;
  - appli du Store : `RemovePackageAsync` pour l'utilisateur courant, après un aperçu marqué **« Définitif : l'appli et ses données partent »**, complété par « elle se réinstalle depuis le Microsoft Store » seulement si elle en vient (signature `Store`).
- [ ] Clean suit la fin : il surveille la clé du programme. Beaucoup d'assistants (NSIS, Inno Setup) se recopient dans `%TEMP%` et rendent la main tout de suite, si bien que le processus lancé ne dit rien. La ligne affiche « En attente de l'assistant de désinstallation » avec un bouton « J'ai terminé ». La désinstallation est finie quand la clé a disparu ; si elle est toujours là après « J'ai terminé », la ligne dit « Le programme est toujours installé ».
- [ ] Un seul programme à la fois. Le journal note « désinstallé » avec le nom et la version. Le code 1605 de Windows Installer (« produit absent ») est traduit par « déjà désinstallé ».

### Restes

- [ ] Une fois la clé disparue, Clean cherche les restes dans `%APPDATA%`, `%LOCALAPPDATA%`, `%LOCALAPPDATA%\Programs`, et dans l'ancien `InstallLocation`. Jamais dans `LocalLow` ni dans les dossiers `~\.<nom>`.
- [ ] Un dossier est un reste si son nom est exactement le nom du programme (avec ou sans le numéro de version) ou `<éditeur>\<nom>`. **Jamais** :
  - le dossier de l'éditeur entier ;
  - un nom général (liste figée dans le code : `Common`, `Updater`, `Cache`, `Programs`, `Microsoft`, `Google`…) ou de moins de trois lettres ;
  - le nom d'un autre programme encore installé ou de son éditeur ;
  - un dossier qui contient l'`InstallLocation` d'un programme encore installé, ou un programme en cours ;
  - un dossier de synchronisation, de jeu ou de la liste des interdits (`%LOCALAPPDATA%\Programs` lui-même y est ajouté).
- [ ] Un dossier qui contient des données (bases `*.db` et `*.sqlite`, coffres `*.kdbx`, `wallet.dat`, `*.pst`, dossiers `Saved*`, `User Data`, `Profiles`) est marqué **« Contient vos données »** et n'est jamais coché d'office.
- [ ] Seul l'ancien `InstallLocation` exact, s'il est dans le profil (au moins un niveau sous `%LOCALAPPDATA%` ou `Programs`), est coché d'office ; les autres restes sont à cocher (« réglages ou données : utiles si vous réinstallez »).
- [ ] Les restes passent par l'aperçu de la 002 et la corbeille.
- [ ] Les restes dans `Program Files` et `ProgramData` sont montrés avec leur taille, en information : « Clean n'y touche pas ».
- [ ] Rien n'est cherché dans le registre, et l'écran le dit quand il n'y a pas de reste : « Rien trouvé dans vos dossiers. Clean ne cherche pas dans le registre : ce serait sans gain et risqué. »

### Programmes protégés

- [ ] Clean lui-même et le runtime WebView2 n'ont pas de bouton « Désinstaller » (Clean ne fonctionnerait plus) : la ligne renvoie aux Paramètres de Windows.
- [ ] Les composants partagés (Visual C++ redistribuables, runtimes .NET et Java, pilotes) gardent leur bouton, mais l'aperçu dit « D'autres programmes en ont sans doute besoin » et demande une case cochée.
- [ ] Une entrée avec `NoRemove = 1` n'a pas de bouton (« L'éditeur bloque la désinstallation »).
- [ ] Une appli du Store que Windows déclare non désinstallable, App Installer (qui fournit winget) et le Microsoft Store n'ont pas de bouton.

### Ligne de commande

- [ ] `clean programmes [--json]` liste les programmes avec leur taille (lecture seule, JSON avec `format: 1`).

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une désinstallation silencieuse ou sans clic | Le service refuse une désinstallation sans aperçu préparé ; `QuietUninstallString` n'est jamais lu (recherche dans le code) |
| Un `UninstallString` piégé lance autre chose que l'exécutable déclaré | Découpage testé : guillemets ou non, espaces, `C:\Program.exe` planté face au vrai chemin, `.bat` et `.msi` refusés, `MsiExec.exe /I{GUID}` (remplacé par `/x`), adresses de lanceur, chemin relatif ; jamais d'argument ni de `cmd /c` ajouté |
| Le dossier d'un éditeur entier, un dossier partagé ou des données proposés comme reste | Test sur arborescence factice : `Éditeur\Autre programme` présent, nom sans version qui désigne plusieurs versions, nom d'un autre programme, dossier avec une base de données |
| Un reste encore utilisé part à la corbeille | Test : dossier qui contient l'`InstallLocation` d'un autre programme, puis un programme en cours, jamais proposés |
| Un dossier de `Program Files` déplacé | Interdits vérifiés juste avant le déplacement (test de la 001, étendu aux restes) |
| L'interface reçoit des chemins ou des commandes | La fenêtre ne reçoit que des clés opaques ; test du service |
| Une écriture au registre ou une désinstallation réelle pendant `cargo test` | Les tests du cœur lisent des clés en mémoire. La désinstallation réelle (faux désinstallateur qui se relance depuis `%TEMP%` puis retire sa clé de HKCU) ne tourne qu'avec `CLEAN_ESSAI_DESINSTALLER=1`, dans l'intégration continue |

## Vérification

1. Tests du cœur : clés en mémoire, filtres, doublons de clés, découpage des commandes, restes sur arborescence factice. Lecture réelle du registre de ce PC en lecture seule.
2. Intégration continue : faux désinstallateur inscrit dans HKCU, listé, désinstallé par Clean, clé disparue, restes trouvés puis mis à la corbeille d'essai.
3. Playwright : écran Programmes (liste, tri, filtre, aperçu, attente de l'assistant, restes, programmes protégés), 4 largeurs, 2 thèmes, axe-core, clavier.
4. **Sur ce PC, avec vous** : désinstaller un petit programme de votre choix, vérifier les restes proposés, puis restaurer un reste depuis la corbeille.

## Hors périmètre

- Nettoyage du registre et des clés « orphelines » (ADR 0007).
- Désinstallation en lot ou silencieuse.
- Date de dernière utilisation : Windows ne l'expose pas de façon fiable sans droits (le Prefetch demande les droits administrateur).
- Fonctionnalités facultatives de Windows et applis fournies avec Windows.

## Relecture du 4 décembre 2026

Trois relecteurs indépendants (sûreté de Windows, produit, faisabilité) ont lu la première version. Retenu : dédoublonnage strict, plus long préfixe et `.exe` seuls, attente de l'assistant avec « J'ai terminé », restes resserrés (noms généraux, données, `Programs` protégé), applis du Store non désinstallables, tailles du Store limitées aux données, code 1605. Écarté : une file de désinstallations à la suite (on garde un programme à la fois, assistant visible).

## Notes de livraison

Codée le 4 décembre 2026 (version 0.4.0).

- **Cœur** : `crates/clean-core/src/programmes.rs`. Les trois clés `Uninstall` (HKLM 64 et 32 bits, HKCU) et les applis du Store ; découpage de la commande déclarée (`UninstallString`, jamais `QuietUninstallString`, refusée aussi par `scripts/verifier-publication.mjs`) ; lanceur de jeux (`steam://uninstall/…`) ouvert par le Shell ; protections (partie de Windows, nécessaire à Clean, partagé, bloqué par l'éditeur). Les restes du profil (Roaming, Local, Programs) peuvent aller à la corbeille ; ceux de Program Files et ProgramData sont montrés, jamais déplacés. Seul l'ancien `InstallLocation` exact est coché d'office.
- **Service et fenêtre** : `src-tauri/src/vue_programmes.rs` derrière le trait `Systeme` (`systeme.rs`), `src/programmes.ts`. La fenêtre n'envoie qu'un identifiant de programme et des clés opaques de restes ; Clean attend la fin de l'assistant, vérifie que le programme a disparu, puis propose les restes, qui passent par l'aperçu et la corbeille. Un refus (« aucune commande de désinstallation déclarée », « l'éditeur bloque la désinstallation ») propose d'ouvrir les Paramètres.
- **Ligne de commande** : `clean programmes [--json]`, lecture seule.
- **Vérifié** : tests du cœur (lecture des clés, découpage des commandes, protections, restes), service avec un faux système (`src-tauri/tests/entretien.rs`), Playwright (liste et protections, désinstallation avec restes envoyés en clés opaques, assistant annulé, programme partagé, Steam et Store). Dans l'intégration continue (`CLEAN_ESSAI_DESINSTALLER=1`, `crates/clean-core/tests/systeme_reel.rs`) : un faux programme inscrit dans HKCU est listé, désinstallé par sa vraie commande déclarée, disparaît, et ses deux restes vont dans une corbeille factice.
- **Lu sur ce PC** (lecture seule) : `clean programmes` liste les programmes sans erreur.
- **Non vérifié sur ce PC** (rien désinstallé) : une vraie désinstallation dans la fenêtre, l'assistant d'un éditeur, les restes d'un vrai programme.
