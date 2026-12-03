# ADR 0003 : scan en trois vitesses, droits administrateur au clic

- Statut : **accepté** le 3 décembre 2026 (choix de l'utilisateur pour les droits)
- Contexte : `docs/PLAN.md` § 3, `docs/BENCHMARK.md` § 1

## Contexte

La vitesse de WizTree, TreeSize et WinDirStat 2.5 vient de la lecture directe de la table des fichiers de NTFS (MFT), qui demande les droits administrateur. Sans eux, il faut parcourir les dossiers : le parcours C# parallèle du benchmark a mis 60 s pour 3,1 millions de fichiers.

## Décision

1. **Emplacements connus** : à chaque ouverture, mesure en parallèle des seuls dossiers du catalogue. Sans droits. Objectif : moins de 2 s.
2. **Disque entier, standard** : parcours parallèle (`rayon`, une tâche par dossier) avec `NtQueryDirectoryFile` ou `FindFirstFileExW` (`FindExInfoBasic`, `FIND_FIRST_EX_LARGE_FETCH`) : la taille est lue dans l'entrée de dossier, sans ouvrir chaque fichier. Sans droits. Objectif : moins de 30 s pour un million de fichiers.
3. **Disque entier, rapide** : lecture de la MFT. Clean démarre sans droits ; **l'élévation n'est demandée qu'au clic sur « Scan rapide »** (invite UAC de Windows). La partie élevée ne fait que lire. Objectif : moins de 5 s pour un million de fichiers. Un réglage permet de le lancer à chaque ouverture.

## Conséquences

- La forme de l'élévation (relancer toute l'appli élevée, ou un petit processus d'aide élevé qui lit la MFT et renvoie l'arbre) sera tranchée par un ADR au lot 2, après mesure.
- Les lecteurs non NTFS et virtuels (Google Drive) ne sont pas lus par la MFT ; les lecteurs virtuels ne sont jamais scannés.
- Les deux scans complets produisent le même arbre compact, comparé dans les tests sur un même volume de test.
