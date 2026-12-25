# 007 : Réglages, agrandir la corbeille, version 0.2

- Statut : codée le 4 décembre 2026 (version 0.2.0)
- Étape : 2 (docs/PLAN.md § 6), clôture

## Contexte

Les specs 003, 005 et 006 laissent des choix en attente de l'écran Réglages :

- les dossiers de projets et le délai avant qu'un projet soit « dormant » ;
- les dossiers à ne jamais analyser ;
- le scan rapide à l'ouverture.

La 002 a aussi renvoyé à plus tard l'agrandissement de la corbeille depuis l'aperçu. Cette spec les réunit, d'après la maquette (`maquette/index.html`, écran Réglages), puis publie la version 0.2 par la chaîne de la 004.

## Critères d'acceptation

### Réglages

- [x] Les réglages sont rangés dans `%LOCALAPPDATA%\Clean\reglages.json`, avec un numéro de format. Un fichier absent, illisible ou d'un format inconnu donne les valeurs par défaut. Il n'est réécrit qu'au premier changement, et l'ancien est gardé à côté en `.bak`.
- [x] **Dossiers de projets** : `%USERPROFILE%` par défaut, plus ceux qu'on ajoute. La règle « projets dormants » de la 003 y cherche les dossiers de build.
- [x] **Délai avant « dormant »** : 30 jours, 90 jours (par défaut), 6 mois ou 1 an. Les dossiers de build d'un projet dormant sont cochés d'office ; c'est la seule exception au « rien de coché d'office » de la 002, et la ligne le dit.
- [x] **Dossiers jamais analysés** : ils sont exclus du catalogue, de « Tout le disque » et du scan rapide. La liste rappelle que Google Drive, OneDrive et Dropbox sont toujours exclus.
- [x] **Scan rapide à l'ouverture** : désactivé par défaut. Le texte dit que Windows demandera l'autorisation à chaque ouverture.
- [x] **Thème** : clair, sombre ou celui du système. Le bouton de l'en-tête et ce réglage restent d'accord.
- [x] Un dossier s'ajoute par le **sélecteur de dossiers de Windows**, que le cœur ouvre lui-même. La fenêtre n'envoie jamais de chemin : seulement « ajouter » ou « retirer l'élément n ».
- [x] « À propos » affiche la version, la licence, le lien du dépôt (sans l'ouvrir d'office) et la phrase « Clean ne se connecte jamais à Internet ».
  (Amendé par l'ADR 0012 et la spec 024 : avec votre accord, Clean demande à GitHub s'il existe une nouvelle version ; la phrase est devenue « Clean n'envoie aucune donnée ».)

### Taille maximale de la corbeille

- [x] Les réglages montrent la taille maximale actuelle de la corbeille de C:, en précisant si c'est la valeur par défaut de Windows. On peut choisir une taille parmi des valeurs proposées : 48 Go, 100 Go ou 250 Go, sans dépasser 30 % du disque.
- [x] La valeur est écrite dans la clé de registre de l'utilisateur (`HKCU`), sans droits administrateur, avec la fonction du cœur déjà testée dans la 001. Elle est relue après écriture.
- [x] Quand l'aperçu bloque parce que « Tout ne tient pas dans la corbeille », il propose **« Agrandir la corbeille à N Go »**, avec la plus petite valeur proposée qui suffit. L'aperçu est ensuite refait.
- [x] Le texte rappelle qu'une corbeille plus grande ne réserve aucune place : elle fixe seulement ce qu'elle peut garder.

### Version 0.2

- [x] Le `CHANGELOG.md` contient la 0.2 : « Tout le disque », scan rapide, catalogue complet, Réglages.
- [x] Le tag `v0.2.0` passe par la chaîne de la 004 et produit une Release en brouillon. Il ne doit y avoir aucune régression sur les garde-fous de la 004 : installateur de moins de 10 Mo, sans droits, sans donnée personnelle.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Un dossier exclu est analysé ou vidé quand même | Bac à sable avec un dossier exclu qui contient une cible du catalogue et un dossier de build dormant : absent de la mesure, de l'arbre et de l'aperçu |
| Un dossier de projets ouvre la porte à un interdit | Une racine de disque, le profil lui-même ou un dossier système ne peuvent être ajoutés qu'en dossier exclu, jamais en dossier de projets. Les interdits de la 001 restent vérifiés au déplacement, quelle que soit la règle (test) |
| La fenêtre fait écrire un chemin ou une valeur de son choix | Les commandes ne prennent que des choix fermés (indices, valeurs d'une liste), même test qui lit le code que la 002. La taille de la corbeille est bornée côté cœur |
| Un réglage corrompu fait planter Clean ou perd les autres | Fichiers tronqués, JSON invalide et format inconnu donnent les valeurs par défaut sans planter, et le `.bak` est gardé (tests) |
| La corbeille est réglée plus petite que ce qu'elle contient | Le cœur refuse une taille inférieure à l'occupation actuelle (test) |

## Vérification

1. Tests du cœur : lecture et écriture des réglages, exclusions appliquées aux trois mesures, bornes de la corbeille. Le test de la corbeille réelle tourne dans l'intégration continue, comme dans la 001.
2. Playwright : écran Réglages, ajout et retrait de dossier (sélecteur simulé), agrandissement depuis l'aperçu ; 4 largeurs, 2 thèmes, axe-core, clavier.
3. Sur ce PC, avec vous : agrandir la corbeille depuis l'aperçu, puis vérifier la valeur dans les propriétés de la corbeille de Windows.
4. Version : vérification de la 004 sur un Windows 11 propre, mise à jour depuis la 0.1 avec les réglages conservés.

## Hors périmètre

- Synchronisation des réglages entre PC, import et export : jamais (rien ne quitte le PC).
- Réglage par disque autre que C:, langues autres que le français.

## Notes de livraison

Codée le 4 décembre 2026.

- **Cœur** (`crates/clean-core/src/reglages.rs`) : `reglages.json` au format 1, lu sans jamais planter (absent, tronqué, JSON invalide, format inconnu : valeurs par défaut ; délai hors liste et chemins relatifs écartés un par un ; doublons retirés ; 50 dossiers au plus par liste), écrit en gardant l'ancien en `.bak` puis par un fichier provisoire renommé. Sélecteur de dossiers de Windows (`IFileOpenDialog`, dossiers seulement) ouvert par le cœur devant la fenêtre.
- **Exclusions** : le catalogue ne parcourt jamais un dossier exclu (`Catalogue::emplacements_dans` et son `Perimetre`) ; un emplacement qui contient un dossier exclu est écarté entier, pour que rien d'exclu ne parte. « Tout le disque » marque le dossier exclu sans le lire ; le scan rapide, dont l'aide ne reçoit aucun chemin, retire les exclus à réception (`Arbre::exclure`). Dans la carte, la ligne dit « Exclu par les réglages, jamais lu ».
- **Dossiers de projets** : ajoutés aux recherches de projets (`target`, `node_modules`, `.venv`, `dist`…), sans doublon avec le profil. Une racine de disque, le profil lui-même, un dossier qui le contient ou un dossier système sont refusés en dossier de projets (mêmes interdits que la 001), et acceptés en dossier exclu.
- **Projets dormants** : leurs dossiers de build sont cochés d'office, et la ligne le dit (« Projet dormant, coché d'office ») ; un emplacement décoché à la main (ou par « Tout décocher ») n'est plus recoché par les mesures suivantes. Un changement de délai, de dossier de projets ou d'exclusion relance la mesure au retour sur « Ce qui se vide ».
- **Corbeille** : `verifier_taille_max` (48, 100 ou 250 Go, au plus 30 % du disque, jamais moins que ce qu'elle contient) puis `MaxCapacity` écrit dans `HKCU` et relu. L'aperçu bloqué par « Tout ne tient pas » propose « Agrandir la corbeille à N Go » (la plus petite taille permise qui suffit) et se refait.
- **Commandes** : `reglages`, `ajouter_dossier(liste)`, `retirer_dossier(liste, index)`, `regler_delai(jours)`, `regler_scan_ouverture(actif)`, `agrandir_corbeille(go)` ; le test qui lit le code des commandes n'accepte que ces paramètres fermés.
- **Interface** : écran Réglages (projets, délai, exclus, corbeille, scan rapide à l'ouverture, thème accordé au bouton de l'en-tête par `src/theme.ts`, À propos sans lien cliquable). Scan rapide à l'ouverture : l'invite UAC s'affiche au démarrage, l'arbre se remplit à côté.
- **Tests** : réglages corrompus et `.bak` (cœur et service) ; projets ajoutés et exclusions sur un faux profil (catalogue) ; dossier exclu qui contient une cible du catalogue et un build : absent de la mesure, de l'aperçu et de l'arbre, disque inchangé (service, faux sélecteur) ; interdits refusés en projets ; délai hors liste refusé ; bornes de la corbeille et agrandissement depuis l'aperçu (corbeille factice) ; vraie taille de la corbeille réglée puis restaurée dans l'intégration continue ; Playwright (Réglages, sélecteur annulé, dossier refusé, délai suivi par la mesure, agrandissement depuis l'aperçu, thème, 4 largeurs × 2 thèmes avec axe-core).

Vérifié sur ce PC : tous les tests sans la vraie corbeille (rien n'a été réglé ni écrit dans le registre de ce PC). Pas vérifié sur ce PC : le sélecteur de dossiers de Windows (il faut cliquer), la taille réelle de la corbeille changée puis lue dans les propriétés de la corbeille de Windows, et la mise à jour depuis la 0.1 avec les réglages conservés.
