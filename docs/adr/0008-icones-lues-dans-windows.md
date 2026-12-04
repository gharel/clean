# ADR 0008 : icônes des programmes lues dans Windows

- Statut : **accepté** le 4 décembre 2026 (spec 018), **amendé** le même jour : retiré un temps au profit des icônes de catégorie (spec 019), puis rétabli à la demande de l'utilisateur (« si tu peux lire les vrais icônes Windows des logiciels, je préfère »). L'icône de catégorie remplace l'initiale quand Windows ne donne pas d'icône.
- Contexte : ADR 0006 (Clean n'envoie rien), ADR 0007 (la fenêtre n'envoie que des identifiants)

## Contexte

La spec 018 montre l'icône de chaque programme. Windows ne la donne pas toute faite : il faut la lire dans un fichier (exécutable, bibliothèque, fichier `.ico`) ou la demander pour un paquet du Store, puis la rendre à la fenêtre sous une forme qu'un navigateur affiche. Trois questions : quel appel de Windows, quels fichiers on accepte d'ouvrir, et sous quelle forme l'icône voyage.

## Décision

| Question | Décision | Écarté |
|---|---|---|
| Appel | `SHDefExtractIconW` : l'extraction par défaut, qui lit les ressources du fichier sans lancer de code de l'éditeur ; seule la réponse `S_OK` est acceptée. Pixels lus par `GetIconInfo`, `GetObjectW` et `GetDIBits` (32 bits, de haut en bas) ; une icône ancienne sans alpha prend sa transparence du masque | `SHGetFileInfoW` et `IExtractIcon` : ils chargent les gestionnaires d'icônes installés (code tiers dans le processus de Clean) |
| Appli du Store | Le logo demandé à Windows : `AppListEntry.DisplayInfo().GetLogo(taille)` du paquet trouvé par son nom complet, 256 Ko au plus, gardé seulement si c'est un PNG | Chercher soi-même le fichier dans le dossier du paquet (variantes `scale-*`, `targetsize-*`, thèmes : fragile) |
| Fichiers | Forme `X:\…` exacte, sans `..`, flux NTFS, point ni espace final ; extension `.exe`, `.dll` ou `.ico` (1 Mo au plus) ; disque fixe (`GetDriveTypeW`) ; aucun lien ni jonction sur le chemin. Pas l'icône d'un désinstallateur (`unins000.exe`, `uninstall*`) | Chemins réseau (`\\serveur\…`, `\\?\…`) et disques amovibles : une icône ne justifie ni une connexion ni le réveil d'un disque ; raccourcis `.lnk` et autres types |
| Qui choisit le fichier | Le cœur, d'après sa dernière liste (programmes, démarrage, winget) ; la fenêtre n'envoie que des clés opaques, 64 au plus par appel | Un chemin envoyé par la fenêtre |
| Forme | PNG de 64 px écrit par la crate `png` 0.17 (déjà présente dans l'arbre des dépendances de Tauri), envoyé en `data:` URL | Un encodeur maison (moins sûr qu'une crate éprouvée pour un gain nul) ; la crate `image` (bien plus lourde) ; un fichier temporaire par icône |
| Durée de vie | En mémoire pour la session : dans le cœur par (source, date du fichier), une mise à jour du programme change donc son icône ; dans la fenêtre par clé | Un cache sur disque |

Les appels non sûrs restent dans `clean-core/src/win/` (`icone.rs`, et `paquets.rs` pour le logo), chaque bloc avec son commentaire `// SÛRETÉ :`. L'icône (`DestroyIcon`) et ses deux bitmaps (`DeleteObject`) sont libérés dans la même fonction ; un test compte les objets GDI avant et après cent extractions.

## Conséquences

- Les listes gagnent un visage sans connexion ni code tiers ; une icône manquante, illisible ou pas encore arrivée laisse l'icône de la catégorie du programme (spec 019), jamais une initiale.
- Un PNG de 64 px pèse quelques kilo-octets : 200 programmes tiennent en quelques centaines de kilo-octets, demandés à l'approche de l'écran, par lots de 64, après la liste.
- La crate `png` devient une dépendance directe de `clean-core` ; les fonctionnalités `Win32_Graphics_Gdi`, `ApplicationModel_Core` et `Storage_Streams` de la crate `windows` sont ajoutées.
