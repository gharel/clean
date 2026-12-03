# 004 : la première version publiée

- Statut : proposée (4 décembre 2026)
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

(à remplir)
