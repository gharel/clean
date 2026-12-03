# Specs

Une fonctionnalité = une spec courte, validée par l'utilisateur avant les tests et le code. Nom : `NNN-nom-court.md` (`001-ce-qui-se-vide.md`, `002-tout-le-disque.md`…), une étape du plan par spec ou moins.

## Modèle

```markdown
# NNN : titre

- Statut : proposée | validée | en cours | livrée (date)
- Étape : N (docs/PLAN.md § 6)

## Contexte

Pourquoi, pour qui, en deux ou trois phrases.

## Critères d'acceptation

- [ ] Vérifiable par un test ou une manipulation décrite (entrée, action, résultat attendu).
- [ ] …

## Garde-fous

Ce qui ne doit jamais arriver (suppression hors corbeille, jonction traversée, dossier de synchronisation touché) et le test qui le prouve.

## Vérification

Tests automatiques (cœur, catalogue, dossier piégé, bancs de vitesse) et vérifications manuelles (vrai cycle corbeille, UAC, lecteur d'écran).

## Hors périmètre

Ce qui n'est volontairement pas fait ici.

## Notes de livraison

Choix faits en route, mesures (temps, mémoire), ce qui n'a pas pu être vérifié.
```
