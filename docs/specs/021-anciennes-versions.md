# 021 : anciennes versions

- Statut : codée le 5 décembre 2026, à votre demande (« le logiciel, dans ses analyses, doit vérifier s'il y a de vieilles versions de logiciels qui ne sont plus d'utilité, et proposer de les supprimer »).
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 003 (catalogue : anciennes versions de JetBrains et des extensions de VS Code, chaînes de rustup), spec 010 (programmes installés), ADR 0002 (tout à la corbeille), ADR 0004 (catalogue écrit en données), ADR 0007 (agir par le geste officiel)

## Contexte

Une mise à jour laisse souvent l'ancienne version derrière elle. Certaines suites installent la nouvelle année à côté de l'ancienne, qui reste dans la liste des programmes. Squirrel garde le dossier `app-x.y.z` de la version précédente. LM Studio garde chaque ancienne version de ses moteurs, plusieurs centaines de Mo pour un moteur CUDA. JetBrains garde les réglages de chaque version. Gradle garde chaque distribution téléchargée, et nvm chaque Node.js installé. Clean repérait déjà les caches des anciennes versions de JetBrains, les anciennes extensions de VS Code et les chaînes de rustup inutilisées. Cette spec couvre le reste, en deux familles qui gardent chacune leur geste.

## Critères d'acceptation

### Lot A : programmes installés en double (écran Programmes, Bilan, `clean programmes`)

- [x] Le cœur (`anciennes.rs`) repère, parmi les programmes installés, une version plus ancienne **du même programme et du même éditeur**, installée à côté d'une plus récente.
  - « Même programme » : même nom une fois les numéros de version retirés (« Atelier 2026 » et « Atelier 2027 », « Python 3.11.9 (64-bit) » et « Python 3.12.7 (64-bit) »). Le reste du nom compte, l'architecture comprise : (64-bit) et (32-bit) sont deux programmes.
  - La version comparée est la `DisplayVersion`, sinon celle du nom. À version égale, rien n'est proposé : Clean ne sait pas laquelle est l'ancienne.
- [x] Jamais proposés :
  - un programme protégé (Clean, WebView2, bloqué par l'éditeur, partie de Windows) ;
  - un programme partagé : redistribuables, runtimes, .NET, Java, pilotes ;
  - un jeu d'un lanceur ;
  - une appli du Store, qui n'a jamais qu'une version.
- [x] Chaque famille connue a son niveau et son conseil, écrits en données (`catalogue/programmes/anciennes-versions.toml`).
  - « Remplacée » : la version récente fait le même travail (Adobe, JetBrains, Blender).
  - « À vérifier » : Python et ses environnements virtuels, Unity et ses projets, PostgreSQL, MySQL et SQL Server et leurs bases, Visual Studio, Windows SDK, Autodesk.
  - Une famille inconnue est « à vérifier », avec le conseil par défaut.
- [x] Écran Programmes : une carte « Anciennes versions » en tête, quand il y en a. Elle donne le nombre et la place connue (mesurée, sinon déclarée par l'éditeur). Chaque ancienne version y a sa ligne : la version qui la remplace, le conseil, la taille et le bouton « Désinstaller… ». Dans la liste complète, la ligne porte le badge « Ancienne version ».
- [x] La désinstallation est celle de la spec 010 : l'assistant de l'éditeur, visible, puis les fichiers laissés, par l'aperçu et la corbeille. Les noms et dossiers de la version récente sont protégés par la règle des restes, car un reste ne vise jamais le nom sans version d'un autre programme installé.
- [x] Bilan : la carte Programmes ajoute « dont N anciennes versions installées à côté d'une plus récente ».
- [x] `clean programmes` marque chaque ancienne version (« ancienne version : … est installée ») ; `--json` ajoute la liste `anciennes`.

### Lot B : dossiers laissés par les anciennes versions (Nettoyage, à la corbeille)

- [x] **Applis mises à jour par Squirrel** (`squirrel-anciennes`, se recrée). Le dossier doit contenir `Update.exe` dans `%LOCALAPPDATA%\<appli>`. Les dossiers `app-x.y.z` autres que le plus récent sont proposés. Un dossier d'où tourne un programme est laissé : l'appli tourne encore sur l'ancienne version tant qu'elle n'a pas redémarré.
- [x] **Moteurs de LM Studio** (`lm-studio-moteurs`, se recrée) : dans `.lmstudio\extensions\backends`, Clean garde la version la plus récente de chaque moteur, ainsi que celle que vous avez choisie dans LM Studio (`backend-preferences-v1.json` et `-v2.json`). Si ces fichiers sont illisibles, rien n'est proposé. Le dossier `vendor`, partagé par les moteurs, n'est jamais proposé.
- [x] **Réglages des anciennes versions de JetBrains** (`jetbrains-reglages-anciens`, à vérifier) : `%APPDATA%\JetBrains\<IDE><version>` quand une version plus récente du même IDE y est.
- [x] **Anciennes extensions des éditeurs de code** (`vscode-extensions-anciennes`, étendue). Elle couvre VS Code, VS Code Insiders, Cursor, Windsurf et VSCodium. L'extension utilisée est celle que l'éditeur cite dans son `extensions.json`, même si vous avez choisi une version plus ancienne. La plus récente ne sert de repère que pour une extension que ce fichier ne cite pas.
- [x] **Distributions de Gradle** (`gradle-anciennes`, se recrée) : `wrapper\dists\gradle-x.y-bin|all` autres que la plus récente. Un projet qui demande une ancienne version la retélécharge.
- [x] **Versions de Node.js installées par nvm** (`nvm-anciennes`, à vérifier). La version active est gardée : la cible du lien `path` de `settings.txt`, ou de `NVM_SYMLINK`. Si elle est inconnue, rien n'est proposé.
- [x] Ces règles passent par la mesure, l'aperçu, la corbeille et le journal, comme tout le catalogue. Elles entrent dans le récupérable du Bilan.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Un runtime, un redistribuable, un pilote ou .NET proposé comme ancienne version | Test du cœur : programmes protégés et partagés ignorés |
| Deux programmes différents pris pour deux versions du même (autre éditeur, autre architecture, autre édition) | Tests du cœur : éditeurs différents, (32-bit) et (64-bit), « Atelier » et « Atelier Pro » |
| Une version proposée quand les deux sont au même numéro | Test du cœur |
| Le moteur de LM Studio choisi, ou `vendor`, proposé | Test du catalogue : préférences v1 et v2, préférences illisibles, `vendor` |
| Le dossier `app-…` d'une appli en cours, ou un dossier sans `Update.exe` | Tests du catalogue (sans `Update.exe` : rien) ; programme en cours : filtre du cœur testé sur une liste fournie |
| L'extension citée par `extensions.json` proposée parce qu'une version plus récente traîne | Test du catalogue |
| La version active de nvm proposée, ou une version proposée sans version active connue | Test du catalogue avec une vraie jonction |
| Une désinstallation sans l'assistant de l'éditeur | Spec 010 inchangée : `commande_de`, jamais `QuietUninstallString` |
| Un octet compté deux fois (caches JetBrains de l'ancienne version et ses réglages) | Les réglages sont dans `%APPDATA%`, les caches dans `%LOCALAPPDATA%` : deux arbres distincts |
| Une liste de vos programmes dans le dépôt public | Le fichier des familles ne cite que des logiciels connus du grand public ; le faux cœur et les tests n'ont que des exemples |

## Vérification

- Cœur : tests de `anciennes.rs` (nom sans version, versions, familles, exclusions) et du fichier des familles ; tests du catalogue sur un faux profil pour chaque nouvelle règle.
- Interface : Vitest pour le résumé ; Playwright pour la carte, le badge, la désinstallation depuis la carte et le Bilan, à 4 largeurs et dans les 2 thèmes, avec axe.
- À la main avec vous : relire la carte « Anciennes versions » sur ce PC, puis désinstaller vous-même une ancienne version et mettre un dossier à la corbeille.

## Hors périmètre

- Les anciens correctifs de .NET : ils sont protégés comme partagés. Microsoft fournit son propre outil de désinstallation, que Clean ne lance pas.
- Les NDK et outils de construction d'Android côte à côte : un projet peut épingler chacun.
- Les anciennes versions de Python d'uv, que les environnements créés par uv peuvent viser par leur numéro exact.
- Les modèles d'IA remplacés par une version plus récente (un modèle n'est pas une version d'un logiciel ; ils restent dans leurs règles).

## Notes de livraison

La mesure en lecture seule du 5 décembre 2026, sur le PC de l'utilisateur, a trouvé des cas réels dans les deux lots : des programmes installés en double, et plusieurs Go de dossiers d'anciennes versions. Aucun nom n'est publié ici. Rien n'a été désinstallé ni mis à la corbeille.
