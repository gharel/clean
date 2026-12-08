# 034 : écran Sécurité (secrets en clair, Defender, ports en écoute)

- Statut : codée le 8 décembre 2026 (proposée le même jour). Écarts : voir les notes de livraison.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 029 (inscriptions de Sécurité Windows, `securite.rs`), spec 015 et 020 (Defender dans Vitesse), ADR 0006, ADR 0015 (écran Sécurité en lecture seule)

## Contexte

Vous demandez une section Sécurité qui cherche, dans l'application, les clés, jetons et mots de passe laissés sans protection, avec l'état de Defender, la liste de ses exclusions (une exclusion large cache un logiciel malveillant) et les ports en écoute avec leur programme. Tout est en lecture seule : Clean montre, explique et donne la commande ; il ne change rien.

## Critères d'acceptation

### Écran et navigation

- [ ] Un écran **Sécurité**, dans la section Entretien, en trois cartes : « Secrets en clair », « Microsoft Defender », « Ports en écoute ». Chacune a son bouton (« Chercher les secrets », « Lire les exclusions… », « Lister les ports ») et la date de sa dernière lecture (`src/analyses.ts`).
- [ ] Les inscriptions orphelines de Sécurité Windows (spec 029) sont reprises dans la carte Defender.
- [ ] Le Bilan reprend un compte par carte (« 2 secrets à protéger », « 1 exclusion large », « 3 programmes ouverts au réseau »), sans note ni score.

### Secrets en clair

- [ ] La recherche parcourt les emplacements de `catalogue/securite/emplacements.toml` et les dossiers de projets ; progression et « Arrêter » dans le panneau Activités (spec 025) ; fichiers de plus de 20 Mo et fichiers binaires sautés, et comptés.
- [ ] Chaque trouvaille montre : type, fichier, ligne, gravité, et la raison. **Jamais la valeur.**
  - « À protéger » : clé privée sans phrase de passe ; secret dans un fichier **suivi par git** (`git ls-files`, ADR 0014) ; secret dans un dossier synchronisé (OneDrive, Drive, Dropbox) ; fichier lisible par d'autres comptes (ACL).
  - « À surveiller » : secret dans un `.env` ignoré par git, dans l'historique de PowerShell, dans une conversation d'un outil d'IA.
  - « Attendu » : fichier d'identifiants d'un outil (`~/.codex/auth.json`, `~/.aws/credentials`…) réservé à votre compte. Replié par défaut.
- [ ] Chaque trouvaille propose « Ouvrir le dossier » et une commande à copier : `ssh-keygen -p -f "…"` (clé sans phrase de passe ; la clé publique ne change pas), `icacls "…" /inheritance:r /grant:r "%USERNAME%:F"` (droits trop larges), `git rm --cached "…"` puis l'ajout au `.gitignore` (fichier suivi), et pour un secret déjà poussé : « Changez-le chez son fournisseur : le retirer du dépôt ne suffit pas. »
- [ ] Les conversations d'IA renvoient vers la règle du Nettoyage (spec 035).
- [ ] `clean secrets [--json]` : mêmes trouvailles, même règle (jamais la valeur) ; code de sortie 1 s'il y a au moins une trouvaille « À protéger ».

### Microsoft Defender

- [ ] État sans droits : protection en temps réel, mode (actif, passif, désactivé par un autre antivirus), âge des définitions, dernière analyse.
- [ ] « Lire les exclusions… » lance l'aide élevée (ADR 0015) ; invite refusée : « Invite refusée : rien n'a été lu. »
- [ ] Chaque exclusion est classée : « Large » (racine d'un disque, profil, `Users`, Téléchargements, Bureau, `%TEMP%`, `AppData` entier, dossier synchronisé ; extension `.exe`, `.dll`, `.ps1`, `.bat`, `.cmd`, `.js`, `.vbs`, `.msi` ; processus `powershell.exe`, `pwsh.exe`, `cmd.exe`, `wscript.exe`, `mshta.exe`, `rundll32.exe`), « Ciblée » (un dossier de programme, de projet ou de machine virtuelle), « Chemin absent ». Règles en données.
- [ ] Une exclusion large explique le risque en une phrase et montre `Remove-MpPreference -ExclusionPath "…"` (ou `-ExclusionExtension`, `-ExclusionProcess`) à lancer dans un terminal administrateur.

### Ports en écoute

- [ ] Liste TCP et UDP : port, adresse, « Ouvert au réseau » ou « Local seulement », programme (icône, nom, chemin) ou « Programme du système ».
- [ ] Les écoutes ouvertes au réseau par un programme hors de `C:\Windows` sont en tête.
- [ ] Gestes : ouvrir le dossier du programme, ouvrir le Gestionnaire des tâches, ouvrir « Pare-feu Windows » (ajouté à `outils.rs`).

### Faux cœur

- [ ] Scénarios `securite` (toutes les sortes de trouvailles, secrets factices), `securite-vide`, `exclusions-refusees`.

## Garde-fous

- Aucune valeur de secret ne sort du module de recherche : test sur un bac à sable avec des secrets factices, qui cherche leur valeur dans le JSON de l'interface, la sortie de `clean secrets --json` et le journal.
- Aucune écriture : ni fichier, ni ACL, ni réglage de Defender, ni pare-feu (test qui lit les sources : pas de `Set-MpPreference`, `Remove-MpPreference` exécuté, `Set-Acl`, `netsh`, `New-NetFirewallRule`).
- Jamais de jonction traversée pendant la recherche ; dossiers de synchronisation lus seulement s'ils sont dans la liste des emplacements (fichiers « en ligne seulement » jamais ouverts : cela les téléchargerait).
- Rien n'est envoyé (ADR 0006).

## Vérification

- Cœur : chaque motif de `secrets.toml` a un cas positif et un cas négatif ; clés OpenSSH et PEM protégées et non protégées, générées par le test.
- Intégration continue : aide élevée des exclusions lancée en administrateur sur une exclusion factice ajoutée puis retirée par le flux (`CLEAN_ESSAI_DEFENDER=1`) ; sans droits, l'aide répond par une erreur en clair.
- Vitesse : recherche des secrets mesurée sur ce PC (conversations d'IA comprises) ; budget visé : moins de 30 s hors conversations.
- À la main avec l'utilisateur : une recherche sur ce PC, trouvailles relues ensemble ; lecture des exclusions avec l'invite UAC.

## Hors périmètre

- Analyse antivirus, réputation d'un programme, connexions sortantes.
- Gestionnaire d'identifiants de Windows, mots de passe des navigateurs (chiffrés par Windows : pas en clair).
- Correction automatique, chiffrement par Clean.

## Notes de livraison

- Cœur : `secrets.rs` (motifs et emplacements en données dans `catalogue/securite/`, lecture seule, test qui lit la source), `defender.rs` (état sans droits, exclusions par l'aide élevée `--exclusions-defender`, classement d'après `catalogue/securite/exclusions.toml`), `ports.rs` (script constant), `win/acl.rs` (DACL lue : Tout le monde, Utilisateurs, Utilisateurs authentifiés, Invités, Anonyme), commandes montrées dans `montrees.rs` (`proteger_cle`, `reserver_au_compte`, `ne_plus_suivre`, `retirer_exclusion`), lectures git `ls-files --error-unmatch` et `check-ignore -q` (ADR 0014). L'aide des exclusions partage le transport de celle de la durée du démarrage (`diagnostic::servir_script`, `lancer_aide`).
- **Code de sortie de `clean secrets` : 5** (et non 1) quand il y a une trouvaille « À protéger » : le code 1 dit déjà « commande mal écrite ».
- Écran **Sécurité** dans un groupe « Protéger » de la barre latérale (pas de section « Entretien » dans la navigation). La progression de la recherche est dans la carte (temps écoulé, « Arrêter la recherche »), comme la recherche de winget, pas dans le panneau Activités.
- Les dossiers de projets ne sont cherchés que s'ils sont dans les Réglages (pas de repli sur le profil entier, trop long) ; l'écran le dit.
- Les jetons sont reconnus avec un préfixe, un alphabet et une longueur ; les `NOM=valeur` seulement dans les fichiers de configuration et les historiques (pas dans les conversations des IA, trop de faux positifs). Une clé PuTTY sans chiffrement est trouvée, sans commande (PuTTYgen).
- Une trouvaille « À protéger » d'un fichier suivi par git porte toujours le conseil de changer le secret chez son fournisseur (Clean ne sait pas si le commit a été poussé).
- Rien n'est écrit au journal pour une recherche : rien n'est gardé.
- Les ports n'ont pas d'icône de programme (icône de la carte seulement) ; les écoutes locales et celles du système sont repliées sous « Autres écoutes ».
- Le badge « Contient un secret » du Nettoyage (spec 035) n'est pas fait.
- Le flux d'intégration continue n'ajoute pas d'exclusion factice : le test `lecture_reelle_des_exclusions` lit les vraies (administrateur en intégration continue, erreur en clair sans droits).
- Mesuré sur ce PC le 8 décembre 2026 : `clean secrets` en 16 s, conversations des IA comprises (196 fichiers lus, 30 de plus de 20 Mo sautés), sans dossier de projets réglé.
- Faux cœur : `src/api-simulee-securite.ts`, scénarios `securite`, `securite-vide`, `exclusions-refusees`.
- Reste : une recherche relue avec l'utilisateur, et la lecture des exclusions avec l'invite UAC.
