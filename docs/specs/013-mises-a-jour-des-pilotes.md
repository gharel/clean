# 013 : pilotes proposés par Windows Update

- Statut : proposée le 4 décembre 2026, révisée après la relecture du même jour, codée le même jour ; reste la vérification à la main avec l'utilisateur
- Étape : 4 (docs/PLAN.md § 6), entretien du PC

## Contexte

Windows Update propose des pilotes plus récents, mais les range dans « Options avancées > Mises à jour facultatives », où peu de gens vont. Sur ce PC, la recherche en trouve 5, dont 3 micrologiciels (mesure du 4 décembre 2026, en 28,5 s, sans droits). Les outils du commerce vont chercher des pilotes sur des sites tiers, avec le risque d'un pilote générique ou mal adapté. L'ADR 0006 décide que Clean ne passe que par Windows Update, et **en lecture seule** : Clean montre et compare, Windows Update installe.

## Critères d'acceptation

### Chercher

- [ ] Le bouton « Chercher les pilotes » interroge l'agent Windows Update (critère `IsInstalled=0 and Type='Driver' and IsHidden=0`), sans droits, par un script PowerShell constant écrit dans le cœur (aucun argument venu de la fenêtre). Le texte sous le bouton dit : « Clean n'envoie rien. Windows Update interroge les serveurs de Microsoft. » **Rien n'est cherché à l'ouverture ni en arrière-plan.**
- [ ] La recherche affiche son avancée (indéterminée, elle dure souvent 30 s) et peut être abandonnée. Une erreur de l'agent (service arrêté, stratégie, pas de réseau) est traduite en une phrase, avec son code.
- [ ] Le bouton « Ouvrir Windows Update » (`ms-settings:windowsupdate-optionalupdates`) est toujours présent : c'est là qu'on installe.

### Afficher

- [ ] Chaque pilote affiche :
  - le périphérique et la classe en français (« Affichage », « Son », « Réseau », « Micrologiciel (programme interne du matériel) »…) ;
  - le fabricant et la date du pilote proposé ; sa version seulement « d'après le titre » (Windows Update ne la donne pas à part) ;
  - la taille du téléchargement, donnée par Windows Update ;
  - **le pilote installé** pour ce périphérique (version et date), retrouvé par son identifiant matériel, ou « inconnu ».
- [ ] La comparaison se fait par la **date** : un pilote proposé plus ancien que l'installé est marqué « plus ancien que le vôtre : inutile ».
- [ ] Un micrologiciel est marqué « À installer depuis Windows Update, PC branché sur secteur ; il peut demander la clé de récupération BitLocker ».
- [ ] Quand rien n'est proposé : « Windows Update n'a rien de plus récent pour votre matériel. Pour une carte graphique, l'application de son fabricant peut proposer un pilote plus récent. »
- [ ] Si le PC est géré par une organisation (stratégie `UseWUServer` ou `ExcludeWUDriversInQualityUpdate`), l'écran le dit : « Votre organisation gère les mises à jour de ce PC ».

### Ligne de commande

- [ ] `clean pilotes [--json]` lance la recherche et affiche le résultat (lecture seule, `format: 1`).

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Un pilote d'une autre source que Windows Update | Le cœur n'a aucun autre moyen d'obtenir un pilote ; le contrôle de publication refuse toute bibliothèque ou feature réseau |
| Une installation, un téléchargement ou un redémarrage lancés par Clean | Le script n'utilise que `IUpdateSearcher` ; un test lit le script et refuse `Download`, `Install`, `CreateUpdateInstaller`, `CreateUpdateDownloader` ; le contrôle de publication refuse les appels d'arrêt du système (`ExitWindowsEx`, `InitiateSystemShutdownExW`) |
| Une conclusion fausse sur la comparaison | Pilote installé inconnu : pas de comparaison ; dates égales : « même date » ; tests sur des valeurs factices |
| Une recherche lancée sans clic | Test du service : rien à l'ouverture ni par `--verifier` |

## Vérification

1. Tests du cœur : lecture du JSON rendu par le script (valeurs factices), traduction des classes et des codes, comparaison des dates, version tirée du titre.
2. Flux `essais-reseau.yml` : recherche réelle avec le service Windows Update réactivé sur le runner (il y est désactivé par défaut).
3. Playwright : partie pilotes de l'écran Mises à jour (recherche, liste, micrologiciel, rien de plus récent, PC géré), 4 largeurs, 2 thèmes, axe-core, clavier.
4. **Sur ce PC, avec vous** : recherche réelle, comparaison avec la page « Mises à jour facultatives » de Windows Update (même liste attendue).

## Hors périmètre

- **Installer un pilote depuis Clean** (relecture du 4 décembre 2026, ADR 0006) : micrologiciels et BitLocker, point de restauration qui « réussit » sans rien créer s'il en existe un de moins de 24 h, PC gérés, aucun essai possible dans l'intégration continue. À reconsidérer après un essai réel avec l'utilisateur, avec une aide élevée dédiée.
- Sites des fabricants, bases de pilotes tierces.
- Masquer un pilote (« ne plus proposer ») : cela se fait dans Windows Update.
- Lister l'âge de tous les pilotes installés : un vieux pilote qui marche n'a pas à être changé.

## Relecture du 4 décembre 2026

Les trois relecteurs ont conclu, chacun de son côté, qu'il fallait sortir l'installation : c'est fait. Retenu aussi : comparaison par la date (l'agent ne donne pas la version), version « d'après le titre », micrologiciels renvoyés à Windows Update avec l'avertissement BitLocker, message pour les cartes graphiques, PC géré signalé, essais réels hors de la chaîne de version.

## Notes de livraison

Codée le 4 décembre 2026 (version 0.4.0).

- **Cœur** : `crates/clean-core/src/pilotes.rs`. Recherche par l'agent Windows Update (script PowerShell constant, en lecture seule : un test refuse `Download`, `Install` et toute écriture), comparée aux pilotes installés : « Plus récent », « Même date », « Plus ancien : inutile » ; avertissement pour un micrologiciel (secteur, clé BitLocker). Clean montre seulement : l'installation se fait dans Windows Update, que Clean ouvre.
- **Service et fenêtre** : dans `vue_mises_a_jour.rs` et `src/majs.ts`, avec « Arrêter la recherche ».
- **Lu sur ce PC** (lecture seule, `clean pilotes`) : environ 45 s ; des pilotes et micrologiciels proposés, chacun comparé à celui installé, les micrologiciels avec leur avertissement.
- **Vérifié** : tests du cœur (comparaison, script en lecture seule), Playwright (pilotes proposés, comparaison, avertissement). Recherche réelle dans le flux `essais-reseau.yml` (`CLEAN_ESSAI_RESEAU=1`), à la main et chaque lundi.
- **Non vérifié sur ce PC** : rien installé (par conception).
