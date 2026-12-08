# ADR 0015 : écran Sécurité en lecture seule (secrets, Defender, ports)

- Statut : **accepté** le 8 décembre 2026 (spec 034, codée le même jour)
- Contexte : ADR 0003 (droits au clic), ADR 0006 (Clean n'envoie rien), ADR 0009 (aide élevée en lecture seule), spec 029 (`securite.rs`, inscriptions de Sécurité Windows)

## Contexte

L'écran Sécurité cherche trois sortes de risques : des secrets laissés en clair sur le disque (clés privées sans phrase de passe, jetons, mots de passe), des exclusions de Microsoft Defender trop larges (un logiciel malveillant s'y cache à l'abri de l'analyse), et des programmes qui écoutent sur le réseau. Chacun touche à des données sensibles ou à des réglages protégés : il faut dire ce que Clean lit, ce qu'il garde et ce qu'il ne fait jamais.

## Décision

### Secrets

| Question | Décision | Écarté |
|---|---|---|
| Où chercher | Une liste fermée d'emplacements, écrite en données (`catalogue/securite/emplacements.toml`) : `~/.ssh`, fichiers d'identifiants connus des outils (AWS, git, npm, Docker, netrc…), historique de PowerShell, conversations des outils d'IA, et dans les dossiers de projets (spec 007) les fichiers `.env*`, `*.pem`, `*.key`, `*.pfx`, `id_*` | Tout le disque : lent, et trop de faux positifs |
| Comment reconnaître | Des motifs simples en données (`catalogue/securite/secrets.toml`) : préfixe connu (`ghp_`, `github_pat_`, `sk-ant-`, `AKIA`, `xoxb-`, `glpat-`, `AIza`…), alphabet et longueur ; en-têtes de clé privée (`-----BEGIN … PRIVATE KEY-----`) ; clé = valeur pour des noms connus (`password`, `_authToken`, `aws_secret_access_key`…) dans les fichiers de configuration. Une clé OpenSSH est dite **protégée** si son en-tête déclare un chiffrement (`ciphername` différent de `none`), une clé PEM si elle porte `Proc-Type: 4,ENCRYPTED` | La crate `regex` (une dépendance pour des motifs qui n'en ont pas besoin) ; gitleaks embarqué (exécutable tiers) ; une liste en ligne |
| Ce qui est montré | Le **type** (« Jeton GitHub », « Clé SSH sans phrase de passe »), le fichier, la ligne, et pour un fichier suivi par git le dépôt. **Jamais la valeur**, ni un extrait, ni ses derniers caractères | Une valeur masquée partiellement : elle fuit dans les captures |
| Ce qui est gardé | Rien : ni cache, ni journal des valeurs. Le résultat vit en mémoire le temps de la session ; le journal note seulement « Recherche de secrets : 4 trouvés » | Un cache d'empreintes des secrets |
| Gestes | Ouvrir le dossier ; copier la commande qui corrige (`ssh-keygen -p`, `icacls`, `git rm --cached`) ; pour les conversations des IA, renvoyer vers la règle du catalogue (spec 035). **Clean ne modifie aucun fichier** et ne chiffre rien lui-même | Réécrire un fichier pour en ôter un secret |

### Microsoft Defender

| Question | Décision | Écarté |
|---|---|---|
| État | `Get-MpComputerStatus`, sans droits, par le script constant de `vitesse.rs` déjà en place | — |
| Exclusions | `Get-MpPreference` ne les montre qu'à un administrateur. Une **aide élevée d'un seul usage, en lecture seule**, comme l'ADR 0009 : `clean-app.exe --exclusions-defender --canal clean-mft-<32 hex>`, script constant sous `VERBES_INTERDITS`, qui lit `ExclusionPath`, `ExclusionExtension`, `ExclusionProcess` et `ExclusionIpAddress`, au clic sur « Lire les exclusions… » | Démarrer Clean en administrateur ; lire le registre de Defender (protégé, et non documenté) |
| Gestes | Aucun. Pour une exclusion à retirer, Clean affiche `Remove-MpPreference -ExclusionPath "…"` à lancer dans un terminal administrateur, et propose d'ouvrir Sécurité Windows (outil de la liste fermée, `outils.rs`) | Retirer l'exclusion lui-même : écriture élevée, refusée par l'ADR 0007 |

### Ports en écoute

`Get-NetTCPConnection -State Listen` et `Get-NetUDPEndpoint`, sans droits, par un script constant ; le programme est retrouvé par l'identifiant du processus (nom et chemin quand Windows les donne sans droits, sinon « Programme du système »). Clean **ne ferme aucun port** et n'arrête aucun programme ; il montre l'adresse d'écoute et dit si elle est ouverte au réseau (`0.0.0.0`, `::`) ou locale (`127.0.0.1`, `::1`). Pour un programme à fermer, il ouvre le Gestionnaire des tâches ; pour le pare-feu, « Pare-feu Windows » rejoint la liste fermée de `outils.rs`.

## Conséquences

- Une troisième aide élevée en lecture seule (après la MFT et la durée du démarrage) ; la règle « la partie élevée ne fait que lire » tient.
- Un test lit les sources et refuse que le module des secrets écrive un fichier, ouvre une connexion ou fasse sortir une valeur trouvée de la fonction de recherche (seuls type, fichier et ligne en sortent).
- Le faux cœur et les tests n'utilisent que des secrets **factices** visiblement faux (`ghp_EXEMPLEexempleEXEMPLE…`), jamais un vrai format valide copié d'un compte ; gitleaks les ignore par `.gitleaksignore`.
