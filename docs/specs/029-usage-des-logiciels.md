# 029 : usage des logiciels (statistiques, dernière utilisation, conseils)

- Statut : codée le 6 décembre 2026 (rédigée le même jour, à votre demande). Écart : BAM n'est pas lu (droits et durée trop courte) ; la dernière utilisation vient de UserAssist, et pour une appli du Store de la date de son dossier, dite approximative ; `securite.rs` passe par un script PowerShell constant en lecture seule, pas par `win/`. Autres écarts (26 décembre 2026) : la dernière partie des lanceurs de jeux et la date d'accès de l'exécutable ne sont pas lues ; la carte des inscriptions orphelines est dans Programmes seulement, pas dans Vitesse.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 010 (programmes installés et leurs restes), spec 014 (Bilan), spec 019 (catégories et icônes), spec 021 (anciennes versions), spec 023 (dossier d'un programme), ADR 0006 (Clean n'envoie rien).

## Contexte

Vos demandes :

1. Des **statistiques** sur les logiciels installés : combien, quelle place, de quelles catégories, installés quand.
2. La **dernière utilisation** de chaque logiciel, pour repérer ceux qui ne servent plus.
3. Des **conseils sur l'utilité** des logiciels : lesquels garder, lesquels se demander, lesquels font doublon.

Cas réel qui a motivé un point de cette spec : un antivirus désinstallé par l'outil de son éditeur reste inscrit dans Sécurité Windows (entrée orpheline dans le Centre de sécurité, programme absent du disque). Clean ne le voit nulle part aujourd'hui.

Résultat visé : en un coup d'œil, savoir ce qui occupe le PC, ce qui dort, et ce qui mérite qu'on se pose la question, sans note ni score, sans rien désinstaller à votre place.

## Principes (inchangés, rappelés)

- **Lecture seule.** Cette spec n'ajoute aucune écriture : ni registre, ni fichier, ni service. La désinstallation reste celle de la spec 010 (assistant de l'éditeur, au clic, puis restes à la corbeille).
- **Rien n'est envoyé** (ADR 0006) : pas de base en ligne, pas d'IA. Les conseils viennent d'un catalogue écrit en données, public et générique.
- **Ni note ni score.** Des faits (date, taille, nombre de lancements quand Windows le sait) et un conseil rédigé, avec sa raison.
- **Jamais de liste réelle** des logiciels d'un PC dans le dépôt : exemples fictifs dans le faux cœur et les tests.
- **Aucun titre, bouton ni badge** ne commence par « Ce qui », « Ce que » ou « Ce qu’ ».

## Décisions

### 1. Statistiques (en tête de l'écran Programmes)

Une bande de chiffres, puis deux graphiques simples (`src/graphiques.ts`, couleurs de famille, jamais de violet) :

- **Chiffres** : nombre de programmes (dont applis du Store), place totale mesurée (taille déclarée en secours, marquée « déclarée »), nombre « Pas utilisés depuis 6 mois », nombre « À vous de voir » (conseils, § 3).
- **Place par catégorie** (catégories de la spec 019) : barres horizontales triées, la catégorie et sa taille écrites en mots à côté de chaque barre ; « Autre » en dernier.
- **Installations dans le temps** : colonnes par mois sur 24 mois, d'après la date d'installation (les dates approximatives de la spec 010 sont comptées et signalées en note).
- **Les 10 plus gros** : liste, avec lien vers la ligne du programme.
- Au **Bilan** (spec 014) : une carte « Logiciels » reprend le nombre, la place et « Pas utilisés depuis 6 mois », avec un lien vers Programmes.
- `clean programmes --stats` : les mêmes chiffres en texte (ligne de commande).

### 2. Dernière utilisation

Chaque programme reçoit `derniere_utilisation` (date ou `null`) et `source_utilisation` (d'où vient la date), affichés dans sa ligne : « Utilisé le 3 nov. », « Pas utilisé depuis 8 mois », « Jamais vu lancé », ou « Inconnu » quand aucune source ne sait.

Sources, toutes en lecture seule et sans droits administrateur sauf mention, de la plus fiable à la moins fiable ; la date la plus récente l'emporte :

| Source | Ce qu'elle donne | Limites |
|---|---|---|
| **UserAssist** (`HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{GUID}\Count`, noms en ROT13) | Dernier lancement et nombre de lancements des exécutables lancés par l'Explorateur (menu Démarrer, bureau, barre des tâches) | Ne voit pas un programme lancé par un autre (ligne de commande, service, lanceur de jeux) ; vidé si l'historique est désactivé |
| **BAM** (`HKLM\SYSTEM\CurrentControlSet\Services\bam\State\UserSettings\<SID>`) | Dernière exécution de chaque exécutable, tous modes de lancement | Lisible selon les droits (à vérifier sur un compte standard : sinon, lu seulement par l'aide élevée déjà demandée au clic, ADR 0005) ; gardé quelques jours à quelques semaines seulement |
| **Lanceurs de jeux** (déjà lus, spec 003) | Dernière partie (Steam, Epic, GOG…) | Jeux seulement |
| **Applis du Store** (`Get-AppxPackage` n'a pas de date d'usage) | Date de modification du dossier `LocalState` du paquet | Approximation, signalée « approximative » |
| **Date d'accès de l'exécutable** | `LastAccessTime` du fichier principal | Peu fiable (mise à jour différée ou désactivée par Windows) : utilisée seulement si rien d'autre, et dite « approximative » |

- Le rapprochement programme ↔ exécutables se fait par le dossier d'installation (`InstallLocation`, ou le dossier de `DisplayIcon` / de l'exécutable de désinstallation, comme `dossier_a_ouvrir`) : tout exécutable sous ce dossier compte pour ce programme.
- **Prefetch** (`C:\Windows\Prefetch`) est écarté : droits administrateur et format binaire à décoder ; à reconsidérer seulement si les sources ci-dessus laissent trop de « Inconnu ».
- **Jamais** l'historique d'activité ni la télémétrie de Windows.
- Les composants (pilotes, runtimes, redistribuables, composants de Windows, spec 019) n'ont pas de dernière utilisation : ils servent sans être lancés. Leur ligne dit « Utilisé par d'autres programmes ».
- Un filtre « Pas utilisés depuis… » (3 mois, 6 mois, 1 an) et un tri par dernière utilisation dans Programmes.

### 3. Conseils sur l'utilité

Un nouveau catalogue `catalogue/programmes/conseils.toml`, générique (logiciels connus du grand public seulement), lu comme `categories.toml` (mots entiers, sans casse, dans le nom, l'éditeur et l'identifiant). Chaque programme reçoit au plus un conseil, avec sa raison écrite :

| Conseil | Quand | Exemple de raison |
|---|---|---|
| **À garder** | Composant dont d'autres dépendent : runtimes, redistribuables, pilotes, .NET, WebView2 | « D'autres programmes en ont besoin pour démarrer. » |
| **Préinstallé, souvent inutile** | Logiciels d'essai et utilitaires ajoutés par le fabricant : antivirus en essai, jeux préinstallés, lanceurs de promotions | « Version d'essai installée avec le PC ; Microsoft Defender protège déjà Windows. » |
| **Fait doublon** | Plusieurs programmes de la même famille de rôle : deux antivirus, plusieurs lecteurs PDF, plusieurs outils de compression, plusieurs nettoyeurs | « Deux antivirus actifs se gênent : gardez-en un seul. » |
| **Pas utilisé depuis longtemps** | Dernière utilisation connue de plus de 6 mois (§ 2), hors composants | « Pas lancé depuis 8 mois et 2,4 Go : à désinstaller si vous n'en avez plus besoin. » |
| **Ancienne version** | Déjà repéré par la spec 021 | (inchangé) |

- Familles de rôle du catalogue (pour « Fait doublon ») : `antivirus`, `lecteur-pdf`, `compression`, `nettoyeur`, `navigateur`, `lecteur-video`, `suite-bureautique`, `messagerie`. Un rôle n'est en doublon que si au moins deux programmes de ce rôle sont installés ; les navigateurs ne sont jamais conseillés au retrait (on en garde souvent deux), seulement comptés.
- Les conseils sont des **suggestions** : badge neutre ou d'avertissement, jamais d'action automatique, jamais de case cochée d'office. Le bouton reste « Désinstaller… » (spec 010).
- Les conseils « préinstallé » ne visent que des familles décrites de façon générique (essais d'antivirus, utilitaires de fabricant) : pas de jugement sur un éditeur au-delà d'un fait vérifiable.

### 4. Antivirus fantôme (inscription orpheline dans Sécurité Windows)

- Le cœur lit, en lecture seule, `root\SecurityCenter2` (`AntiVirusProduct`, `FirewallProduct`, `AntiSpywareProduct`) : nom, état (`productState`) et chemin de l'exécutable qui rend compte.
- Une inscription dont l'exécutable **n'existe plus** et qu'aucun programme installé ne porte est montrée dans une carte « Inscriptions orphelines dans Sécurité Windows » (Programmes et Vitesse, point « antivirus » de la spec 020) : « Antivirus Exemple est encore inscrit dans Sécurité Windows, mais ses fichiers ont disparu. »
- Clean **ne la retire pas** (écriture dans WMI, droits administrateur, hors de ses gestes). Il explique le geste :
  1. relancer l'outil de suppression de l'éditeur, puis redémarrer ;
  2. si l'inscription reste : la commande PowerShell à lancer soi-même en administrateur, montrée repliée avec un bouton « Copier » (`Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct -Filter "displayName='<nom>'" | Remove-CimInstance`, idem pour `FirewallProduct`), puis redémarrer.
- Lire `productState` : le bit « actif » et le bit « à jour » donnent l'état écrit (« Actif », « Désactivé », « Pas à jour ») ; deux antivirus actifs déclenchent le conseil « Fait doublon ».

## Hors champ

- Désinstaller en lot, désinstaller en silence, ou désinstaller sur conseil sans clic : jamais.
- Mesurer le temps d'utilisation (durée de premier plan) : demande une surveillance continue, contraire à Clean qui ne tourne pas en fond.
- Toute base de réputation en ligne.

## Critères d'acceptation

### Statistiques

- [ ] La bande de chiffres, la place par catégorie, les installations par mois et les 10 plus gros s'affichent de 320 à 1440 px, en clair et en sombre, sans violation axe.
- [ ] Chaque barre et chaque colonne porte son chiffre en mots (la couleur n'est jamais seule porteuse d'information) ; un tableau équivalent est lisible au clavier.
- [ ] La carte « Logiciels » du Bilan reprend les mêmes nombres que Programmes.
- [ ] `clean programmes --stats` donne les mêmes totaux que l'écran.

### Dernière utilisation

- [ ] UserAssist est décodé (ROT13, structure `Count` de Windows 10 et 11 : nombre de lancements et `FILETIME`) et testé sur un faux registre.
- [ ] La date la plus récente des sources l'emporte ; la source est dite (« d'après le menu Démarrer », « d'après Steam », « approximative »).
- [ ] Un composant (pilote, runtime) affiche « Utilisé par d'autres programmes », jamais « Pas utilisé ».
- [ ] Le filtre et le tri par dernière utilisation fonctionnent ; « Inconnu » est trié à part, jamais confondu avec « ancien ».
- [ ] Aucune écriture : un test lit les sources et vérifie qu'aucun appel d'écriture du registre n'existe dans le code ajouté.

### Conseils

- [ ] `conseils.toml` est validé au chargement (identifiants uniques, mots en minuscules, rôle connu), comme `categories.toml`.
- [ ] « Fait doublon » n'apparaît qu'avec au moins deux programmes du même rôle ; jamais pour les navigateurs.
- [ ] Aucun conseil ne coche, ne lance ni ne désinstalle quoi que ce soit.
- [ ] Le dépôt ne contient aucune liste réelle de logiciels : `scripts/verifier-publication.mjs` et le contrôle des données personnelles passent.

### Antivirus fantôme

- [ ] Une inscription dont l'exécutable manque est montrée avec son nom et son chemin ; une inscription valide ne l'est pas.
- [ ] La commande de retrait est affichée, jamais exécutée par Clean ; le texte dit qu'il faut les droits administrateur et un redémarrage.
- [ ] Testé avec un faux `SecurityCenter2` (trait du cœur, comme `Outils` pour WSL).

## Fichiers touchés (prévus)

- `crates/clean-core/src/programmes.rs` (dernière utilisation, rapprochement par dossier), nouveau `crates/clean-core/src/usage.rs` (UserAssist, BAM, dates d'accès), nouveau `crates/clean-core/src/securite.rs` (`SecurityCenter2`, sous `win/` pour les appels WMI)
- `catalogue/programmes/conseils.toml` (nouveau)
- `src-tauri/src/vue_programmes.rs` (`ProgrammeVue` : `derniere_utilisation`, `source_utilisation`, `conseil`), `src-tauri/src/vue_bilan.rs` (carte Logiciels)
- `src/programmes.ts`, `src/bilan.ts`, `src/graphiques.ts`, `src/types.ts`, `src/api-simulee-entretien.ts` (exemples fictifs)
- `crates/clean-cli` (`programmes --stats`)
- Tests : `crates/clean-core/tests/usage.rs`, `src-tauri/tests/entretien.rs`, `tests-ui/entretien.spec.ts`
- `CHANGELOG.md`, `AGENTS.md`, `README.md`

## Vérification

- `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace` (jamais `--include-ignored` en local), `npm test`, Playwright sur le faux cœur.
- Sur ce PC, en lecture seule : `clean programmes --stats`, comparer quelques dates avec l'usage réel ; vérifier que l'inscription orpheline d'antivirus est détectée.
- Rien n'est désinstallé ni retiré pendant la vérification.
