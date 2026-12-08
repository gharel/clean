# ADR 0016 : régler toutes les entrées de démarrage

- Statut : **accepté** le 8 décembre 2026 (spec 036), amende l'ADR 0007 et la relecture du 4 décembre 2026 (« pas d'aide élevée qui écrit » pour le démarrage)
- Contexte : ADR 0003 (élévation au clic seulement), ADR 0007 (agir par le geste officiel), ADR 0010 (gestes élevés aux arguments fixes), ADR 0013 (entrées orphelines)

## Contexte

Clean ne règle aujourd'hui que les entrées de votre compte (`HKCU\…\Run` et votre dossier Démarrage) ; les entrées de tous les comptes et les tâches planifiées renvoient au Gestionnaire des tâches et au Planificateur. Vous demandez de pouvoir les activer et les désactiver toutes depuis Clean, une à une ou en lot.

## Décision

Clean règle **l'état** de toute entrée lue par l'écran Démarrage, **par le même mécanisme que l'outil de Windows**, sans jamais retirer l'entrée :

| Source | Geste | Droits |
|---|---|---|
| `HKCU\…\Run`, votre dossier Démarrage | Valeur `StartupApproved` de HKCU (inchangé, spec 011) | Aucun |
| Tâche planifiée dont vous êtes le compte | `schtasks.exe /Change /TN <chemin> /ENABLE` ou `/DISABLE`, arguments passés un à un (jamais par un interpréteur) | Aucun ; si Windows refuse, Clean propose l'invite de Windows |
| `HKLM\…\Run`, `Run32`, dossier Démarrage commun | Valeur `StartupApproved` de HKLM, comme le Gestionnaire des tâches | Administrateur, par l'aide élevée |
| Tâche planifiée d'un autre compte (Système, tous les utilisateurs) | `schtasks.exe /Change` | Administrateur, par l'aide élevée |

- **Aide élevée** `clean-app.exe --regler-demarrage <identifiants> <0|1> --canal <nom>`. Elle ne reçoit que des identifiants encodés en hexadécimal (`[0-9a-f.]`, 64 au plus) et un état ; **elle relit elle-même** les entrées, refuse tout identifiant absent de sa lecture ou non réglable, applique, et rend pour chacun le résultat. Une seule invite de Windows pour un lot.
- **Jamais réglées** : les composants de Windows (cible dans `C:\Windows`), les stratégies, les tâches sous `\Microsoft\` (pas lues), et les entrées que le catalogue verrouille (`verrou = true` : antivirus, son, pavé tactile, stockage). Le lot « Désactiver les entrées conseillées » ne prend que le niveau « Désactivable ».
- **Tout se défait** : chaque réglage est noté au journal ; « Annuler » et « Tout réactiver » refont le geste inverse par le même chemin.
- Rien n'est retiré : l'ADR 0013 reste la seule exception, et elle ne change pas.

## Conséquences

- Une nouvelle aide élevée qui **écrit**. Garde-fous : arguments analysés strictement (test), relecture par l'aide, sources permises codées en dur, test qui lit la source (aucun `/Delete`, aucun interpréteur).
- Les essais réels (tâche factice, valeur HKLM factice) ne tournent que dans l'intégration continue (`CLEAN_ESSAI_DEMARRAGE=1`), jamais sur un PC de développement.
- Le Gestionnaire des tâches et le Planificateur restent proposés à un clic.
