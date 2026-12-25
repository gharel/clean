# ADR 0007 : désinstaller et régler le démarrage, sans aide élevée

- Statut : **accepté**, appliqué (specs 010 et 011) ; proposé le 4 décembre 2026, révisé après la relecture du même jour, complété le même jour par la spec 015 (vitesse), amendé le 5 décembre 2026 par l'ADR 0010 (trois gestes de l'écran Vitesse), et le 8 décembre 2026 par l'ADR 0013 (retirer une entrée de démarrage dont le programme est introuvable) et l'ADR 0016 (régler aussi les entrées de tout le PC et les tâches, avec l'autorisation de Windows)
- Contexte : ADR 0002 (tout passe par la corbeille), ADR 0003 (droits au clic), ADR 0005 (aide élevée d'un seul scan), ADR 0006 (mises à jour déléguées)

## Contexte

Jusqu'ici, Clean ne faisait qu'une chose au système : déplacer des fichiers vers la corbeille. Les specs 010 et 011 lui font faire deux gestes d'une autre nature : désinstaller un programme, et empêcher un programme de se lancer à l'ouverture de session. Aucun ne passe par la corbeille. Il faut dire, pour chacun, par quel mécanisme Clean agit, comment on revient en arrière et quels droits il faut.

La première version de cet ADR prévoyait une aide élevée qui écrivait (`--demarrage`, `--pilotes`). La relecture l'a écartée : tout processus de l'utilisateur pourrait la lancer, l'invite UAC afficherait « Clean », et il aurait fallu y refaire toutes les règles de l'écran. Les gestes qui demandent les droits passent donc par les outils de Windows.

## Décision

Clean ne fait jamais le travail lui-même quand Windows ou l'éditeur fournit le geste officiel. Il prépare, montre un aperçu, lance le geste officiel au clic, puis vérifie et note le résultat.

| Geste | Mécanisme | Retour en arrière | Droits |
|---|---|---|---|
| Désinstaller un programme classique | Le **programme de désinstallation de l'éditeur** (`UninstallString`), lancé tel quel, assistant visible ; pour un paquet Windows Installer, `%SystemRoot%\System32\msiexec.exe /x {code produit}` | Réinstaller le programme | Ceux que demande l'assistant (invite UAC de l'éditeur, pas de Clean) |
| Désinstaller une appli du Store (MSIX) | L'API de Windows (`PackageManager.RemovePackageAsync`), pour l'utilisateur courant | Réinstaller depuis le Store quand elle en vient ; les données de l'appli sont perdues : l'aperçu dit « Définitif » | Aucun |
| Restes d'un programme désinstallé | Les dossiers du profil, montrés dans l'aperçu de la 002, puis **mis à la corbeille** | La corbeille | Aucun |
| Désactiver un programme de l'utilisateur au démarrage | La valeur `StartupApproved` de HKCU, **le mécanisme du Gestionnaire des tâches** : l'entrée reste en place, seul l'état change, et le Gestionnaire des tâches affiche le même état que Clean | « Réactiver », dans Clean ou dans le Gestionnaire des tâches | Aucun |
| Entrée de démarrage de la machine, tâche planifiée, appli du Store | Montrées avec leur état ; Clean ouvre le **Gestionnaire des tâches** (onglet Démarrage), le **Planificateur de tâches** ou les **Paramètres** | Dans ces outils | Ceux qu'ils demandent |
| Point de vitesse (spec 015) : mode d'alimentation, fichier d'échange, optimisation des disques, antivirus, programme gourmand, redémarrage | Clean **ne change aucun réglage** : il ouvre l'outil de Windows, pris dans la liste fermée de `crates/clean-core/src/outils.rs` (Gestionnaire des tâches, Moniteur de ressources, Optimiser les lecteurs, Options de performances, Alimentation, Sécurité Windows, Windows Update) ; la fenêtre n'envoie que le nom de l'outil | Dans l'outil | Ceux qu'il demande |

### Ce que Clean ne fait jamais

- **Supprimer une entrée de démarrage**, une clé de registre ou une tâche planifiée : il désactive seulement les entrées de l'utilisateur, ce qui se défait en un clic.
- **Nettoyer le registre** (« clés orphelines », restes dans le registre) : aucun gain mesurable, et une clé partagée retirée peut casser un programme.
- Désinstaller **en silence** (`QuietUninstallString`, `/S`, `/quiet`) ou plusieurs programmes à la suite : l'assistant de l'éditeur reste visible, un programme à la fois.
- Supprimer lui-même le dossier d'un programme ou arrêter un processus. Les restes dans `Program Files` et `ProgramData` sont montrés, jamais déplacés (liste des interdits).
- Régler une entrée qui lance un composant de Windows, ou dont l'état `StartupApproved` est inconnu.
- Écrire avec les droits administrateur : **aucune aide élevée n'écrit** au registre ni n'installe quoi que ce soit. Les seules aides élevées restent celles qui lisent la MFT (ADR 0005) et compactent un disque virtuel (spec 008).

## Conséquences

- L'ADR 0002 reste vrai pour tout ce que Clean retire lui-même : fichiers et dossiers vont à la corbeille. Les gestes officiels de cet ADR sont annoncés dans l'aperçu avec leur retour en arrière, et « Définitif » quand il n'y en a pas (appli du Store).
- Le journal gagne deux sortes de lignes : « désinstallé » et « démarrage désactivé / réactivé » (avec les octets d'avant). Elles sont distinctes des mises à la corbeille, comme « compacté » (spec 008).
- Les entrées de la machine et les tâches se règlent hors de Clean : c'est un clic de plus, contre une surface d'attaque en moins.
- Aucun de ces gestes n'est essayé sur le PC de développement : l'intégration continue les éprouve sur des cibles qu'elle crée (faux désinstallateur, entrée de démarrage factice de l'utilisateur), et l'utilisateur les vérifie à la main. `cargo test` n'écrit jamais au registre.
