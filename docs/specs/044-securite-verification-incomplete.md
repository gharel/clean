# 044 : « Tout vérifier » dit ce qu'il n'a pas vérifié

- Statut : codée le 24 décembre 2026 (version 0.18.2), correction demandée par l'utilisateur
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : specs 034 et 039 (Sécurité), 040 (« Tout analyser »), 043

## Contexte

« Tout vérifier » pouvait conclure « Rien à signaler » alors que la recherche des secrets ou la lecture des ports avait échoué ou avait été arrêtée.

## Critères d'acceptation

- [x] Échec ou arrêt : « Vérification incomplète » (ou « À regarder » s'il y a déjà quelque chose), avec ce qui manque. Une partie en échec ne donne pas de compte.
- [x] Les tuiles ne sont jamais vertes après un échec ou un arrêt ; pas de « Aucun secret en clair » après un arrêt.
- [x] Fichiers non lus annoncés : trop gros, en ligne seulement, refusés par Windows (`illisibles`, compté par le cœur). Les binaires restent dans le détail de la carte.
- [x] Exclusions de Defender non lues : annoncées, et le titre devient « Rien à signaler pour les secrets et les ports ». Lues, les exclusions larges comptent. L'invite de Windows n'est jamais ouverte par « Tout vérifier ».
- [x] Recherche arrêtée pendant le parcours des dossiers : rendue comme interrompue.
- [x] « Tout analyser » compte ces échecs.

## Vérification

- Playwright : `tests-ui/retours-ux.spec.ts` (scénarios `securite-echec`, `ports-echec`, `secrets-lents`). Rust : `crates/clean-core/tests/secrets_bac.rs`.
