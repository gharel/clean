# 032 : entrées de démarrage orphelines

- Statut : proposée le 8 décembre 2026
- Étape : 4 (docs/PLAN.md § 6)
- Contexte : spec 011 (programmes au démarrage), ADR 0007 (agir sur le système), ADR 0013 (retirer une entrée orpheline)

## Contexte

Un programme désinstallé laisse souvent son entrée de démarrage. Clean la montre déjà avec « Ne lance plus rien : le programme n'existe plus » et propose de la désactiver. Vous demandez de pouvoir la retirer, par Clean ou à la main avec la commande affichée. L'ADR 0013 fixe les deux conditions : cible absente lors d'une lecture fraîche, retrait qui se défait.

## Critères d'acceptation

- [ ] Une entrée dont la cible est absente porte le badge « Programme introuvable » et, dans sa ligne, « Retirer l'entrée… » (ou « Voir la commande » quand Clean ne peut pas la retirer lui-même, ADR 0013).
- [ ] « Retirer l'entrée… » ouvre un aperçu : source (`HKCU\…\Run`, dossier Démarrage…), nom, commande complète, chemin introuvable, et la phrase « Clean garde de quoi la remettre ». Un seul bouton principal : « Retirer l'entrée ».
- [ ] Au clic, le cœur relit l'entrée et la cible. Si l'entrée a changé ou si la cible est revenue, rien n'est retiré et l'écran dit pourquoi (« Le programme est de nouveau là : l'entrée est gardée. »).
- [ ] Valeur `HKCU\…\Run` ou `RunOnce` : la valeur et sa valeur `StartupApproved` sont retirées ; le journal note nom, type et données d'avant. Raccourci du dossier Démarrage de l'utilisateur : à la corbeille.
- [ ] « Remettre l'entrée », dans le journal et dans l'écran tant que la session dure, réécrit la valeur à l'identique (type compris) ; refusé si une valeur du même nom existe déjà.
- [ ] Le bloc « Commande pour le faire à la main » montre, avec un bouton « Copier » : pour une valeur de registre, `reg export "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" "%USERPROFILE%\Desktop\demarrage-Nom.reg" /y` puis `reg delete "…\Run" /v "Nom" /f` ; pour une tâche, `schtasks /Query /TN "…" /XML` vers un fichier puis `schtasks /Delete /TN "…" /F`. Les noms sont échappés pour l'invite de commandes.
- [ ] Sources de la machine (`HKLM`, dossier Démarrage commun) et tâches planifiées : commande seulement, avec « dans un terminal administrateur » pour `HKLM`.
- [ ] Cible jamais dite introuvable : disque amovible, lecteur réseau ou UNC, lettre de lecteur absente, dossier de OneDrive, Google Drive ou Dropbox, hôte de Windows au script inconnu (test unitaire par cas).
- [ ] `clean demarrage` marque les orphelines (`"introuvable": true` en JSON) ; la ligne de commande ne retire rien.
- [ ] Faux cœur : scénario `demarrage-orphelines` (une valeur HKCU, un raccourci, une valeur HKLM, une tâche, une cible sur clé USB débranchée) ; Playwright vérifie l'aperçu, le refus quand la cible revient, la commande copiée.

## Garde-fous

- Jamais de retrait d'une entrée dont la cible existe (test : cible créée entre l'aperçu et le clic).
- Jamais d'écriture hors de la valeur visée : le test lit la clé `Run` factice avant et après, seule la valeur visée manque.
- Jamais d'aide élevée qui écrit (test qui lit les sources, comme pour l'ADR 0007).
- La fenêtre n'envoie qu'un identifiant d'entrée ; le cœur retrouve source, nom et chemin lui-même.

## Vérification

- Cœur : `orpheline()` (cible absente, cas jamais absents), relecture fraîche, commande manuelle échappée (noms avec espaces, `&`, `%`, guillemets).
- Intégration continue (`CLEAN_ESSAI_DEMARRAGE=1`) : valeur factice `HKCU\…\Run\CleanEssaiOrpheline` vers un chemin absent, retirée puis remise ; type `REG_EXPAND_SZ` conservé.
- À la main avec l'utilisateur : une vraie entrée orpheline de ce PC, retirée puis remise.

## Hors périmètre

- Retrait par Clean des entrées de la machine et des tâches planifiées (droits administrateur).
- Services Windows et pilotes orphelins.
- Restes de programmes dans le registre hors démarrage.

## Notes de livraison

(à remplir)
