# Clean

**Analyse et nettoyage du disque, entretien du PC.** Clean mesure en quelques secondes l'occupation du disque d'un PC Windows (modèles d'IA, caches Hugging Face, npm, pip et uv, dossiers de build, caches des applis et des navigateurs, fichiers temporaires) et met à la corbeille les fichiers que vous choisissez. Il entretient aussi le PC : programmes installés et fichiers laissés après leur désinstallation, vitesse du PC, programmes lancés au démarrage, mises à jour des logiciels et des pilotes. Il fait aussi le ménage dans les dépôts git et repère les mots de passe et les clés restés en clair.

Windows 11 x64. Licence MIT. Présentation : [gharel.github.io/clean](https://gharel.github.io/clean/).

## Fonctions

- **Bilan** : l'état du PC en une page, d'après des mesures et les rapports de Windows (place libre et état des disques, place à récupérer, vitesse, mises à jour, démarrage, programmes). Ni note globale ni pourcentage de « santé ».
- **Nettoyage** : 91 emplacements connus, chacun expliqué en une phrase, mesurés en quelques secondes et rangés par famille (IA, développement, jeux, système, navigateurs et applis, synchronisation) et par niveau :
  - **Se recrée seul** : caches et builds, que l'outil concerné recrée quand il en a besoin ; cochés d'office (un interrupteur le règle), sauf les builds d'un projet actif et ce que vous avez décoché ;
  - **À vérifier** : modèles, navigateurs de test, fichiers d'applis, à vous de juger ;
  - **Information** : géré par Windows ou par une autre appli, Clean explique sans y toucher.
- **Emplacement par emplacement** : chaque projet, modèle ou appli se coche à part ; les projets que vous n'avez pas touchés depuis 90 jours sont signalés « dormants ». Vos cases sont retenues pour la fois suivante, et les éléments vides se masquent. Une icône ouvre chaque emplacement dans l'Explorateur. Caches couverts entre autres : npm, pnpm, Yarn, Bun, Deno, Cargo, pip, uv, Electron, Tauri, Playwright, VS Code, JetBrains, Steam, navigateurs, Hugging Face, Ollama, LM Studio, Invoke, Unsloth, Antigravity, ChatGPT et Codex, OpenCode, Open Design, Hermes.
- **Espace disque** : la carte de l'espace, colorée par famille (IA, développement, jeux, système…), et les 100 plus gros fichiers.
- **Doublons** : les fichiers de plus de 100 Mo en copies identiques, dans un écran à part ; la dernière copie ne part jamais.
- **Dépôts git** : les copies de travail et les branches laissées dans vos dossiers de projets par vous ou par un outil d'IA. Seules celles qui sont fusionnées, sans fichier modifié ni travail récent, sont proposées ; les autres disent pourquoi elles restent. Le dossier d'une copie va à la corbeille ; une branche retirée est notée au journal et se remet en un clic. Clean utilise votre git, sans réseau.
- **Programmes** : les programmes installés et les applis du Store, avec leur taille mesurée. Clean ouvre l'assistant de désinstallation de l'éditeur (jamais en silence), puis montre les fichiers laissés dans votre profil ; ils passent par l'aperçu et la corbeille. Une carte « Anciennes versions » propose celles qui sont installées à côté d'une version plus récente du même programme, avec un conseil (remplacée, ou à vérifier : environnements Python, projets Unity, bases de données…). Runtimes, redistribuables et pilotes ne sont jamais proposés. Une vue d'ensemble (place par catégorie, installations par mois, les 10 plus gros), la dernière utilisation de chaque programme d'après l'historique du menu Démarrer, un filtre « Pas utilisés depuis 6 mois » et des conseils (préinstallé, doublon, pas utilisé), jamais une note. Un antivirus désinstallé resté inscrit dans Sécurité Windows est signalé, avec la commande à lancer vous-même.
- **Vitesse** : les points mesurés qui ralentissent un PC (redémarrage en attente, mémoire, processeur, place sur le disque de Windows, optimisation des disques, mode d'alimentation, fichier d'échange, antivirus, démarrage), chacun avec son seuil : « À régler », « À vous de voir », « Non lu » ou « En ordre ». Clean ouvre l'outil de Windows où le faire ; il ne fait lui-même que trois gestes proposés par la mesure, après votre accord (revenir au plan Équilibré, réactiver TRIM, lancer une analyse rapide de Defender). La durée des démarrages et ce qui les ralentit se lisent au clic, avec les droits administrateur, en lecture seule. Ni note ni score.
- **Démarrage** : les programmes lancés à l'ouverture de session, rangés en « Désactivables », « À vous de voir » et « À laisser actifs ». Toutes les entrées se règlent par un interrupteur, comme dans le Gestionnaire des tâches, et se réactivent de la même façon : celles de votre compte sans droits, celles de tout le PC après l'autorisation de Windows, annoncée avant le clic. Les tâches de Windows et quelques entrées utiles (antivirus, son, pavé tactile, stockage) restent verrouillées. « Désactiver les entrées conseillées » et « Tout réactiver » règlent plusieurs entrées d'un coup.
- **Mises à jour** : les logiciels que winget sait mettre à jour (une à une, après un aperçu et l'acceptation des licences ; les programmes ouverts, pilotes, VPN et runtimes ne sont jamais cochés d'office) et les pilotes que Windows Update propose, comparés à ceux installés (l'installation se fait dans Windows Update). Clean compare les versions par des règles fixes, sans IA ni service en ligne.
- **Sécurité** : en lecture seule. Clean cherche les clés privées sans phrase de passe, les jetons d'API et les mots de passe laissés en clair dans des fichiers connus et vos dossiers de projets ; il donne le type, le fichier et la ligne, jamais la valeur, et la commande à lancer vous-même. L'écran montre aussi l'état de Microsoft Defender, ses exclusions et les programmes qui écoutent le réseau, chacun avec un avis.
- **Aperçu avant tout** : la liste exacte des fichiers sélectionnés et le total, avant chaque action. Un élément qui pose problème est écarté ou laissé de côté, nommé avec sa raison, et le reste part ; un aperçu trop ancien est refait de lui-même, sans jamais rien ajouter.
- **Journal et corbeille** : les fichiers mis à la corbeille, les programmes désinstallés, les réglages du démarrage et les mises à jour, regroupés par minute et à déplier, avec leur date.

## Limites que Clean s'impose

- **Supprimer sans passer par la corbeille.** Chaque fichier retiré par Clean se restaure depuis la corbeille de Windows. Si elle est trop petite, Clean le dit au lieu de laisser Windows supprimer en silence. Deux gestes sont définitifs, et se confirment à part : « Vider la corbeille » et « Retirer les données Docker inutilisées ».
- **Toucher aux dossiers de synchronisation** : Google Drive, OneDrive et Dropbox sont montrés, jamais vidés (un fichier pas encore envoyé serait perdu).
- **Toucher aux jeux, au système ou à vos documents** : un jeu se désinstalle avec son lanceur (Clean ouvre Steam pour vous) ; `Windows`, `Program Files` et vos dossiers personnels sont interdits, vérifiés juste avant chaque déplacement.
- **Envoyer vos données** : **Clean n'envoie aucune donnée.** Pour chercher les mises à jour de vos logiciels, il demande à Windows (winget, Windows Update), qui se connecte à Internet, seulement quand vous cliquez. Si vous l'avez accepté au premier lancement, il demande aussi à GitHub, à l'ouverture, s'il existe une nouvelle version de Clean. Aucune télémétrie ; le journal reste dans `%LOCALAPPDATA%\Clean`.
- **Fermer un programme de force** : les fichiers en cours d'utilisation sont laissés en place, et comptés ; un programme ouvert n'est pas mis à jour.
- **Supprimer une entrée de démarrage ou une clé du registre** : désactiver se fait comme le Gestionnaire des tâches, et se défait. Une seule exception : une entrée de votre compte dont le programme a disparu se retire à votre demande, après vérification, et peut se remettre (ADR 0013).

## Pratiques refusées, et pourquoi

D'autres outils d'entretien les proposent ; Clean s'en abstient :

- **Nettoyer le registre** : cela ne rend pas le PC plus rapide et peut le casser.
- **« Optimiser » la mémoire, vider le Prefetch, mettre les applis en veille** : Windows gère déjà la mémoire, et le Prefetch accélère le lancement des programmes ; ces outils promettent un gain qu'ils ne mesurent pas.
- **Couper des services de Windows** : un service coupé casse une fonction de Windows des semaines plus tard, pour un gain que personne ne mesure.
- **Réglages cachés du registre ou du réseau « pour accélérer »** : ils datent souvent d'anciennes versions de Windows ; au mieux, ils ne changent rien. L'écran Vitesse montre les points qui comptent, mesurés.
- **Nettoyer le stockage en ligne** (Drive, OneDrive, Dropbox) : un fichier pas encore envoyé serait perdu. La place de chaque service est montrée dans « Nettoyage » ; pour OneDrive, Windows sait libérer de l'espace.
- **Pilotes de sources tierces, installation de pilotes** : seulement Windows Update, qui connaît votre matériel ; l'installation se fait dans Windows Update.
- **Effacer l'historique et les cookies** : ce sont vos données personnelles, et vous seriez déconnecté de tous vos sites ; votre navigateur le fait mieux (Ctrl+Maj+Suppr).
- **Effacement sécurisé et défragmentation** : inutiles sur un SSD ; Windows optimise déjà les disques durs.

## Installer

Téléchargez la dernière version sur la page [Releases](https://github.com/gharel/clean/releases) :

- `Clean_<version>_x64-setup.exe` : l'installateur, pour votre compte seulement, sans droits administrateur ;
- `Clean_<version>_x64.exe` : l'exécutable portable, sans installation.

**Vérifier le fichier** : comparez son empreinte à celle des notes de la version.

```powershell
Get-FileHash .\Clean_0.1.0_x64-setup.exe -Algorithm SHA256
```

**Premier lancement** : Clean n'est pas encore signé, Windows SmartScreen affiche donc « Windows a protégé votre ordinateur ». Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.

**Antivirus** : Microsoft Defender, ou un autre antivirus, peut signaler Clean à tort comme un cheval de Troie (« Trojan… »), surtout dans les jours qui suivent une nouvelle version. Un programme récent, non signé, qui lit tout le disque et demande les droits administrateur pour le scan rapide ressemble, pour eux, à un logiciel suspect. Dans ce cas :

1. comparez l'empreinte SHA-256 du fichier à celle des notes de la version (commande ci-dessus) ;
2. si elle est identique, ouvrez Sécurité Windows, **Protection contre les virus et menaces**, **Historique de protection**, choisissez l'alerte de Clean, puis **Actions**, **Autoriser sur l'appareil** ;
3. signalez le faux positif à Microsoft sur [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/wdsi/filesubmission), pour que la détection soit retirée pour tout le monde.

Ne désactivez jamais votre antivirus et n'excluez pas un dossier entier. Si l'empreinte diffère, ne lancez pas le fichier : il ne vient pas de cette page.

**Mises à jour de Clean** : au premier lancement, Clean demande s'il doit vérifier ses mises à jour à chaque ouverture. Si vous acceptez, il demande à GitHub s'il existe une nouvelle version et vous la propose dans un bandeau ; « Mettre à jour et relancer » télécharge l'installateur, vérifie sa signature et relance Clean. Rien ne s'installe sans votre clic, et le réglage se change dans les Réglages. La version portable ouvre la page de la version au lieu de s'installer. (Depuis la version 0.6.0.)

**Désinstaller** : Paramètres de Windows, Applications, Clean. Le journal est gardé, sauf si vous cochez « Supprimer les données de l'application ».

## Ligne de commande

`clean.exe` est joint à chaque Release depuis la version 0.3 : posez-le dans un dossier de votre `PATH`. `clean --help` décrit chaque commande.

```powershell
clean caches [--json]               # mesure les emplacements connus (lecture seule)
clean vider npm                     # montre l'aperçu des fichiers retirés
clean vider npm --oui               # met à la corbeille, après l'aperçu
clean disque C: [--profondeur N]    # arbre du disque entier, sans droits (--rapide : terminal administrateur)
clean gros C: [--nombre N] [--json] # les N plus gros fichiers (100 par défaut)
clean doublons C: [--seuil Mo] [--json] # fichiers de plus de 100 Mo en plusieurs copies identiques
clean programmes [--json]           # programmes installés (registre et applis du Store)
clean programmes --stats            # vue d'ensemble : catégories, dernière utilisation, conseils
clean demarrage [--json]            # programmes lancés à l'ouverture de session, avec un conseil
clean depots [dossier] [--json]     # copies de travail et branches git, avec leur état (sans réseau)
clean secrets [--json]              # clés, jetons et mots de passe en clair : type, fichier et ligne, jamais la valeur
clean vitesse [--json]              # points qui ralentissent le PC, mesurés (lecture seule, une dizaine de secondes)
clean logiciels [--json]            # mises à jour proposées par winget (winget se connecte à Internet)
clean pilotes [--json]              # pilotes proposés par Windows Update (il se connecte à Internet)
```

Seule `clean vider … --oui` modifie quelque chose ; tout le reste ne fait que lire. Désinstaller, régler le démarrage et mettre à jour se font dans la fenêtre, après un aperçu. Pour un script :

- **Codes de sortie** : `0` fait, `1` commande mal écrite (rien n'a été fait), `2` refusé (cible interdite ou introuvable, programme ouvert, droits manquants), `3` alerte (Windows a supprimé un fichier sans passer par la corbeille), `4` outil absent ou trop ancien (winget, git), `5` au moins un secret « À protéger » (`clean secrets`).
- **JSON** : `--json` écrit un seul objet sur la sortie standard ; celui de `gros`, `doublons`, `programmes`, `demarrage`, `vitesse`, `logiciels`, `pilotes`, `depots` et `secrets` porte un champ `format` (aujourd'hui `1`), qui ne change qu'en cas de rupture. Tailles en octets, dates en secondes depuis 1970.

## Pour contribuer

- Le produit et ses étapes : [docs/PLAN.md](docs/PLAN.md) ; les outils existants et les mesures de départ : [docs/BENCHMARK.md](docs/BENCHMARK.md)
- Les décisions : [docs/adr/](docs/adr/) ; les spécifications : [docs/specs/](docs/specs/) ; les versions : [CHANGELOG.md](CHANGELOG.md)
- Les consignes de travail et les commandes : [AGENTS.md](AGENTS.md)

Tauri 2 et Rust, interface en TypeScript sans framework. Les versions sont construites et contrôlées par l'intégration continue (tests de la vraie corbeille, recherche de données personnelles dans les fichiers publiés, installation et désinstallation réelles), puis publiées à la main.

## Technologies

- Langages : Rust, TypeScript
- Interface : Tauri, HTML et CSS sans framework
- Autres : API Windows
- Outils : Cargo, Vite, Vitest, Playwright

## Licence

MIT, voir [LICENSE](LICENSE).
