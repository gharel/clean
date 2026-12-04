# 020 : vitesse, toutes les solutions

- Statut : **proposée** le 4 décembre 2026, à votre demande (« propose toutes les solutions possibles, de façon exhaustive, qui peuvent améliorer la vitesse et l'optimisation ») ; **validée en entier** (lots A à E, « code tout ») et **codée** le 5 décembre 2026 (ADR 0009 et 0010) ; restent la lecture de la durée du démarrage sur ce PC avec l'utilisateur (invite UAC) et un geste fait par lui-même
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 015 (écran Vitesse, lecture seule), ADR 0003 (droits au clic), ADR 0006 (Clean n'envoie rien), ADR 0007 (geste officiel)

## Contexte

L'écran Vitesse (spec 015) mesure déjà neuf points : redémarrage, mémoire, processeur, disque de Windows, optimisation des disques, mode d'alimentation, fichier d'échange, antivirus, démarrage. Il ouvre neuf outils de Windows et refuse les placebos (nettoyeur de registre, « optimiseur » de mémoire, coupure de services…).

Cette proposition recense **tous** les moyens connus d'accélérer un PC sous Windows 11, logiciels, réglages, matériel et réparation, y compris les mythes, avec pour chacun ce que Clean peut honnêtement en faire :

- **Mesurer** : un nouveau point de l'écran Vitesse, lu sans droits sauf mention ;
- **Ouvrir** : l'outil de Windows qui fait le réglage, ajouté à la liste fermée ;
- **Conseiller** : une phrase, quand seul vous pouvez agir (matériel, BIOS, réglages d'une appli) ;
- **Agir** : Clean change lui-même le réglage ; contraire aux principes actuels, à décider ;
- **Refuser** : placebo ou nocif, dit avec sa raison.

Toujours : aucune note ni score, rien n'est envoyé sur Internet, aucune IA, un seuil fixe et écrit pour chaque verdict.

## 1. Programmes et arrière-plan

| Solution | Clean | Comment |
|---|---|---|
| Programmes qui se figent ou plantent | Mesurer, puis ouvrir | Journal Application (événements 1000 et 1002) sur 30 jours, par programme ; Moniteur de fiabilité (`perfmon /rel`). Jamais son « indice de stabilité » (une note) |
| Processeur graphique occupé par un programme (fond d'écran animé, mineur) | Mesurer | Compteurs « GPU Engine », deux échantillons ; à côté du point Processeur |
| Interruptions et DPC élevés (saccades, son qui grésille : souvent un pilote) | Mesurer | Compteurs du processeur `% DPC Time` et `% Interrupt Time` ; « À vous de voir » |
| Services tiers lancés au démarrage (outils de mise à jour des éditeurs) | Mesurer | Liste en information dans Démarrage ; Clean ne coupe jamais un service |
| Autorisation d'arrière-plan d'une appli du Store | Ouvrir | Page de l'appli dans les Paramètres, appli par appli |
| Synchronisation OneDrive ou Drive en cours | Mesurer | Reconnue comme une tâche passagère, à laisser finir |
| Démarrage minimal pour trouver un coupable | Conseiller | Les étapes de Microsoft, en texte |

## 2. Démarrage et arrêt de Windows

| Solution | Clean | Comment |
|---|---|---|
| Durée du démarrage et ce qui le ralentit (pilote, service, appli nommés) | Mesurer, avec droits au clic | Journal `Diagnostics-Performance` (événements 100 à 110, 200 à 203). Probablement réservé aux administrateurs : une aide élevée **qui ne fait que lire**, comme le scan rapide (nouvel ADR) |
| Temps du BIOS (« Dernier temps BIOS ») trop long | Mesurer, puis conseiller | Valeur `FwPOSTTime` ; option « Fast Boot » du BIOS, périphériques USB débranchés |
| Type du dernier démarrage (à froid, rapide, sortie d'hibernation) | Mesurer | Précise le point Redémarrage existant |
| Fichier d'échange effacé à chaque arrêt (arrêt de plusieurs minutes) | Mesurer, puis conseiller | `ClearPageFileAtShutdown`, souvent laissé par un « optimiseur » |
| Lecteurs réseau injoignables (Explorateur lent à l'ouverture) | Mesurer | Sous réserve : la lecture ne doit pas tenter de reconnexion |
| Délai du menu de démarrage (double démarrage) | Conseiller | Démarrage et récupération, dans les propriétés système |

## 3. Mémoire

| Solution | Clean | Comment |
|---|---|---|
| Manque réel de mémoire : pagination soutenue, pas seulement « mémoire pleine » | Mesurer | Affine le point Mémoire : « À régler » si mémoire pleine **et** pagination soutenue |
| Programmes fermés par « mémoire insuffisante » | Mesurer | Événement 2004 du journal Système, qui nomme le programme, sur 30 jours |
| Fuite de mémoire d'un pilote | Mesurer | Mémoire non paginée ; « À vous de voir » |
| Mémoire installée mais pas visible (réservée au graphique intégré, bridée) | Mesurer, puis conseiller | Installée comparée à visible ; BIOS ou msconfig |
| Emplacements libres, une seule barrette | Mesurer, puis conseiller | « Votre PC a 1 barrette et 1 emplacement libre » ; une seconde barrette identique double la bande passante |

## 4. Processeur et alimentation

| Solution | Clean | Comment |
|---|---|---|
| Plan d'alimentation bridé (état maximal du processeur sous 100 %, boost coupé) | Mesurer, puis ouvrir | Souvent laissé par un « optimiseur de batterie » ; gain **fort** quand c'est le cas. Options d'alimentation, « Rétablir les paramètres par défaut » |
| Économiseur d'énergie actif sur secteur | Mesurer, puis ouvrir | Dans le point Alimentation |
| Processeur bridé par le matériel (chaleur, puissance) | Mesurer, puis conseiller | Événement 37 ; « À vous de voir » seulement sur secteur et pour un bridage long ; jamais « surchauffe » affirmé. Conseil : aérations, mode de refroidissement du fabricant |
| Température du processeur | Refuser | Windows ne la donne pas de façon fiable : le chiffre serait trompeur |

## 5. Disques

| Solution | Clean | Comment |
|---|---|---|
| Windows sur un disque dur alors qu'un SSD est présent | Conseiller | Le plus grand gain possible ; migrer Windows (hors Clean) |
| TRIM désactivé (SSD qui ralentit avec le temps) | Mesurer, puis conseiller | Lu dans le registre sans droits ; la commande pour le réactiver est donnée |
| Disque occupé à 100 % | Mesurer, puis ouvrir | Instantané, jamais « À régler » ; Moniteur de ressources, onglet Disque |
| Erreurs et réessais du disque (gels de plusieurs secondes) | Mesurer | Journal Système (`disk`, `stornvme`, `Ntfs`) ; « Sauvegardez » à côté de la santé du disque |
| Usure et température du SSD | Ouvrir | Paramètres, Disques et volumes, Propriétés |
| Indexation qui travaille sur des dossiers de projets | Ouvrir | Options d'indexation : exclure des dossiers. Jamais couper la recherche |
| Contrôleur en mode IDE, partition mal alignée | Mesurer, puis conseiller | Rares |

## 6. Graphismes, écran et jeux

| Solution | Clean | Comment |
|---|---|---|
| Pilote d'affichage de base de Microsoft (aucune accélération graphique) | Mesurer, puis ouvrir | « À régler » : gain **fort** ; mises à jour facultatives de Windows Update |
| Périphérique en erreur | Mesurer, puis ouvrir | Gestionnaire de périphériques |
| Écran réglé sous sa fréquence maximale (60 Hz sur une dalle 144 Hz) | Mesurer, puis ouvrir | Fluidité ressentie ; Paramètres d'affichage |
| Jeu lancé sur le processeur graphique intégré (portable à deux GPU) | Conseiller, puis ouvrir | Paramètres, Graphiques |
| Mode Jeu coupé ; enregistrement en arrière-plan de la Game Bar | Mesurer, puis ouvrir | Paramètres, Jeux |
| Planification GPU accélérée, optimisations des jeux en fenêtre | Ouvrir | Sans verdict : effet variable |

## 7. Sécurité

| Solution | Clean | Comment |
|---|---|---|
| Analyse antivirus ancienne, signatures anciennes | Mesurer, puis ouvrir | Defender, sans droits ; Sécurité Windows |
| Coût de Defender sur vos builds | Conseiller | L'analyseur de performances de Defender (administrateur) ; le Dev Drive plutôt que des exclusions |
| Couper Defender, l'intégrité de la mémoire, l'UAC, SmartScreen | Refuser | Quelques % au mieux contre la sécurité ; WSL 2 et Docker en ont besoin |

## 8. Réseau (seulement des lectures locales : Clean n'envoie rien)

| Solution | Clean | Comment |
|---|---|---|
| Câble Ethernet bridé à 10 ou 100 Mb/s | Mesurer, puis conseiller | Débit du lien de la carte |
| Débit du lien Wi-Fi | Mesurer | Le signal demanderait la localisation : non |
| Proxy oublié (parfois laissé par un logiciel indésirable) | Mesurer, puis ouvrir | Paramètres, Proxy |
| VPN actif | Mesurer | Information |
| Optimisation de la distribution (mises à jour envoyées à d'autres PC) | Ouvrir | Ses limites de bande passante |
| Test de débit, ping | Refuser | Envoie des données |

## 9. Matériel et BIOS

| Solution | Clean | Comment |
|---|---|---|
| Passer au SSD, ajouter de la mémoire | Conseiller | Déjà dit, rendu précis par les emplacements libres |
| Profil XMP ou EXPO de la mémoire | Conseiller | Vitesse configurée montrée **sans verdict** : Windows ne permet pas d'affirmer que le profil est coupé |
| BIOS ancien | Conseiller | Sa date, sans verdict ; risque de clé BitLocker rappelé |
| Poussière, pâte thermique, chargeur trop faible | Conseiller | Lié au bridage du § 4 |
| Overclocking, undervolting | Refuser | Risqué |

## 10. Réparation de Windows

| Solution | Clean | Comment |
|---|---|---|
| Plantages de Windows (écrans bleus, coupures) | Mesurer, puis ouvrir | Journal Système ; Moniteur de fiabilité |
| `sfc /scannow`, puis `DISM /RestoreHealth` | Conseiller | Commandes administrateur, données telles quelles |
| Réinstaller Windows par Windows Update (garde applis et fichiers) | Ouvrir | Paramètres, Récupération ; proposé seulement après des plantages mesurés |
| Réinitialiser ce PC | Conseiller | Dernier recours, jamais un bouton direct |

## 11. Navigateurs, développeurs, WSL et Docker

| Solution | Clean | Comment |
|---|---|---|
| Onglets et extensions gourmands, onglets en veille, accélération matérielle | Conseiller | Clean ne touche pas aux réglages des navigateurs |
| Dev Drive pour les projets et les caches de paquets | Conseiller, puis ouvrir | Dossiers de projets connus de Clean sur C: ; variables `npm_config_cache`, `PIP_CACHE_DIR`, `CARGO_HOME`… |
| Mémoire de la machine de WSL (`VmmemWSL`) | Mesurer, puis conseiller | Une phrase dédiée ; `.wslconfig` |
| Projets WSL rangés sur `/mnt/c` | Conseiller | Microsoft : ranger les fichiers dans le système de fichiers Linux |

## 12. Mythes et pratiques nocives : refusés, avec leur raison

Les refus de la spec 015 restent. S'y ajoutent, chacun avec sa phrase : « boost » en un clic ; couper SysMain, la recherche ou la compression de la mémoire ; ReadyBoost ; « Nombre de processeurs » et « Mémoire maximale » de msconfig (ils brident) ; plan « Performances ultimes » ; « game boosters » qui ferment des programmes ; scripts de « debloat » ; couper Windows Update ; exclusions antivirus « pour accélérer » ; retouches du registre et de `bcdedit` ; réglages TCP, Nagle, « réserve QoS de 20 % », DNS « rapide » ; « optimiseurs de SSD » ; cache d'écriture sans vidage ; compression NTFS « pour aller plus vite » ; vider les caches de shaders ou de miniatures « pour accélérer » (ils se reconstruisent en ralentissant) ; effacer les journaux d'événements, « défragmenter le registre » ; toute note de performance.

## 13. Agir soi-même : trois candidats, à décider

| Geste | Pour | Contre |
|---|---|---|
| Rétablir le plan d'alimentation par défaut (`PowerSetActiveScheme`) | Sans droits, réversible, gain fort quand le plan est bridé | Contraire à la spec 015 (« aucun réglage changé ») |
| Réactiver TRIM | Une commande officielle, réversible | Demande les droits administrateur à l'écriture |
| Lancer une analyse rapide de Defender | Officiel, sans risque | Sécurité Windows le fait aussi bien |

Recommandation de départ : rester sur « ouvrir l'outil ». **Décision** : les trois gestes sont retenus (ADR 0010), proposés seulement quand la mesure les justifie, faits après une confirmation et notés au journal.

## Lots proposés

1. **Lot A, nouveaux points mesurés sans droits** (§ 1 à 8 et 10) : plantages et blocages, pagination et mémoire insuffisante, plan d'alimentation bridé, économiseur d'énergie, bridage du processeur, pilote d'affichage de base, périphériques en erreur, erreurs du disque, TRIM, temps du BIOS, fichier d'échange effacé à l'arrêt, emplacements de mémoire, réseau bridé et proxy, mémoire de WSL. Chaque point avec son seuil fixe, « En ordre », « À vous de voir » ou « À régler ».
2. **Lot B, outils de Windows à ouvrir** : Moniteur de fiabilité, Gestionnaire de périphériques, Observateur d'événements, Options d'alimentation, Options d'indexation, et les pages des Paramètres citées.
3. **Lot C, conseils** : matériel et BIOS, Dev Drive, WSL, réparation, navigateurs, et les refus du § 12 avec leur raison.
4. **Lot D, durée du démarrage et ralentisseurs**, avec une aide élevée qui ne fait que lire, au clic (nouvel ADR).
5. **Lot E, agir** (§ 13).

Recommandation de départ : A, B et C ensemble, D ensuite, E non. **Décision** : tout.

## Réalisation (5 décembre 2026)

- **Lot A** (`vitesse.rs`) : 19 points avec la mesure de 3 s (17 pour le bilan). Nouveaux : « Pilotes, disques et graphismes » (DPC, interruptions, disques occupés, processeur graphique), « Bridage du processeur », « Plantages et blocages », « Mémoire installée et BIOS », « Carte graphique et écran », « Périphériques », « Erreurs des disques », « Démarrage et arrêt de Windows », « Jeux », « Réseau » ; « Mémoire », « Optimisation des disques », « Mode d'alimentation », « Antivirus » et « Démarrage » affinés. L'état maximal et le boost des plans se lisent par `PowerReadACValueIndex` (sans droits) ; les journaux vides comptent zéro, un journal illisible reste « Non lu ».
- **Lot B** (`outils.rs`) : 18 outils de plus dans la liste fermée (32 en tout), dont 7 dans la carte « Outils de Windows ».
- **Lot C** : carte « Conseils » repliée (matériel et BIOS, développeurs et WSL, navigateurs, réparation, démarrage minimal, graphismes) ; 14 refus de plus dans « Pratiques refusées », avec un lien depuis Vitesse.
- **Lot D** (`diagnostic.rs`, ADR 0009) : carte « Durée du démarrage », lue au clic par une aide élevée en lecture seule.
- **Lot E** (`gestes.rs`, ADR 0010) : trois gestes, essayés pour de vrai seulement dans l'intégration continue.
- **Pas codés** : la synchronisation OneDrive ou Drive reconnue comme passagère, le contrôleur en mode IDE et l'alignement des partitions (rares), l'autorisation d'arrière-plan appli par appli, le délai du menu de démarrage.

Vérifié sur ce PC en lecture seule : le journal Diagnostics-Performance est refusé sans droits ; `DisableDeleteNotification` vaut 0 ; les clés `GameBar`, `GameDVR` et `HwSchMode` peuvent manquer (valeurs par défaut) ; `FwPOSTTime` est en millisecondes ; l'événement 1000 se filtre par fournisseur (`Application Error`, `Application Hang`), un service tiers l'employant aussi ; `Win32_PowerSettingDataIndex` met 2 s et son filtre échoue, d'où l'API.

## Points à vérifier avant de coder

- Droits du journal `Diagnostics-Performance` (lot D), et événement 100 parfois absent depuis 2020.
- Noms de valeurs du registre : `DisableDeleteNotification`, `AutoGameModeEnabled`, `HistoricalCaptureEnabled`, `HwSchMode`.
- `FwPOSTTime` en millisecondes (une seule source Microsoft).
- Économiseur d'énergie lisible sur un PC de bureau.
- Pages `ms-settings:` qui n'existent pas partout (`batterysaver` sans batterie).

Chaque fait sera vérifié par un test en lecture seule sur ce PC avant d'être affiché.
