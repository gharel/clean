# 024 : mise à jour de Clean par GitHub

- Statut : codée le 5 décembre 2026, à votre demande (vérification proposée au premier lancement, installation dans Clean).
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : ADR 0012 (mise à jour de Clean par GitHub), ADR 0006, spec 004 (flux de version), spec 007 (Réglages).

## Contexte

« Prévois un système de mise à jour automatique via GitHub : quand on ouvre l'appli, il vérifie et propose de mettre à jour. » Choix faits avec vous : la vérification est demandée au premier lancement ; après votre accord, Clean installe lui-même la nouvelle version.

## Critères d'acceptation

### Accord

- [x] Au premier lancement (réglage jamais répondu), un dialogue demande : « Vérifier les mises à jour de Clean à chaque ouverture ? ». Il dit ce qui part (une demande à GitHub, aucune donnée) et propose « Vérifier à chaque ouverture » ou « Ne pas vérifier ». Fermé sans réponse, il revient à l'ouverture suivante.
- [x] Réglages, carte « Mises à jour de Clean » : l'interrupteur, « Vérifier maintenant » et le résultat de la dernière vérification.
- [x] Sans accord, rien ne part à l'ouverture : le cœur le revérifie (la commande d'ouverture rend « rien » sans contacter GitHub).

### Proposition

- [x] Une version plus récente trouvée : un bandeau en tête de l'écran, qui ne bloque rien, donne la version, ses nouveautés (repliées) et deux boutons : « Mettre à jour et relancer », « Plus tard ».
- [x] Une vérification à l'ouverture qui échoue (pas d'Internet) ne montre rien ; « Vérifier maintenant » dit l'erreur.
- [x] Pendant le téléchargement : une barre et le pourcentage. Puis l'installateur s'ouvre en mode passif et Clean se relance.
- [x] Version portable : « Ouvrir la page de la version » au lieu d'installer.

### Publication

- [x] Le flux de version signe l'installateur (clé de mise à jour en secret GitHub), écrit `latest.json` (version, nouveautés du CHANGELOG, date, adresse et signature de l'installateur) et le joint à la Release.
- [x] Le contrôle de publication refuse une autre adresse que celle de l'ADR 0012, et toute bibliothèque réseau qui ne viendrait pas du greffon.

## Garde-fous

| Ne doit jamais arriver | Test |
|---|---|
| Une vérification sans votre accord | Test du service : `verifier_a_l_ouverture` sans accord ne contacte rien ; Playwright : aucune vérification à l'ouverture tant que le réglage n'est pas « oui » |
| Une adresse ou un fichier choisi par la fenêtre | Les commandes ne prennent aucun paramètre de chemin (test de garde existant) ; aucune permission du greffon dans `capabilities/` |
| Un installateur non signé ou d'une autre clé | Vérification de la signature par le greffon (clé publique dans `tauri.conf.json`) |
| Une autre adresse, une autre bibliothèque réseau | `scripts/verifier-publication.mjs reseau` |

## Vérification

- Cœur : réglage lu et écrit, ancien fichier sans le champ, accord exigé à l'ouverture.
- Faux cœur et Playwright : question du premier lancement, bandeau, téléchargement simulé, version portable, Réglages, axe.
- Flux de version : `latest.json` écrit et joint.
- À la main, une fois la 0.6.0 publiée : passer de la 0.6.0 à la suivante.

## Hors périmètre

- Mise à jour silencieuse sans votre clic.
- Canal « bêta ».
- Signature de code Windows (certificat payant).
