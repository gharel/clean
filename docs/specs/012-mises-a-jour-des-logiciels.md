# 012 : mises à jour des logiciels par winget

- Statut : proposée le 4 décembre 2026, révisée après la relecture du même jour, codée le même jour ; reste la vérification à la main avec l'utilisateur
- Étape : 4 (docs/PLAN.md § 6), entretien du PC

## Contexte

Un logiciel pas à jour garde ses failles. Windows 11 fournit winget, qui sait quelles versions existent pour une partie des programmes installés, mais il ne s'utilise qu'en ligne de commande. Sur ce PC, winget propose 25 mises à jour (mesure du 4 décembre 2026, winget 1.29). L'ADR 0006 décide que Clean passe par winget, au clic, sans code réseau à lui.

## Critères d'acceptation

### Chercher

- [ ] Le bouton « Chercher les mises à jour » lance `winget list --upgrade-available --disable-interactivity`, commande qui ne peut rien installer (sortie en UTF-8, attente bornée à 3 minutes, annulable). Le texte sous le bouton dit : « Clean n'envoie rien. winget, l'outil de Windows, interroge les serveurs de Microsoft et des éditeurs. » **Rien n'est cherché à l'ouverture ni en arrière-plan.**
- [ ] Le cœur analyse le tableau **par la position des colonnes**, sans dépendre des mots de l'en-tête (ils changent avec la langue de winget) :
  - il repère la ligne de tirets et prend l'en-tête juste au-dessus ;
  - une colonne commence là où l'en-tête a un mot et où **toutes** les lignes ont une espace juste avant (ce qui résiste à un en-tête de plusieurs mots) ;
  - les largeurs sont comptées en cellules d'affichage (un caractère chinois en prend deux, comme dans winget) ;
  - chaque ligne est vérifiée par la droite : identifiant sans espace ni « … », source de winget valide.
- [ ] Il écarte les lignes de progression (`\r`, barres, toupie), les lignes vides et le pied du tableau. Une ligne qui ne tombe pas juste est **écartée et comptée** (« 2 lignes illisibles »), jamais devinée. Un tableau dont les colonnes ne se retrouvent pas donne « résultat illisible » sans bloquer l'écran.
- [ ] Si les sources de winget demandent d'accepter leurs conditions (code `0x8A150046`), Clean l'affiche avec une case « J'accepte les conditions de Microsoft pour chercher des mises à jour avec winget » ; la recherche n'est relancée avec `--accept-source-agreements` qu'une fois la case cochée.
- [ ] Si winget manque ou est plus ancien que 1.6, l'écran le dit et propose la page d'App Installer dans le Microsoft Store.
- [ ] L'écran dit que winget ne suit qu'une partie des programmes : « winget connaît N de vos programmes ; les autres se mettent à jour par eux-mêmes ou depuis le site de leur éditeur ».

### Afficher

- [ ] Chaque ligne affiche le nom, la version installée, la version proposée et la source.
- [ ] Sont cochées d'office les lignes dont le programme ne tourne pas, **sauf** les pilotes, les VPN et les runtimes (Visual C++, .NET, Java), à cocher soi-même.
- [ ] Un programme qui tourne est signalé (« ouvert : fermez-le avant, Clean ne le ferme pas »), d'après l'`InstallLocation` de la 010 quand on le retrouve.
- [ ] « Ne plus proposer » sur une ligne la range dans une liste gardée par Clean (`reglages.json`), réversible dans les Réglages. Clean ne touche pas aux épingles de winget.
- [ ] La date de la dernière recherche est affichée.

### Mettre à jour

- [ ] « Mettre à jour N programmes » ouvre un aperçu :
  - la liste et la durée annoncée (« N installations, une à une : comptez plusieurs minutes ») ;
  - « les installateurs peuvent demander les droits administrateur, fermer le programme ou redémarrer le PC : enregistrez votre travail » ;
  - une case **« J'accepte les conditions de licence de ces programmes »**, obligatoire, qui seule ajoute `--accept-package-agreements`.
- [ ] Les mises à jour se font **une à une** : `winget upgrade --id <Id> --exact --source <source> --disable-interactivity`, sans `--force` ni `--silent` (winget garde le mode par défaut de chaque installateur, souvent une simple fenêtre de progression). App Installer et Clean passent en dernier.
- [ ] Chaque ligne passe par « en attente », « en cours », puis « fait », « redémarrage nécessaire » ou « échec » avec la raison traduite des codes de winget :

  | Code | Texte |
  |---|---|
  | `0x8A150101`, `0x8A150111`, `0x8A150103` | programme ouvert : fermez-le puis réessayez |
  | `0x8A15010C` | annulé dans l'installateur |
  | `0x8A150077` | authentification annulée |
  | `0x8A150109`, `0x8A15010A` | redémarrez le PC pour terminer |
  | `0x8A15010B` | l'installateur redémarre le PC (**la file s'arrête**) |
  | `0x8A15002B`, `0x8A15004F` | plus de mise à jour applicable |
  | `0x8A150107` | pas de connexion réseau |
  | `0x8A150105` | disque plein |
  | `0x8A150041` | licence non acceptée |
  | `0x8A15010F`, `0x8A15003A` | bloqué par une stratégie de l'organisation |
  | `0x8A150068` | version épinglée dans winget |
  | autre | winget a renvoyé 0x… |

- [ ] « Arrêter après celle-ci » laisse finir l'installateur en cours (jamais interrompu) et n'en lance pas d'autre.
- [ ] À la fin, un résumé (« 21 faites, 3 programmes ouverts, 1 échec ») avec « Réessayer ceux qui étaient ouverts », puis une nouvelle recherche. Le journal note « mis à jour » avec l'identifiant, l'ancienne et la nouvelle version, ou l'échec et son code.

### Ligne de commande

- [ ] `clean logiciels [--json]` lance la recherche et affiche le résultat (lecture seule, `format: 1`, code de sortie 4 si winget manque).

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une mauvaise mise à jour à cause d'une colonne mal lue | Tableaux synthétiques figés : anglais et français, en-tête de plusieurs mots, caractères larges, identifiants du Store (`9N…`), lignes de progression avec `\r`, séquences d'échappement, pied variable, tableau vide, en-tête sans ligne de tirets, colonne décalée |
| Une installation pendant la recherche | La recherche n'utilise que `winget list` (test des arguments) |
| Une recherche lancée sans clic | Aucun appel à winget en dehors des commandes déclenchées par l'utilisateur ; test du service (rien à l'ouverture, rien par `--verifier`) |
| Une licence ou des conditions acceptées à la place de l'utilisateur | Le service refuse l'acceptation sans la case de l'aperçu ; test des arguments construits |
| Une commande winget construite à partir d'un texte de la fenêtre | La fenêtre ne renvoie que des clés opaques ; l'identifiant et la source viennent du tableau analysé par le cœur et sont vérifiés (lettres, chiffres, `.`, `-`, `_`, `+`) |
| Deux installateurs en même temps | File d'attente unique dans le service ; test |
| Une mise à jour réelle pendant les tests ordinaires | La mise à jour réelle ne tourne que dans le flux `essais-reseau.yml` (manuel et hebdomadaire, hors chaîne de version) : un petit paquet installé en ancienne version puis mis à jour (non codé à ce jour : le flux ne fait que la recherche des pilotes) |

## Vérification

1. Tests du cœur : analyse des tableaux d'essai, codes de winget, construction des commandes.
2. Flux `essais-reseau.yml` : recherche réelle sur le runner, puis mise à jour réelle d'un petit paquet. (26 décembre 2026 : non codé à ce jour ; le flux ne fait que la recherche des pilotes.)
3. Playwright : partie logiciels de l'écran Mises à jour (recherche, conditions, aperçu, progression, échecs, résumé), 4 largeurs, 2 thèmes, axe-core, clavier.
4. **Sur ce PC, avec vous** : la recherche réelle (lecture seule ; faite le 4 décembre 2026 : 25 mises à jour lues, aucune ligne illisible), puis la mise à jour d'un programme de votre choix.

## Hors périmètre

- Programmes que winget ne connaît pas : Clean ne cherche pas leurs versions ailleurs (ADR 0006).
- Mises à jour automatiques et planifiées.
- Trier selon les droits demandés : winget ne le dit pas avant de lancer l'installateur.

## Relecture du 4 décembre 2026

Retenu : recherche par `winget list --upgrade-available` (sans risque d'installer), colonnes placées par les espaces communes à toutes les lignes et contrôle par la droite, durée et redémarrage annoncés, pilotes, VPN et runtimes non cochés d'office, App Installer et Clean en dernier, file arrêtée sur `0x8A15010B`, codes corrigés (`0x8A150077`) et complétés (`0x8A15003A`, `0x8A150068`), résumé final, « Ne plus proposer », message sur la couverture de winget, essais réels hors de la chaîne de version. Retiré : compléter un nom tronqué (winget ne tronque pas quand sa sortie est redirigée). Écarté : l'API COM de winget (ADR 0006).

## Notes de livraison

Codée le 4 décembre 2026 (version 0.4.0).

- **Cœur** : `crates/clean-core/src/logiciels.rs`. Recherche par `winget list --upgrade-available --disable-interactivity`, au clic seulement ; winget n'a pas de sortie JSON et ses en-têtes changent avec sa langue : le tableau est lu par la position des colonnes, comptée en cellules d'affichage, et une ligne qui ne tombe pas juste est écartée et comptée. Mises à jour une à une (`winget upgrade --id … --exact`), après l'acceptation des licences ; `Microsoft.AppInstaller` et `gharel.Clean` passent en dernier. Programme ouvert, pilote, VPN ou runtime jamais cochés d'office ; « Ne plus proposer » se défait dans les Réglages.
- **Service et fenêtre** : `src-tauri/src/vue_mises_a_jour.rs`, `src/majs.ts`. Code de sortie `4` de la ligne de commande quand winget manque ou est trop ancien.
- **Écart** : l'écran ne donne pas « winget connaît N de vos programmes » (winget ne le dit pas sans une seconde recherche complète) ; il dit « winget ne suit qu'une partie de vos programmes ; les autres se mettent à jour par eux-mêmes ou depuis le site de leur éditeur », et compte les programmes dont winget ne connaît pas la version.
- **Lu sur ce PC** (lecture seule, `clean logiciels`) : 25 mises à jour proposées, lues sans ligne écartée. Aucune installée.
- **Vérifié** : tests du cœur (tableaux anglais et français, caractères larges, colonne décalée et identifiant tronqué écartés, codes de sortie et version, ordre de la file), service avec un faux système, Playwright (rien cherché à l'ouverture, file « 3 faites, 1 à finir au redémarrage », programme ouvert, « Ne plus proposer » puis retour, conditions, winget absent, PC géré).
- **Non vérifié** : une vraie mise à jour, ni sur ce PC ni dans l'intégration continue (elle téléchargerait un installateur tiers). À faire à la main.
