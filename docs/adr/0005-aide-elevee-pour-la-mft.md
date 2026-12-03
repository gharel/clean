# ADR 0005 : une aide élevée d'un seul scan pour lire la MFT

- Statut : **accepté** le 4 décembre 2026 (spec 006)
- Contexte : ADR 0003 (droits administrateur au clic), `docs/specs/006-scan-rapide.md`

## Contexte

Lire la table des fichiers de NTFS (MFT) demande d'ouvrir le volume (`\\.\C:`), ce que Windows réserve aux administrateurs. Clean démarre sans droits (ADR 0003) et ne doit les demander qu'au clic sur « Scan rapide ». Le parcours standard de la 005 a mis 21 s à froid pour 3,1 millions de fichiers sur le PC de référence : la lecture de la MFT vise moins de 5 s pour un million.

## Options comparées

| | Relancer toute l'appli élevée | **Aide élevée d'un seul scan** | Service Windows |
|---|---|---|---|
| Ce qui tourne en administrateur | Tout : fenêtre WebView2, catalogue, mise à la corbeille | Un processus qui ne fait que lire le volume et écrire dans un tube | Un service permanent, en `SYSTEM` |
| Durée de l'élévation | Toute la session | Un scan (quelques secondes), puis arrêt | Toujours |
| Installation | Rien de plus | Rien de plus (même exécutable) | Droits administrateur à l'installation, ce que l'installateur par utilisateur exclut (spec 004) |
| Ce que perd l'utilisateur | L'état de la fenêtre (relance), et le glisser-déposer entre une fenêtre élevée et l'Explorateur | Rien | Rien |
| Surface d'attaque | Une WebView élevée qui affiche des noms de fichiers | Deux arguments vérifiés, aucun chemin accepté | Un point d'entrée permanent pour tout processus local |

## Décision

**Une aide élevée d'un seul scan**, qui est le même exécutable :

1. Au clic, le processus principal tire un nom de canal au hasard (`clean-mft-` et 128 bits du générateur du système) et crée un tube nommé en lecture : une seule instance, clients distants refusés, accès réservé au SID de l'utilisateur courant (`D:P(A;;GA;;;<SID>)`).
2. Il relance `clean-app.exe --mft C: --canal <nom>` par `ShellExecuteExW` avec le verbe `runas` : Windows affiche l'invite UAC. Un refus (`ERROR_CANCELLED`) n'affiche rien et ne change rien.
3. Il attend la connexion, puis vérifie que l'identifiant du processus client (`GetNamedPipeClientProcessId`) est celui qu'il a lancé ; sinon il coupe.
4. L'aide refuse tout autre argument avant d'ouvrir quoi que ce soit (pas de chemin, pas de `\\?\`, pas de `subst`, pas de réseau, NTFS seulement), ouvre le volume avec le seul droit `GENERIC_READ`, lit la MFT, envoie l'avancée cinq fois par seconde puis l'arbre compact, et s'arrête.
5. Annuler, c'est fermer le tube : l'écriture suivante de l'aide échoue (dans les 200 ms) et elle s'arrête. Un chien de garde l'arrête aussi après deux minutes sans pouvoir écrire.

L'arbre reçu est relu avec toutes ses bornes vérifiées (`Arbre::lire`) : un arbre incohérent est refusé, jamais de panique.

## Mesures et vérifications

- Sur le PC de référence, sans droits : l'aide lancée sans invite (comme dans le test `scan_rapide_par_l_aide`) se connecte, est reconnue par son identifiant, et renvoie « le scan rapide demande les droits administrateur » par le tube, en 2 s, compilation de l'exécutable de test comprise.
- Le temps de la lecture de la MFT sur le PC de référence reste à mesurer avec l'utilisateur (il faut accepter l'invite UAC) ; l'intégration continue mesure la lecture d'un disque virtuel de test et la compare au parcours standard, nœud par nœud.

## Conséquences

- Pas de second fichier à installer ni à signer ; l'invite UAC montre « Clean » et son éditeur.
- Un compte standard qui saisit le mot de passe d'un autre compte administrateur obtient une aide qui tourne sous un autre SID : le tube la refuse, le scan rapide échoue avec un message, et l'analyse standard reste disponible.
- Le réglage « Scan rapide à chaque ouverture » (Réglages) redemandera l'invite à chaque fois : c'est voulu, l'élévation n'est jamais gardée.
