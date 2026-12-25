# 011 : programmes lancés au démarrage

- Statut : proposée le 4 décembre 2026, révisée après la relecture du même jour, codée le même jour ; reste la vérification à la main avec l'utilisateur
- Étape : 4 (docs/PLAN.md § 6), entretien du PC

## Contexte

Chaque programme qui se lance à l'ouverture de session retarde le bureau et occupe de la mémoire toute la journée, souvent pour une icône dans la zone de notification. Sur ce PC, 16 entrées du registre, une du dossier Démarrage et 7 tâches planifiées (hors Microsoft) se lancent à l'ouverture de session (mesure du 4 décembre 2026). Le Gestionnaire des tâches en montre une partie, sans dire lesquelles on peut couper sans risque.

Cette spec ajoute l'écran « Démarrage » : la liste du Gestionnaire des tâches plus les tâches planifiées, un conseil par entrée, et la désactivation réversible des entrées de l'utilisateur (ADR 0007).

## Critères d'acceptation

### Liste

- [ ] Le cœur lit :
  - les clés `Run` de l'utilisateur et de la machine (`HKCU`, `HKLM`, `HKLM\…\WOW6432Node`) ;
  - les dossiers Démarrage de l'utilisateur et de tous les utilisateurs (raccourcis lus par `IShellLinkW::GetPath(SLGP_RAWPATH)`, jamais résolus ni réécrits) ;
  - les clés `Policies\Explorer\Run`, montrées comme « imposée par une stratégie » ;
  - les tâches planifiées déclenchées à l'ouverture de session, hors dossier `\Microsoft\`, avec tous leurs déclencheurs et leur portée.
- [ ] L'état de chaque entrée est celui du Gestionnaire des tâches, lu dans `StartupApproved\Run`, `Run32` et `StartupFolder` : `02` ou `06` = activée, `03` ou `07` = désactivée, valeur absente = activée, **toute autre valeur = « état inconnu »**. Les valeurs `StartupApproved` sans entrée sont ignorées.
- [ ] Chaque ligne affiche le nom, l'éditeur (lu dans les informations de version), la source (« registre », « dossier Démarrage », « tâche planifiée », « stratégie »), la portée, l'état et la commande complète dans le détail.
- [ ] Ce qui est jugé est **ce qui est vraiment lancé** : quand la commande passe par un outil de Windows (`rundll32`, `regsvr32`, `wscript`, `cscript`, `cmd`, `powershell`, `mshta`, `conhost`…), c'est la DLL ou le script qu'il exécute. Si on ne le trouve pas : « Lance une commande ou un script par un outil de Windows : vérifiez que vous le reconnaissez ».
- [ ] Une entrée dont le programme n'existe plus est marquée « ne lance plus rien ».

### Conseils

- [ ] Un catalogue de démarrage en données (`catalogue/demarrage/conseils.toml`, ADR 0004), d'au moins 40 règles, associe un exécutable connu (et au besoin un morceau de la commande) à un conseil et à un niveau :
  - « Désactivable » : il s'ouvre quand on en a besoin (lanceurs de jeux, messageries, lecteurs de musique, outils lourds comme Docker Desktop) ;
  - « À garder » : synchronisation, antivirus, gestionnaires de mots de passe, **outils de mise à jour** (ils installent les correctifs de sécurité), pilotes de son, de pavé tactile ou de tablette ;
  - les entrées inconnues sont « À vous de voir », avec « Réactivable en un clic ».
- [ ] L'écran montre d'abord les « Désactivables », puis « À vous de voir » ; « À garder » et les composants de Windows sont repliés.
- [ ] L'en-tête résume : « 12 programmes se lancent à l'ouverture de session, dont 5 désactivables ».

### Désactiver et réactiver

- [ ] Un interrupteur pour chaque entrée **de l'utilisateur** (clé `Run` de HKCU, dossier Démarrage de l'utilisateur), sans droits. Désactiver écrit la valeur `StartupApproved` comme le Gestionnaire des tâches (`03 00 00 00` puis l'heure de la désactivation) ; réactiver écrit `02 00 00 00` puis des zéros. **L'entrée elle-même n'est jamais retirée ni modifiée.** Les octets d'avant sont gardés au journal.
- [ ] L'état est relu juste avant d'écrire ; un état inconnu n'est jamais écrasé.
- [ ] Les entrées de la machine ont un bouton « Régler dans le Gestionnaire des tâches » (`taskmgr.exe /0 /startup`), les tâches « Ouvrir le Planificateur de tâches », les stratégies aucun bouton. **Clean n'écrit jamais avec les droits administrateur** (ADR 0007).
  (Amendée par la spec 036 et l'ADR 0016 : les entrées de tout le PC et les tâches planifiées se règlent aussi dans Clean, avec l'autorisation de Windows. Amendée par la spec 032 et l'ADR 0013 : une entrée orpheline peut être retirée.)
- [ ] Pas d'interrupteur pour un composant de Windows (ce qui est vraiment lancé est dans `C:\Windows`), ni pour un état inconnu.
- [ ] Le changement prend effet à la prochaine ouverture de session : le texte le dit, Clean ne ferme pas le programme qui tourne déjà.
- [ ] Une entrée que Clean a désactivée et qui est de nouveau active (le programme s'est réactivé lui-même) est signalée : « s'est réactivé tout seul ».
- [ ] Le journal note « démarrage désactivé » ou « démarrage réactivé » avec le nom de l'entrée.

### Ligne de commande

- [ ] `clean demarrage [--json]` liste les entrées, leur état et leur conseil (lecture seule).

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une entrée `Run`, un raccourci ou une tâche supprimés ou modifiés | Le cœur n'a aucune fonction de suppression ; test d'intégration : après désactivation puis réactivation, la valeur `Run` est identique octet pour octet |
| Un état différent de celui du Gestionnaire des tâches | Décodage testé sur `02…`, `03…`, `06…`, `07…`, `04…`, valeur absente, valeur vide |
| Une écriture hors de l'utilisateur | `regler` refuse toute source autre que HKCU et le dossier Démarrage de l'utilisateur (test) ; aucune aide élevée n'écrit |
| Un composant de Windows coupé, ou un script tiers pris pour un composant de Windows | Tests : `SecurityHealthSystray.exe` sans interrupteur ; `rundll32 "C:\…\outil.dll",X` jugé sur la DLL ; `powershell -Command …` marqué « vérifiez » |
| Une écriture au registre pendant `cargo test` | Les tests du cœur décodent des octets en mémoire. L'écriture dans le vrai `StartupApproved` ne tourne qu'avec `CLEAN_ESSAI_DEMARRAGE=1` (intégration continue), sur une entrée factice de HKCU créée puis retirée par le test |

## Vérification

1. Tests du cœur : décodage et encodage de `StartupApproved`, cible des commandes et des outils de Windows, catalogue de démarrage (lu, validé, reconnaissance testée), lecture réelle de ce PC en lecture seule.
2. Intégration continue : entrée factice dans `HKCU\…\Run`, désactivation, relecture par la même méthode que le Gestionnaire des tâches, réactivation, valeur `Run` inchangée, retrait de l'entrée factice par le test.
3. Playwright : écran Démarrage (liste, conseils, interrupteurs, entrées de la machine, états inconnus), 4 largeurs, 2 thèmes, axe-core, clavier.
4. **Sur ce PC, avec vous** : désactiver une entrée de votre choix, vérifier dans le Gestionnaire des tâches qu'elle y apparaît désactivée, ouvrir une nouvelle session, puis la réactiver.

## Hors périmètre

- Régler les entrées de la machine et les tâches depuis Clean (il faudrait une aide élevée qui écrit : écartée par l'ADR 0007).
- Applis du Store au démarrage : aucune API ne les lit depuis l'extérieur du paquet ; elles se règlent dans les Paramètres (`ms-settings:startupapps`).
- `RunOnce` et `RunOnceEx` : ils ne se lancent qu'une fois et s'effacent seuls.
- Services Windows, pilotes au démarrage, extensions de l'Explorateur : le terrain d'Autoruns, où une erreur empêche Windows de démarrer.
- « Impact au démarrage » chiffré : Windows ne l'expose pas aux autres programmes sans droits. Aucun chiffre inventé.

## Relecture du 4 décembre 2026

Retenu : état inconnu sans interrupteur, stratégies montrées, jugement sur ce qui est vraiment lancé (persistance classique par `rundll32` ou `powershell`), outils de mise à jour « À garder », catalogue d'au moins 40 règles, désactivables d'abord, octets d'avant au journal, réactivation spontanée signalée. Changé : les entrées de la machine et les tâches ne se règlent plus dans Clean (pas d'aide élevée qui écrit). Coupé : applis du Store au démarrage. Écarté : regrouper les changements en un bouton « Appliquer » (sans aide élevée, chaque interrupteur agit tout de suite, sans invite).

## Notes de livraison

Codée le 4 décembre 2026 (version 0.4.0).

- **Cœur** : `crates/clean-core/src/demarrage.rs`. Clés Run (HKCU, HKLM), dossiers Démarrage de l'utilisateur et de tous les utilisateurs, tâches planifiées à l'ouverture de session (lues par un script PowerShell constant, `powershell.rs`) ; état lu dans `StartupApproved` ; conseils dans `catalogue/demarrage/conseils.toml`. Une entrée de l'utilisateur se désactive en écrivant le premier octet `03` de `StartupApproved`, se réactive avec `02` : la valeur Run n'est jamais touchée ni supprimée. Les entrées de la machine et les tâches renvoient au Gestionnaire des tâches ou au Planificateur.
- **Service et fenêtre** : `src-tauri/src/vue_demarrage.rs`, `src/demarrage.ts`. Interrupteurs de 44 px, au clavier ; chaque réglage est noté au journal.
- **Écart** : l'en-tête ajoute, s'il y en a, « N entrée(s) déjà désactivée(s) », pour que le compte du groupe « Désactivables » (qui les inclut) ne contredise pas celui de l'en-tête.
- **Lu sur ce PC** (lecture seule) : 24 entrées, dont 17 actives ; deux tâches dont le programme n'existe plus sont signalées « ne lance plus rien ». Un service audio installé dans `DriverStore` était d'abord conseillé « désactivable » : tout programme de `DriverStore` est désormais « À garder » (composant de Windows).
- **Vérifié** : tests du cœur (sources, état, conseils), service avec un faux système, Playwright (groupes, interrupteurs seulement pour votre compte, réglage au clavier et journal). Dans l'intégration continue (`CLEAN_ESSAI_DEMARRAGE=1`) : une entrée factice de HKCU est désactivée (premier octet `03`), réactivée, sa valeur Run reste intacte, et le réglage d'une entrée HKLM est refusé.
- **Non vérifié sur ce PC** (rien désactivé) : un vrai réglage dans la fenêtre, une entrée réactivée toute seule par son programme.
