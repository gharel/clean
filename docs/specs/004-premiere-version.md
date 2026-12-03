# 004 : la première version publiée

- Statut : codée le 4 décembre 2026 (essai sur un Windows 11 propre à faire avec l'utilisateur)
- Étape : 1 (docs/PLAN.md § 6), livrable

## Contexte

Avec les specs 001 à 003, Clean sait mesurer et vider le catalogue de la V1 depuis sa fenêtre. Il reste à le rendre installable par quelqu'un d'autre : un installateur et un exécutable portable publiés sur GitHub Releases, une procédure de version reproductible, et le minimum pour que l'appli inspire confiance sans signature de code.

## Critères d'acceptation

- [ ] Un tag `v0.1.0` poussé sur `main` lance l'intégration continue de version : tests complets, `tauri build`, puis une Release GitHub en brouillon avec l'installateur NSIS par utilisateur (`Clean_0.1.0_x64-setup.exe`, sans droits) et l'exécutable portable (`Clean_0.1.0_x64.exe`), chacun avec son empreinte SHA-256 dans les notes.
- [ ] Les notes de version sont écrites à la main dans `CHANGELOG.md` (français, ce qui change pour l'utilisateur) et reprises dans la Release.
- [ ] La version vient d'un seul endroit (`Cargo.toml` de l'espace de travail) et se retrouve dans la fenêtre (« À propos »), `clean --version` et les propriétés du fichier.
- [ ] L'icône de l'appli (olive, au trait) existe dans toutes les tailles demandées par Windows ; l'installateur crée le raccourci du menu Démarrer et une désinstallation propre (rien ne reste hors de `%LOCALAPPDATA%\Clean`, qui est gardé sauf case cochée).
- [ ] Le README explique en une page : à quoi sert Clean, ce qu'il ne fait jamais (supprimer sans corbeille, toucher aux dossiers de synchronisation, envoyer quoi que ce soit), l'avertissement SmartScreen au premier lancement et comment le passer, la vérification de l'empreinte.
- [ ] Taille : installateur de moins de 10 Mo.
- [ ] Aucune connexion réseau à l'exécution, vérifiée (pas de greffon de mise à jour automatique dans cette version ; la nouvelle version se télécharge à la main).

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une version publiée sans que les tests de suppression soient passés | La tâche de version dépend des tâches de test, y compris la vraie corbeille de Windows ; une Release ne sort qu'en brouillon, publiée à la main par vous |
| Une donnée personnelle dans l'installateur ou les notes | Recherche automatique du nom d'utilisateur et des chemins personnels dans les fichiers publiés et le binaire ; échec si trouvés |
| Un installateur qui demande les droits administrateur | Test sur le manifeste NSIS (`perMachine` interdit) et lancement réel dans la machine d'intégration continue sans élévation |

## Vérification

1. Intégration continue de version sur `windows-latest`.
2. **Sur un Windows 11 propre** (machine virtuelle ou Windows Sandbox) : installer, lancer, voir SmartScreen, mesurer, vider une cible, restaurer, désinstaller ; noter chaque écran dans les notes de livraison.
3. Sur ce PC : installation par-dessus la version de développement, puis désinstallation.

## Hors périmètre

- Signature de code (certificat payant) et mise à jour automatique : à reconsidérer après les premiers retours.
- Microsoft Store, winget : plus tard.

## Notes de livraison

Codée le 4 décembre 2026.

- **Flux de version** : `.github/workflows/version.yml`, déclenché par un tag `vX.Y.Z` (ou à la main, sans Release, pour un essai). Il réutilise toute l'intégration continue (`ci.yml`, vraie corbeille comprise), vérifie que le tag égale la version de `Cargo.toml` et que `CHANGELOG.md` a sa section, construit avec `--remap-path-prefix` (aucun chemin de la machine dans les binaires), contrôle, installe et désinstalle pour de vrai, puis crée la Release **en brouillon** avec les notes du `CHANGELOG.md` et les empreintes SHA-256 (`scripts/notes-de-version.mjs`).
- **Contrôles** (`scripts/verifier-publication.mjs`) : installateur de moins de 10 Mo (2,4 Mo pour la 0.1.0), `installMode` `currentUser`, manifeste `asInvoker`, aucun `X:\Users\<nom>` ni nom de la session dans les fichiers publiés (ASCII et UTF-16), aucune bibliothèque réseau (`reqwest`, `hyper`, `rustls`, greffons de mise à jour…) et une politique de contenu sans adresse web. Essayé sur ce PC : la recherche trouve bien le chemin personnel dans un binaire construit ici, et plus aucun chemin de bibliothèque avec le remappage (reste le dossier du projet, que l'intégration continue place hors de `Users`).
- **Essai de l'installateur** (`scripts/essai-installateur.ps1`, refusé hors de l'intégration continue) : installation silencieuse, raccourci du menu Démarrer, désinstallation inscrite dans `HKCU` et jamais dans `HKLM`, version du fichier, lancement réel de dix secondes, désinstallation qui garde le journal, puis désinstallation `/DELETEAPPDATA` qui ne laisse rien.
- **Désinstallation** : crochet NSIS (`src-tauri/windows/hooks.nsh`) qui retire le cache de WebView2 et, seulement si la case est cochée, `%LOCALAPPDATA%\Clean`. L'application s'installe elle-même dans `%LOCALAPPDATA%\Clean` (choix de Tauri pour une installation par utilisateur), à côté du journal.
- **Version** : un seul endroit, le `Cargo.toml` de l'espace de travail ; la fenêtre la lit à la construction (Vite) et l'affiche au pied de la barre latérale (« Clean 0.1.0, licence MIT ») ; `clean --version` ; propriétés du fichier par Tauri. `package.json` n'a plus de version.
- **Icône** : `icon.ico` en 16, 24, 32, 48, 64 et 256 px.
- README réécrit (à quoi sert Clean, ce qu'il ne fait jamais, SmartScreen, empreinte) ; `CHANGELOG.md` créé.

Écart : l'essai « sans élévation » ne peut pas se faire pour de vrai sur la machine d'intégration continue, qui est administratrice ; il est remplacé par la vérification du manifeste (`asInvoker`) et de l'inscription dans `HKCU` seulement.

Reste à faire avec l'utilisateur : l'essai sur un Windows 11 propre (Windows Sandbox) et sur ce PC (installation par-dessus la version de développement, puis désinstallation), puis la publication à la main du brouillon.
