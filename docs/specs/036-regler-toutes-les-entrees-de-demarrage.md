# 036 : régler toutes les entrées de démarrage

- Statut : codée le 8 décembre 2026 (version 0.11.0) ; amendée par la spec 038 : les confirmations ne s'ouvrent plus dans une fenêtre, mais dans l'écran
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 011 (Démarrage), spec 032 (entrées orphelines), ADR 0016

## Contexte

L'écran Démarrage règle seulement vos propres entrées ; pour les tâches planifiées et les entrées de tous les comptes, il renvoie au Gestionnaire des tâches et au Planificateur. Vous voulez pouvoir tout activer ou désactiver depuis Clean, une à une ou en lot, en gardant les liens vers les outils de Windows.

## Critères d'acceptation

- [ ] Chaque entrée réglable porte un interrupteur, quelle que soit sa source. Celles qui demandent l'administrateur le disent (« Windows demandera l'autorisation ») ; le clic ouvre une confirmation, puis l'invite de Windows.
- [ ] Une tâche planifiée de votre compte se règle sans droits ; si Windows refuse, Clean passe par l'invite de Windows après confirmation.
- [ ] Invite de Windows refusée : rien ne change, l'écran le dit sans alarme.
- [ ] Composants de Windows, stratégies et entrées verrouillées par le catalogue : pas d'interrupteur, un cadenas et la raison.
- [ ] « Désactiver les entrées conseillées (N) » : un aperçu liste les entrées « Désactivables » actives et réglables, en disant celles qui demandent l'administrateur ; une seule invite de Windows pour elles. Le résultat dit ce qui est fait et ce qui ne l'est pas.
- [ ] « Tout réactiver (N) » remet ce que Clean a désactivé (d'après le journal) et qui l'est encore.
- [ ] Chaque réglage est noté au journal ; « Annuler » refait le geste inverse.
- [ ] Les boutons « Ouvrir le Gestionnaire des tâches » et « Ouvrir le Planificateur de tâches » restent en tête de l'écran.

## Garde-fous

- L'aide élevée n'accepte que `--regler-demarrage <hex>[.<hex>…] <0|1> --canal <nom>` (test d'analyse) et relit les entrées elle-même ; un identifiant hors de sa lecture, verrouillé ou du système est refusé (test).
- Aucun retrait : test qui lit la source (pas de `/Delete`, pas d'interpréteur).
- Le nom d'une tâche n'est jamais passé à un interpréteur : `schtasks.exe` reçoit ses arguments un à un.
- Jamais sur ce PC : les essais réels ne tournent qu'avec `CLEAN_ESSAI_DEMARRAGE=1` (intégration continue).

## Vérification

- Cœur : routes de réglage par source, verrous du catalogue, analyse des arguments de l'aide, encodage des identifiants, lot conseillé.
- Intégration continue : tâche factice désactivée puis réactivée, valeur HKLM factice réglée par la fonction de l'aide, autres valeurs inchangées.
- Interface (faux cœur, `?scenario=demarrage-tout`) : interrupteurs, confirmation, invite refusée, lot, tout réactiver, axe-core.
- À la main avec vous : une tâche et une entrée de tous les comptes réglées, avec l'invite UAC.

## Hors périmètre

- Retirer une tâche ou une entrée de tous les comptes (ADR 0013 inchangé : commande montrée seulement).
- Les tâches de Windows (`\Microsoft\`), les services, les applis du Store.

## Notes de livraison

- Cœur : `Reglage` (`Clean`, `Tache`, `Administrateur`, `Aucun`) dans `demarrage.rs`, `regler_tache` (`schtasks.exe /Change /TN … /ENABLE|/DISABLE`, arguments un par un, jamais une tâche sous `\Microsoft\`), `regler_machine` (`StartupApproved` de HKLM seulement), verrous `verrou = true` du catalogue (antivirus, son, pavé tactile, stockage Intel). `reglage_demarrage.rs` : aide élevée `--regler-demarrage <ids> <0|1> --canal X`, qui relit elle-même les entrées et refuse ce qui n'est pas réglable ou ce que Clean règle sans droits ; un test lit ses sources et y refuse toute suppression.
- Service : `regler_demarrage` (sans droits : `StartupApproved` de l'utilisateur, tâches de votre compte), `regler_demarrage_eleve`, `lot_demarrage` (« Désactiver les entrées conseillées », « Tout réactiver » d'après le journal), une seule invite par lot ; chaque changement noté au journal avec l'état d'avant.
- Interface : « Ouvrir le Planificateur de tâches », dialogue de confirmation `#dlg-reglage` (liste, invite annoncée), cadenas « Clean n'y touche pas », « Réessayer avec l'invite de Windows » quand Windows refuse une tâche sans droits. Faux cœur : `?scenario=demarrage-tout`, `tache-refusee`, et `uac-refusee` pour l'invite refusée.
- Vérifié : tests du cœur, du service (faux système) et Playwright ; le réglage réel d'une tâche `\CleanEssai\Demarrage` et d'une valeur Run de HKLM tourne dans l'intégration continue seulement (`CLEAN_ESSAI_DEMARRAGE=1`).
- Reste avec l'utilisateur : une tâche et une entrée de tous les comptes réglées sur ce PC, avec l'invite UAC.
