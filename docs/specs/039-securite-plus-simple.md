# 039 : Sécurité plus simple à lire et à trier

- Statut : codée le 9 décembre 2026 (version 0.12.0)
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 034 (écran Sécurité), spec 037 (conseils des ports), spec 038 (barre de sélection commune), ADR 0015 (lecture seule)

## Contexte

L'écran Sécurité a trois cartes et trois boutons à lancer un par un, sans résumé ; chaque ligne déplie tout (raisons, conseil, commande) ; il n'y a ni filtre, ni moyen de copier plusieurs commandes d'un coup, ni de taire ce que vous savez attendu.

## Critères d'acceptation

- [ ] Résumé en tête : trois tuiles (secrets à protéger, exclusions larges, écoutes à vérifier), chacune un lien vers sa carte ; « Pas encore lu » tant que la lecture n'est pas faite.
- [ ] « Tout vérifier » lance la recherche des secrets et la liste des ports, suivies dans « Activités ». Les exclusions de Defender restent à part (invite de Windows).
- [ ] Lignes courtes : nom, badge, fichier ou port ; « Que faire » déplie les raisons, le conseil et la commande. « Tout déplier » et « Tout replier » par carte.
- [ ] Filtres en pastilles avec leur compte : secrets (« À protéger », « À surveiller », « Attendu ») et ports (« À vérifier », « Attendu », « Normal ») ; l'interrupteur « Masquer ce qui est normal » (ports normaux et secrets attendus), retenu.
- [ ] Secrets et exclusions ont des cases et la barre de sélection commune ; exclusions larges et à chemin absent cochées d'office, secrets « À protéger » aussi. « Copier les commandes cochées » copie un seul script PowerShell commenté ; Clean ne le lance jamais.
- [ ] « Ne plus signaler » sur un secret « À surveiller » ou « Attendu » et sur un programme hors système qui écoute ; retenu dans la mémoire de la fenêtre ; la section « Signalements masqués (N) » les liste avec « Signaler de nouveau ». Un secret « À protéger » ne se masque pas.
- [ ] Ports : une ligne par programme, avec tous ses ports ; le verdict le plus fort de ses écoutes.

## Garde-fous

- Toujours en lecture seule : aucune commande lancée, aucun réglage changé ; le cœur n'est pas modifié.
- Un signalement masqué n'est jamais effacé : il reste listé dans « Signalements masqués ».

## Vérification

- Playwright (faux cœur `?scenario=securite`) : tuiles, « Tout vérifier », filtres et comptes, « Que faire », cases et script copié, « Ne plus signaler » puis « Signaler de nouveau », regroupement des ports, axe-core, 320 et 1440 px, aucune `dialog`.

## Hors périmètre

- Masquer au Bilan : il compte toujours tout ce que le cœur a lu.

## Notes de livraison

- Tuiles en tête (`#tuiles-securite`), « Tout vérifier » (secrets et ports en parallèle, une activité à deux étapes), interrupteur « Masquer ce qui est normal » (`clean:securite-masquer-normal`, allumé d'office).
- Lignes courtes : raisons, conseil et commande sous « Que faire » ; « Tout déplier » et « Tout replier » pour les secrets et les ports.
- Cases et barre commune pour les secrets ayant une commande (« À protéger » cochés d'office) et les exclusions (larges et à chemin absent cochées d'office) ; « Copier les commandes cochées » copie un script PowerShell commenté, jamais lancé.
- « Ne plus signaler » : `clean:securite-masques` (mémoire de la fenêtre, pas `reglages.json`) ; carte « Signalements masqués (N) » avec « Signaler de nouveau ». Le Bilan compte toujours tout.
- Ports réunis par exécutable (par programme et sorte de port pour le système), verdict le plus fort, conseils réunis.
- Vérifié : Playwright (faux cœur `?scenario=securite`, une deuxième écoute du même programme ajoutée), axe-core, 320 et 1440 px. Rien de changé dans le cœur.
- Reste avec l'utilisateur : « Tout vérifier » et les signalements masqués relus sur ce PC.
