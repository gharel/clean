# Organisation du code

Déplacée d'`AGENTS.md`.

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
                     selection.ts : barre de sélection commune et filtres en pastilles, nav-comptes.ts : compteurs et progression de la navigation, tout-analyser.ts : « Tout analyser » du Bilan (spec 040), apercu-ecran.ts : aperçu dans l'écran, partagé par le Nettoyage, les Doublons, les fichiers laissés et les mises à jour (specs 038 et 041 ; `#dlg-apercu` et `#dlg-maj` sont des panneaux, plus des `dialog`) (spec 038),
                     notes.ts et styles/notes.css : fenêtre « Notes de version » (copies du maître perso/socle/, à ne pas modifier ici), notes-version.ts : son contenu,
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
