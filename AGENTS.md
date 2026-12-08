# AGENTS.md : Clean (analyse et nettoyage du disque, entretien du PC)

Consignes pour les agents de code (Claude Code, Codex, Copilot…) et pour les humains qui travaillent sur ce dépôt. Le produit est décrit dans `docs/PLAN.md`, l'analyse des outils existants et les mesures de départ dans `docs/BENCHMARK.md`, les décisions dans `docs/adr/`.

Les demandes explicites de l'utilisateur priment sur ce document.

## État du projet

**Cadrage validé le 3 décembre 2026** : nom Clean, dépôt public `gharel/clean` (licence MIT), Tauri 2 et Rust (ADR 0001), Windows 11 x64 seulement, tout passe par la corbeille (ADR 0002), scan rapide en administrateur demandé au clic (ADR 0003), catalogue écrit en données (ADR 0004), couleur de marque **olive**. La maquette de référence est `maquette/index.html`. **Spec 001 livrée le 4 décembre 2026** (`docs/specs/001-coeur-et-corbeille.md`) : le cœur et la ligne de commande mesurent, prévisualisent et mettent à la corbeille, testés et éprouvés sur un vrai vidage. **Spec 002 codée le 4 décembre 2026** (l'application : écrans « Ce qui se vide » et « Journal et corbeille ») ; reste sa vérification à la main avec l'utilisateur. **Spec 003 codée le 4 décembre 2026** (catalogue complet : 69 règles, choix emplacement par emplacement par clé opaque, jeux lus dans les lanceurs, projets dormants) ; reste un vidage réel par famille avec l'utilisateur. **Spec 004 codée le 4 décembre 2026** (flux de version en brouillon, contrôles de publication, README, CHANGELOG). **Spec 005 codée le 4 décembre 2026** (tout le disque sans droits : arbre compact, carte en `canvas`, `clean disque`) ; reste la comparaison avec WizTree. **Spec 006 codée le 4 décembre 2026** (scan rapide : aide élevée d'un seul scan qui lit la MFT, ADR 0005) ; égalité des deux scans vérifiée dans l'intégration continue ; reste le banc sur ce PC avec l'invite UAC. **Spec 007 codée le 4 décembre 2026** (Réglages, exclusions, dossiers de projets, projets dormants cochés d'office, agrandir la corbeille, version 0.2.0) ; reste le sélecteur et la vraie corbeille avec l'utilisateur. **Spec 008 codée le 4 décembre 2026** (compacter les disques de WSL et Docker sans rien retirer, retrait définitif de ce que Docker n'utilise plus, jamais les volumes) ; compactage réel vérifié dans l'intégration continue sur un VHDX d'essai ; reste le compactage du disque WSL de ce PC avec l'utilisateur. **Spec 009 codée le 4 décembre 2026** (doublons de plus de 100 Mo, 100 plus gros fichiers, rappel du disque plein par une tâche planifiée de l'utilisateur, `clean.exe` publié, version 0.3.0) ; création et retrait réels de la tâche vérifiés dans l'intégration continue ; restent la notification et le rappel sur ce PC avec l'utilisateur. **Page de présentation** publiée le 4 décembre 2026 sur [gharel.github.io/clean](https://gharel.github.io/clean/) (`site/`). **Specs 010 à 014 codées le 4 décembre 2026** (entretien du PC, version 0.4.0, ADR 0006 et 0007) : programmes installés et leurs restes, programmes au démarrage, mises à jour des logiciels par winget et des pilotes par Windows Update (au clic seulement), bilan, navigation en sections ; désinstallation et réglage du démarrage réels vérifiés dans l'intégration continue ; restent une désinstallation, un réglage du démarrage et une recherche de mises à jour sur ce PC avec l'utilisateur. **Specs 015 et 016 codées le 4 décembre 2026** : écran « Vitesse » en lecture seule (points mesurés, seuils, outils de Windows d'une liste fermée, `clean vitesse`), vocabulaire de l'interface ; reste la comparaison de `clean vitesse` avec le Gestionnaire des tâches sur ce PC. **Spec 017 codée le 4 décembre 2026** : moins de texte, plus de visuels (jauges à repère de seuil, barres de comparaison et segmentées, colonnes du journal, frises d'étapes, schéma des connexions), `src/graphiques.ts`, version 0.4.1 ; reste la relecture à l'œil avec l'utilisateur. **Specs 018 et 019 codées le 4 décembre 2026** : partie de la version qui change surlignée, badges, titres et états vides à icône, icônes de classe des pilotes ; icône de chaque programme lue dans Windows (ADR 0008), sinon celle de sa catégorie (`catalogue/programmes/categories.toml`) ; reste un coup d'œil aux vraies icônes de ce PC dans `npm run tauri dev`. **Spec 020 codée le 5 décembre 2026** (vitesse, toutes les solutions, lots A à E) : 19 points mesurés, 32 outils de Windows, conseils, refus, durée du démarrage par une aide élevée en lecture seule (ADR 0009), trois gestes confirmés (ADR 0010) ; restent la durée du démarrage et un geste sur ce PC avec l'utilisateur. **Spec 021 codée le 5 décembre 2026** (anciennes versions) : programmes installés en double, repérés par `anciennes.rs` et `catalogue/programmes/anciennes-versions.toml`, carte en tête de Programmes et compte au Bilan ; dossiers des anciennes versions au Nettoyage (Squirrel, moteurs de LM Studio, réglages de JetBrains, Gradle, nvm, extensions des éditeurs de code) ; restent la carte relue sur ce PC et une désinstallation par l'utilisateur. **Spec 022 codée le 5 décembre 2026** (UX et UI, après audit sur le faux cœur) : dialogues à pied fixe et corps défilant, blocages en tête de l'aperçu, Vitesse « Mesure impossible », retour du Démarrage dans la ligne avec « Annuler », chiffres du Bilan et du Nettoyage alignés, mises en page stables, lien « Aller au contenu » ; reste la relecture à l'œil dans `npm run tauri dev`. **Spec 023 codée le 5 décembre 2026** (retours d'usage, ADR 0011) : progression de l'aperçu, programmes qui bloquent (fermer poliment ou laisser de côté), scan rapide sur MFT fragmentée, dossier d'un programme, file des mises à jour sans dialogue bloquant, avertissement antivirus, version 0.5.0 ; restent le scan rapide relancé sur ce PC avec l'invite UAC, et une fermeture vue par l'utilisateur. **Spec 024 codée le 5 décembre 2026** (mise à jour de Clean par GitHub, ADR 0012) : question au premier lancement, vérification à l'ouverture avec votre accord, bandeau, installation signée et relance, Réglages ; reste un passage réel d'une version à la suivante, une fois une version avec ce système publiée. **Spec 025 codée le 5 décembre 2026** (retours d'usage n° 2) : panneau « Activités » (`src/activite.ts`), temps des recherches, laisser de côté sans remesurer, refus regroupés, `$BadClus` et « Métadonnées de NTFS », winget 0x80073D28 ; reste un vidage et une mise à la corbeille suivis dans `npm run tauri dev`. **Spec 026 codée le 6 décembre 2026** (retours d'usage n° 3) : sélection du Nettoyage retenue, « Tout cocher », « Tout décocher », « Réinitialiser », éléments vides masqués, écran « Doublons », date de chaque analyse (`src/analyses.ts`, `quand()`) reprise au Bilan avec une barre, libellés harmonisés ; reste un coup d'œil dans `npm run tauri dev`. **Spec 027 codée le 6 décembre 2026** (retours d'usage n° 4) : journal à résultat court, carte de l'Espace disque colorée par famille (`parts` calculées par `vue_disque.rs` : catalogue et noms connus, classés une fois par analyse), légende de la carte, Bilan en colonnes ; reste un coup d'œil sur un vrai disque dans `npm run tauri dev`. **Spec 028 codée le 6 décembre 2026** (retours d'usage n° 5) : « Se recrée seul » coché d'office (sauf builds d'un projet actif) avec l'interrupteur `cocher-recree`, champ `explication` de chaque règle, programmes sans fenêtre expliqués et « Vérifier à nouveau » (`reverifier_apercu`), refus expliqués (`expliquerRefus`), 9 nouvelles règles (dont `hermes-medias`, lien `steam://flushconfig` de `steam-caches`) et `INVOKE_RACINE`, `.tauri` interdit, icône dossier (`ouvrir_emplacement`), messages du compactage de WSL en clair ; restent un vrai nettoyage avec refus et le compactage de WSL relus avec l'utilisateur. **Spec 029 codée le 6 décembre 2026** (usage des logiciels) : vue d'ensemble de Programmes (`src/programmes-stats.ts`), dernière utilisation par UserAssist (`usage.rs`, lecture seule du registre de l'utilisateur ; date du dossier pour les applis du Store, dite approximative ; BAM écarté), conseils en données (`conseils.rs`, `catalogue/programmes/conseils.toml` : préinstallé, rôle et doublon, pas utilisé depuis 183 jours, composant « Utile à d'autres programmes »), inscriptions orphelines de `SecurityCenter2` (`securite.rs`, script PowerShell constant en lecture seule ; la commande de retrait est montrée, jamais lancée), `clean programmes --stats` ; restent les vraies dates relues avec l'utilisateur. **Spec 030 codée le 6 décembre 2026** (journal par minute, `src/journal-groupes.ts`, dépliable ; pas de `clean journal`, donc pas de `--par-minute`). **Spec 031 codée le 6 décembre 2026** : `choisir` écarte (`EcarteVue`) au lieu de refuser, `executer` laisse de côté ce que retient un programme rouvert et le groupe de doublons modifié (`MisDeCoteVue`), erreur typée `ErreurNettoyage` (`expire`, `introuvable`, `general`, `cle`), relance automatique dans `agir()` (sous-ensemble de l'aperçu validé seulement, 3 au plus, `sousEnsemble` dans `activite-calcul.ts`) ; le cœur ne nomme pas encore d'élément fautif (`cle` toujours vide : seuls l'aperçu expiré et le faux cœur déclenchent une relance), la relance n'est pas notée au journal ; reste un vrai nettoyage avec un programme rouvert, avec l'utilisateur. **Specs 032 à 035 codées le 8 décembre 2026** (version 0.10.0, ADR 0013 à 0015) : entrées de démarrage orphelines retirées par Clean pour les vôtres (« Remettre l'entrée »), commande à copier pour les autres (`montrees.rs`, commandes montrées, jamais lancées) ; écran **Dépôts git** (`git.rs` : exécutable git de l'utilisateur, arguments constants, jamais de réseau ; `vue_depots.rs`, `src/depots.ts`, `clean depots`) ; écran **Sécurité** en lecture seule (`secrets.rs` et `catalogue/securite/`, jamais la valeur d'un secret ; `defender.rs`, aide élevée `--exclusions-defender` en lecture seule ; `ports.rs` ; `win/acl.rs` ; `vue_securite.rs`, `src/securite.ts`, `clean secrets`, code 5 si « À protéger ») ; huit règles du catalogue (conversations de Claude Code et Codex avec durée de conservation, scratch-workspaces, installateurs de Téléchargements, anciennes versions de Playwright, distributions WSL, `Windows.old` et vidages du système). Restent avec l'utilisateur : un retrait d'entrée orpheline, une passe des dépôts sur les vrais dossiers de projets, une recherche de secrets relue ensemble et la lecture des exclusions avec l'invite UAC. **Specs 036 et 037 codées le 8 décembre 2026** (version 0.11.0, ADR 0016) : toutes les entrées de démarrage se règlent (tâches de votre compte sans droits par `schtasks /Change`, entrées de tout le PC et autres tâches par l'aide élevée `--regler-demarrage` de `reglage_demarrage.rs`, une invite par lot ; « Désactiver les entrées conseillées », « Tout réactiver » ; tâches de Windows et entrées `verrou = true` intouchables ; jamais de suppression) ; avis de chaque port en écoute (`catalogue/securite/ports.toml`, `ports::avis` : « Normal », « Attendu », « À vérifier », conseils, services, éditeur, liens vers Programmes et Démarrage ; toujours en lecture seule). Restent avec l'utilisateur : une tâche et une entrée de tous les comptes réglées avec l'invite UAC, et les avis relus sur les vrais ports.

## Le produit

Un petit logiciel Windows qui répond en quelques secondes à « qu'est-ce qui remplit mon disque, et qu'est-ce que je peux vider sans rien casser ? ». Douze écrans : **Bilan** (l'accueil, sans note globale), **Nettoyage** (les emplacements connus du catalogue, rangés par famille : IA, développement, jeux, système, navigateurs et applis, synchronisation), **Espace disque** (carte de l'espace et classement), **Doublons** (copies identiques de plus de 100 Mo, après l'analyse de l'Espace disque), **Dépôts git** (copies de travail et branches fusionnées), **Programmes** (assistant de l'éditeur, puis fichiers laissés à la corbeille ; anciennes versions installées à côté d'une plus récente), **Vitesse** (points mesurés, seuils, outils de Windows, conseils, durée du démarrage ; trois gestes confirmés, rien d'autre changé), **Démarrage** (interrupteur `StartupApproved` ou `schtasks /Change` pour chaque entrée, invite de Windows pour celles de tout le PC), **Mises à jour** (winget, et pilotes de Windows Update montrés seulement), **Sécurité** (secrets en clair, Microsoft Defender et ses exclusions, ports en écoute ; lecture seule), **Journal et corbeille**, **Réglages**. Rien n'est supprimé sans aperçu ; tout passe par la corbeille ; Clean n'envoie rien (les mises à jour sont cherchées par les outils de Windows, au clic, et comparées par des règles fixes, sans IA).

## Organisation

```
crates/clean-core/   Bibliothèque sans interface : chemins et interdits, catalogue, mesure, aperçu, corbeille, journal,
                     disque.rs (arbre compact du disque entier), mft.rs (analyseur de la MFT), eleve.rs (aide élevée),
                     reglages.rs (reglages.json, sélecteur de dossiers), virtuels.rs (disques de WSL et Docker : trouver,
                     commandes, aide élevée `--compacter`), doublons.rs (candidats, empreintes SHA-256, cache
                     empreintes.json), rappel.rs (tâche planifiée du rappel, message de la notification),
                     programmes.rs (registre Uninstall, applis du Store, découpage des commandes, restes),
                     anciennes.rs (programmes installés en double, spec 021), usage.rs (dernière utilisation : UserAssist,
                     spec 029), conseils.rs (conseils des programmes, catalogue/programmes/conseils.toml), securite.rs
                     (inscriptions de Sécurité Windows, lecture seule),
                     demarrage.rs (Run, dossiers Démarrage, tâches, StartupApproved, conseils de catalogue/demarrage/),
                     logiciels.rs (winget : lecture des colonnes, codes, file), pilotes.rs (Windows Update en lecture
                     seule), sante.rs (état des disques), vitesse.rs (points de vitesse : script de lecture, seuils),
                     outils.rs (liste fermée des outils de Windows), powershell.rs (scripts constants, lecture seule),
                     diagnostic.rs (durée du démarrage : aide élevée `--duree-demarrage`, lecture seule, ADR 0009),
                     gestes.rs (les trois gestes de Vitesse, ADR 0010 ; win/alimentation.rs pour les plans),
                     categories.rs (catégorie d'un programme : vidéo, photo, bureautique…, d'après des règles en données),
                     icones.rs (icônes des programmes : sources, filtre des chemins, PNG ; win/icone.rs pour l'extraction),
                     fermeture.rs (fermer poliment les programmes qui bloquent un aperçu, ADR 0011 ; win/fenetres.rs),
                     montrees.rs (commandes montrées, jamais lancées), git.rs (dépôts git, ADR 0014), secrets.rs,
                     defender.rs, ports.rs (écran Sécurité, ADR 0015 ; win/acl.rs pour les droits d'un fichier ; avis des ports, spec 037),
                     reglage_demarrage.rs (aide élevée `--regler-demarrage`, ADR 0016)
                     (src/win/ : seuls appels Windows `unsafe` ; tests/ : garde-fous, mesure, catalogue, propriétés, vraie corbeille)
crates/clean-cli/    Ligne de commande : clean caches [--json], clean vider <cible> (aperçu), --oui pour agir, clean disque C:,
                     clean gros C:, clean doublons C:, clean programmes, demarrage, vitesse, logiciels, pilotes (JSON numéroté,
                     codes de sortie dans --help)
src-tauri/           L'application : src/service.rs (logique testable sans fenêtre), vue_disque.rs (niveau affiché de l'arbre),
                     vue_reglages.rs (Réglages, choix fermés), vue_virtuels.rs (compacter, Docker), vue_doublons.rs
                     (doublons par clés opaques, plus gros fichiers), vue_rappel.rs (rappel, `clean-app.exe --verifier`),
                     systeme.rs (trait Systeme : ce qui agit sur Windows, remplacé par un faux dans tests/entretien.rs),
                     vue_icones.rs (icônes par clés opaques, cache de la session), vue_programmes.rs, vue_depots.rs,
                     vue_securite.rs,
                     vue_demarrage.rs, vue_mises_a_jour.rs, vue_bilan.rs, vue_vitesse.rs,
                     mise_a_jour.rs (mise à jour de Clean par GitHub, ADR 0012 : greffon officiel, appelé par le cœur seulement),
                     src/lib.rs (commandes, simple colle)
src/                 Interface (Vite + TypeScript sans framework), socle shadcn, un module par écran (carte.ts : treemap,
                     reglages.ts, theme.ts : thème commun au bouton et aux Réglages, virtuels.ts : compacter et Docker,
                     doublons.ts : plus gros fichiers et doublons, bilan.ts, programmes.ts, vitesse.ts, demarrage.ts, majs.ts,
                     graphiques.ts : jauges, barres, colonnes, frises et schémas en HTML et CSS, sans dépendance,
                     activite.ts : panneau « Activités » des gestes longs et temps des recherches (spec 025 ;
                     activite-calcul.ts : temps restant, refus regroupés, sans DOM),
                     analyses.ts : date de la dernière analyse ou recherche et avancée, reprises au Bilan (spec 026),
                     memoire.ts : préférences de la fenêtre dans le stockage local (sélection, éléments vides, dates),
                     journal-jours.ts : place retirée par jour, sans DOM, journal-groupes.ts : journal par minute (spec 030),
                     programmes-stats.ts : vue d'ensemble et dernière utilisation des programmes (spec 029), duree.ts : durée du démarrage, sans DOM,
                     depots.ts : Dépôts git (spec 033), securite.ts : Sécurité (spec 034), copier.ts : boutons « Copier la commande »,
                     reperes.ts : vignettes (icône ou catégorie),
                     écart de version, icônes de classe de pilote, icones-programmes.ts : icônes demandées à
                     l'approche de l'écran) ;
                     api-simulee.ts et api-simulee-entretien.ts : faux cœur anonymisé du mode « essai » (tests-ui/ : Playwright)
catalogue/           Une règle TOML par cible (famille, emplacements, niveau, conséquence, méthode) ;
                     catalogue/demarrage/conseils.toml : conseils pour les programmes au démarrage ;
                     catalogue/programmes/categories.toml : catégories des programmes (spec 019)
                     catalogue/programmes/anciennes-versions.toml : familles des anciennes versions (spec 021)
                     catalogue/securite/ports.toml : ports et programmes connus, pour l'avis des écoutes (spec 037)
maquette/            Maquette HTML autonome, avec les mesures réelles et anonymisées du 3 décembre 2026 (disque.js)
docs/                PLAN.md, BENCHMARK.md, adr/, specs/, captures/
site/                Page de présentation statique (GitHub Pages, flux pages.yml) : vrais écrans pris sur le faux cœur
                     anonymisé (img/), Geist servie par le site, kit de mise en page copié dans assets/ (à ne pas modifier)
```

## Commandes

| Commande | Rôle |
| --- | --- |
| `cargo test --workspace` | Tests du cœur, du catalogue et des garde-fous (bac à sable, corbeille factice) |
| `cargo test --workspace -- --include-ignored --test-threads=1` | En plus : la vraie corbeille de Windows, avec restauration (l'intégration continue le fait toujours) |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lint, aucun avertissement accepté |
| `cargo fmt --all --check` | Mise en forme (`rustfmt.toml` : 120 colonnes) |
| `cargo run --release -p clean-cli -- caches` | Mesure du catalogue sur ce PC (lecture seule) |
| `cargo run --release -p clean-cli -- vider <cible>` | Aperçu seulement ; `--oui` met à la corbeille : jamais sans l'accord de l'utilisateur |
| `cargo run --release -p clean-core --example chrono -- <dossier>…` | Chronomètre la mesure exacte de dossiers |
| `cargo run --release -p clean-core --example chrono_catalogue` | Chronomètre chaque règle du catalogue (mesure rapide) |
| `cargo run --release -p clean-cli -- disque C: [--profondeur N]` | Arbre du disque entier, sans droits (lecture seule) |
| `cargo run --release -p clean-core --example chrono_disque -- C:` | Chronomètre le parcours du disque et la mémoire de crête |
| `cargo run --release -p clean-cli -- disque C: --rapide` | Scan rapide par la MFT, dans un terminal administrateur (lecture seule) |
| `cargo run --release -p clean-cli -- gros C:` | Les 100 plus gros fichiers (lecture seule) |
| `cargo run --release -p clean-cli -- doublons C:` | Doublons de plus de 100 Mo (lecture seule ; écrit le cache `%LOCALAPPDATA%\Clean\empreintes.json`) |
| `cargo run --release -p clean-cli -- depots [dossier]` / `secrets` | Copies de travail et branches git, secrets laissés en clair (lecture seule ; jamais la valeur d'un secret) |
| `cargo run --release -p clean-cli -- programmes` / `demarrage` | Programmes installés, programmes au démarrage (lecture seule) |
| `cargo run --release -p clean-cli -- vitesse [--json]` | Points de vitesse mesurés (lecture seule, une dizaine de secondes ; aucun réglage changé, aucun geste) |
| `cargo run --release -p clean-cli -- logiciels` / `pilotes` | Mises à jour proposées par winget, pilotes de Windows Update (lecture seule ; winget et Windows Update se connectent à Internet) |
| `npm ci` puis `npm run tauri dev` | Développement de l'application (vraies mesures, lecture seule tant qu'on ne valide rien) |
| `npm run essai` | La fenêtre dans le navigateur avec le faux cœur (`?scenario=premier`, `programme`, `trop-gros`, `refus`, `lien`, `charge`, `lent`, `uac-refusee`, `selecteur-annule`, `dossier-refuse`, `rapide-ouverture`, `docker-ouvert`, `creux-refuse`, `doublons-vide`, `rappel-refuse`, et pour l'entretien `conditions`, `winget-absent`, `desinstaller-annule`, `pc-gere`, `disque-alerte`, `sante-illisible`, pour les icônes `icones` et `icones-muettes`, et pour la vitesse `vitesse-en-ordre`, `vitesse-illisible`, `vitesse-lente`, `vitesse-gestes` (`uac-refusee` refuse aussi TRIM et la durée du démarrage), pour le journal `journal-rempli`, pour la spec 023 `apercu-lent`, `mft-illisible`, `maj-lente`, pour la spec 024 `maj-clean-question`, `maj-clean`, `maj-clean-portable`, et pour la spec 025 `vidage-lent`, pour la spec 028 `arriere-plan`, pour la spec 029 `sans-orpheline`, pour la spec 031 `emplacement-disparu`, `programme-rouvert`, `apercu-expire`, `erreur-element`, pour la spec 032 `demarrage-orphelines`, pour la spec 036 `demarrage-tout`, `tache-refusee`, pour la spec 033 `depots`, `git-absent`, pour la spec 034 `securite`, `securite-vide`, `exclusions-refusees`) |
| `npm test` puis `npm run test:ui` | Tests unitaires de l'interface, puis Playwright (axe-core, largeurs, thèmes) |
| `npm run tauri build -- --config src-tauri/tauri.essai.conf.json` | Installateur NSIS et exécutable portable, sans signature de mise à jour (`@tauri-apps/api` de la même version mineure que la crate `tauri`) ; seul le flux de version signe, avec la clé en secret GitHub |

Les tests destructifs ne touchent que leur bac à sable (`%TEMP%\clean-essai\…`) : les corbeilles d'essai refusent tout autre chemin. Les tests qui règlent la taille de la vraie corbeille ne tournent qu'avec `CLEAN_ESSAI_REGLER_CORBEILLE=1` (intégration continue), et la remettent comme avant. Le test d'égalité des deux scans ne tourne qu'avec `CLEAN_ESSAI_MFT_VOLUME` (un VHDX monté par l'intégration continue). Le compactage réel (VHDX créé, distribution factice au registre) ne tourne qu'avec `CLEAN_ESSAI_COMPACTER=1` (intégration continue), la vraie tâche planifiée du rappel qu'avec `CLEAN_ESSAI_RAPPEL=1`, la désinstallation d'un faux programme inscrit dans HKCU qu'avec `CLEAN_ESSAI_DESINSTALLER=1`, le réglage d'une entrée de démarrage factice qu'avec `CLEAN_ESSAI_DEMARRAGE=1` (intégration continue), la recherche réelle des pilotes qu'avec `CLEAN_ESSAI_RESEAU=1` (flux `essais-reseau.yml`, à la main et chaque semaine), les gestes de Vitesse qu'avec `CLEAN_ESSAI_ALIMENTATION=1` (le plan d'avant est remis), `CLEAN_ESSAI_TRIM=1` et `CLEAN_ESSAI_DEFENDER=1` (intégration continue), la fermeture polie d'un Bloc-notes lancé par le test qu'avec `CLEAN_ESSAI_FERMETURE=1` (intégration continue ; jamais de fermeture de programmes réels sur un PC de développement). **Jamais sur ce PC** : `wsl --shutdown`, mode creux, `fstrim`, compactage, `docker … prune`, création de la tâche du rappel (`schtasks /Create`), désinstallation, désactivation d'une entrée de démarrage, `winget upgrade` ou `install`, changement du plan d'alimentation, `fsutil behavior set`, analyse lancée par `MpCmdRun` : seulement dans l'intégration continue, ou par l'utilisateur lui-même.

## Façon de travailler

1. **Lire avant d'écrire** : `docs/PLAN.md`, la spec concernée dans `docs/specs/` et les fichiers touchés.
2. **Une fonctionnalité = une spec courte** (`docs/specs/NNN-nom.md`, modèle dans `docs/specs/README.md`), validée par l'utilisateur, **puis les tests, puis le code**.
3. **Une décision structurante** (dépendance, format, API Windows, droits, distribution) = un ADR dans `docs/adr/NNNN-titre.md`. Pas de nouvelle crate ni de paquet npm sans besoin concret.
4. **Petits changements ciblés**, un sujet par commit. Logique dans `clean-core` (testable sans Windows réel quand c'est possible), effets de bord aux bords.
5. **Sous-agents** seulement si l'utilisateur le demande ; leur attribuer des fichiers distincts.
6. **Ce fichier est la mémoire partagée du projet** : le mettre à jour quand une règle ou une commande change, en restant court. `CLAUDE.md` ne fait que l'importer.
7. **Rendre compte honnêtement** : ce qui a changé, ce qui a été vérifié, ce qui ne l'a pas été. Ne jamais annoncer une mesure de vitesse, une taille ou une suppression qui n'a pas été faite.

## Règles

### Ne rien casser (prioritaire sur tout le reste)

- **Aucune suppression directe** : Clean déplace vers la corbeille ; le seul geste définitif est « Vider la corbeille », confirmé à part (ADR 0002). Une commande officielle qui supprime sans corbeille (`pnpm store prune`, `docker system prune`, `conda clean`) n'est lancée qu'après un aperçu qui dit « Définitif ».
- **Aperçu obligatoire** : la liste exacte des fichiers retirés et le total, toujours, y compris en ligne de commande (`--essai` par défaut, `--oui` pour agir).
- **Jamais traverser une jonction ni un lien symbolique**, ni pendant le scan ni pendant le déplacement ; un point d'analyse est traité comme une entrée à part entière, jamais comme son dossier cible.
- **Liste d'interdits codée en dur**, vérifiée juste avant chaque déplacement, sur le chemin canonique : racine d'un disque, `C:\Windows` hors cibles du catalogue, `Program Files` et `Program Files (x86)`, `ProgramData` hors cibles, le profil utilisateur lui-même et ses dossiers connus (Documents, Images, Bureau…).
- **Synchronisation** : Google Drive (`DriveFS`), OneDrive et Dropbox sont en information seulement ; Clean n'y touche jamais (un fichier pas encore envoyé serait perdu). Les lecteurs virtuels (G: de Drive) ne sont jamais scannés.
- **Jeux** : désinstallation par le lanceur (Steam, Epic, EA, Ubisoft, GOG) ; Clean ne déplace jamais un dossier de jeu.
- **Programmes en cours** : l'aperçu liste ceux de la règle et tout programme lancé depuis les dossiers retirés (exécutable ou ligne de commande) ; `--oui` refuse tant qu'ils tournent. **Jamais de fermeture forcée** (ni `TerminateProcess`, ni `taskkill`, test qui lit les sources) : à votre clic, Clean peut seulement demander à un programme à fenêtre noté par l'aperçu de se fermer, comme un clic sur sa croix (`WM_CLOSE`, ADR 0011), jamais à Clean, à l'Explorateur ni au bureau de Windows. Sinon, l'aperçu laisse de côté ce qu'il utilise.
- **Fichiers verrouillés** : sautés, comptés et annoncés (« 312 Mo non retirés : fichiers en cours d'utilisation ») ; jamais de fermeture forcée d'un programme.
- **Corbeille trop petite** : vérifier sa capacité avant d'agir ; si tout n'y tient pas, le dire et proposer de l'agrandir, sans jamais laisser Windows supprimer en silence.
- Tout changement du code de déplacement ou des interdits s'accompagne de tests sur un dossier temporaire piégé (jonction vers un dossier « précieux », lien symbolique, fichier verrouillé, chemin de plus de 260 caractères, nom Unicode).

### Mesurer juste

- Afficher la **taille sur le disque** (ce que la suppression libère), pas la taille apparente.
- Un fichier à plusieurs liens physiques n'est compté qu'une fois ; les fichiers « disponibles en ligne seulement » ne comptent pas.
- Chaque taille affichée vient d'une mesure ; aucune estimation présentée comme une mesure.

### Vitesse (budgets, vérifiés par les bancs)

- Emplacements du catalogue : moins de 2 s (sans droits, 4,5 à 6 s mesurés : le plafond est l'ouverture des dossiers par Windows ; la liste utilise la mesure rapide et s'affiche au fil de l'eau, l'aperçu utilise la mesure exacte). Disque entier par la MFT : moins de 5 s pour un million de fichiers sur SSD NVMe. Disque entier sans droits : moins de 30 s pour un million de fichiers (référence du 3 décembre 2026 : 3,1 millions de fichiers en 60 s avec un parcours C# parallèle).
- Mémoire : moins de 250 Mo pour deux millions de fichiers (nœuds indexés dans un tableau, noms dans un seul tampon).
- L'interface ne reçoit que le niveau affiché, jamais l'arbre entier ; la carte de l'espace est dessinée en `canvas`, les listes sont virtualisées.

### Catalogue

- Une règle TOML par cible dans `catalogue/` : identifiant, famille, nom affiché, emplacements (avec variables d'environnement et emplacements configurés : `HF_HOME`, `OLLAMA_MODELS`, `npm config get cache`, bibliothèques Steam), niveau (`se-recree`, `a-verifier`, `information`), conséquence en une phrase, méthode, programmes à fermer.
- Règles génériques d'abord (caches Electron et Chromium, dossiers `*-updater`, copies de PyTorch, dossiers de build des projets) ; une règle dédiée seulement pour ce que le générique ne voit pas.
- Chaque règle a un test sur une arborescence factice.

### Droits et confidentialité

- Clean démarre sans droits. L'élévation n'est demandée qu'au clic sur « Scan rapide » (ADR 0003) sur « Lire la durée du démarrage… » (ADR 0009) et sur « Lire les exclusions… » de Defender (ADR 0015), où la partie élevée **ne fait que lire**, au réglage d'une entrée de démarrage de tout le PC ou d'une tâche d'un autre compte (ADR 0016 : l'aide ne reçoit que des identifiants, relit les entrées et ne change que leur état), au geste « Réactiver TRIM… » (ADR 0010, `fsutil` aux arguments fixes), et au compactage classique d'un disque virtuel (spec 008), où l'aide ne reçoit qu'un identifiant (`wsl:{GUID}` ou `docker`), relit elle-même le chemin et ne fait que compacter ce disque. Un assistant de désinstallation ou un installateur de winget demande ses droits lui-même, par Windows.
- **Clean n'envoie aucune donnée** (ADR 0006) : aucune télémétrie ; winget et Windows Update se connectent, au clic. Seul code réseau de Clean : le greffon de mise à jour (ADR 0012), qui lit l'adresse fixe du manifeste sur GitHub, à l'ouverture seulement avec votre accord (réglage `verifier_maj_clean`, revérifié par le cœur), et n'installe qu'un fichier signé par la clé de Clean ; la fenêtre n'a aucune permission du greffon. `scripts/verifier-publication.mjs reseau` refuse toute autre bibliothèque réseau ou adresse. Journal et réglages dans `%LOCALAPPDATA%\Clean`.
- **Agir sur le système par le geste officiel** (ADR 0007) : l'`UninstallString` déclaré (jamais `QuietUninstallString`), `StartupApproved` (jamais de suppression d'entrée), winget une mise à jour à la fois ; la fenêtre n'envoie que des identifiants. Pour la vitesse (spec 015), Clean ouvre l'outil de Windows, pris dans la liste fermée de `outils.rs` ; il ne fait lui-même que les trois gestes de `gestes.rs` (spec 020, ADR 0010), seulement quand la dernière mesure les propose, après confirmation, notés au journal.
- **Dépôt public : aucune donnée personnelle** dans le code, les docs, les captures, les jeux de test ni les commits (nom d'utilisateur, noms de projets, de modèles ou de dossiers personnels). Une mesure réelle est anonymisée avant d'être publiée (`Users\Utilisateur`, `projet-b`, « Modèle 3D »…) ; relire les captures avant de les committer.

### Rust

- Édition 2024, `unsafe_code` refusé dans tout l'espace de travail (`forbid` dans `clean-cli`), sauf dans le module des appels Windows (`clean-core/src/win/`), où chaque bloc `unsafe` porte un commentaire `// SÛRETÉ :` qui dit pourquoi il l'est.
- Erreurs typées (`thiserror`) dans le cœur, `anyhow` seulement dans les exécutables ; pas d'`unwrap` ni d'`expect` hors des tests.
- Appels Windows par la crate `windows` (Microsoft), pas de crate non maintenue.

### Interface

- **Socle commun des applis perso** : `src/styles/socle-shadcn.css` est une copie du maître `perso/socle/socle-shadcn.css`, à ne pas modifier ici. Inter (fichiers locaux), une seule couleur de marque : olive, `--marque: oklch(0.5 0.118 120)`, `--marque-sombre: oklch(0.8 0.14 120)`. Couleurs de données : une par famille (`--f-ia`, `--f-dev`, `--f-jeux`, `--f-systeme`, `--f-nav`, `--f-sync`), en jetons, définies en clair et en sombre, jamais seules porteuses d'information (nom ou icône à côté). Jamais de violet.
- Barre latérale dès 900 px, onglets en bas en fenêtre étroite ; un seul bouton principal par zone ; thème commun (`skazy-outils:theme`, bouton `#bouton-theme` à trois états).
- **Pilules** : rayon égal à la moitié de la hauteur, jamais 999px. **Pas d'emoji** : icônes Lucide au trait, décoratives (`aria-hidden`).
- **Textes** : français, vouvoiement, titres qui nomment la chose, boutons « verbe + objet ». Aucun titre, bouton, lien, onglet ni badge ne commence par « Ce qui » ou « Ce que » : on nomme la chose (« Nettoyage », « Fichiers laissés par… », « Voir l’aperçu ») ; glossaire dans la spec 016, test Playwright. Typographie : ’, « », espace insécable avant `: ; ! ? » %` et entre un nombre et son unité (« 39,1 Go »), décimales à virgule ; dans le code, la séquence `\u00a0`, jamais le caractère invisible.
- **Icônes des programmes** (spec 018, ADR 0008 ; spec 019) : lues par le cœur dans des fichiers locaux filtrés, jamais téléchargées ; la fenêtre ne demande que des clés opaques. À défaut, l'icône de la catégorie, au trait, d'une seule teinte. Le faux cœur ne rend aucune icône par défaut (`?scenario=icones` : formes synthétiques), jamais le logo d'une marque. Les règles de catégorie ne citent que des logiciels connus du grand public.
- **Visuels** (spec 017) : par `src/graphiques.ts`. Un visuel ne montre qu'une mesure (jamais une note ni un score) et dit ses chiffres dans son nom accessible ; marques fines (8 px dans les listes), 2 px entre segments, une légende ou un nom à côté de chaque couleur, le texte en jetons de texte.
- **Accessibilité** : WCAG 2.2 AA, clavier, focus visible, `prefers-reduced-motion`, une seule `h1` par écran.
- **Français partout** : identifiants, commentaires, messages de commit (Conventional Commits : `feat(scan): …`, `fix(corbeille): …`). Exceptions : noms imposés par Windows, Rust ou les crates.

## Vérification

- Cœur : tests des règles du catalogue, des garde-fous de suppression (dossier piégé), de l'agrégation des tailles (liens physiques, fichiers en ligne seulement).
- Vitesse : `cargo bench` comparé à la référence du benchmark et, sur la machine de l'utilisateur, à WizTree (écart de moins de 1 % sur le total).
- Interface : clair et sombre, 320, 390, 820 et 1440 px de large, axe-core sans violation, aucune erreur dans la console, aucun débordement horizontal.
- Avant chaque version : un vrai cycle sur un compte de test (scan, mise à la corbeille, restauration, vidage), et l'installateur lancé sur un Windows 11 propre.

## Git et publication

**Publier une version** : changer `version` dans le `Cargo.toml` de l'espace de travail (seul endroit), écrire sa section dans `CHANGELOG.md` (`## X.Y.Z (date)`), committer, puis pousser le tag `vX.Y.Z`. Le flux `.github/workflows/version.yml` relance tous les tests, construit sans chemin de la machine (`--remap-path-prefix`), contrôle (`scripts/verifier-publication.mjs` : taille, droits, données personnelles, bibliothèques réseau), installe et désinstalle pour de vrai (`scripts/essai-installateur.ps1`, intégration continue seulement), puis crée une Release **en brouillon** : l'utilisateur la publie à la main. Jamais de version construite sur un PC personnel (les binaires contiendraient ses chemins). **Mise à jour de Clean** (spec 024) : le flux signe l'installateur avec la clé de mise à jour (secrets `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` ; sauvegarde gardée par l'utilisateur hors du dépôt, jamais committée) et joint `latest.json` (`scripts/manifeste-mise-a-jour.mjs`) ; les copies installées ne voient une version qu'une fois sa Release publiée.

- Dépôt **public** `gharel/clean` (licence MIT), branche `main`. Versions publiées sur GitHub Releases (installateur NSIS par utilisateur, sans droits, et exécutable portable), sans signature de code au départ : SmartScreen avertira au premier lancement.
- Intégration continue GitHub Actions sur `windows-latest` (fmt, clippy, tests), actions épinglées par SHA.
- Ne pas committer `target/`, `node_modules/`, `dist/`, `.env`, identifiants ni réglages d'IDE.
- Fins de ligne LF (`.gitattributes`), même avec `core.autocrlf=true`.
- Pas de `push --force`, de `reset --hard` ni de réécriture d'historique sans demande explicite.
