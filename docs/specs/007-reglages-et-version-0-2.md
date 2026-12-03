# 007 : Réglages, agrandir la corbeille, version 0.2

- Statut : validée le 4 décembre 2026
- Étape : 2 (docs/PLAN.md § 6), clôture

## Contexte

Les specs 003, 005 et 006 laissent des choix en attente de l'écran Réglages :

- les dossiers de projets et le délai avant qu'un projet soit « dormant » ;
- les dossiers à ne jamais analyser ;
- le scan rapide à l'ouverture.

La 002 a aussi renvoyé à plus tard l'agrandissement de la corbeille depuis l'aperçu. Cette spec les réunit, d'après la maquette (`maquette/index.html`, écran Réglages), puis publie la version 0.2 par la chaîne de la 004.

## Critères d'acceptation

### Réglages

- [ ] Les réglages sont rangés dans `%LOCALAPPDATA%\Clean\reglages.json`, avec un numéro de format. Un fichier absent, illisible ou d'un format inconnu donne les valeurs par défaut. Il n'est réécrit qu'au premier changement, et l'ancien est gardé à côté en `.bak`.
- [ ] **Dossiers de projets** : `%USERPROFILE%` par défaut, plus ceux qu'on ajoute. La règle « projets dormants » de la 003 y cherche les dossiers de build.
- [ ] **Délai avant « dormant »** : 30 jours, 90 jours (par défaut), 6 mois ou 1 an. Les dossiers de build d'un projet dormant sont cochés d'office ; c'est la seule exception au « rien de coché d'office » de la 002, et la ligne le dit.
- [ ] **Dossiers jamais analysés** : ils sont exclus du catalogue, de « Tout le disque » et du scan rapide. La liste rappelle que Google Drive, OneDrive et Dropbox sont toujours exclus.
- [ ] **Scan rapide à l'ouverture** : désactivé par défaut. Le texte dit que Windows demandera l'autorisation à chaque ouverture.
- [ ] **Thème** : clair, sombre ou celui du système. Le bouton de l'en-tête et ce réglage restent d'accord.
- [ ] Un dossier s'ajoute par le **sélecteur de dossiers de Windows**, que le cœur ouvre lui-même. La fenêtre n'envoie jamais de chemin : seulement « ajouter » ou « retirer l'élément n ».
- [ ] « À propos » affiche la version, la licence, le lien du dépôt (sans l'ouvrir d'office) et la phrase « Clean ne se connecte jamais à Internet ».

### Taille maximale de la corbeille

- [ ] Les réglages montrent la taille maximale actuelle de la corbeille de C:, en précisant si c'est la valeur par défaut de Windows. On peut choisir une taille parmi des valeurs proposées : 48 Go, 100 Go ou 250 Go, sans dépasser 30 % du disque.
- [ ] La valeur est écrite dans la clé de registre de l'utilisateur (`HKCU`), sans droits administrateur, avec la fonction du cœur déjà testée dans la 001. Elle est relue après écriture.
- [ ] Quand l'aperçu bloque parce que « Tout ne tient pas dans la corbeille », il propose **« Agrandir la corbeille à N Go »**, avec la plus petite valeur proposée qui suffit. L'aperçu est ensuite refait.
- [ ] Le texte rappelle qu'une corbeille plus grande ne réserve aucune place : elle fixe seulement ce qu'elle peut garder.

### Version 0.2

- [ ] Le `CHANGELOG.md` contient la 0.2 : « Tout le disque », scan rapide, catalogue complet, Réglages.
- [ ] Le tag `v0.2.0` passe par la chaîne de la 004 et produit une Release en brouillon. Il ne doit y avoir aucune régression sur les garde-fous de la 004 : installateur de moins de 10 Mo, sans droits, sans donnée personnelle.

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

(à remplir)
