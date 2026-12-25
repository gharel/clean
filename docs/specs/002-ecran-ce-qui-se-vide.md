# 002 : l'écran « Ce qui se vide »

- Statut : codée le 4 décembre 2026, vérification à la main en attente (validée le 4 décembre 2026)
- Étape : 1 (docs/PLAN.md § 6), seconde moitié

## Contexte

La spec 001 a livré un cœur qui mesure, prévisualise et met à la corbeille sans rien casser, utilisable seulement en ligne de commande. Celle-ci y branche la fenêtre : l'application Tauri, avec l'écran d'accueil « Ce qui se vide » de la maquette (`maquette/index.html`), son aperçu et la corbeille. Elle n'ajoute aucune règle de suppression : tout ce qui touche au disque passe par `clean-core`, déjà testé.

Le catalogue reste celui de la 001 (12 règles : IA, développement, système). Son extension aux applis d'IA, jeux, navigateurs et règles génériques fera l'objet de la spec 003, l'installateur et la première version publiée de la 004.

## Critères d'acceptation

### Application

- [ ] `npm run tauri dev` ouvre la fenêtre « Clean » ; `npm run tauri build` produit l'installateur NSIS par utilisateur, sans droits.
- [ ] La fenêtre s'affiche en moins d'une seconde et montre tout de suite **la dernière mesure**, datée (« Mesuré il y a 3 jours »), lue dans `%LOCALAPPDATA%\Clean\derniere-mesure.json` ; au premier lancement, un état vide « Analyse en cours ».
- [ ] Une nouvelle mesure démarre à chaque ouverture et au clic sur « Relancer l'analyse » ; chaque règle se met à jour **au fil de l'eau**, dès qu'elle est mesurée (événement Tauri par règle), puis la date devient « à l'instant ».
- [ ] Barre latérale dès 900 px (« Ce qui se vide », « Journal et corbeille » ; « Tout le disque » et « Réglages » affichés mais inactifs, avec la mention « Bientôt »), onglets en bas en dessous ; bouton de thème à trois états ; socle shadcn, Inter en fichiers locaux, marque olive, icônes Lucide au trait.

### Ce qui se vide

- [ ] Carte « Disque C: » : place libre et totale (lues par `GetDiskFreeSpaceExW`), barre empilée par famille de ce que le catalogue a trouvé, légende avec nom et taille.
- [ ] Les trois niveaux résumés en tête : « Se recrée seul », « À vérifier », « Information », avec leur total.
- [ ] Filtre par famille (onglets) ; chaque règle en ligne : nom, taille, nombre de fichiers, dernière modification, niveau (pastille avec texte, jamais la couleur seule), conséquence en une phrase, emplacements dépliables.
- [ ] Case à cocher par règle « Se recrée seul » ou « À vérifier » ; aucune case pour « Information ». Bouton « Cocher tout ce qui se recrée seul ». Aucune case n'est cochée d'office.
- [ ] Barre d'action en bas dès qu'une case est cochée : « 3 éléments, 27,4 Go », « Tout décocher », « Voir ce qui part ».

### Aperçu puis corbeille

- [ ] « Voir ce qui part » ouvre un dialogue : pour chaque règle cochée, la liste exacte des éléments (mesure **exacte**, `apercu::preparer`), les éléments laissés en place et pourquoi, le total.
- [ ] Alertes dans l'aperçu : programmes à fermer (ceux de la règle et ceux lancés depuis la cible), corbeille trop petite (de combien), corbeille désactivée, Windows qui retirera ses éléments les plus anciens. Le bouton d'action est désactivé tant qu'un programme bloque ou que tout ne tient pas.
- [ ] Bouton unique « Mettre 27,4 Go à la corbeille » ; pendant l'action, progression par élément ; à la fin, le rapport : déplacé, sauté (« 312 Mo non retirés : fichiers en cours d'utilisation »), et l'alerte si Windows a supprimé définitivement.
- [ ] Ce qui part est exactement ce que l'aperçu a listé : l'interface n'envoie au cœur que l'identifiant de l'aperçu, jamais un chemin.
- [ ] Après l'action, les règles concernées sont remesurées et le journal est écrit.

### Journal et corbeille

- [ ] Rappel permanent dans la barre latérale : « Corbeille : 42,3 Go » et « Vider la corbeille ».
- [ ] Écran « Journal et corbeille » : capacité et remplissage de la corbeille de C:, « Ouvrir la corbeille » (dossier de Windows), « Vider la corbeille » ; historique lu dans `journal.jsonl` (date, règle, taille, sautés), total récupéré.
- [ ] « Vider la corbeille » ouvre une confirmation à part, qui dit que c'est définitif et combien de place revient ; seul geste définitif de l'application.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| L'interface fait déplacer un chemin que l'aperçu n'a pas listé | Les commandes Tauri ne prennent que des identifiants (règle, aperçu) ; test Rust de la couche de commandes : un aperçu inconnu, périmé (plus de 10 min) ou déjà exécuté est refusé ; aucune commande n'accepte de chemin |
| Une action part sans aperçu, ou d'un double clic | L'exécution consomme l'aperçu (usage unique) ; test : deux appels, le second est refusé |
| La fenêtre accède au disque ou au réseau par un autre chemin | Capacités Tauri minimales : aucun greffon `fs`, `shell`, `http` ; CSP stricte sans `connect-src` externe ; test qui lit `capabilities/*.json` et la configuration et échoue si l'un d'eux apparaît |
| La corbeille est vidée sans confirmation | Commande « vider la corbeille » qui exige un jeton délivré par le dialogue de confirmation ; test : sans jeton, refus |
| Une règle « Information » se retrouve cochée ou vidée | Test d'interface (aucune case) et test de commande (refus, comme `clean vider`) |

Les garde-fous de la 001 restent en place sous l'interface : interdits, jonctions, identité vérifiée juste avant le déplacement, capacité de la corbeille, programmes ouverts.

## Vérification

1. **Rust** : `cargo test --workspace` couvre aussi la couche de commandes (`src-tauri`, logique dans une bibliothèque testable sans fenêtre) avec la corbeille factice de la 001.
2. **Interface** : Playwright sur le serveur Vite avec les commandes Tauri simulées (`@tauri-apps/api/mocks`) et des mesures anonymisées : parcours complet (cocher, aperçu, corbeille, rapport) ; 320, 390, 820 et 1440 px, clair et sombre ; axe-core sans violation ; aucune erreur de console ; aucun débordement horizontal ; clavier seul (tabulation, Espace, Échap ferme le dialogue).
3. **Intégration continue** : en plus de la 001, `npm ci`, vérification TypeScript, tests Playwright, `tauri build`.
4. **À la main sur ce PC, avec vous** : ouverture, dernière mesure affichée puis mise à jour, un vidage réel d'une petite cible verte par l'interface, restauration depuis la corbeille de Windows, vidage de la corbeille par Clean.

## Hors périmètre

- Nouvelles règles du catalogue (spec 003), installateur publié sur GitHub Releases (spec 004).
- « Tout le disque », le scan MFT et l'élévation (étape 2) ; l'écran Réglages.
- Agrandir la corbeille depuis l'aperçu (le plan le prévoit) : ici Clean dit seulement de combien il faudrait l'agrandir.
- Restaurer depuis Clean : la restauration passe par la corbeille de Windows (« Ouvrir la corbeille »).
- Autres disques que C: (le catalogue n'en vise pas encore).

## Notes de livraison

Codée le 4 décembre 2026. Vérifications 1 à 3 faites ; la 4 (à la main, avec vous) reste à faire avant de déclarer la spec livrée.

- **Rust** : `src-tauri/src/service.rs` porte toute la logique (aperçu à usage unique valable 10 min, jeton de vidage valable 2 min, refus du niveau information, programmes revérifiés juste avant d'agir) ; `lib.rs` n'est que la colle des commandes. 10 tests dans `src-tauri/tests/service.rs`, dont deux qui lisent le code : aucune commande ne prend de chemin, aucune permission ni extension dangereuse, CSP stricte.
- **Interface** : 16 tests Playwright (parcours complet, programme ouvert, corbeille trop petite, refus du cœur, rien de coché d'office, clavier, 4 largeurs × 2 thèmes avec axe-core, console et débordement) et 5 tests unitaires de mise en forme.
- **Écart 1** : la vérification prévoyait `@tauri-apps/api/mocks` ; les tests utilisent plutôt un faux cœur complet (`src/api-simulee.ts`, mode Vite `essai`), qui joue aussi les scénarios de refus et enregistre ce que la fenêtre envoie.
- **Écart 2** : la progression avance par emplacement (groupe), pas par élément.
- « Tout le disque » et « Réglages » figurent dans la navigation, désactivés et marqués « Bientôt ».
- `@tauri-apps/api` est fixé à la version mineure de la crate `tauri` (2.11.1 à l'époque, 2.13 depuis le 25 décembre 2026) : `tauri build` refuse un paquet npm d'une autre version mineure que la crate.
- Sur ce PC : `tauri build` produit `Clean_0.1.0_x64-setup.exe` (2,2 Mo) ; la vraie fenêtre mesure les 12 emplacements en 6,5 s et enregistre la mesure dans `%LOCALAPPDATA%\Clean`.
