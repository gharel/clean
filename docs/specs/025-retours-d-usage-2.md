# 025 : retours d'usage n° 2 (espace disque, laisser de côté, activités, refus)

- Statut : codée le 5 décembre 2026, à votre demande, après un usage réel de la version 0.5.0.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 006 (scan rapide), spec 009 (plus gros fichiers), spec 012 (mises à jour), spec 023 (programmes qui bloquent, file des mises à jour).

## Contexte

Vos retours après usage :

1. Le plus gros fichier affiché est `$BadClus`, de 924 Go, dans « C:\Système de fichiers ».
2. L'Espace disque montre un dossier « Système de fichiers » de 928 Go (55 % du disque).
3. « Laisser ces éléments de côté » relance une préparation complète de l'aperçu.
4. Pendant la mise à la corbeille, le dialogue empêche de changer d'écran.
5. Barres de progression : montrer l'action en cours, les étapes faites et à venir (à déplier), un pourcentage, le temps écoulé et le temps restant estimé ; pour le nettoyage, les mises à jour, les recherches, etc.
6. Windows refuse de mettre à la corbeille des fichiers (0x80270027, 0x80270028), et quelques-uns sont « introuvables ».
7. winget échoue avec 0x80073D28 pour certains paquets du Microsoft Store.
8. Vider la corbeille grise le bouton, sans progression, et le dialogue bloque Clean.

## Critères d'acceptation

### Espace disque

- [x] Un flux aux plages creuses sans drapeau « creux » ne compte que ses plages réelles : `$BadClus:$Bad` (taille déclarée : celle du volume) compte 0 octet.
- [x] L'entrée des métadonnées s'appelle « Métadonnées de NTFS ». Ses fichiers (`$MFT`, `$LogFile`, `$Extend\$UsnJrnl`…) sont marqués « interne » : jamais parmi les plus gros fichiers ni les doublons.

### Laisser de côté

- [x] « Laisser ces éléments de côté » reprend les mesures de l'aperçu, sans rien remesurer : seuls les programmes ouverts sont relus. L'aperçu d'origine est consommé ; un aperçu déjà laissé de côté reste valable.
- [x] La mise à la corbeille revérifie toujours chaque élément (identité, garde-fous) juste avant de le déplacer.

### Activités en arrière-plan

- [x] Un panneau « Activités », commun à tous les écrans, suit les gestes longs : mise à la corbeille, vidage de la corbeille, file des mises à jour. La navigation reste libre pendant ce temps ; le dialogue ne sert qu'à confirmer.
- [x] Chaque activité montre l'action en cours, une barre et un pourcentage, le temps écoulé et le temps restant estimé (« estimation… » tant qu'il n'y a pas assez de recul), et un bouton « Voir les étapes » qui déplie les étapes faites, en cours et à venir.
- [x] Une fois finie, l'activité montre son bilan et reste jusqu'à « Fermer ».
- [x] Les recherches (mesure du Nettoyage, analyse de l'Espace disque, doublons, mises à jour des logiciels et des pilotes, préparation de l'aperçu) montrent, à leur place, l'action en cours, le temps écoulé et, quand le total est connu, le pourcentage et le temps restant.
- [x] Vider la corbeille : la progression vient de la place occupée dans la corbeille, relue pendant le vidage.

### Refus de Windows

- [x] 0x80270027 et 0x80270028 (partage refusé par la copie de Windows) se disent « fichier en cours d'utilisation », comme 0x80070020.
- [x] Le bilan regroupe les refus par raison : nombre et taille, explication (« ils partiront une fois ces programmes fermés »), liste des fichiers à déplier.
- [x] Un élément déjà supprimé par son programme entre l'aperçu et le clic (« introuvable ») n'est ni déplacé, ni compté comme refusé : il est seulement compté à part.
- [x] winget 0x80073D28 (privilèges administrateur requis pour un paquet du Store avec service) se dit en clair, avec la solution : le Microsoft Store, ou Clean en administrateur. 0x80073D02 se dit « le programme est ouvert ».

## Garde-fous

- Rien de plus n'est déplacé : la mise à la corbeille ne prend que ce que l'aperçu listait, revérifié.
- Le vidage reste le seul geste définitif, confirmé à part, avec un jeton à usage unique.
- Aucun nouvel accès réseau, aucune nouvelle permission de la fenêtre.

## Vérification

- `cargo test --workspace` : flux creux, métadonnées marquées, laisser de côté sans remesurer, élément disparu, codes de Windows et de winget, progression du vidage.
- Vitest : estimation du temps restant, regroupement des refus.
- Playwright : laisser de côté sans `preparer`, panneau des activités (navigation libre, étapes, pourcentage, temps), vidage de la corbeille, axe-core en clair et en sombre.

## Hors périmètre

- Mettre à jour un paquet du Store qui exige l'administrateur : Clean ne s'élève pas pour winget.
- Fermer les programmes qui retiennent des fichiers refusés après coup : l'aperçu les propose déjà avant.

## Notes de livraison

- Cœur : `mft.rs` (`allouee_hors_creux`, drapeau `disque::SYSTEME` propagé sous « Métadonnées de NTFS »), `doublons.rs` (plus gros fichiers et candidats sans fichiers internes), `corbeille.rs` (`disparus`, `RAISON_UTILISE` pour 0x80270027 et 0x80270028), `logiciels.rs` (0x80073D28, 0x80073D02).
- Service : `Brut` gardé avec chaque aperçu et commande `laisser_de_cote(id)` ; `vider_corbeille_avec` et l'événement `vidage-avancee`.
- Interface : `src/activite.ts` (`Activite`, `Chrono`), `src/activite-calcul.ts` ; la mise à la corbeille, le vidage et la file des mises à jour passent dans le panneau `#activites` ; `#file-maj` disparaît.
- Vérifié : `cargo test --workspace`, clippy, fmt ; Vitest 41/41 ; Playwright (laisser de côté sans `preparer`, panneau de la corbeille avec refus regroupés et axe en clair et en sombre, vidage lent avec navigation libre, file des mises à jour dans le panneau).
- Non vérifié sur ce PC : un vrai vidage et une vraie mise à la corbeille suivis dans `npm run tauri dev` ; l'Espace disque après un nouveau scan rapide (l'invite UAC demande l'utilisateur).
