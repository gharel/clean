# ADR 0009 : une aide élevée en lecture seule pour la durée du démarrage

- Statut : **accepté** le 5 décembre 2026 (spec 020, lot D)
- Contexte : ADR 0003 (droits administrateur au clic), ADR 0005 (aide élevée d'un seul scan), ADR 0006 (Clean n'envoie rien)

## Contexte

Windows chronomètre chaque démarrage et chaque arrêt, et nomme ce qui les a ralentis (programme, pilote, service, périphérique), dans le journal `Microsoft-Windows-Diagnostics-Performance/Operational`. Sur le PC de référence, ce journal est refusé à un compte sans droits (vérifié le 4 décembre 2026, en lecture seule) : il faut les droits administrateur. Clean démarre sans droits et ne les demande qu'au clic (ADR 0003).

## Décision

| Question | Décision | Écarté |
|---|---|---|
| Qui lit | Une aide élevée d'un seul usage, comme le scan rapide (ADR 0005) : `clean-app.exe --duree-demarrage --canal clean-mft-<32 chiffres hexadécimaux>`, lancée par l'invite UAC au clic sur « Lire la durée du démarrage… » | Démarrer Clean en administrateur ; une tâche planifiée élevée ; un service |
| Ce qu'elle fait | Un script PowerShell **constant** (`diagnostic::SCRIPT`), sous le contrôle de `powershell::VERBES_INTERDITS` : `Get-WinEvent` sur les événements 100 à 103, 109, 200 et 203 des 90 derniers jours, 400 au plus ; rien n'est écrit, rien n'est effacé | `wevtutil` (il sait aussi effacer un journal) ; lire tout le journal |
| Arguments | Exactement `--duree-demarrage --canal clean-mft-…`, vérifiés avant d'ouvrir le tube ; tout le reste arrête l'aide sans rien lire | Un chemin ou un filtre envoyé par la fenêtre |
| Réponse | Le tube nommé de l'ADR 0005, réservé à l'utilisateur et vérifié par l'identifiant du processus ; un message JSON de 8 Mo au plus, ou une erreur en clair ; 90 s sans nouvelles arrêtent l'attente | Un fichier temporaire |
| Refus | L'invite refusée : « Invite refusée : rien n'a été lu. », sans autre message | Redemander |

L'écran montre le dernier démarrage, la médiane des derniers, les dix dernières durées en colonnes, le dernier arrêt et les dix ralentisseurs au plus long retard total. Aucun verdict : Windows ne dit pas quelle durée est normale pour un PC donné.

## Conséquences

- Une seconde invite UAC possible, toujours au clic et toujours en lecture seule ; la règle « la partie élevée ne fait que lire » de l'ADR 0003 tient.
- L'événement 100 manque sur certains PC depuis 2020 : l'écran le dit (« aucun démarrage chronométré ») sans inventer de durée.
- Le test `src-tauri/tests/diagnostic.rs` lance l'aide pour de vrai, sans invite : sans droits, elle doit répondre par une erreur en clair ; en administrateur (intégration continue), par les démarrages lus.
