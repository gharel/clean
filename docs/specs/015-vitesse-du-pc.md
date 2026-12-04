# 015 : vitesse du PC

- Statut : proposée le 4 décembre 2026, révisée après la relecture du même jour, codée le même jour ; reste la vérification à la main avec l'utilisateur. **Amendée** le 5 décembre 2026 par la spec 020 et l'ADR 0010 : trois gestes confirmés font exception à « aucun réglage changé »
- Étape : 4 (docs/PLAN.md § 6), entretien du PC

## Contexte

Vous avez demandé une section pour accélérer et optimiser le PC. Les outils du commerce y mettent un « optimiseur » qui met les applis en veille, une note de performance, ou des réglages cachés du registre et du réseau : Clean refuse ces pratiques (spec 014), parce qu'elles promettent un gain qu'elles ne mesurent pas.

Ce qui ralentit vraiment un PC sous Windows 11, et se mesure sans droits, tient en quelques points : la mémoire pleine, un programme qui occupe le processeur, un disque presque plein ou mécanique, des mises à jour qui attendent un redémarrage, un mode d'alimentation d'économie, l'optimisation des disques arrêtée, un fichier d'échange absent ou trop petit, deux antivirus qui se gênent, des programmes au démarrage. Le 4 décembre 2026, un script PowerShell de lecture a lu tous ces points sur ce PC, sans droits, en 6 secondes environ.

Cette spec ajoute l'écran « Vitesse » : chaque point est mesuré, expliqué en une phrase, et se règle dans l'outil de Windows que Clean ouvre. **Clean ne change aucun réglage de Windows dans cet écran.**

## Critères d'acceptation

### Écran « Vitesse »

- [ ] Le nouvel écran « Vitesse » (titre « Vitesse du PC ») ouvre la section de navigation « Accélérer », avant « Démarrage ». Neuf écrans en tout ; en fenêtre étroite, il est dans « Plus ».
- [ ] La mesure se lance à l'ouverture de l'écran, avec son avancée et son annulation, et au clic sur « Mesurer de nouveau ». Rien n'est lu sur le réseau.
- [ ] L'en-tête dit le nombre de points à régler (« 2 points à régler ») et l'heure de la mesure. **Ni note, ni pourcentage d'optimisation.**
- [ ] Chaque point a un nom, la valeur mesurée, un verdict (texte et icône, jamais la couleur seule), une phrase qui dit pourquoi, le seuil appliqué (dans le détail) et au plus un bouton, qui ouvre un outil de Windows ou un écran de Clean. Quatre verdicts :
  - **À régler** : une valeur mesurée dépasse un seuil écrit dans cette spec et le geste est clair ;
  - **À vous de voir** : un compromis, un instantané, ou une valeur à vérifier ;
  - **En ordre** ;
  - **Non lu** : Windows n'a pas répondu, ou Clean ne sait pas juger ; jamais présenté comme « En ordre ».
- [ ] Ordre : À régler, À vous de voir, Non lu, puis les points en ordre, repliés (« 5 points en ordre »).

### Les points

| Point | Lu dans (sans droits) | Verdict | Phrase | Bouton |
|---|---|---|---|---|
| **Redémarrage** | `Win32_OperatingSystem.LastBootUpTime` ; clés `WindowsUpdate\Auto Update\RebootRequired` et `Component Based Servicing\RebootPending` ; `HiberbootEnabled` | À régler si une mise à jour attend un redémarrage ; À vous de voir à partir de 30 jours sans redémarrage | « Dernier démarrage il y a 9 jours. » Mise à jour en attente : « Des mises à jour de Windows s'appliqueront au prochain redémarrage. » Avec le démarrage rapide : « “Arrêter” ne remet pas Windows à zéro ; “Redémarrer”, si. » | « Ouvrir Windows Update », seulement si une mise à jour attend. **Pas de bouton Redémarrer.** |
| **Mémoire** | `Win32_OperatingSystem` (mémoire totale et disponible) ; jeu de travail privé de chaque processus (`Win32_PerfRawData_PerfProc_Process.WorkingSetPrivate`, le chiffre du Gestionnaire des tâches), regroupé par programme | À régler à 85 % d'occupation **et** moins de 3 Go disponibles | « Mémoire utilisée : 12,1 Go sur 16 Go (76 %). » Les 5 programmes qui en occupent le plus. Au-dessus du seuil : « Quand la mémoire est pleine, Windows déplace des données sur le disque et tout ralentit : fermez les programmes dont vous n'avez pas besoin. » Avec 8 Go ou moins : « Si votre modèle le permet, ajouter de la mémoire est le gain le plus net. » | « Ouvrir le Gestionnaire des tâches » |
| **Processeur** | `PercentProcessorTime` lu deux fois à 3 secondes d'écart, rapporté au nombre de processeurs logiques ; le PowerShell de la mesure et Clean sont exclus | **Jamais « À régler »** sur un instantané ; À vous de voir si un programme dépasse 25 % de la machine | « Processeur occupé à 18 % pendant la mesure. » Les 5 programmes les plus actifs. Au-dessus : « Programme A occupait 32 % du processeur pendant la mesure ; s'il continue, regardez-le dans le Gestionnaire des tâches. » Pour l'antivirus, l'indexation ou les mises à jour de Windows : « Analyse ou mise à jour de Windows en cours : laissez-la finir. » | « Ouvrir le Gestionnaire des tâches » |
| **Disque de Windows** | Place libre du volume système (déjà mesurée par Clean) ; `MSFT_PhysicalDisk.MediaType` du disque qui le porte | À régler sous 10 Go libres, ou sous 10 % **et** 50 Go ; sinon À vous de voir sur un disque dur | « 8,2 Go libres sur C: (3 %), sur un SSD. » Sous le seuil : « Windows a besoin de place pour ses mises à jour et son fichier d'échange. » Disque dur : « Passer à un SSD est le plus grand gain de vitesse possible. » | « Ouvrir le nettoyage » sous le seuil (écran de Clean) |
| **Optimisation des disques** | Tâche `\Microsoft\Windows\Defrag\ScheduledDefrag` (état, dernière exécution ; une date d'avant 2000 = jamais) | Si la tâche est désactivée : À régler sur un disque dur, À vous de voir sur un SSD | « L'optimisation planifiée de Windows est active. Dernière fois le 2 décembre. » Désactivée : « Sur un disque dur, les fichiers se fragmentent avec le temps. » / « Sur un SSD, l'effet est faible : Windows envoie déjà le TRIM à chaque suppression. » | « Ouvrir Optimiser les lecteurs » (`dfrgui.exe`). Clean ne défragmente ni n'optimise lui-même. |
| **Mode d'alimentation** | Plan actif et mode de Windows 11 sur secteur et sur batterie (`HKLM\…\Power\User\PowerSchemes`) ; secteur ou batterie par `GetSystemPowerStatus` | À vous de voir si le PC est branché en mode d'économie ; En ordre sinon ; Non lu pour un plan du fabricant ou inconnu | Le curseur de Windows 11 ne compte que si le plan actif est Équilibré ; un autre plan connu l'emporte. Libellés de Clean : « Économie d'énergie », « Équilibré », « Performances ». Branché en économie : « Branché, ce mode bride le processeur pour économiser l'énergie. » Clean ne conseille jamais « Performances » d'office (plus de chaleur, de bruit et de consommation). | « Ouvrir Alimentation » (`ms-settings:powersleep`) |
| **Fichier d'échange** | `Win32_ComputerSystem.AutomaticManagedPagefile`, `Win32_PageFileSetting` (tailles fixées), `Win32_PageFileUsage` (taille, pic), valeur `PagingFiles` | À régler s'il n'y a aucun fichier d'échange (À vous de voir avec 32 Go de mémoire ou plus), ou si le pic atteint 90 % d'une taille fixe (taille initiale = taille maximale) | « Géré par Windows, qui l'agrandit au besoin. » ou « Taille fixe de 8 Go, pic à 4,6 Go. » Aucun : « Sans fichier d'échange, un programme peut se fermer d'un coup quand la mémoire est pleine. » | « Ouvrir les options de performances » (`SystemPropertiesPerformance.exe`, onglet Avancé, Mémoire virtuelle) |
| **Antivirus** | `root/SecurityCenter2`, `AntiVirusProduct` (actif quand `productState & 0xF000 = 0x1000`, date du dernier signe de vie) ; `Get-MpComputerStatus` (mode de Microsoft Defender) | À régler si aucun antivirus n'est actif, ou si plusieurs le sont et ont tous donné signe de vie depuis moins de 30 jours ; À vous de voir si l'un d'eux est muet depuis plus de 30 jours ; Non lu si Windows ne répond pas | « Antivirus actif : Microsoft Defender. » Plusieurs, récents : « Deux antivirus qui surveillent en même temps se gênent. Si l'un ne vous sert plus, désinstallez-le dans Programmes ou avec l'outil de retrait de son éditeur. » L'un muet : « Antivirus B n'a plus donné signe de vie depuis le 24 octobre 2025 : c'est peut-être un reste de désinstallation. Vérifiez dans Programmes, ou avec l'outil de retrait de son éditeur. » | « Ouvrir Sécurité Windows » (`windowsdefender:`) |
| **Démarrage** | Les entrées de la spec 011 | À vous de voir dès qu'un programme « désactivable » est actif | « 5 programmes désactivables se lancent à l'ouverture de session : ils peuvent retarder le bureau et occuper de la mémoire. » | « Ouvrir Démarrage » (écran de Clean) |

- [ ] Sous les points, « Outils de Windows » : Gestionnaire des tâches, Moniteur de ressources (`resmon.exe`), Optimiser les lecteurs, options de performances, Alimentation, chacun avec une phrase. Les effets visuels y sont, sans verdict : « Couper les animations rend l'affichage plus vif à l'œil ; les programmes ne vont pas plus vite. »
- [ ] Tous les outils passent par `ouvrir_outil`, liste fermée, déplacée dans le cœur (`outils.rs`) et testée : la fenêtre n'envoie qu'un nom. L'ADR 0007 et `AGENTS.md` les citent.

### Bilan

- [ ] La carte « Démarrage » du bilan devient « Vitesse » : le nombre de points à régler, sans la mesure du processeur (le lancement de Clean la fausserait), et le nombre de programmes au démarrage. Bouton secondaire « Ouvrir Vitesse ».

### Pratiques refusées

- [ ] La section des refus (spec 014, renommée par la spec 016) gagne :
  - **couper des services de Windows** : « Un service coupé casse une fonction de Windows des semaines plus tard, pour un gain que personne ne mesure. » ;
  - **réglages cachés du registre ou du réseau « pour accélérer »** : « Ces réglages datent souvent d'anciennes versions de Windows ; au mieux ils ne changent rien. »
- [ ] Le refus de la mémoire devient : « **“Optimiser” la mémoire, vider le Prefetch ou mettre les applis en veille** : Windows gère déjà la mémoire, et le Prefetch accélère le lancement des programmes ; ces outils promettent un gain qu'ils ne mesurent pas. »

### Ligne de commande

- [ ] `clean vitesse [--json]` affiche les mêmes points (lecture seule, sans droits).

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Un réglage de Windows changé par Clean | Le module `vitesse` ne fait que lire ; son script est constant et passe le test des verbes interdits, élargi à `powercfg`, `Optimize-` et `defrag.exe` ; `outils.rs` est une liste fermée, testée |
| Un programme fermé ou mis en veille | Aucune fonction qui ferme un processus ; Playwright : aucun bouton « Fermer », « Arrêter » ni « Redémarrer » sur l'écran |
| Un PC redémarré ou arrêté par Clean | Contrôle de publication : aucune fonction d'arrêt (spec 014) |
| Une fausse assurance | Une valeur absente ou illisible donne « Non lu », jamais « En ordre » (tests sur des JSON incomplets) |
| Une alarme sans fondement | Chaque « À régler » vient d'un seuil de cette spec, montré dans le détail ; tests aux bornes ; le processeur, le démarrage et l'alimentation ne sont jamais « À régler » ; un antivirus muet depuis plus de 30 jours n'est pas « À régler » |
| Une note d'optimisation | Playwright : le contenu de l'écran ne contient ni « score » ni « note » ni « % optimisé » |
| Des données personnelles dans le dépôt | Jeux de test synthétiques (« Antivirus Exemple », « programme-a ») ; aucune mesure de ce PC publiée |

## Vérification

1. Tests du cœur : lecture du JSON du script ; chaque point avec ses seuils aux bornes ; champs absents ; PC de bureau sans batterie ; plan du fabricant ; fichier d'échange géré par Windows sans `AutomaticManagedPagefile` ; antivirus muet ; disque `Unspecified` (machine virtuelle).
2. Lecture réelle dans l'intégration continue (`windows-latest` : machine virtuelle, sans batterie, Windows en anglais) et sur ce PC (portable, compte sans élévation, Windows en français).
3. Tests du service : la mesure passe par le trait `Systeme` (faux Windows) ; aucun appel qui écrit.
4. Playwright : écran « Vitesse » (points à régler, tout en ordre, réponse illisible, annulation), carte « Vitesse » du bilan, outils ouverts par leur nom, 4 largeurs, 2 thèmes, axe-core, clavier.
5. `clean vitesse --json` sur ce PC, comparé au Gestionnaire des tâches.

## Hors périmètre

- Changer un réglage (alimentation, fichier d'échange, effets visuels, services) : c'est l'outil de Windows qui le fait, sous vos yeux.
- Fermer un programme, le mettre en veille, vider la mémoire.
- Activité du disque, durée du dernier démarrage (journal Diagnostics-Performance), températures, banc de vitesse, mode Jeu : à reconsidérer plus tard.
- Surveillance continue en arrière-plan.

## Relecture du 4 décembre 2026

Retenu :
- **fichier d'échange** : taille fixe seulement quand les tailles initiale et maximale sont égales ; un fichier géré par Windows sans `AutomaticManagedPagefile`, comme sur ce PC, n'est pas pris pour une taille fixe ;
- **antivirus** : un antivirus muet depuis plus de 30 jours est « À vous de voir », peut-être un reste, et la phrase n'affirme plus un double contrôle non mesuré ;
- **optimisation** : selon le type de disque ;
- **redémarrage** : seule une mise à jour en attente est « À régler » ; le seuil de 7 jours est passé à 30, en « À vous de voir » ;
- **alimentation** : « À vous de voir » plutôt que « À régler » ; priorité du plan classique ; libellés de Clean ; `GetSystemPowerStatus` plutôt que `Win32_Battery` (un onduleur passe pour une batterie) ;
- **place** : « sous 10 Go, ou sous 10 % et 50 Go » ;
- **mémoire** : 85 % et moins de 3 Go disponibles ;
- **processeur** : 3 secondes, 25 %, Clean exclu, tâches de Windows reconnues ;
- **démarrage** : « À vous de voir » ;
- « Disque de Windows » réuni à la place libre ; nouveau nom d'outil pour l'onglet Processus du Gestionnaire des tâches ; mots interdits limités au contenu de l'écran.

Écarté : renommer la section « Accélérer » (elle garde son nom, qui dit ce que vous cherchez) ; l'activité du disque et la durée du démarrage, renvoyées à plus tard.

## Notes de livraison

Codée le 4 décembre 2026 (version 0.4.0).

- **Cœur** : `crates/clean-core/src/vitesse.rs`. Un script PowerShell constant, en lecture seule (test des verbes interdits élargi à `powercfg`, `Optimize-` et `defrag.exe`), lit en une fois le démarrage, la mémoire, le fichier d'échange, l'alimentation (`GetSystemPowerStatus` par `SystemInformation.PowerStatus`), le plan et son mode superposé, l'optimisation planifiée, les antivirus de SecurityCenter2 et Defender, et le type du disque de Windows ; le processeur est échantillonné deux fois à 3 secondes d'écart (`Win32_PerfRawData_PerfProc_Process`), Clean et le service WMI qui sert la mesure exclus du calcul. Les seuils sont des constantes nommées ; `constats` range les points par verdict. Une valeur absente donne « Non lu ».
- **Outils de Windows** : `crates/clean-core/src/outils.rs`, liste fermée de 14 noms avec leurs chemins complets ; `ouvrir_outil` de l'application la consulte. Aucun outil ne change de réglage à l'ouverture.
- **Application** : `src-tauri/src/vue_vitesse.rs` (mesure annulable, une à la fois, démarrage lu en parallèle, place libre par la corbeille du volume), commandes `mesurer_vitesse` et `annuler_vitesse` ; `src/vitesse.ts` (points à voir d'abord, « N points en ordre » repliés, seuil sous chaque point, mesure annulable) ; carte « Vitesse » du bilan, mesurée sans le processeur une fois par session ; l'écran remesure s'il a plus de 5 minutes.
- **Ligne de commande** : `clean vitesse [--json]`.
- **Pratiques refusées** : trois lignes de plus dans les Réglages, le README et le plan (Prefetch, services, réglages cachés « pour accélérer »).
- **Vérifié** : 11 tests du cœur (seuils aux bornes, fichier d'échange, antivirus, alimentation, optimisation selon le disque, rien de lu jamais « En ordre », script en lecture seule, lecture réelle sur ce PC) ; test du service sur le faux Windows ; 5 tests Playwright (points, outils ouverts par leur nom, carte du bilan, tout en ordre, réponse illisible, annulation ; aucun bouton qui ferme ou arrête, ni note ni score) et l'écran dans la passe des 4 largeurs, 2 thèmes et axe-core ; clippy, `cargo fmt`, contrôle `reseau`.
- **Mesure réelle sur ce PC** (lecture seule, résultat gardé hors du dépôt) : la mesure complète prend une dizaine de secondes ; elle a relevé un antivirus muet depuis longtemps (« À vous de voir ») et un plan d'alimentation du fabricant (« Non lu »).
- **Non vérifié** : la comparaison de `clean vitesse` avec le Gestionnaire des tâches, la lecture dans l'intégration continue (machine virtuelle en anglais, sans batterie) avant le prochain passage, et l'ouverture réelle de chaque outil depuis la fenêtre.
