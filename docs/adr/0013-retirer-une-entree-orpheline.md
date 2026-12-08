# ADR 0013 : retirer une entrée de démarrage orpheline

- Statut : **accepté** le 8 décembre 2026 (spec 032, codée le même jour), amende l'ADR 0007
- Contexte : ADR 0002 (tout passe par la corbeille), ADR 0007 (agir sur le système par le geste officiel ; « Clean ne supprime jamais une entrée de démarrage »)

## Contexte

L'écran Démarrage montre des entrées dont le programme n'existe plus : un logiciel désinstallé a laissé sa valeur `Run`, son raccourci du dossier Démarrage ou sa tâche planifiée. Aujourd'hui Clean propose seulement de les désactiver (`StartupApproved`). L'entrée reste alors à l'écran, dans le Gestionnaire des tâches et au registre, sans rien lancer : c'est du bruit, et l'utilisateur demande à pouvoir la retirer.

L'ADR 0007 l'interdit, pour deux raisons qui restent vraies : une clé retirée peut casser un programme qui la partage, et un retrait ne se défait pas. Il faut donc une exception étroite, qui garde ces deux raisons.

## Décision

Clean peut retirer une entrée de démarrage **seulement si les deux conditions sont réunies** :

1. **La cible est absente lors d'une lecture fraîche.** Juste avant le geste, Clean relit l'entrée (même source, même nom, même commande) et vérifie de nouveau que son exécutable n'existe pas. Une cible sur un disque amovible, un lecteur réseau, un chemin UNC, un lecteur absent ou un dossier de synchronisation n'est **jamais** dite absente : elle peut être débranchée. Une entrée qui lance un hôte de Windows (`rundll32`, `wscript`, `powershell`…) dont le script ou la DLL est inconnu n'est pas retirable.
2. **Le retrait peut se défaire.** Clean garde de quoi remettre l'entrée à l'identique, et l'écran propose « Remettre l'entrée ».

| Source | Retrait | Retour en arrière | Droits |
|---|---|---|---|
| Valeur `HKCU\…\Run` ou `RunOnce` | Par Clean : `RegDeleteValueW` sur cette valeur seule, plus sa valeur `StartupApproved` éventuelle | Nom, type (`REG_SZ` ou `REG_EXPAND_SZ`) et données exactes notés au journal **avant** le retrait ; « Remettre l'entrée » les réécrit | Aucun |
| Raccourci du dossier Démarrage de l'utilisateur | Par Clean : à la corbeille (ADR 0002) | La corbeille | Aucun |
| Valeur `HKLM\…\Run`, raccourci du dossier Démarrage commun | À la main : Clean affiche les commandes (`reg export` vers un fichier, puis `reg delete … /v "Nom" /f`), à lancer dans un terminal administrateur | Le fichier `.reg` exporté | Administrateur, par l'utilisateur |
| Tâche planifiée | À la main : Clean affiche `schtasks /Query /TN "…" /XML > sauvegarde.xml` puis `schtasks /Delete /TN "…" /F` | `schtasks /Create /XML sauvegarde.xml /TN "…"` | Ceux de la tâche |

La commande manuelle est aussi affichée pour les entrées que Clean retire lui-même, pour qui préfère le faire à la main.

### Ce qui reste interdit (ADR 0007 inchangé sur ces points)

- Retirer une entrée dont la cible existe, même désactivée : la désactivation suffit et se défait en un clic.
- Retirer une clé entière, une valeur hors de `Run`, `RunOnce` et `StartupApproved`, ou « nettoyer le registre ».
- Écrire au registre avec les droits administrateur : aucune aide élevée n'est ajoutée.
- Retirer plusieurs entrées sans qu'elles soient listées une à une dans l'aperçu.

## Conséquences

- Le journal gagne une sorte de ligne : « entrée de démarrage retirée », avec ce qu'il faut pour la remettre. Ces lignes sont gardées tant que le journal l'est.
- `systeme.rs` (trait `Systeme`) gagne `retirer_valeur_run` et `remettre_valeur_run`, remplacés par le faux dans les tests ; l'intégration continue éprouve le vrai geste sur une valeur factice de HKCU (`CLEAN_ESSAI_DEMARRAGE=1`), jamais sur ce PC.
- Le cœur ne fait que lire et vérifier ; le retrait réel reste au bord (`win/`).
