# ADR 0002 : tout passe par la corbeille

- Statut : **accepté** le 3 décembre 2026 (choix de l'utilisateur)
- Contexte : `docs/PLAN.md` § 4

## Contexte

Deux façons de retirer ce que l'on a coché : supprimer définitivement ce qui se retélécharge (et envoyer le reste à la corbeille), ou tout envoyer à la corbeille. La première libère la place tout de suite ; la seconde permet de revenir en arrière.

## Décision

**Tout passe par la corbeille de Windows.** Le seul geste définitif de Clean est « Vider la corbeille », confirmé à part.

## Conséquences

- Sur un même disque, l'envoi à la corbeille est un simple déplacement : instantané, même pour 92 Go.
- La place n'est récupérée qu'au vidage : Clean affiche en permanence ce que contient la corbeille, avec le bouton « Vider la corbeille ».
- **Capacité** : la corbeille a une taille maximale par disque (48 Go pour C: sur le PC de référence, alors que le seul dossier `target` d'un projet en pèse 92). Au-delà, Windows supprime sans passer par la corbeille. Clean vérifie la capacité avant d'agir et propose de l'agrandir (réglage par disque dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{GUID}`, `MaxCapacity` en Mo) ; l'agrandir ne réserve aucune place.
- **Commandes officielles** : `ollama rm` et `hf cache delete` suppriment sans corbeille. Clean déplace donc lui-même les fichiers, en suivant la structure de chaque outil (pour Ollama : le manifeste et les couches non partagées ; pour Hugging Face : le dossier `models--org--nom`). Quand seule la commande officielle est sûre (`pnpm store prune`, `docker system prune`, `conda clean`), l'aperçu l'annonce : « Définitif : cette commande ne passe pas par la corbeille ».
- Le déplacement passe par `IFileOperation` avec `FOFX_RECYCLEONDELETE`, sans jamais demander à Windows une suppression silencieuse quand la corbeille est pleine.
- La restauration est possible depuis Clean (journal) et depuis l'Explorateur.

Modifié le 26 décembre 2026 (constat) : Clean ne restaure pas les fichiers lui-même ; on les restaure depuis la corbeille de Windows, que Clean peut ouvrir. Depuis le journal et les écrans, seules se remettent les branches git retirées (spec 033) et les entrées de démarrage retirées (ADR 0013).
