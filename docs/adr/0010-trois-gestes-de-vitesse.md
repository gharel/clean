# ADR 0010 : trois gestes de l'écran Vitesse

- Statut : **accepté** le 5 décembre 2026 (spec 020, lot E), à la demande de l'utilisateur (« code tout ») ; amende la spec 015 (« Clean ne change aucun réglage ») et l'ADR 0007
- Contexte : ADR 0003 (droits au clic), ADR 0007 (agir par le geste officiel), spec 015 (écran Vitesse)

## Contexte

L'écran Vitesse mesure et ouvre l'outil de Windows où régler chaque point. Trois réglages sont simples, officiels et réversibles, et leur gain est réel quand la mesure les justifie : un plan d'alimentation qui bride le processeur sur secteur, TRIM coupé sur le SSD de Windows, une analyse de Microsoft Defender ancienne. La spec 020 les proposait comme « à décider » ; l'utilisateur les a retenus.

## Décision

| Geste | Proposé quand | Comment | Droits |
|---|---|---|---|
| Revenir au plan Équilibré | Le plan actif bride le processeur sur secteur (état maximal sous 100 %, boost coupé) ou est « Économie d'énergie » sur secteur, et le plan Équilibré, lui, ne le bride pas | `PowerSetActiveScheme` sur le plan Équilibré livré avec Windows (`381b4222-…`), puis relecture du plan actif. L'ancien plan reste installé | Aucun |
| Réactiver TRIM… | TRIM coupé pour NTFS (`DisableDeleteNotification` = 1) sur un SSD de Windows | `System32\fsutil.exe behavior set DisableDeleteNotify NTFS 0` par l'invite UAC, attente d'une minute au plus, code de sortie 0, puis relecture du registre | Administrateur, au clic |
| Lancer une analyse rapide | Microsoft Defender protège et n'a pas fait d'analyse rapide depuis 14 jours | `%ProgramFiles%\Windows Defender\MpCmdRun.exe -Scan -ScanType 1`, sans fenêtre ; un refus de Defender dans les 5 premières secondes est dit, sinon l'analyse continue en arrière-plan | Aucun |

Règles communes :

- **Liste fermée** : `vitesse::Geste`, trois valeurs ; la fenêtre n'envoie que le nom (`plan-equilibre`, `reactiver-trim`, `analyse-defender`), jamais une commande, un chemin ni un argument. Les programmes et arguments sont des constantes de `gestes.rs`.
- **Seulement ce que la dernière mesure propose** : le service garde les gestes de la dernière mesure et refuse les autres ; un geste fait n'est plus proposé avant la mesure suivante.
- **Confirmation** : un dialogue dit ce que fait le geste et comment le défaire ; rien ne se fait sans le second clic.
- **Journal** : chaque geste, fait ou refusé, est noté (`action: "geste"`).
- **Jamais sur un PC de développement** : les essais réels ne tournent que dans l'intégration continue (`CLEAN_ESSAI_ALIMENTATION`, qui remet l'ancien plan ; `CLEAN_ESSAI_TRIM` ; `CLEAN_ESSAI_DEFENDER`).

Écarté : `powercfg /setactive` (un programme de plus, et `powercfg` reste interdit dans les scripts) ; rétablir les réglages par défaut d'un plan du fabricant (il faudrait écrire ses valeurs) ; couper TRIM, une analyse complète ou hors ligne ; toute autre retouche (services, registre, réseau), toujours refusée (spec 015 et § 12 de la spec 020).

## Conséquences

- La phrase « Clean ne change aucun réglage » devient « Clean ne change un réglage que pour trois gestes proposés par la mesure, après votre accord ».
- `clean-core` gagne `gestes.rs` et `win/alimentation.rs` (`PowerGetActiveScheme`, `PowerReadACValueIndex`, `PowerSetActiveScheme`) ; la fonctionnalité `Win32_System_Power` de la crate `windows` est ajoutée. La lecture de l'état maximal et du boost des plans passe aussi par cette API, sans droits.
- `fsutil` et `MpCmdRun` restent interdits dans la liste des outils (`outils.rs`) : ils ne se lancent que par ces gestes.
