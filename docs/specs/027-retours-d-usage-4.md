# 027 : retours d'usage n° 4 (journal lisible, carte en couleurs, Bilan en colonnes)

- Statut : codée le 6 décembre 2026, à votre demande, après un usage réel de la version 0.7.0.
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 005 (Espace disque), spec 013 (journal), spec 014 (Bilan), spec 026 (retours d'usage n° 3).

## Contexte

Vos retours :

1. L'historique du journal est écrasé : le long détail d'une mise à jour en échec occupe la colonne « Résultat », repousse « Quoi » et fait sortir le tableau à droite.
2. La carte de l'Espace disque est grise au premier niveau (Users, Program Files, Windows…) : des couleurs selon la famille (IA, développement, jeux…) aideraient à lire où part la place.
3. Au Bilan, une carte courte laisse un trou sous elle : disposer les cartes en colonnes plutôt qu'en lignes.

## Décisions

- **Journal** : la colonne « Résultat » ne porte qu'un mot ou une taille, sur une ligne (« 11,5 Go », « Désinstallé », « Désactivé », « Réactivé », « Fermés », « Mis à jour », « Au redémarrage », « Fait », « Échec »). Le détail, la note de compactage et les fichiers laissés passent sous le nom, dans « Quoi », qui prend la place restante et revient à la ligne.
- **Familles sur la carte** : le cœur calcule, pour chaque élément affiché et pour ses sous-éléments, la place de chaque famille. Deux sources, sans ouvrir aucun fichier :
  - les emplacements de la dernière mesure du catalogue (ils l'emportent) ;
  - des noms connus : dossiers à toute profondeur (`node_modules`, `.git`, `.cargo`, `.ollama`, `huggingface`, `steamapps`, `OneDrive`…), éléments de Windows à la racine du volume (`Windows`, `pagefile.sys`, `hiberfil.sys`…) et extensions de modèles d'IA ou de disques virtuels (`.gguf`, `.safetensors`, `.vhdx`…).
  Les noms connus sont cherchés une fois par analyse (on ne descend pas dans un dossier reconnu) ; la répartition d'un niveau n'additionne que les nœuds classés les plus hauts, sans double compte. Aucune agrégation n'est gardée pour tout l'arbre (budget mémoire de la spec 005).
- **Dessin** : chaque case est découpée en tranches proportionnelles, une teinte par famille, le reste en gris. Une légende sous la carte nomme les familles du niveau avec leur taille ; la bulle et la liste les disent en mots (« dont IA 39,1 Go, Développement 3,0 Go ») : la couleur n'est jamais seule porteuse d'information.
- **Bilan** : colonnes CSS (`columns`), au plus trois de 320 px au moins ; une carte n'est jamais coupée entre deux colonnes. L'ordre de lecture et de tabulation descend la première colonne, puis la suivante.

## Critères d'acceptation

### Journal

- [x] Un long détail reste sous le nom, dans « Quoi » ; « Résultat » tient sur une ligne et reste visible, de 320 à 1440 px.
- [x] Chaque action a son mot court ; une mise à jour dont le détail dit « échec » affiche « Échec ».

### Espace disque

- [x] `ElementDisque` et `SousElement` portent `parts` (famille, taille), triées de la plus grosse à la plus petite ; leur somme ne dépasse jamais la taille de l'élément.
- [x] Un niveau situé dans un dossier classé est entièrement de cette famille.
- [x] La carte montre les familles en tranches ; la légende, la bulle et la liste les nomment avec leur taille.
- [x] Les noms connus ne changent rien sur le disque (lecture de l'arbre déjà en mémoire).

### Bilan

- [x] Les cartes se rangent en colonnes sans trou sous une carte courte ; une seule colonne à 320 px.

## Tests

- `src-tauri/tests/service.rs` : `familles_par_nom`, et la répartition de `AppData` dans `tout_le_disque_niveau_par_niveau`.
- `tests-ui/fenetre.spec.ts` : légende de la carte, mots courts du journal, colonnes du Bilan.
