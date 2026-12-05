# 0012 : mise à jour de Clean par GitHub, avec votre accord

- Statut : acceptée le 5 décembre 2026, à votre demande
- Contexte : ADR 0006 (Clean n'envoie rien), ADR 0007 (la fenêtre n'envoie que des identifiants), spec 004 (flux de version), spec 024

## Contexte

Vous voulez que Clean vérifie à l'ouverture s'il existe une nouvelle version et propose de l'installer. Jusqu'ici, Clean ne contenait aucun code réseau (ADR 0006), et le contrôle de publication refusait toute bibliothèque réseau, dont le greffon de mise à jour de Tauri.

## Décision

1. **Votre accord d'abord.** Au premier lancement, Clean demande s'il doit vérifier ses mises à jour à chaque ouverture. Rien ne part avant votre réponse ; la réponse se change dans les Réglages, qui ont aussi « Vérifier maintenant ».
2. **Une seule adresse.** Le greffon officiel `tauri-plugin-updater` lit `https://github.com/gharel/clean/releases/latest/download/latest.json`, le manifeste joint à la dernière Release publiée (jamais un brouillon). La requête ne contient aucune donnée de Clean : ni mesure, ni nom de fichier, ni identifiant. GitHub voit l'adresse IP, comme pour toute page web.
3. **Installation signée.** Le manifeste donne l'installateur de la version et sa signature de mise à jour (clé gratuite de Tauri, distincte d'une signature de code). Clean refuse un fichier dont la signature ne correspond pas à la clé publique livrée dans l'application. La clé privée n'est que dans un secret GitHub (`TAURI_SIGNING_PRIVATE_KEY`) et dans une sauvegarde gardée par vous.
4. **Au clic seulement.** Clean montre la version et ses nouveautés ; il ne télécharge et n'installe qu'après « Mettre à jour et relancer ». L'installateur tourne en mode passif, pour votre compte, sans droits administrateur.
5. **La fenêtre n'envoie rien.** Le greffon n'est appelé que par le cœur ; la fenêtre n'a aucune permission du greffon et ne peut ni choisir une adresse ni un fichier. Elle demande « vérifier » et « installer la version vérifiée ».
6. **Version portable** : elle n'est pas installée, Clean ouvre la page de la version dans le navigateur au lieu d'installer.
7. Le contrôle de publication accepte la bibliothèque réseau seulement comme dépendance du greffon de mise à jour, et vérifie que l'adresse configurée est exactement celle du point 2.

## Conséquences

- La promesse devient : « Clean n'envoie aucune donnée. Si vous l'avez accepté, il demande à GitHub, à l'ouverture, s'il existe une nouvelle version de Clean. » README, page de présentation, Réglages et PLAN le disent.
- Perdre la clé privée empêche de publier une mise à jour installable : il faudrait une nouvelle clé, et donc une installation à la main une fois.
- Les versions 0.5.0 et antérieures n'ont pas ce système : la première mise à jour automatique sera depuis la 0.6.0.
- Les mises à jour des autres logiciels restent à winget, au clic (ADR 0006).
