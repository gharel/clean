# ADR 0011 : fermer poliment un programme qui bloque l'aperçu

- Statut : **accepté** le 5 décembre 2026 (spec 023), à la demande de l'utilisateur (« Clean doit proposer de fermer les programmes qui bloquent ») ; précise la règle « jamais de fermeture forcée » (AGENTS.md, Sécurité)
- Contexte : spec 002 (aperçu), ADR 0007 (agir par le geste officiel)

## Contexte

Un aperçu est bloqué quand un programme de la règle tourne (un navigateur pour son cache) ou quand un programme a été lancé depuis ce qui partirait (un script de `node` dans le cache de npm). Jusqu'ici, Clean disait « Fermez d'abord… » et vous laissait chercher la fenêtre. Fermer de force ferait perdre un travail non enregistré : c'est exclu depuis le début.

## Décision

Clean peut demander à un programme de se fermer, de la même façon qu'un clic sur la croix de sa fenêtre, à votre clic et jamais de force.

- **Comment** : le message `WM_CLOSE` est posté (`PostMessageW`) aux fenêtres visibles de premier niveau, sans propriétaire, des processus notés. Le programme décide : il peut demander d'enregistrer, refuser ou se fermer.
- **Lesquels** : seulement les processus que le dernier aperçu a notés comme bloquants (identifiants de processus gardés par le service, avec le nom de l'exécutable). La fenêtre n'envoie que l'identifiant de l'aperçu. Avant d'envoyer le message, Clean vérifie que le processus porte toujours le même nom.
- **Jamais** : Clean lui-même, `explorer.exe` et les hôtes du bureau de Windows (`dwm.exe`, `sihost.exe`, `ShellExperienceHost.exe`, `StartMenuExperienceHost.exe`, `SearchHost.exe`, `TextInputHost.exe`, `ApplicationFrameHost.exe`, `csrss.exe`, `winlogon.exe`), un processus sans fenêtre visible, un processus d'une autre session.
- **Ensuite** : Clean attend 8 secondes au plus que les processus se terminent, puis la fenêtre prépare un nouvel aperçu. Ce qui reste ouvert est dit, avec la raison probable.
- **Jamais de fermeture forcée** : ni `TerminateProcess`, ni `taskkill`, ni `WM_QUIT`, ni `WM_ENDSESSION`. Un test lit les sources pour le vérifier.
- **Journal** : chaque demande de fermeture est notée (`action: "fermeture"`, programmes demandés, programmes fermés).
- **Jamais sur un PC de développement** : l'essai réel tourne dans l'intégration continue, sur un Bloc-notes lancé par le test (`CLEAN_ESSAI_FERMETURE`).

L'autre réponse proposée, **laisser de côté** ce que les programmes utilisent, ne ferme rien : l'aperçu suivant saute les règles dont le programme tourne et laisse en place les éléments utilisés.

Écarté : la fermeture forcée ; le Restart Manager (`RmShutdown`), qui peut forcer et toucher des services ; fermer un processus sans fenêtre (rien ne permet de lui demander poliment).

## Conséquences

- La règle de sécurité devient : « jamais de fermeture forcée ; Clean peut demander à un programme de se fermer, comme un clic sur sa croix, à votre clic ».
- `clean-core` gagne `win/fenetres.rs` (`EnumWindows`, `GetWindowThreadProcessId`, `IsWindowVisible`, `GetWindow(GW_OWNER)`, `PostMessageW`) et une fonction pure de sélection, testée.
- Le service garde, pour chaque aperçu, les processus bloquants et leurs identifiants.
