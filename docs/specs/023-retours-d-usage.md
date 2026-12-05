# 023 : retours d'usage (aperçu, blocages, scan rapide, programmes, mises à jour)

- Statut : codée le 5 décembre 2026, à votre demande, après un premier usage réel de l'application.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 002 (aperçu), spec 006 et ADR 0005 (scan rapide), spec 010 (programmes), spec 012 (mises à jour), spec 022 (UX et UI). Nouvelle décision : ADR 0011 (fermer poliment un programme qui bloque).

## Contexte

Vos retours après usage :

1. La préparation de l'aperçu est longue, sans pourcentage ni barre.
2. Quand un programme ouvert bloque l'aperçu, Clean dit seulement « Fermez d'abord… ». Il devrait proposer de fermer ces programmes, ou de laisser de côté ce qu'ils utilisent.
3. Le scan rapide échoue avec « la MFT illisible sur C:\ : utilisez l'analyse standard », alors que les droits administrateur ont été accordés.
4. Programmes : ouvrir le dossier d'un programme dans l'Explorateur.
5. Mises à jour : pas de barre de progression globale ; la liste ne remonte pas jusqu'au programme en cours ; deux ascenseurs dans le dialogue. Surtout, le dialogue empêche de faire autre chose dans Clean pendant toute la file.
6. Prévenir que Windows peut prendre Clean pour un cheval de Troie.

## Critères d'acceptation

### Aperçu : progression

- [x] Pendant la préparation, le dialogue montre une barre et un pourcentage, le nom de l'emplacement mesuré et le nombre de fichiers déjà mesurés.
- [x] Le pourcentage est pondéré par le nombre de fichiers de la dernière analyse, emplacement par emplacement ; sans analyse, chaque emplacement compte pour un. Il avance aussi pendant la mesure d'un gros emplacement (fichiers comptés en cours de route) et ne recule jamais.
- [x] Le cœur envoie l'événement `apercu-avancee` au plus cinq fois par seconde.

### Aperçu : programmes qui bloquent

- [x] Chaque programme qui bloque est décrit : son nom, le nombre d'exemplaires, ce qu'il retient (règles, nombre d'éléments, taille) et s'il peut être fermé par Clean.
- [x] **Fermer les programmes** (ADR 0011) : Clean demande à chaque programme de se fermer, comme un clic sur sa croix, attend 8 secondes au plus, puis prépare un nouvel aperçu. Un programme resté ouvert est dit, avec la raison probable (une question attend peut-être dans sa fenêtre).
- [x] Seuls les programmes que l'aperçu a notés, et qui ont une fenêtre, peuvent être fermés. Ne le sont jamais : Clean lui-même, l'Explorateur et le bureau de Windows, un programme sans fenêtre (`node.exe` lancé par un éditeur), ni un programme d'un autre utilisateur.
- [x] **Laisser ces éléments de côté** : un nouvel aperçu saute les emplacements des règles dont le programme tourne, et laisse en place les éléments qu'un programme utilise, avec la raison (« utilisé par node.exe »). La mise à la corbeille revérifie : un programme lancé entre-temps bloque de nouveau.
- [x] Jamais de fermeture forcée : ni `TerminateProcess`, ni `taskkill`.

### Scan rapide

- [x] Chaque échec de lecture de la MFT donne sa cause précise (lecture refusée et code de Windows, lecture incomplète, liste d'attributs, plages).
- [x] La liste d'attributs de la MFT peut être non résidente (MFT très fragmentée) : elle est lue sur le disque.
- [x] Les tampons de lecture sont alignés sur 4 Kio, comme l'exige la lecture directe d'un volume. Une lecture refusée est réessayée en morceaux plus petits (8 Mio, puis 1 Mio, puis 64 Kio). Une lecture incomplète est poursuivie.
- [x] Après un échec, l'Espace disque propose « Analyser sans droits ».

### Programmes

- [x] Chaque programme dont le dossier est connu a un bouton « Ouvrir le dossier » : le dossier d'installation déclaré, sinon celui de son icône.
- [x] Jamais la racine d'un disque, `C:\Windows` ni le dossier des applications du Store. Clean revérifie le dossier au clic : la fenêtre n'envoie que l'identifiant du programme.

### Mises à jour : la file sans dialogue bloquant

- [x] Le dialogue sert seulement à confirmer. Sa liste n'a plus d'ascenseur propre : seul le corps du dialogue défile.
- [x] Une fois la file lancée, le dialogue se ferme. Un panneau en tête de l'écran montre :
  - une barre globale (« 2 sur 5 ») ;
  - le programme en cours, avec une barre animée et le temps écoulé ;
  - « Arrêter après celle-ci ».
- [x] Chaque ligne de la liste montre son état (en attente, en cours, faite, redémarrage, échec, non lancée). La liste défile jusqu'à la ligne en cours au lancement et à chaque étape, sauf si vous faites défiler vous-même.
- [x] Pendant la file, les autres écrans restent utilisables. La navigation montre « 2/5 » à côté de Mises à jour. Les cases et les boutons de lancement sont grisés jusqu'à la fin.
- [x] À la fin, le panneau montre le résumé, l'état de chaque programme et « Réessayer ceux qui étaient ouverts » ; « Masquer » le referme.

### Antivirus

- [x] Le README, la page de présentation et les notes de version préviennent : Windows (SmartScreen ou Microsoft Defender) peut signaler Clean à tort. La cause : un programme récent, non signé, qui lit le disque en profondeur.
- [x] La marche à suivre : « Informations complémentaires », puis « Exécuter quand même » ; vérifier l'empreinte SHA-256 publiée avec la version ; signaler le faux positif à Microsoft.
- [x] Jamais de conseil de couper l'antivirus ni d'exclure un dossier entier.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une fermeture forcée | Le code ne contient ni `TerminateProcess` ni `taskkill` (test du cœur qui lit les sources) |
| Fermer un programme non noté par l'aperçu, ou envoyé par la fenêtre | La commande ne reçoit que l'identifiant de l'aperçu ; test du service |
| Fermer Clean, l'Explorateur ou un programme sans fenêtre | Test de la fonction pure de sélection |
| Mettre à la corbeille un élément qu'un programme utilise | Fonction pure testée ; revérification à l'exécution, inchangée |
| Fermer un programme réel sur un PC de développement | Essai réel seulement dans l'intégration continue (`CLEAN_ESSAI_FERMETURE`, sur un Bloc-notes lancé par le test) |
| Une écriture sur le volume pendant le scan rapide | Test existant qui lit `win/volume.rs` |
| Un dialogue qui bloque l'écran pendant les mises à jour | Playwright : la navigation reste utilisable pendant la file |

## Vérification

- Cœur : sélection des fenêtres à fermer, éléments à laisser de côté, liste d'attributs non résidente, lecture de repli (faux volume), pondération de la progression.
- Faux cœur et Playwright : progression de l'aperçu, fermer et laisser de côté, échec du scan rapide, dossier du programme, file des mises à jour en ligne, un seul ascenseur.
- Intégration continue : fermeture polie d'un Bloc-notes lancé par le test.
- À la main sur ce PC : le scan rapide, avec l'invite UAC.

## Hors périmètre

- Fermer un service ou un programme sans fenêtre.
- Signer le programme (certificat payant) : à décider plus tard.
- Mettre à jour plusieurs logiciels en même temps : winget reste une mise à jour à la fois (ADR 0006).

## Notes de livraison

Codée le 5 décembre 2026.

- **Aperçu** : `mesure::mesurer_compte` compte les fichiers dans un `AtomicU64` ; un fil du service envoie `apercu-avancee` toutes les 200 ms (`part_faite` : fichiers déjà mesurés, plafonnés au poids de l'emplacement en cours). La fenêtre garde le plus haut pourcentage atteint.
- **Programmes qui bloquent** : `apercu::bloquants` (par règle et par élément), `apercu::laisser_de_cote` (fonction pure), `fermeture.rs` (sélection `fermable`, liste `PROTEGES`, attente) et `win/fenetres.rs` (`EnumWindows`, `PostMessageW(WM_CLOSE)`). Le service garde les cibles de chaque aperçu ; la commande `fermer_bloquants` ne reçoit que l'identifiant de l'aperçu, le consomme et note la fermeture au journal (`action: "fermeture"`). Un programme sans fenêtre est marqué « À fermer vous-même ».
- **Scan rapide** : la cause la plus probable de l'échec signalé est une liste d'attributs non résidente (MFT fragmentée), que l'analyseur ne savait pas lire ; elle est lue sur le disque. Les lectures passent par des tampons alignés sur 4 Kio, avec repli en morceaux plus petits et poursuite des lectures incomplètes. Chaque erreur dit sa cause. **Non vérifié sur ce PC** : il faut relancer le scan rapide (invite UAC).
- **Programmes** : `vue_programmes::dossier_a_ouvrir` (dossier déclaré, sinon celui de l'icône ; jamais une racine, `Windows`, `WindowsApps` ni un dossier trop large), commande `ouvrir_dossier_programme`.
- **Mises à jour** : le dialogue ne sert plus qu'à confirmer ; la file se suit dans le panneau `#file-maj` (barre globale, programme en cours et temps écoulé, « Arrêter après celle-ci »), chaque ligne porte son état et la liste suit la ligne en cours tant que vous ne défilez pas. La navigation montre la pastille « 2/5 ».
- **Antivirus** : README, page de présentation (FAQ) et notes de version (`scripts/notes-de-version.mjs`).
- **Tests** : cœur (sélection, laisser de côté, liste d'attributs non résidente, lecture de repli, garde-fou sans fermeture forcée dans les sources, `part_faite`), service, Playwright (progression, fermer puis laisser de côté, échec du scan rapide, dossier, file en ligne avec navigation libre et un seul ascenseur, axe en clair et en sombre). Fermeture réelle d'un Bloc-notes : intégration continue seulement (`CLEAN_ESSAI_FERMETURE`).
- Faux cœur : scénarios `apercu-lent`, `programme` (node.exe sans fenêtre, Editeur.exe fermable), `mft-illisible`, `maj-lente`.
