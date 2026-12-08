# 037 : conseils pour les ports en écoute

- Statut : codée le 8 décembre 2026 (version 0.11.0)
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 034 (écran Sécurité), ADR 0015 (lecture seule)

## Contexte

La carte « Ports en écoute » liste les programmes qui écoutent le réseau, sans dire si c'est normal ni quoi faire. Vous voulez des conseils : port normal ou pas, désinstaller, arrêter le programme.

## Critères d'acceptation

- [ ] Chaque écoute porte un avis : **Normal** (composant de Windows), **Attendu** (programme connu, ou écoute limitée à ce PC) ou **À vérifier** (programme inconnu ouvert au réseau, serveur de développement ouvert au réseau, port sensible ouvert au réseau : bureau à distance 3389, Docker 2375, VNC 5900, bases de données, SSH, WinRM).
- [ ] Chaque avis dit en une phrase ce qu'est le port ou le programme, puis ce qu'il faut faire, d'après `catalogue/securite/ports.toml` (ports connus et programmes connus du grand public).
- [ ] Services de Windows : le nom des services hébergés (lu sans droits) et un bouton vers la console Services.
- [ ] Programme hors système : son éditeur (signature), « Voir dans Programmes » s'il correspond à un programme installé, « Voir dans Démarrage » s'il se lance à l'ouverture de session, et l'ouverture de son dossier.
- [ ] Arrêter le programme : Clean ne le fait jamais (pas de fermeture forcée) ; l'avis dit comment faire dans le Gestionnaire des tâches (Détails, Fin de tâche) et l'ouvre à un clic.
- [ ] Serveur de développement ouvert au réseau : le conseil de le relancer sur `127.0.0.1`.
- [ ] Les écoutes « À vérifier » viennent en tête, puis « Attendu », puis « Normal » (repliées sous « Autres écoutes »).

## Garde-fous

- Lecture seule : le script reste constant (test des verbes interdits) ; aucun port fermé, aucun programme arrêté, aucune règle du pare-feu changée.
- Le catalogue ne cite que des logiciels connus du grand public ; jamais d'avis « dangereux » affirmé : « À vérifier » seulement.

## Vérification

- Cœur : avis par cas (Windows, local, développement ouvert, port sensible, programme connu, inconnu), lecture du catalogue, services réunis par processus.
- Interface (faux cœur `?scenario=securite`) : badges, conseils, boutons, ordre, axe-core.

## Hors périmètre

- Les règles du pare-feu par port (lecture lente) ; fermer un port ; arrêter un service.

## Notes de livraison

- Catalogue `catalogue/securite/ports.toml` : ports de Windows (normaux quand le système écoute), ports sensibles (accès à distance, bases de données, Docker, Ollama : « À vérifier » s'ils sont ouverts au réseau, avec un conseil) et programmes connus du grand public ou de développement.
- Cœur : `ports.rs` lit aussi les services hébergés par chaque processus (`Win32_Service`, script constant en lecture seule) et donne un `Avis` (verdict, titre, explication, conseils) ; jamais « dangereux », toujours « À vérifier ». `outils.rs` : « Services » (`services.msc`) rejoint la liste fermée.
- Service : chaque écoute porte son avis, l'éditeur de l'exécutable, le programme installé qui le contient et l'entrée de démarrage qui le lance ; tri « À vérifier », « Attendu », « Normal ».
- Interface : badge du verdict, explication, conseils (désinstaller depuis Programmes, Gestionnaire des tâches pour l'arrêter tout de suite : Clean ne ferme jamais un programme de force), boutons « Voir dans Programmes », « Voir dans Démarrage », « Ouvrir les Services », écoutes normales repliées.
- Vérifié : tests du catalogue et des avis, lecture réelle des ports avec les services sur ce PC, Playwright.
- Reste avec l'utilisateur : les avis relus sur les vrais ports de ce PC.
