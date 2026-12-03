# ADR 0001 : pile technique

- Statut : **accepté** le 3 décembre 2026
- Contexte : `docs/PLAN.md` § 5, `docs/BENCHMARK.md`

## Contexte

Clean doit parcourir un disque entier le plus vite possible (lecture directe de la MFT de NTFS, parcours parallèle sinon), déplacer des fichiers vers la corbeille sans jamais traverser une jonction, lancer des commandes d'outils (`pnpm`, `docker`), et afficher une interface au niveau des autres applis perso (socle shadcn). Windows 11 seulement.

## Options

| Critère | Tauri 2 + Rust | C# / .NET (WinUI 3) | Rust + Slint ou egui | Electron | Appli web installable |
| --- | --- | --- | --- | --- | --- |
| Vitesse du scan | Excellente (Rust natif, `rayon`, API Windows directes) | Bonne (le parcours C# du benchmark : 3,1 millions de fichiers en 60 s) | Excellente | Node : moyenne | **Impossible** : pas d'accès au disque entier ni à la MFT |
| Interface et socle shadcn | Le socle tel quel (WebView2) | À refaire en XAML | À refaire | Le socle tel quel | Le socle tel quel |
| Poids de l'installateur | 5 à 10 Mo | 50 Mo et plus avec le runtime | Quelques Mo | 80 Mo et plus | Aucun |
| Accessibilité | La meilleure (UIA par WebView2, ARIA) | Bonne | AccessKit, partielle | Bonne | Bonne |
| Sûreté mémoire | Rust | Gérée | Rust | Gérée | Gérée |

## Décision

**Tauri 2**, cœur en **Rust**, interface en **Vite + TypeScript sans framework** :

- `crates/clean-core` est une bibliothèque Rust indépendante de Tauri (testable seule, réutilisée par `clean-cli`) ;
- `src-tauri` ne fait que la colle : commandes, événements de progression ;
- l'interface reprend le socle commun et les composants de la maquette ; la carte de l'espace est dessinée en `canvas`.

## Conséquences

- Horizon avait quitté Tauri pour une appli web installable (son ADR 0004) ; ici ce n'est pas possible, d'où le retour à Tauri.
- Dépendance à WebView2 (présent sur Windows 11).
- Deux langages (Rust, TypeScript) ; la frontière est un petit ensemble de commandes sérialisées, et l'interface ne reçoit jamais l'arbre entier.
- Installateur non signé au départ : SmartScreen avertira au premier lancement.
