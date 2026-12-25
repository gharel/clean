# ADR 0006 : les mises à jour passent par winget et Windows Update, jamais par Clean

- Statut : **accepté**, appliqué (specs 012 et 013) ; proposé le 4 décembre 2026, révisé après la relecture du même jour ; amendé par l'ADR 0012
- Modifié le 26 décembre 2026 (constat) : le seul code réseau de Clean est sa mise à jour par GitHub (ADR 0012) ; `essais-reseau.yml` ne fait que la recherche des pilotes, la mise à jour réelle par winget n'y est pas codée à ce jour
- Contexte : `docs/PLAN.md` § 4, règle 7 (« Rien ne sort du PC ») ; ADR 0003 (droits au clic)

## Contexte

L'utilisateur veut que Clean propose les mises à jour des logiciels et des pilotes, comme les outils d'entretien du commerce. Pour cela, il faut savoir quelle version existe ailleurs que sur le PC, donc interroger un serveur. Or la règle 7 du plan dit : aucune télémétrie, aucune connexion réseau. Il faut choisir qui se connecte, quand, et ce qui part.

## Options comparées

### Logiciels

| | Base de versions propre à Clean | API COM de winget | **winget en ligne de commande** | Module PowerShell `Microsoft.WinGet.Client` |
|---|---|---|---|---|
| Code réseau dans Clean | Oui : client HTTP, serveur à tenir | Non | Non | Non |
| Ce qui part du PC | La liste des logiciels, vers un serveur à nous | Ce que winget envoie déjà | Ce que winget envoie déjà | Ce que winget envoie déjà |
| Disponible | — | Oui (App Installer), mais son `.winmd` n'est pas dans la crate `windows` : il faudrait `windows-bindgen` et des liaisons générées | Oui, Windows 11 (App Installer, mis à jour par le Store) | Non : à installer depuis PowerShell Gallery |
| Sortie | À nous | Objets typés | **Tableau de texte** (pas de JSON dans winget 1.29), traduit selon la langue de winget, jamais tronqué quand la sortie est redirigée (code de `TableOutput.h`) | Objets typés |

### Pilotes

| | Base de pilotes tierce (sites, agrégateurs) | **Agent Windows Update** | Page « Mises à jour facultatives » des Paramètres |
|---|---|---|---|
| Source | Inconnue, parfois des pilotes génériques ou modifiés | Microsoft, pilotes validés pour ce matériel | Microsoft |
| Code réseau dans Clean | Oui | Non : l'agent de Windows se connecte | Non |
| Recherche sans droits | — | Oui (vérifié sur ce PC le 4 décembre 2026 : 5 pilotes facultatifs en 28,5 s) | Oui |

## Décision

1. **Clean ne contient toujours aucun code réseau** : pas de client HTTP, pas de résolution de nom, pas de bibliothèque ni de feature réseau. Le contrôle de publication (`scripts/verifier-publication.mjs`) le vérifie, y compris les features `Web*`, `Networking*` et `Win32_Networking*` de la crate `windows`.
2. **Logiciels : winget en ligne de commande.**
   - La recherche lance `winget list --upgrade-available`, qui ne peut rien installer, même si un argument était mal construit.
   - Clean analyse le tableau par la position des colonnes : là où **toutes** les lignes ont une espace, sous l'en-tête, puis il vérifie chaque ligne par la droite (identifiant sans espace, source connue). Les mots de l'en-tête ne comptent pas.
   - Une ligne qui ne tombe pas juste est écartée et comptée, jamais devinée.
   - L'API COM reste une piste si l'analyse du texte se révèle fragile ; elle demandera alors un ADR.
3. **Pilotes : l'agent Windows Update, en lecture seule.** Clean cherche et compare au pilote installé ; l'installation se fait dans Windows Update (bouton « Ouvrir Windows Update »). **Aucune source de pilotes tierce.** L'installation par Clean est écartée pour l'instant (relecture du 4 décembre 2026) :
   - un micrologiciel UEFI peut déclencher la récupération BitLocker, qu'aucun point de restauration ne défait ;
   - `SRSetRestorePointW` rend « réussi » sans rien créer quand un point a moins de 24 h ;
   - sur un PC géré (WSUS, Intune), installer soi-même contourne l'organisation ;
   - rien de cela ne peut s'éprouver dans l'intégration continue (le service Windows Update y est désactivé).
4. **Au clic seulement** : winget et Windows Update ne sont lancés que lorsque l'utilisateur clique sur « Chercher les mises à jour », jamais à l'ouverture, jamais en arrière-plan, jamais par la tâche du rappel.
5. **Aucun accord accepté à la place de l'utilisateur** : les conditions des sources de winget (`--accept-source-agreements`) et les licences des programmes (`--accept-package-agreements`) ne sont acceptées qu'après une case cochée qui dit ce qu'elle accepte.

La règle 7 du plan et les textes de l'appli deviennent : « **Clean n'envoie rien.** Pour chercher des mises à jour, il demande à Windows (winget, Windows Update), qui se connecte à Internet, seulement quand vous cliquez. »

## Conséquences

- Pas de serveur à tenir, pas de base de versions, aucune liste de logiciels envoyée ailleurs que là où Windows l'envoie déjà.
- Clean dépend de winget : s'il manque ou s'il est trop ancien (avant 1.6), l'écran le dit et propose App Installer dans le Microsoft Store.
- L'analyse du tableau est la partie fragile : tableaux d'essai synthétiques figés (anglais, français, en-têtes de plusieurs mots, caractères larges, lignes de progression), et une version de winget qui casserait le format donne « résultat illisible », jamais une mauvaise mise à jour.
- Les installateurs lancés par winget demandent eux-mêmes les droits quand il le faut : Clean n'élève pas winget.
- Les essais réels (winget sur le runner, recherche Windows Update avec le service réactivé) vont dans un flux à part, `essais-reseau.yml`, manuel et hebdomadaire, hors de la chaîne de version : un runner instable ne bloque jamais une version.
