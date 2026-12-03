# Benchmark : analyseurs d'espace disque et nettoyeurs

Fait le 3 décembre 2026, avant le plan. Objectif : savoir ce qui existe, ce qui marche, et ce qu'aucun outil ne fait pour un PC de développeur qui fait de l'IA locale et du jeu.

## 1. Analyseurs généralistes (Windows)

| Outil | Vitesse | Ce qu'il fait bien | Ce qui manque pour nous |
|---|---|---|---|
| **WizTree** | La référence : lit la MFT de NTFS, un disque entier en quelques secondes (droits administrateur requis pour ce mode) | Treemap, liste des plus gros fichiers, export CSV | Gratuit pour l'usage personnel seulement, code fermé. Montre des dossiers, pas des « caches npm » ou des « modèles Ollama » : à toi de savoir ce qui se supprime sans risque |
| **WinDirStat 2.x** | Lent jusqu'en 2024 ; parcours multi-thread depuis la 2.0.1 (octobre 2024), lecture de la MFT depuis la 2.5 (début 2026) | Libre (GPL), treemap historique, doublons | Même angle mort : aucune connaissance des caches |
| **TreeSize Free / Pro** | MFT sur disque NTFS local en administrateur, sinon deux threads | Interface soignée, rapports (Pro) | Pro payant ; aucune règle de nettoyage |
| **SpaceSniffer** | Moyen | Treemap qui se met à jour en direct | Plus maintenu activement, aucune règle |

Leçon : la vitesse vient de la **lecture directe de la MFT** (WizTree, TreeSize, WinDirStat 2.5). Sans droits administrateur, tous retombent sur un parcours de dossiers, 5 à 20 fois plus lent.

## 2. Outils ciblés « développeur »

| Outil | Ce qu'il fait | Limite |
|---|---|---|
| **npkill** | Trouve et supprime les `node_modules` | Node seulement, en ligne de commande |
| **kondo** (Rust) | Nettoie les artefacts de build (`node_modules`, `target`, `.venv`, `build`…) projet par projet | Ne voit pas les caches globaux |
| **Czkawka / Krokiet** (Rust) | Doublons, gros fichiers, dossiers vides, fichiers temporaires | Généraliste, aucune règle par outil |
| **`hf cache scan` / `hf cache delete`** | Liste et supprime les modèles Hugging Face révision par révision | Hugging Face seulement, en ligne de commande |
| **`npm cache clean`, `pnpm store prune`, `pip cache purge`, `uv cache prune`, `conda clean`, `ollama rm`, `docker system prune`** | La bonne façon de vider chaque cache | Il faut connaître chaque commande, et savoir qu'il y a quelque chose à vider |

## 3. Nettoyeurs système

| Outil | Ce qu'il fait | Limite |
|---|---|---|
| **Assistant de stockage de Windows 11** (Paramètres, Stockage, Recommandations de nettoyage) | Fichiers temporaires, mises à jour Windows, corbeille, Téléchargements | Ignore tous les caches de développement et d'IA |
| **BleachBit** | Caches de navigateurs et d'applications, libre | Pas d'analyse de l'espace, interface datée |
| **CCleaner** | Caches système et navigateurs | Publicités, offres payantes, historique de confiance entaché (version piégée en 2017) |

## 4. Ce qu'on trouve sur un PC de développeur (mesure du 3 décembre 2026)

Mesures réelles, anonymisées : ni nom d'utilisateur, ni noms de projets, ni noms de modèles.

Disque C : 734 Go utilisés, 190 Go libres. Le lecteur G : est Google Drive (virtuel : ses 744 Go sont dans le nuage, pas sur le disque).

Premier essai avec `du` : plus de cinq minutes sans finir une vingtaine de dossiers (un appel système par fichier). Deuxième essai avec un script PowerShell qui parcourt 95 dossiers en parallèle et lit la taille dans l'entrée de dossier : **1,66 million de fichiers, 321 Go, en 38 secondes**. C'est la base que le mode standard de Clean doit battre ; la lecture de la MFT doit faire dix fois mieux.

Ce qui pèse le plus :

| Dossier | Taille | Ce que c'est |
|---|---|---|
| `AppData\Local\Google\DriveFS` | 91,3 Go | Cache de Google Drive pour ordinateur (fichiers hors connexion et en attente d'envoi) |
| `AppData\Local\Temp` | 41,2 Go | Fichiers temporaires, dont 30,7 Go laissés par Claude Code (`Temp\claude`) |
| `.cache\huggingface` | 39,1 Go | 9 modèles, dont un modèle de langage GGUF (15,1 Go) et deux modèles 3D (9,2 Go et 4 Go) |
| `AppData\Local\uv` | 22,6 Go | Cache de paquets Python de uv |
| `AppData\Roaming\Claude` | 17,5 Go | Appli Claude, dont 14,6 Go de machines virtuelles (`vm_bundles`) |
| `AppData\Local\wsl` | 11,5 Go | Disque virtuel de WSL |
| `AppData\Local\hermes` | 11,3 Go | Hermes Agent : agent, outils, cache, installations |
| `AppData\Local\Docker` | 11,2 Go | Disque virtuel de Docker Desktop |
| `AppData\Roaming\anythingllm-desktop` | 9,5 Go | AnythingLLM : modèles et données |
| `.lmstudio` | 8,4 Go | Modèles de LM Studio |
| `AppData\Local\JetBrains` | 7,6 Go | Caches et index de PhpStorm et autres IDE JetBrains |
| `.unsloth` | 6,6 Go | Unsloth Studio, llama.cpp, stable-diffusion.cpp, whisper.cpp |
| `.claude` | 4,7 Go | Claude Code : sessions, historique de fichiers |
| `AppData\Roaming\Open Design` | 4,5 Go | Open Design |
| `AppData\Local\Google\Chrome` | 4,4 Go | Chrome |
| `AppData\Local\BraveSoftware` | 3,8 Go | Brave |
| `AppData\Local\npm-cache` | 3,2 Go | Cache npm (349 000 fichiers) |
| `AppData\Local\ms-playwright` | 3,1 Go | Navigateurs de Playwright |
| `.rustup` | 2,7 Go | Chaînes d'outils Rust |

Un scan complet de C: (programme C# parallèle, sans droits administrateur) a ensuite parcouru **3,1 millions de fichiers, 740 Go, en 60 secondes**, et trouvé ce que le catalogue ne visait pas encore : 101 Go de dossiers de build Rust (`target`) dans un projet de `www`, 8,2 Go de mises à jour téléchargées par la NVIDIA app, Photoshop et Illustrator 2026 installés à côté de 2027 (8,9 Go), 13,8 Go d'environnements Python embarquant chacun PyTorch, et 3,7 Go de sauvegardes d'iPhone d'il y a un an. Au total, **206,5 Go se recréent seuls** sur ce disque qui n'a que 190 Go libres.

Trois enseignements pour Clean :

1. **Les applis d'IA dominent** : Hugging Face, uv, Claude, Hermes, AnythingLLM, LM Studio, Unsloth et Open Design pèsent ensemble plus de 120 Go. Aucun nettoyeur existant ne les connaît.
2. **Les caches de synchronisation sont un piège** : les 91 Go de Google Drive ne se suppriment pas à la main (on peut perdre des fichiers pas encore envoyés). Clean doit les montrer, expliquer, et renvoyer vers les réglages de Drive (taille maximale du cache, fichiers hors connexion), sans jamais y toucher. Même règle pour OneDrive et Dropbox.
3. **Les lecteurs virtuels** (G : de Google Drive) ne sont pas des disques NTFS : Clean les exclut du scan.

Point à surveiller : sur Windows sans le mode développeur, Hugging Face ne peut pas créer de liens symboliques et **duplique les fichiers** de chaque révision d'un modèle. Le même modèle peut donc compter deux fois.

## 5. Le créneau de Clean

Aucun outil ne réunit les trois :

1. **La vitesse de WizTree** (MFT) pour voir tout le disque en quelques secondes ;
2. **Un catalogue de ce qui se vide sans risque** : chaque cache nommé (« Modèles Hugging Face », « Cache npm », « Jeux Steam »), avec sa taille, sa date de dernière utilisation, et ce qui se passe si on le vide ;
3. **La bonne méthode de nettoyage pour chaque cible** : la commande officielle de l'outil quand elle existe (`ollama rm`, `hf cache delete`, `pnpm store prune`), la désinstallation par le lanceur pour un jeu, la suppression directe pour un vrai cache.

## Sources

- [WinDirStat, Wikipédia (versions et fonctions)](https://en.wikipedia.org/wiki/WinDirStat)
- [WinDirStat 2.5 : lecture de la MFT, AlternativeTo](https://alternativeto.net/news/2026/1/windirstat-2-5-adds-dark-mode-ntfs-mft-scanning-improved-search-and-new-file-actions)
- [WinDirStat 2.0.1, AlternativeTo](https://alternativeto.net/news/2024/10/windirstat-releases-first-update-in-19-years-with-many-new-features-and-improvements)
- [Fonctions de TreeSize, JAM Software](https://www.jam-software.com/treesize/features.shtml)
- [Contrat de licence de WizTree](https://diskanalyzer.com/eula)
- [Gérer le cache de huggingface_hub](https://huggingface.co/docs/huggingface_hub/main/en/guides/manage-cache)
- [Installation de huggingface_hub, limites sous Windows](https://huggingface.co/docs/huggingface_hub/en/installation)
