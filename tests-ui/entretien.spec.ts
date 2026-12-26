// Entretien du PC (specs 010 à 014), avec le faux cœur (src/api-simulee-entretien.ts) : bilan,
// programmes, démarrage, mises à jour, pilotes. Rien n'est cherché sur le réseau sans clic, la
// fenêtre n'envoie que des identifiants, et chaque écran reste accessible à toutes les largeurs.
import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";

const erreursConsole = (page: Page) => {
  const erreurs: string[] = [];
  page.on("console", (m) => {
    if (m.type() === "error") erreurs.push(m.text());
  });
  page.on("pageerror", (e) => erreurs.push(e.message));
  return erreurs;
};

const appels = (page: Page) =>
  page.evaluate(() => (window as unknown as { __appels: { commande: string; args: unknown }[] }).__appels);

const commandes = async (page: Page) => (await appels(page)).map((a) => a.commande);

const deborde = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);

async function axe(page: Page, zone?: string) {
  // Les transitions finies : axe lirait sinon une couleur intermédiaire.
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((a) => a instanceof CSSTransition)
        .map((a) => a.finished.catch(() => undefined)),
    ),
  );
  const constructeur = new AxeBuilder({ page });
  if (zone) constructeur.include(zone);
  const r = await constructeur.analyze();
  return r.violations.map((v) => `${v.id} : ${v.nodes.map((n) => n.target).join(" | ")}`);
}

test.describe("Bilan (spec 014)", () => {
  test("à l’ouverture : mesures locales, aucune recherche réseau", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/");
    await expect(page.locator("#ecran-bilan")).toBeVisible();
    await expect(page.getByRole("heading", { level: 1, name: "Bilan" })).toBeVisible();
    await expect(page.locator("#bilan-maj")).toHaveText("Pas encore cherchées.");
    await expect(page.locator("#bilan-programmes")).toHaveText("19 programmes installés, dont 2 anciennes versions à côté d’une plus récente et 1 pas utilisé depuis 6 mois.");
    await expect(page.locator("#bilan-demarrage")).toHaveText(
      "8 programmes se lancent à l’ouverture de session, dont 3 désactivables.",
    );
    await expect(page.locator("#bilan-disques")).toContainText("C:");
    await expect(page.locator("#bilan-disques")).toContainText("Windows ne signale aucun problème");
    await expect(page.locator("#bilan-vider")).toContainText("peuvent partir");
    // Ni note globale ni pourcentage de « santé ».
    await expect(page.locator("#ecran-bilan")).not.toContainText(/santé|score|\/ ?100/i);
    const liste = await commandes(page);
    expect(liste).not.toContain("chercher_logiciels");
    expect(liste).not.toContain("chercher_pilotes");
    expect(erreurs).toEqual([]);
  });

  test("« Préparer le nettoyage » coche les « Se recrée seul », sans rien retirer", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#bilan-vider")).toContainText("peuvent partir");
    await page.getByRole("button", { name: "Préparer le nettoyage" }).click();
    await expect(page.locator("#ecran-vider")).toBeVisible();
    await expect(page.locator("#barre-action")).toBeVisible();
    expect(await commandes(page)).not.toContain("executer");
  });

  test("un disque signalé par Windows : alerte et page Stockage", async ({ page }) => {
    await page.goto("/?scenario=disque-alerte");
    const disques = page.locator("#bilan-disques");
    await expect(disques).toContainText("Sauvegardez vos fichiers dès maintenant");
    await disques.getByRole("button", { name: "Ouvrir la page Stockage de Windows" }).click();
    expect((await appels(page)).find((a) => a.commande === "ouvrir_outil")?.args).toEqual({ outil: "stockage" });
  });

  test("état illisible : dit tel quel, sans inventer", async ({ page }) => {
    await page.goto("/?scenario=sante-illisible");
    await expect(page.locator("#bilan-disques")).toContainText("État non communiqué par Windows.");
  });

  test("« Chercher les mises à jour » du bilan : logiciels et pilotes, puis le résumé", async ({ page }) => {
    await page.goto("/");
    await page.getByRole("button", { name: "Chercher les mises à jour" }).click();
    await expect(page.locator("#bilan-maj")).toContainText("6 logiciels à mettre à jour", { timeout: 10_000 });
    await expect(page.locator("#bilan-maj")).toContainText("3 pilotes proposés par Windows Update");
    await page.locator("#bilan-maj").getByRole("link", { name: "Ouvrir Mises à jour" }).click();
    await expect(page.locator("#ecran-maj")).toBeVisible();
    await expect(page.locator("#liste-logiciels .logiciel")).toHaveCount(6);
  });

  test("« Pratiques refusées » : lien vers la section des Réglages", async ({ page }) => {
    await page.goto("/");
    await page.getByRole("link", { name: "Pratiques refusées par Clean, et pourquoi" }).click();
    await expect(page.locator("#ecran-reglages")).toBeVisible();
    await expect(page.locator("#ne-fait-pas")).toBeFocused();
    await expect(page.locator("#ne-fait-pas")).toContainText("Nettoyer le registre");
    await expect(page.locator("#ne-fait-pas")).toContainText("Pilotes de sources tierces");
  });
});

test.describe("Navigation", () => {
  test("fenêtre étroite : cinq onglets, les autres écrans sous « Plus »", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 800 });
    await page.goto("/");
    const onglets = page.locator(".onglets-bas");
    await expect(onglets.locator("a, button")).toHaveCount(5);
    await onglets.getByRole("button", { name: "Plus" }).click();
    const plus = page.locator("#dlg-plus");
    await expect(plus).toBeVisible();
    await plus.getByRole("link", { name: "Démarrage" }).click();
    await expect(plus).toBeHidden();
    await expect(page.locator("#ecran-demarrage")).toBeVisible();
    await expect(page.locator("#bouton-plus")).toHaveAttribute("aria-current", "page");
    await onglets.getByRole("link", { name: "Bilan" }).click();
    await expect(page.locator("#bouton-plus")).not.toHaveAttribute("aria-current", "page");
    // Échap ferme le menu « Plus ».
    await onglets.getByRole("button", { name: "Plus" }).click();
    await expect(plus).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(plus).toBeHidden();
  });

  test("barre latérale : un lien par écran, l’écran courant marqué", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/#programmes");
    const nav = page.locator(".laterale .nav");
    await expect(nav.locator("a")).toHaveCount(12);
    await expect(nav.getByRole("link", { name: "Programmes" })).toHaveAttribute("aria-current", "page");
    await nav.getByRole("link", { name: "Mises à jour" }).click();
    await expect(page.locator("#ecran-maj")).toBeVisible();
    await expect(page).toHaveURL(/#maj$/);
  });
});

test.describe("Anciennes versions (spec 021)", () => {
  test("une carte en tête : la version récente, le niveau, le conseil et le bouton, hors du filtre de recherche", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#programmes");
    const carte = page.locator("#carte-anciennes");
    await expect(carte).toBeVisible();
    await expect(carte.getByRole("heading", { name: "Anciennes versions" })).toBeVisible();
    const lignes = carte.locator(".programme");
    await expect(lignes).toHaveCount(2);
    // La plus grosse d'abord, la somme seulement une fois chaque taille mesurée.
    await expect(lignes.first().locator(".programme__nom")).toHaveText("Atelier Photo Exemple 2026");
    await expect(page.locator("#resume-anciennes")).toHaveText(
      /^2 programmes installés à côté d’une version plus récente du même programme, \d+,\d\u00a0Go en tout\. Chacune se désinstalle par l’assistant de son éditeur\.$/,
    );
    await expect(lignes.first()).toContainText("Remplacée");
    await expect(lignes.first().locator(".programme__conseil")).toContainText("Plus récente, déjà installée\u00a0: Atelier Photo Exemple 2027 28.0.");
    await expect(lignes.nth(1)).toContainText("À vérifier");
    await expect(lignes.nth(1).locator(".programme__conseil")).toContainText("GIMP 3.0.4");
    await expect(lignes.first().getByRole("button", { name: "Désinstaller Atelier Photo Exemple 2026" })).toBeVisible();
    // Dans la liste complète, un badge ; la version récente n'en a pas.
    const liste = page.locator("#liste-programmes");
    await expect(liste.getByText("Ancienne version", { exact: true })).toHaveCount(2);
    await expect(liste.locator('[data-id="hklm:Atelier Photo 2027"]')).not.toContainText("Ancienne version");
    // La recherche filtre la liste, jamais la carte.
    await page.getByLabel("Chercher un programme").fill("videolan");
    await expect(lignes).toHaveCount(2);
    expect(erreurs).toEqual([]);
  });

  test("désinstaller depuis la carte : l’assistant de l’éditeur ; la carte suit la liste", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#programmes");
    const carte = page.locator("#carte-anciennes");
    await carte.getByRole("button", { name: "Désinstaller Atelier Photo Exemple 2026" }).click();
    const d = page.locator("#dlg-desinstaller");
    await expect(d.locator(".geste")).toContainText("Atelier Photo 2026");
    await d.getByRole("button", { name: "Ouvrir l’assistant" }).click();
    await expect(page.locator("#desinstaller-titre")).toHaveText("Atelier Photo Exemple 2026 désinstallé");
    await d.getByRole("button", { name: "Laisser ces fichiers" }).click();
    await expect(carte.locator(".programme")).toHaveCount(1);
    expect((await appels(page)).find((a) => a.commande === "desinstaller_programme")?.args).toEqual({ id: "hklm:Atelier Photo 2026" });
    // La version récente désinstallée, l'autre n'est plus une ancienne version : la carte disparaît.
    await page.locator("#liste-programmes").getByRole("button", { name: "Désinstaller GIMP 3.0.4" }).click();
    await d.getByRole("button", { name: "Ouvrir l’assistant" }).click();
    await expect(page.locator("#desinstaller-titre")).toHaveText("GIMP 3.0.4 désinstallé");
    await d.getByRole("button", { name: /Fermer|Laisser ces fichiers/ }).click();
    await expect(carte).toBeHidden();
    await expect(page.locator("#liste-programmes").getByText("Ancienne version", { exact: true })).toHaveCount(0);
    expect(erreurs).toEqual([]);
  });
});

test.describe("Programmes (spec 010)", () => {
  test("liste, tailles mesurées, protections et recherche", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#programmes");
    const liste = page.locator("#liste-programmes");
    await expect(liste.locator(".programme")).toHaveCount(19);
    await expect(page.locator("#compte-programmes")).toHaveText("19 programmes installés.");
    await expect(liste.locator('[data-id="hklm:VLC media player"] .programme__taille')).toHaveText("172 Mo");
    // Clean et son runtime : pas de bouton, renvoi aux Paramètres de Windows.
    const clean = liste.locator('[data-id="hkcu:Clean"]');
    await expect(clean.getByRole("button", { name: /Désinstaller/ })).toHaveCount(0);
    await expect(clean).toContainText("Nécessaire à Clean");
    await expect(clean.getByRole("button", { name: "Ouvrir les Paramètres" })).toBeVisible();
    const store = liste.locator('[data-id="msix:Microsoft.WindowsStore"]');
    await expect(store).toContainText("Fait partie de Windows");
    await expect(store.getByRole("button")).toHaveCount(0);
    await expect(liste.locator('[data-id="hklm:Pilote audio"]')).toContainText("L’éditeur bloque la désinstallation");
    // Recherche par nom ou éditeur.
    await page.getByLabel("Chercher un programme").fill("videolan");
    await expect(liste.locator(".programme")).toHaveCount(1);
    await expect(page.locator("#compte-programmes")).toHaveText("1 sur 19 programmes.");
    await page.getByLabel("Chercher un programme").fill("");
    await page.getByLabel("Trier par").selectOption("taille");
    await expect(liste.locator(".programme__nom").first()).toHaveText("Jeu de plateformes");
    expect(erreurs).toEqual([]);
  });

  test("ouvrir le dossier d’un programme dans l’Explorateur, par son identifiant (spec 023)", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#programmes");
    const liste = page.locator("#liste-programmes");
    await expect(liste.locator(".programme")).toHaveCount(19);
    const bouton = liste.getByRole("button", { name: "Ouvrir le dossier de VLC media player" });
    await expect(bouton).toBeVisible();
    await bouton.click();
    expect((await appels(page)).find((a) => a.commande === "ouvrir_dossier_programme")?.args).toEqual({
      id: "hklm:VLC media player",
    });
    // Ni une appli du Store, ni Clean lui-même : pas de bouton.
    await expect(liste.locator('[data-id="msix:Microsoft.WindowsStore"] [data-dossier]')).toHaveCount(0);
    // L’emplacement en clair sur la ligne, celui du paquet pour une appli du Store.
    await expect(liste.locator('[data-id="hklm:VLC media player"] .programme__emplacement .mono')).toHaveText(/^[A-Z]:\\.+VLC/);
    await expect(liste.locator('[data-id="msix:Microsoft.WindowsStore"] .programme__emplacement .mono')).toHaveText("C:\\Program Files\\WindowsApps\\Microsoft.WindowsStore");
    expect(erreurs).toEqual([]);
  });

  test("désinstaller : l’assistant de l’éditeur, puis les fichiers laissés, par clés opaques et la corbeille", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#programmes");
    await page.getByRole("button", { name: "Désinstaller VLC media player" }).click();
    const d = page.locator("#dlg-desinstaller");
    await expect(d).toBeVisible();
    await expect(d.locator(".geste")).toContainText("uninstall.exe");
    // Le programme visé est reconnaissable, et la suite est dite (spec 022).
    await expect(d.locator(".desinstaller__fiche")).toHaveText(/^VideoLAN · 3\.0\.20 · \d/);
    await expect(d).toContainText("Ensuite, Clean cherchera les fichiers laissés par VLC media player");
    await expect(d.locator("[data-fermer]")).toBeFocused();
    await d.getByRole("button", { name: "Ouvrir l’assistant" }).click();
    await expect(page.locator("#desinstaller-titre")).toHaveText("VLC media player désinstallé");
    // Rien n'est coché d'office hors de l'ancien dossier d'installation ; les données sont signalées.
    const cases = d.locator("input[data-reste]");
    await expect(cases).toHaveCount(2);
    for (const c of await cases.all()) await expect(c).not.toBeChecked();
    await expect(d).toContainText("Contient vos données");
    await expect(d).toContainText(String.raw`C:\ProgramData\VideoLAN`);
    const apercu = d.getByRole("button", { name: "Retirer les fichiers laissés" });
    await expect(apercu).toBeDisabled();
    await d.getByRole("checkbox", { name: /AppData\\Local\\VideoLAN/ }).check();
    await expect(apercu).toBeEnabled();
    await apercu.click();
    const dlgApercu = page.locator("#dlg-apercu");
    await expect(dlgApercu).toContainText("Fichiers laissés par VLC media player");
    await dlgApercu.locator("#apercu-valider").click();
    await expect(dlgApercu).toBeHidden();
    await expect(page.locator('[data-activite="corbeille"] .activite__titre strong')).toContainText("dans la corbeille");
    await expect(page.locator("#liste-programmes")).not.toContainText("VLC media player");

    // La fenêtre n'a envoyé que l'identifiant du programme et des clés opaques.
    const liste = await appels(page);
    expect(liste.find((a) => a.commande === "desinstaller_programme")?.args).toEqual({ id: "hklm:VLC media player" });
    expect(liste.find((a) => a.commande === "preparer_restes")?.args).toEqual({ id: "hklm:VLC media player", cles: ["reste-1"] });
    expect(JSON.stringify(liste)).not.toContain("\\\\");

    await page.goto("/#journal");
    await expect(page.locator("#historique")).toContainText("VLC media player");
    expect(erreurs).toEqual([]);
  });

  test("assistant annulé : le programme est encore installé, et c’est dit", async ({ page }) => {
    await page.goto("/?scenario=desinstaller-annule#programmes");
    await page.getByRole("button", { name: "Désinstaller 7-Zip 24.08 (x64)" }).click();
    await page.getByRole("button", { name: "Ouvrir l’assistant" }).click();
    const d = page.locator("#dlg-desinstaller");
    await expect(d).toContainText("Vous avez fermé l’assistant sans désinstaller\u00a0: 7-Zip 24.08 (x64) est toujours installé.");
    expect(await commandes(page)).not.toContain("restes_programme");
  });

  test("programme partagé : une case de plus avant d’ouvrir l’assistant", async ({ page }) => {
    await page.goto("/#programmes");
    await page.getByRole("button", { name: /Désinstaller Microsoft Visual C\+\+/ }).click();
    const lancer = page.getByRole("button", { name: "Ouvrir l’assistant" });
    await expect(lancer).toBeDisabled();
    await page.getByLabel("Je sais que d’autres programmes peuvent en avoir besoin.").check();
    await expect(lancer).toBeEnabled();
  });

  test("jeu d’un lanceur et appli du Store : le bon geste", async ({ page }) => {
    await page.goto("/#programmes");
    await page.getByRole("button", { name: "Désinstaller Jeu de plateformes" }).click();
    await page.getByRole("button", { name: "Ouvrir Steam" }).click();
    await expect(page.locator("#dlg-desinstaller")).toContainText("Steam s’est ouvert");
    await page.locator("#dlg-desinstaller").getByRole("button", { name: "Fermer" }).click();
    await page.getByRole("button", { name: "Désinstaller Podcasts" }).click();
    await expect(page.locator("#dlg-desinstaller")).toContainText("Windows retire l’appli pour votre compte");
    await page.getByRole("button", { name: "Retirer l’appli" }).click();
    await expect(page.locator("#desinstaller-titre")).toHaveText("Podcasts désinstallé");
    await expect(page.locator("#dlg-desinstaller")).toContainText("Aucun fichier laissé dans votre profil.");
  });
});

test.describe("Usage des logiciels (spec 029)", () => {
  test("vue d’ensemble : chiffres, place par catégorie, installations par mois, les 10 plus gros", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#programmes");
    await expect(page.locator("#liste-programmes .programme")).toHaveCount(19);
    const stats = page.locator("#stats-programmes");
    await expect(stats).toBeVisible();
    await expect(stats.getByRole("heading", { name: "Vue d’ensemble" })).toBeVisible();
    await expect(page.locator("#stats-chiffres")).toContainText("Programmes");
    await expect(page.locator("#stats-chiffres")).toContainText("Pas utilisés depuis 6 mois");
    await expect(page.locator("#stats-categories li").first()).toBeVisible();
    await expect(page.locator("#stats-mois")).not.toBeEmpty();
    await expect(page.locator("#stats-gros li")).toHaveCount(10);
    // Une mesure, jamais une note.
    await expect(stats).not.toContainText(/score|\/ ?100/i);
    expect(erreurs).toEqual([]);
  });

  test("dernière utilisation, filtre « Pas utilisés depuis 6 mois », tri et conseil", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#programmes");
    const liste = page.locator("#liste-programmes");
    await expect(liste.locator(".programme")).toHaveCount(19);
    const vlc = liste.locator('[data-id="hklm:VLC media player"]');
    await expect(vlc.locator(".programme__usage")).toHaveText("Pas utilisé depuis 10\u00a0mois · 3 lancements");
    await expect(vlc).toContainText("Pas utilisé depuis longtemps");
    await expect(vlc.locator(".programme__conseil")).toContainText("à désinstaller si vous n’en avez plus besoin");
    await page.getByLabel("Montrer").selectOption("6");
    await expect(liste.locator(".programme")).toHaveCount(1);
    await expect(liste.locator(".programme__nom")).toHaveText("VLC media player");
    await page.getByLabel("Montrer").selectOption("tous");
    await page.getByLabel("Trier par").selectOption("utilisation");
    await expect(liste.locator(".programme__nom").first()).toHaveText(/Firefox/);
    expect(erreurs).toEqual([]);
  });

  test("inscription orpheline de Sécurité Windows : la commande montrée et copiée, jamais lancée", async ({ page, context }) => {
    const erreurs = erreursConsole(page);
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await page.goto("/#programmes");
    const carte = page.locator("#carte-securite");
    await expect(carte).toBeVisible();
    await expect(carte).toContainText("Antivirus Exemple");
    await expect(carte).not.toContainText("Microsoft Defender");
    await carte.getByText("Voir la commande").click();
    await expect(carte.locator("pre")).toContainText("Remove-CimInstance");
    await carte.getByRole("button", { name: "Copier la commande" }).click();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toContain("Remove-CimInstance");
    const liste = await commandes(page);
    expect(liste).toContain("inscriptions_securite");
    expect(liste.filter((c) => /retirer|supprimer|securite/.test(c) && c !== "inscriptions_securite")).toEqual([]);
    expect(erreurs).toEqual([]);
  });

  test("sans inscription orpheline : la carte reste cachée", async ({ page }) => {
    await page.goto("/?scenario=sans-orpheline#programmes");
    await expect(page.locator("#liste-programmes .programme")).toHaveCount(19);
    await expect(page.locator("#stats-programmes")).toBeVisible();
    await expect(page.locator("#carte-securite")).toBeHidden();
  });
});

test.describe("Démarrage (spec 011)", () => {
  test("groupes, interrupteurs, outils de Windows pour ce que Clean ne règle pas", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#demarrage");
    await expect(page.locator("#resume-demarrage")).toHaveText(
      "8 programmes se lancent à l’ouverture de session, dont 3 désactivables sans rien casser. 1 entrée est déjà désactivée.",
    );
    // Le compte du titre est celui du résumé ; l'entrée coupée est dite à part (spec 022).
    await expect(page.getByRole("heading", { name: "Désactivables (3)" })).toBeVisible();
    await expect(page.locator("#groupe-desactivable + .ui-card__description")).toContainText("En plus\u00a0: 1 déjà désactivée.");
    await expect(page.getByRole("heading", { name: "À vous de voir (1)" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "À laisser actifs (4)" })).toBeVisible();
    // La tâche de tous les comptes se règle aussi, par l'invite de Windows (spec 036).
    await expect(page.getByRole("switch")).toHaveCount(7);
    const securite = page.locator('.entree[data-id="hklm-run:SecurityHealth"]');
    await expect(securite.getByRole("switch")).toHaveCount(0);
    await securite.getByRole("button", { name: "Régler dans le Gestionnaire des tâches" }).click();
    expect((await appels(page)).find((a) => a.commande === "ouvrir_outil")?.args).toEqual({ outil: "gestionnaire" });
    await expect(page.locator('.entree[data-id="hkcu-run:Steam"]')).toContainText("S’est réactivé tout seul");
    await expect(page.locator('.entree[data-id="hkcu-run:Ancien"]')).toContainText("Programme introuvable");
    await expect(page.locator('.entree[data-id="tache:\\\\Exemple\\\\MiseAJour"]')).toContainText(
      "déclencheurs : ouverture de session, chaque jour",
    );
    expect(erreurs).toEqual([]);
  });

  test("désactiver puis réactiver : un identifiant envoyé, le journal le note", async ({ page }) => {
    await page.goto("/#demarrage");
    const steam = page.getByRole("switch", { name: "Lancer Steam à l’ouverture de session" });
    await expect(steam).toBeChecked();
    const ligneSteam = page.locator('.entree[data-id="hkcu-run:Steam"]');
    await expect(ligneSteam.locator(".demarrage__etat")).toHaveText("Activée");
    await steam.uncheck();
    // Le retour est dans la ligne touchée, avec « Annuler » (spec 022).
    await expect(ligneSteam.locator(".entree__retour")).toContainText("Steam ne se lancera plus à l’ouverture de session. Noté au journal.");
    await expect(ligneSteam.locator(".demarrage__etat")).toHaveText("Désactivée");
    await expect(page.locator("#statut-demarrage")).toBeEmpty();
    await expect(page.locator("#resume-demarrage")).toContainText("7 programmes se lancent");
    await expect(page.locator('.entree[data-id="hkcu-run:Steam"]')).not.toContainText("S’est réactivé tout seul");
    // Le focus reste sur l'interrupteur, réactivable au clavier.
    await expect(steam).toBeFocused();
    await page.keyboard.press("Space");
    await expect(steam).toBeChecked();
    await expect(ligneSteam.locator(".entree__retour")).toContainText("se lancera de nouveau");
    // « Annuler » refait le réglage inverse, par le même chemin.
    await ligneSteam.getByRole("button", { name: "Annuler" }).click();
    await expect(steam).not.toBeChecked();
    await expect(ligneSteam.locator(".entree__retour")).toContainText("ne se lancera plus");
    const reglages = (await appels(page)).filter((a) => a.commande === "regler_demarrage").map((a) => a.args);
    expect(reglages).toEqual([
      { id: "hkcu-run:Steam", activer: false },
      { id: "hkcu-run:Steam", activer: true },
      { id: "hkcu-run:Steam", activer: false },
    ]);
    await page.goto("/#journal");
    await expect(page.locator("#historique")).toContainText("Ne se lance plus à l’ouverture de session.");
  });
});

test.describe("Régler toutes les entrées (spec 036)", () => {
  test("une entrée de tous les comptes : confirmation, puis l’invite de Windows ; verrou et outils de Windows", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=demarrage-tout#demarrage");
    await expect(page.locator("#ecran-demarrage").getByRole("button", { name: "Ouvrir le Planificateur de tâches" })).toBeVisible();
    const audio = page.locator('.entree[data-id="hklm-run:Audio"]');
    await expect(audio.getByRole("switch")).toHaveCount(0);
    await expect(audio).toContainText("Clean n’y touche pas");
    const lanceur = page.locator('.entree[data-id="hklm-run:Lanceur"]');
    await expect(lanceur).toContainText("Windows demandera l’autorisation");
    const inter = lanceur.getByRole("switch");
    await inter.click();
    const dlg = page.locator("#apercu-demarrage");
    await expect(dlg).toBeVisible();
    await expect(dlg.getByRole("heading")).toHaveText("Désactiver Lanceur de jeux");
    await expect(dlg).toContainText("Windows va demander l’autorisation");
    await expect(inter).toBeChecked();
    await expect(page.locator("dialog[open]")).toHaveCount(0);
    expect(await axe(page, "#ecran-demarrage")).toEqual([]);
    await dlg.getByRole("button", { name: "Désactiver l’entrée" }).click();
    await expect(dlg).toBeHidden();
    await expect(page.locator('#activites [data-activite="demarrage"]')).toContainText("Fait");
    await expect(page.locator("#statut-demarrage")).toContainText("1 entrée désactivée. Noté au journal.");
    await expect(page.locator('.entree[data-id="hklm-run:Lanceur"]').getByRole("switch")).not.toBeChecked();
    expect((await appels(page)).filter((a) => a.commande === "regler_demarrage_eleve").map((a) => a.args)).toEqual([
      { ids: ["hklm-run:Lanceur"], activer: false },
    ]);
    // « Tout réactiver » remet ce que Clean a désactivé.
    await page.getByRole("button", { name: "Tout réactiver (1)" }).click();
    await page.locator("#apercu-demarrage").getByRole("button", { name: "Réactiver les entrées" }).click();
    await expect(page.locator("#statut-demarrage")).toContainText("1 entrée réactivée");
    await expect(page.getByRole("button", { name: /Tout réactiver/ })).toHaveCount(0);
    expect(erreurs).toEqual([]);
  });

  test("désactiver les entrées conseillées : aperçu, une seule invite, résultat", async ({ page }) => {
    await page.goto("/?scenario=demarrage-tout#demarrage");
    await page.getByRole("button", { name: "Désactiver les entrées conseillées (5)" }).click();
    const dlg = page.locator("#apercu-demarrage");
    await expect(dlg.getByRole("heading")).toHaveText("Désactiver 5 entrées conseillées");
    await expect(dlg.locator(".reglage__liste li")).toHaveCount(5);
    await expect(dlg.locator(".reglage__liste")).toContainText("autorisation de Windows");
    await expect(dlg).toContainText("une seule fois pour toutes");
    await dlg.getByRole("button", { name: "Désactiver les entrées" }).click();
    await expect(page.locator("#statut-demarrage")).toContainText("5 entrées désactivées");
    expect((await appels(page)).filter((a) => a.commande === "lot_demarrage").map((a) => a.args)).toEqual([{ activer: false }]);
    await expect(page.getByRole("button", { name: /Désactiver les entrées conseillées/ })).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Tout réactiver (5)" })).toBeVisible();
  });

  test("invite de Windows refusée : rien ne change, sans alarme", async ({ page }) => {
    await page.goto("/?scenario=uac-refusee#demarrage");
    const tache = page.locator('.entree[data-id="tache:\\\\Exemple\\\\MiseAJour"]');
    await tache.getByRole("switch").click();
    await page.locator("#apercu-demarrage").getByRole("button", { name: "Désactiver l’entrée" }).click();
    await expect(page.locator("#statut-demarrage")).toContainText("Invite de Windows refusée");
    await expect(page.locator("#statut-demarrage .ui-alert--attention")).toHaveCount(0);
    await expect(tache.getByRole("switch")).toBeChecked();
  });

  test("une tâche que Windows refuse sans droits : réessayer avec l’invite", async ({ page }) => {
    await page.goto("/?scenario=tache-refusee#demarrage");
    const rappel = page.locator('.entree[data-id="tache:\\\\Exemple\\\\Rappel"]');
    await rappel.getByRole("switch").click();
    await expect(rappel).toContainText("Windows a refusé");
    await expect(rappel.getByRole("switch")).toBeChecked();
    await rappel.getByRole("button", { name: "Réessayer avec l’invite de Windows" }).click();
    await page.locator("#apercu-demarrage").getByRole("button", { name: "Désactiver l’entrée" }).click();
    await expect(page.locator("#statut-demarrage")).toContainText("1 entrée désactivée");
    expect((await appels(page)).filter((a) => a.commande === "regler_demarrage_eleve").map((a) => a.args)).toEqual([
      { ids: ["tache:\\Exemple\\Rappel"], activer: false },
    ]);
  });
});

test.describe("Mises à jour (specs 012 et 013)", () => {
  test("rien n’est cherché à l’ouverture ; le texte dit qui se connecte", async ({ page }) => {
    await page.goto("/#maj");
    // « n’envoie rien » dit une fois sur l'écran, par le schéma (spec 022).
    await expect(page.locator("#ecran-maj")).toContainText("n’envoie rien");
    expect(((await page.locator("#ecran-maj").textContent()) ?? "").split("envoie rien").length - 1).toBe(1);
    await expect(page.locator("#liste-logiciels")).toBeEmpty();
    const liste = await commandes(page);
    expect(liste).not.toContain("chercher_logiciels");
    expect(liste).not.toContain("chercher_pilotes");
  });

  test("logiciels : barre de sélection commune, Tout cocher, Tout décocher, Réinitialiser (spec 040)", async ({ page }) => {
    await page.goto("/#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    const barre = page.locator("#action-logiciels");
    await expect(barre.locator(".selection__compte")).toHaveText("4 mises à jour cochées");
    await expect(barre.getByRole("button", { name: "Réinitialiser" })).toBeDisabled();
    await barre.getByRole("button", { name: "Tout décocher" }).click();
    await expect(barre.locator(".selection__compte")).toHaveText("0 mise à jour cochée");
    await expect(barre.getByRole("button", { name: "Mettre à jour 0 programme" })).toBeDisabled();
    await barre.getByRole("button", { name: "Tout cocher" }).click();
    await expect(barre.locator(".selection__compte")).toHaveText("6 mises à jour cochées");
    await barre.getByRole("button", { name: "Réinitialiser" }).click();
    await expect(barre.locator(".selection__compte")).toHaveText("4 mises à jour cochées");
    await expect(page.getByLabel("Mettre à jour VLC media player")).not.toBeChecked();
  });

  test("logiciels : ouverts et runtimes jamais cochés d’office, aperçu, licences, file une à une", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    const liste = page.locator("#liste-logiciels");
    await expect(liste.locator(".logiciel")).toHaveCount(6);
    await expect(liste.locator('[data-id="VideoLAN.VLC"]')).toContainText("Ouvert : fermez-le avant");
    await expect(page.getByLabel("Mettre à jour VLC media player")).not.toBeChecked();
    await expect(page.getByLabel(/Mettre à jour Microsoft Visual C\+\+/)).not.toBeChecked();
    await expect(liste).toContainText("3 programmes dont winget ne connaît pas la version");
    await expect(page.locator("#action-logiciels .selection__compte")).toHaveText("4 mises à jour cochées");

    await page.getByRole("button", { name: "Mettre à jour 4 programmes" }).click();
    const d = page.locator("#dlg-maj");
    await expect(d).toBeVisible();
    await expect(d).toContainText("Enregistrez votre travail");
    const lancer = d.locator("#maj-lancer");
    await expect(lancer).toBeDisabled();
    await expect(d.locator(".maj-confirmation li")).toHaveCount(4);
    await d.getByLabel("J’accepte les conditions de licence de ces programmes").check();
    await lancer.click();
    // La file se suit dans le panneau des activités, sans popup (specs 023 et 025).
    await expect(d).toBeHidden();
    const file = page.locator('[data-activite="maj"]');
    await expect(file).toBeVisible();
    await expect(file.locator(".activite__titre strong")).toHaveText("Mises à jour terminées", { timeout: 10_000 });
    await expect(file.locator("[data-resume]")).toHaveText("3 faites, 1 à finir au redémarrage.");
    await expect(file.locator(".file-maj__bilan li")).toHaveCount(4);
    await expect(file.locator(".file-maj__bilan li", { hasText: "Notepad++" }).locator(".logiciel__etat")).toHaveText(
      "Redémarrage nécessaire : redémarrez le PC pour terminer",
    );
    await expect(file.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "100");
    // Le détail se déplie : le résultat de chaque programme.
    await file.getByRole("button", { name: "Voir le détail" }).click();
    await expect(file.locator(".file-maj__bilan")).toBeVisible();
    const maj = (await appels(page)).find((a) => a.commande === "mettre_a_jour_logiciels")?.args as {
      ids: string[];
      accepter_licences: boolean;
    };
    expect(maj.accepter_licences).toBe(true);
    expect(maj.ids.sort()).toEqual(["7zip.7zip", "Microsoft.AppInstaller", "Mozilla.Firefox", "Notepad++.Notepad++"]);
    // La liste est relue : il ne reste que ce qui n'a pas été fait.
    await expect(liste.locator(".logiciel")).toHaveCount(2);
    await file.getByRole("button", { name: "Fermer" }).click();
    await expect(file).toBeHidden();
    await expect(page.locator("#activites")).toBeHidden();
    expect(erreurs).toEqual([]);
  });

  test("pendant la file : barre globale, ligne en cours, navigation libre, un seul ascenseur", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.setViewportSize({ width: 1440, height: 600 });
    await page.goto("/?scenario=maj-lente#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    await expect(page.locator("#liste-logiciels .logiciel")).toHaveCount(6);
    await page.getByRole("button", { name: "Mettre à jour 4 programmes" }).click();
    await page.getByLabel("J’accepte les conditions de licence de ces programmes").check();
    await page.locator("#maj-lancer").click();
    const file = page.locator('[data-activite="maj"]');
    await expect(page.locator("#dlg-maj")).toBeHidden();
    // Spec 025 : action en cours, pourcentage, temps écoulé et restant, étapes à déplier.
    await expect(file.locator(".activite__action")).toContainText("sur 4");
    await expect(file.locator(".activite__temps")).toContainText("Écoulé");
    await expect(file.locator(".activite__temps")).toContainText("Reste");
    await expect(file.locator(".activite__pourcent")).toHaveText(/^\d+\s%$/);
    await file.getByRole("button", { name: "Voir les étapes" }).click();
    await expect(file.locator('.activite__etapes [data-etat="en-cours"]')).toHaveCount(1);
    await expect(file.locator('.activite__etapes [data-etat="a-venir"]').first()).toBeVisible();
    await expect(page.locator("#liste-logiciels .logiciel--en-cours")).toHaveCount(1);
    await expect(page.locator("#liste-logiciels .logiciel--en-cours")).toBeInViewport();
    await expect(page.locator("#liste-logiciels input[data-logiciel]").first()).toBeDisabled();
    // Un seul ascenseur : aucun bloc de la file ne défile à part.
    const defilants = await page.evaluate(() =>
      [...document.querySelectorAll("#ecran-maj *")].filter((n) => {
        const s = getComputedStyle(n);
        return /(auto|scroll)/.test(s.overflowY) && n.scrollHeight > n.clientHeight + 1;
      }).length,
    );
    expect(defilants).toBe(0);
    // Le reste de Clean reste utilisable, la pastille suit la file.
    await page.locator('.laterale [data-ecran="programmes"]').click();
    await expect(page.locator("#ecran-programmes")).toBeVisible();
    await expect(page.locator(".laterale [data-file-maj]")).toHaveText(/^\d\/4$/);
    // Le panneau suit sur les autres écrans.
    await expect(file).toBeVisible();
    expect(await axe(page)).toEqual([]);
    await page.locator('.laterale [data-ecran="maj"]').click();
    await expect(file.locator(".activite__titre strong")).toHaveText("Mises à jour terminées", { timeout: 20_000 });
    await expect(page.locator(".laterale [data-file-maj]")).toBeHidden();
    expect(await axe(page, "#activites")).toEqual([]);
    expect(erreurs).toEqual([]);
  });

  test("un programme ouvert échoue : « Réessayer ceux qui étaient ouverts »", async ({ page }) => {
    await page.goto("/#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    await expect(page.locator("#liste-logiciels .logiciel")).toHaveCount(6);
    for (const c of await page.locator("#liste-logiciels input[data-logiciel]").all()) await c.uncheck();
    await page.getByLabel("Mettre à jour VLC media player").check();
    await page.getByRole("button", { name: "Mettre à jour 1 programme" }).click();
    await page.getByLabel("J’accepte les conditions de licence de ces programmes").check();
    await page.locator("#maj-lancer").click();
    const file = page.locator('[data-activite="maj"]');
    await expect(file.locator(".activite__titre strong")).toHaveText("Mises à jour terminées");
    await expect(file.locator("[data-resume]")).toHaveText("0 faite, 1 programme ouvert.");
    await page.getByRole("button", { name: "Réessayer ceux qui étaient ouverts" }).click();
    await expect(page.locator("#dlg-maj")).toBeVisible();
    await expect(page.locator("#maj-titre")).toHaveText("Mettre à jour 1 programme ?");
  });

  test("ne plus proposer, puis proposer de nouveau depuis les Réglages", async ({ page }) => {
    await page.goto("/#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    await page.getByRole("button", { name: "Ne plus proposer Notepad++ (64-bit x64)" }).click();
    await expect(page.locator(".ecartes summary")).toHaveText("Jamais proposées (1)");
    await expect(page.locator("#liste-logiciels > ul .logiciel")).toHaveCount(5);
    expect((await appels(page)).find((a) => a.commande === "ne_plus_proposer")?.args).toEqual({
      id: "Notepad++.Notepad++",
      oui: true,
    });
    await page.goto("/#reglages");
    const ecartes = page.locator("#liste-ecartes");
    await expect(ecartes).toContainText("Notepad++.Notepad++");
    await ecartes.getByRole("button", { name: "Proposer de nouveau Notepad++.Notepad++" }).click();
    await expect(ecartes).toContainText("Aucune pour l’instant.");
  });

  test("winget demande d’accepter ses sources : jamais à votre place", async ({ page }) => {
    await page.goto("/?scenario=conditions#maj");
    await page.locator('[data-action="chercher-logiciels"]').first().click();
    const relancer = page.getByRole("button", { name: "Chercher avec ces conditions acceptées" });
    await expect(relancer).toBeDisabled();
    await page.getByLabel("J’accepte les conditions de Microsoft pour chercher des mises à jour avec winget").check();
    await relancer.click();
    await expect(page.locator("#liste-logiciels .logiciel")).toHaveCount(6);
    const recherches = (await appels(page)).filter((a) => a.commande === "chercher_logiciels").map((a) => a.args);
    expect(recherches).toEqual([{ accepter_sources: false }, { accepter_sources: true }]);
  });

  test("winget absent : c’est dit, avec le Microsoft Store", async ({ page }) => {
    await page.goto("/?scenario=winget-absent#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    await expect(page.locator("#liste-logiciels")).toContainText("winget est introuvable");
    await page.getByRole("button", { name: "Ouvrir le Microsoft Store" }).click();
    expect((await appels(page)).find((a) => a.commande === "ouvrir_outil")?.args).toEqual({ outil: "app-installer" });
  });

  test("pilotes : montrés et comparés, micrologiciel averti, installation dans Windows Update", async ({ page }) => {
    await page.goto("/#maj");
    await page.locator('[data-action="chercher-pilotes"]').click();
    const pilotes = page.locator("#liste-pilotes .pilote");
    await expect(pilotes).toHaveCount(4);
    await expect(pilotes.nth(0)).toContainText("Plus récent que le vôtre");
    await expect(pilotes.nth(1)).toContainText("clé de récupération BitLocker");
    await expect(pilotes.nth(3)).toContainText("Plus ancien que le vôtre : inutile");
    // Pas de bouton d'installation : Windows Update s'en charge.
    await expect(page.locator("#liste-pilotes").getByRole("button")).toHaveCount(0);
    await page.getByRole("button", { name: "Ouvrir Windows Update" }).click();
    expect((await appels(page)).find((a) => a.commande === "ouvrir_outil")?.args).toEqual({ outil: "windows-update" });
  });

  test("PC géré par une organisation : la limite est dite", async ({ page }) => {
    await page.goto("/?scenario=pc-gere#maj");
    await page.locator('[data-action="chercher-pilotes"]').click();
    await expect(page.locator("#liste-pilotes")).toContainText("Votre organisation gère les mises à jour de ce PC");
  });
});

test.describe("Vitesse (spec 015)", () => {
  test("mesure à l’ouverture, points à voir d’abord, outils de Windows et gestes proposés", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#vitesse");
    await expect(page.getByRole("heading", { level: 1, name: "Vitesse du PC" })).toBeVisible();
    await expect(page.locator("#resume-vitesse")).toContainText("2 points à régler, 3 à voir.");
    const constats = page.locator("#liste-vitesse > .constats > .constat");
    await expect(constats).toHaveCount(5);
    await expect(constats.first()).toHaveAttribute("data-constat", "redemarrage");
    await expect(constats.first()).toContainText("À régler");
    await expect(page.locator(".constats__en-ordre summary")).toHaveText("14 points en ordre");
    await expect(page.locator('[data-constat="antivirus"]')).toContainText("Antivirus Exemple");
    // Chaque point dit son seuil ; aucune note, aucun score.
    await expect(page.locator("#ecran-vitesse .constat__seuil")).toHaveCount(19);
    await expect(page.locator("#ecran-vitesse")).not.toContainText(/score|\bnote\b|% optimisé|\/ ?100/i);
    // Clean ne règle rien lui-même : ni fermer, ni arrêter, ni désactiver, ni « optimiser » d’un clic.
    await expect(
      page.locator("#ecran-vitesse").getByRole("button", { name: /^(Fermer|Arrêter|Redémarrer|Désactiver|Nettoyer|Libérer|Accélérer)/ }),
    ).toHaveCount(0);
    const liste = await appels(page);
    expect(liste.filter((a) => a.commande === "mesurer_vitesse").map((a) => a.args)).toContainEqual({ processus: true });

    await page.locator('[data-constat="antivirus"]').getByRole("button", { name: "Ouvrir Sécurité Windows" }).click();
    expect((await appels(page)).filter((a) => a.commande === "ouvrir_outil").map((a) => a.args)).toEqual([{ outil: "securite" }]);
    await page.getByRole("button", { name: "Moniteur de ressources" }).click();
    expect((await appels(page)).filter((a) => a.commande === "ouvrir_outil").at(-1)?.args).toEqual({ outil: "moniteur-ressources" });

    // Un point qui renvoie à un écran de Clean n’ouvre aucun outil.
    await page.locator('[data-constat="demarrage"]').getByRole("button", { name: "Ouvrir Démarrage" }).click();
    await expect(page.locator("#ecran-demarrage")).toBeVisible();
    expect((await appels(page)).filter((a) => a.commande === "ouvrir_outil")).toHaveLength(2);
    expect(erreurs).toEqual([]);
  });

  test("carte du bilan : les points à régler, nommés, sans le processeur", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#bilan-vitesse")).toHaveText("2 points à régler\u00a0: Redémarrage, Mode d’alimentation.");
    const mesures = (await appels(page)).filter((a) => a.commande === "mesurer_vitesse");
    expect(mesures.map((a) => a.args)).toEqual([{ processus: false }]);
    await page.getByRole("button", { name: "Ouvrir Vitesse" }).click();
    await expect(page.locator("#ecran-vitesse")).toBeVisible();
    await expect(page.locator('[data-constat="processeur"]')).toBeAttached();
    await expect(page.locator('[data-constat="activite"]')).toBeAttached();
  });

  test("tout en ordre : une pastille et une ligne repliée (spec 022)", async ({ page }) => {
    await page.goto("/?scenario=vitesse-en-ordre#vitesse");
    await expect(page.locator("#resume-vitesse")).toContainText("Aucun point à régler.");
    await expect(page.locator(".constats__en-ordre summary")).toHaveText("19 points en ordre");
    await expect(page.locator(".constats__en-ordre")).not.toHaveAttribute("open", "");
    await expect(page.locator("#points-vitesse .point")).toHaveCount(1);
    await expect(page.locator("#points-vitesse")).toContainText("19 points en ordre");
  });

  test("Windows ne répond pas : « Mesure impossible », jamais « En ordre » ni « Aucun point à régler »", async ({ page }) => {
    await page.goto("/?scenario=vitesse-illisible#vitesse");
    await expect(page.locator(".constat--non-lu")).toHaveCount(19);
    await expect(page.locator(".constat--en-ordre")).toHaveCount(0);
    await expect(page.locator("#resume-vitesse")).toContainText("Mesure impossible");
    await expect(page.locator("#ecran-vitesse")).not.toContainText("Aucun point à régler");
    await expect(page.locator("[data-geste]")).toHaveCount(0);
    // Une seule alerte ; les 19 cartes restent repliées dessous, sans répéter leur titre.
    await expect(page.locator("#liste-vitesse .ui-alert")).toHaveCount(1);
    await expect(page.locator(".constats__non-lus")).not.toHaveAttribute("open", "");
    await expect(page.locator(".constats__non-lus summary")).toHaveText("19 points non lus");
    await expect(page.locator('[data-constat="memoire"] .constat__valeur')).toHaveText("Valeur non communiquée par Windows.");
    const mesures = async () => (await commandes(page)).filter((c) => c === "mesurer_vitesse").length;
    const avant = await mesures();
    await page.locator("#liste-vitesse").getByRole("button", { name: "Relancer l’analyse" }).click();
    await expect.poll(mesures).toBe(avant + 1);
    expect(await axe(page, "#ecran-vitesse")).toEqual([]);
  });

  test("mesure annulée : c’est dit, et la mesure suivante repart", async ({ page }) => {
    await page.goto("/?scenario=vitesse-lente#vitesse");
    await page.getByRole("button", { name: "Arrêter l’analyse" }).click();
    await expect(page.locator("#statut-vitesse")).toContainText("Analyse arrêtée.");
    expect(await commandes(page)).toContain("annuler_vitesse");
    await expect(page.getByRole("button", { name: "Relancer l’analyse" })).toBeEnabled();
  });
});

test.describe("Vitesse : toutes les solutions (spec 020)", () => {
  const gestes = async (page: Page) => (await appels(page)).filter((a) => a.commande === "faire_geste_vitesse").map((a) => a.args);

  test("geste proposé : confirmé, fait, noté au journal, puis le point est réglé", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#vitesse");
    const alimentation = page.locator('[data-constat="alimentation"]');
    await expect(alimentation).toContainText("À régler");
    const bouton = alimentation.getByRole("button", { name: "Revenir au plan Équilibré" });
    await expect(bouton).toBeVisible();
    // Annuler ne fait rien.
    await bouton.click();
    const dialogue = page.locator("#dlg-geste");
    await expect(dialogue).toBeVisible();
    await expect(dialogue.getByRole("heading")).toHaveText("Revenir au plan Équilibré\u00a0?");
    await expect(dialogue).toContainText("Votre plan actuel reste installé");
    expect(await axe(page, "#dlg-geste")).toEqual([]);
    await dialogue.getByRole("button", { name: "Annuler" }).click();
    await expect(dialogue).toBeHidden();
    expect(await gestes(page)).toEqual([]);
    // Confirmer : la fenêtre n'envoie que le nom du geste.
    await bouton.click();
    await dialogue.getByRole("button", { name: "Revenir au plan Équilibré" }).click();
    await expect(dialogue).toBeHidden();
    expect(await gestes(page)).toEqual([{ geste: "plan-equilibre" }]);
    await expect(alimentation.locator(".constat__resultat--fait")).toContainText("Plan Équilibré activé.");
    await expect(alimentation.locator("[data-geste]")).toHaveCount(0);
    // La mesure suivante montre le point réglé.
    await page.getByRole("button", { name: "Relancer l’analyse" }).click();
    await expect(page.locator("#resume-vitesse")).toContainText("1 point à régler, 3 à voir.");
    await expect(page.locator('[data-constat="alimentation"]')).toHaveClass(/constat--en-ordre/);
    await page.goto("/#journal");
    await expect(page.locator("#historique")).toContainText("Plan d’alimentation");
    await expect(page.locator("#historique")).toContainText("Plan Équilibré activé.");
    expect(erreurs).toEqual([]);
  });

  test("les trois gestes, et l’invite refusée dite sans rien changer", async ({ page }) => {
    await page.goto("/?scenario=vitesse-gestes#vitesse");
    await expect(page.locator("[data-geste]")).toHaveCount(3);
    await expect(page.getByRole("button", { name: "Réactiver TRIM… (droits administrateur)" })).toBeVisible();
    await page.getByRole("button", { name: "Lancer une analyse rapide" }).click();
    await page.locator("#dlg-geste").getByRole("button", { name: "Lancer une analyse rapide" }).click();
    await expect(page.locator('[data-constat="antivirus"] .constat__resultat--fait')).toContainText("Analyse rapide en cours");
    expect(await gestes(page)).toEqual([{ geste: "analyse-defender" }]);

    await page.goto("/?scenario=uac-refusee#vitesse");
    await page.getByRole("button", { name: /^Réactiver TRIM/ }).click();
    const dialogue = page.locator("#dlg-geste");
    await expect(dialogue).toContainText("Windows demande l’autorisation administrateur.");
    // L'invite dite une fois ; la commande dans un détail replié (spec 022).
    expect(((await dialogue.textContent()) ?? "").match(/administrateur/g)).toHaveLength(1);
    await expect(dialogue.locator(".geste__commande")).not.toHaveAttribute("open", "");
    await dialogue.getByText("Commande exécutée").click();
    await expect(dialogue.locator(".geste__commande code")).toHaveText("fsutil behavior set DisableDeleteNotify NTFS 0");
    await dialogue.getByRole("button", { name: "Réactiver TRIM" }).click();
    await expect(dialogue).toContainText("Rien n’a changé");
    await expect(dialogue).toContainText("Invite refusée");
    await dialogue.getByRole("button", { name: "Fermer" }).click();
    await expect(page.locator('[data-constat="optimisation"] [data-geste="reactiver-trim"]')).toBeVisible();
  });

  test("durée du démarrage : lue au clic seulement, ralentisseurs nommés ; invite refusée", async ({ page }) => {
    await page.goto("/#vitesse");
    await expect(page.locator(".constat").first()).toBeVisible();
    expect(await commandes(page)).not.toContain("lire_duree_demarrage");
    await page.getByRole("button", { name: "Lire la durée du démarrage… (droits administrateur)" }).click();
    const zone = page.locator("#duree-demarrage");
    await expect(zone).toContainText("Dernier démarrage\u00a0: 44\u00a0s");
    await expect(zone).toContainText("Médiane des 10\u00a0derniers");
    await expect(zone.locator(".g-colonnes li")).toHaveCount(10);
    await expect(zone.locator(".constat__programmes li")).toHaveCount(4);
    await expect(zone.locator(".constat__programmes li").first()).toContainText("Service Exemple");
    expect((await commandes(page)).filter((c) => c === "lire_duree_demarrage")).toHaveLength(1);
    expect(await axe(page, "#duree-demarrage")).toEqual([]);

    await page.goto("/?scenario=uac-refusee#vitesse");
    await page.getByRole("button", { name: /^Lire la durée du démarrage/ }).click();
    await expect(page.locator("#duree-demarrage")).toContainText("Invite refusée\u00a0: rien n’a été lu.");
  });

  test("conseils repliés, outils de Windows de la liste fermée, refus expliqués", async ({ page }) => {
    await page.goto("/#vitesse");
    await expect(page.locator(".conseil")).toHaveCount(6);
    await expect(page.locator(".conseil[open]")).toHaveCount(0);
    await page.getByText("Graphismes et jeux").click();
    await page.getByRole("button", { name: "Ouvrir Graphiques" }).click();
    await page.locator('.outil[data-outil="fiabilite"]').click();
    expect((await appels(page)).filter((a) => a.commande === "ouvrir_outil").map((a) => a.args)).toEqual([
      { outil: "graphiques" },
      { outil: "fiabilite" },
    ]);
    await page.locator("#ecran-vitesse").getByRole("link", { name: "Pratiques refusées par Clean, et pourquoi" }).click();
    const refus = page.locator("#ne-fait-pas");
    await expect(refus).toBeVisible();
    for (const mot of ["ReadyBoost", "Performances ultimes", "debloat", "Température du processeur", "Test de débit"]) {
      await expect(refus).toContainText(mot);
    }
  });
});

test.describe("Visuels (spec 017)", () => {
  const nom = (page: Page, selecteur: string) => page.locator(selecteur).first().getAttribute("aria-label");

  test("Bilan : barre du disque, chiffres des mises à jour, pastilles de vitesse, rappel de sauvegarde une fois", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#bilan-vider")).toContainText("peuvent partir");
    const disque = await nom(page, "#bilan-espace .g-segments");
    for (const part of ["Se recrée seul 133,1\u00a0Go", "À vérifier", "Autres fichiers", "Libre 180,3\u00a0Go"]) expect(disque).toContain(part);
    await expect(page.locator("#bilan-espace .g-legende li")).toHaveCount(4);
    await expect(page.locator("#bilan-points .point")).toHaveCount(6);
    await expect(page.locator("#bilan-points .point--a-regler").first()).toContainText("Redémarrage");
    await expect(page.locator("#bilan-points")).toContainText("12 points en ordre");
    const disques = (await page.locator("#bilan-disques").textContent()) ?? "";
    expect(disques.split("ne remplace pas une sauvegarde").length - 1).toBe(1);
    await page.getByRole("button", { name: "Chercher les mises à jour" }).click();
    await expect(page.locator("#bilan-maj .bilan-chiffre__n")).toHaveText(["6", "3"], { timeout: 10_000 });
  });

  test("Vitesse : jauges du cœur avec leur seuil, seulement quand un nombre existe", async ({ page }) => {
    await page.goto("/#vitesse");
    // Cinq points à voir, et les 14 points en ordre dans une pastille (spec 022).
    await expect(page.locator("#points-vitesse .point")).toHaveCount(6);
    await page.locator(".constats__en-ordre summary").click();
    expect(await nom(page, '[data-constat="memoire"] .g-jauge')).toBe("Mémoire\u00a0: 61\u00a0%, seuil de Clean à 85\u00a0%");
    expect(await nom(page, '[data-constat="disque"] .g-jauge')).toBe("Disque de Windows\u00a0: 80\u00a0%, seuil de Clean à 95\u00a0%");
    await expect(page.locator('[data-constat="disque"] .g-jauge__seuil')).toHaveCount(1);
    await expect(page.locator('[data-constat="redemarrage"] .g-jauge, [data-constat="echange"] .g-jauge')).toHaveCount(0);
    await expect(page.locator('[data-constat="memoire"] .constat__programmes .g-barre')).toHaveCount(5);
    await expect(page.locator("#ecran-vitesse .outil")).toHaveCount(12);
    // Le ton suit le verdict du cœur : un point en ordre n'est jamais orange.
    await expect(page.locator('[data-constat="memoire"] .g-jauge__part')).toHaveAttribute("style", /var\(--primary\)/);
    await page.reload();
    await expect(page.locator(".constats__en-ordre")).not.toHaveAttribute("open", "");
    await page.locator("#points-vitesse").getByRole("button", { name: "14 points en ordre" }).click();
    await expect(page.locator(".constats__en-ordre")).toHaveAttribute("open", "");
    await expect(page.locator(".constats__en-ordre > summary")).toBeFocused();
    await page.locator("#points-vitesse").getByRole("button", { name: /Redémarrage/ }).click();
    await expect(page.locator('[data-constat="redemarrage"]')).toBeFocused();

    await page.goto("/?scenario=vitesse-illisible#vitesse");
    await expect(page.locator(".constat--non-lu")).toHaveCount(19);
    await expect(page.locator("#ecran-vitesse .g-jauge")).toHaveCount(0);
  });

  test("Nettoyage et Programmes : barres de comparaison", async ({ page }) => {
    await page.goto("/#vider");
    await expect(page.locator("#niveaux .niveau .g-barre")).toHaveCount(3);
    await expect(page.locator("#niveaux .niveau").first()).toHaveAttribute("title", /Caches et builds/);
    await expect(page.locator(".ligne .ligne__droite .g-barre").first()).toBeVisible();
    await page.goto("/#programmes");
    await expect(page.locator(".programme__taille .g-barre").first()).toBeVisible();
    await expect(page.locator('.programme[data-id] .programme__taille .chiffre').first()).not.toBeEmpty();
  });

  test("Démarrage : la barre compte comme la phrase, suit un réglage, la commande garde son état", async ({ page }) => {
    await page.goto("/#demarrage");
    await expect(page.getByRole("switch").first()).toBeVisible();
    await expect(page.locator("#resume-demarrage")).toContainText("8 programmes se lancent à l’ouverture de session, dont 3 désactivables");
    await expect(page.locator("#groupes-demarrage .g-segments")).toHaveAttribute(
      "aria-label",
      "Entrées au démarrage\u00a0: Désactivables 3, À vous de voir 1, À laisser actifs 4, Déjà désactivées 1",
    );
    await expect(page.locator("details.entree__commande:not(.entree__retrait)")).toHaveCount(9);
    await expect(page.locator("details.entree__commande:not(.entree__retrait)[open]")).toHaveCount(1);
    const steam = page.locator('.entree[data-id="hkcu-run:Steam"]');
    await steam.locator("summary").click();
    await page.getByRole("switch", { name: "Lancer Steam à l’ouverture de session" }).click();
    await expect(page.locator("#groupes-demarrage .g-segments")).toHaveAttribute(
      "aria-label",
      "Entrées au démarrage\u00a0: Désactivables 2, À vous de voir 1, À laisser actifs 4, Déjà désactivées 2",
    );
    await expect(steam.locator("details.entree__commande")).toHaveAttribute("open", "");
  });

  test("Mises à jour : le schéma de qui se connecte, les passages de version", async ({ page }) => {
    await page.goto("/#maj");
    await expect(page.locator("#flux-maj .g-flux__noeud")).toHaveCount(3);
    await expect(page.locator("#flux-maj")).toContainText("Microsoft et éditeurs");
    await page.locator('[data-action="chercher-logiciels"]').click();
    await page.locator('[data-action="chercher-pilotes"]').click();
    await expect(page.locator('[data-id="Mozilla.Firefox"] .g-version')).toHaveText("132.0 vers 133.0.3");
    await expect(page.locator("#liste-pilotes .pilote__dates")).toHaveCount(4);
    await expect(page.locator("#liste-pilotes .pilote__dates").first()).toContainText("Installé");
    await expect(page.locator("#liste-pilotes .pilote__dates").first()).toContainText("Proposé");
    // La flèche seulement vers un pilote plus récent.
    await expect(page.locator("#liste-pilotes .pilote").first().locator(".g-version")).toHaveCount(1);
    await expect(page.locator("#liste-pilotes .pilote").nth(3).locator(".g-version")).toHaveCount(0);
    await expect(page.locator("#liste-pilotes .pilote").nth(3).locator(".pilote__dates")).toContainText("Installé le");
  });

  test("Journal : jauge de la corbeille, colonnes à partir de deux jours actifs", async ({ page }) => {
    await page.goto("/#journal");
    await expect(page.locator("#jauge-corbeille .g-jauge--epaisse")).toHaveCount(1);
    await expect(page.locator("#journal-colonnes")).toBeEmpty();
    await page.goto("/?scenario=journal-rempli#journal");
    await expect(page.locator("#journal-colonnes .g-colonnes__barre")).toHaveCount(30);
    await expect(page.locator("#journal-colonnes .g-colonnes__chiffre")).toHaveCount(1);
    const colonnes = await nom(page, "#journal-colonnes .g-colonnes");
    expect(colonnes).toContain("Place retirée par jour sur 30 jours");
    expect(colonnes?.split(",").length).toBeGreaterThanOrEqual(5);
  });

  test("Aperçu et désinstallation : frises d'étapes et jauge de la corbeille", async ({ page }) => {
    await page.goto("/#vider");
    await expect(page.locator('#ecran-vider [data-quand="nettoyage"]')).toHaveText("Dernière analyse\u00a0: à l’instant", { timeout: 10_000 });
    // Un lot qui tient dans la corbeille : le cache npm seul (spec 028 : « Se recrée seul » est coché d’office).
    await page.getByRole("button", { name: "Tout décocher" }).click();
    await page.getByLabel("Cocher Cache npm").check();
    await page.locator("#barre-action").getByRole("button", { name: "Lancer le nettoyage" }).click();
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    await expect(page.locator('#apercu-frise [aria-current="step"]')).toContainText("Aperçu");
    expect(await nom(page, ".apercu-corbeille .g-jauge")).toContain("de ce lot");
    await page.locator("#apercu-valider").click();
    // Spec 025 : la mise à la corbeille se suit dans le panneau des activités.
    await expect(page.locator("#dlg-apercu")).toBeHidden();
    await expect(page.locator('[data-activite="corbeille"] .activite__titre strong')).toContainText("dans la corbeille");

    await page.goto("/#programmes");
    await page.getByRole("button", { name: "Désinstaller Éditeur de code (pour vous)" }).click();
    await expect(page.locator('#desinstaller-corps [aria-current="step"]')).toContainText("Assistant");
    await page.getByRole("button", { name: "Ouvrir l’assistant" }).click();
    await expect(page.locator("#desinstaller-corps input[data-reste]")).toHaveCount(3);
    await expect(page.locator('#desinstaller-corps [aria-current="step"]')).toContainText("Fichiers laissés");
  });

  for (const largeur of [320, 1440]) {
    test(`journal rempli et aperçu, ${largeur} px : accessible, sans débordement`, async ({ page }) => {
      await page.setViewportSize({ width: largeur, height: 900 });
      await page.goto("/?scenario=journal-rempli#journal");
      await expect(page.locator("#journal-colonnes .g-colonnes")).toBeVisible();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);
      await page.goto("/#vider");
      await expect(page.locator('#ecran-vider [data-quand="nettoyage"]')).toHaveText("Dernière analyse\u00a0: à l’instant", { timeout: 10_000 });
      // Un lot qui tient dans la corbeille : le cache npm seul (spec 028 : « Se recrée seul » est coché d’office).
      await page.getByRole("button", { name: "Tout décocher" }).click();
      await page.getByLabel("Cocher Cache npm").check();
      await page.locator("#barre-action").getByRole("button", { name: "Lancer le nettoyage" }).click();
      await expect(page.locator("#apercu-valider")).toBeEnabled();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page, "#dlg-apercu")).toEqual([]);
    });
  }
});

test.describe("Journal par minute (spec 030)", () => {
  test("une ligne par minute, résumé et échec visibles, dépliage au clavier, tout déplier", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=journal-rempli#journal");
    const h = page.locator("#historique");
    await expect(h.locator(".journal-jour th").first()).toHaveText("Aujourd’hui");
    // Le nettoyage de 15 règles tient sur une ligne, repliée.
    const nettoyage = h.locator(".journal-groupe", { hasText: "15 emplacements mis à la corbeille" });
    await expect(nettoyage).toHaveCount(1);
    // Le total compte les nettoyages du tableau, pas les emplacements.
    await expect(page.locator("#total-libere")).toContainText("mis à la corbeille par Clean en 5 nettoyages.");
    await expect(nettoyage.locator(".journal-detail")).toHaveCount(15);
    await expect(nettoyage.locator(".journal-detail").first()).toBeHidden();
    // La file de 6 mises à jour : l'échec se voit replié.
    const file = h.locator(".journal-groupe", { hasText: "5 logiciels mis à jour, 1 échec" });
    await expect(file.locator("tr").first().locator("td").last()).toHaveText("1 échec");
    // Une entrée seule : la ligne de la spec 027, sans bouton.
    const seule = h.locator("tbody", { hasText: "Outil B" });
    await expect(seule.locator("button")).toHaveCount(0);
    await expect(seule).toContainText("Désinstallé");

    const bouton = nettoyage.locator("button[data-groupe]");
    await expect(bouton).toHaveAttribute("aria-label", /^Voir le détail de \d\d\u00a0h\u00a0\d\d$/);
    await bouton.focus();
    await page.keyboard.press("Enter");
    await expect(bouton).toHaveAttribute("aria-expanded", "true");
    await expect(nettoyage.locator(".journal-detail:visible")).toHaveCount(15);
    await expect(bouton).toBeFocused();
    await page.keyboard.press(" ");
    await expect(bouton).toHaveAttribute("aria-expanded", "false");
    await expect(nettoyage.locator(".journal-detail:visible")).toHaveCount(0);

    await page.getByRole("button", { name: "Tout déplier" }).click();
    await expect(h.locator(".journal-detail:visible")).toHaveCount(21);
    await page.setViewportSize({ width: 320, height: 900 });
    expect(await deborde(page)).toBe(false);
    expect(await axe(page, "#historique")).toEqual([]);
    await page.getByRole("button", { name: "Tout replier" }).click();
    await expect(h.locator(".journal-detail:visible")).toHaveCount(0);
    expect(erreurs).toEqual([]);
  });
});

test.describe("Icônes et catégories (specs 018 et 019)", () => {
  const clesDemandees = async (page: Page) =>
    (await appels(page)).filter((a) => a.commande === "icones").flatMap((a) => (a.args as { cles: string[] }).cles);

  test("Programmes : l'icône de catégorie quand Windows n'en donne pas, son nom en tête des détails", async ({ page }) => {
    await page.goto("/#programmes");
    await expect(page.locator("#liste-programmes .programme__corps > .vignette--icone")).toHaveCount(19);
    await expect(page.locator("#liste-programmes .programme__corps > .vignette svg")).toHaveCount(19);
    await expect(page.locator(".vignette:not([aria-hidden=true])")).toHaveCount(0);
    const ligne = (id: string) => page.locator(`#liste-programmes .programme[data-id="${id}"]`);
    await expect(ligne("hklm:VLC media player").locator(".vignette")).toHaveAttribute("data-categorie", "video");
    await expect(ligne("hklm:VLC media player").locator(".programme__meta")).toContainText(/^Vidéo · VideoLAN/);
    await expect(ligne("hklm:GIMP-2_is1").locator(".programme__meta")).toContainText(/^Photo et dessin · /);
    await expect(ligne("hklm:Steam App 400").locator(".vignette")).toHaveAttribute("data-categorie", "jeux");
    // Les icônes sont demandées à l'approche de l'écran ; aucune ici : la catégorie reste.
    // Ligne par ligne : un saut jusqu’en bas passerait au-dessus de celles du milieu.
    await expect(page.locator("#resume-anciennes")).toContainText("en tout"); // mesures finies : la liste ne se redessine plus
    for (const v of await page.locator("#liste-programmes .vignette").all()) await v.scrollIntoViewIfNeeded();
    await expect(page.locator("#liste-programmes .programme__corps > .vignette[data-lue]")).toHaveCount(19);
    await expect(page.locator("#liste-programmes img")).toHaveCount(0);
  });

  test("Programmes : l'icône lue dans Windows remplace la catégorie, par clés opaques", async ({ page }) => {
    await page.goto("/?scenario=icones#programmes");
    await expect(page.locator("#liste-programmes .programme__corps > .vignette")).toHaveCount(19);
    await expect(page.locator("#liste-programmes .programme__corps > .vignette--image img").first()).toBeVisible();
    // Demandées à l'approche de l'écran : les dernières lignes attendent le défilement.
    expect(await page.locator("#liste-programmes .programme__corps > .vignette[data-lue]").count()).toBeLessThan(19);
    // Ligne par ligne : un saut jusqu’en bas passerait au-dessus de celles du milieu.
    await expect(page.locator("#resume-anciennes")).toContainText("en tout"); // mesures finies : la liste ne se redessine plus
    for (const v of await page.locator("#liste-programmes .vignette").all()) await v.scrollIntoViewIfNeeded();
    await expect(page.locator("#liste-programmes .programme__corps > .vignette[data-lue]")).toHaveCount(19);
    // Celles sans icône gardent la catégorie ; jamais lues à voix haute.
    const sans = page.locator("#liste-programmes .programme__corps > .vignette--icone");
    expect(await sans.count()).toBeGreaterThan(0);
    await expect(sans.first().locator("svg")).toHaveCount(1);
    await expect(page.locator(".vignette:not([aria-hidden=true])")).toHaveCount(0);
    await expect(page.locator(".vignette img:not([alt=''])")).toHaveCount(0);
    // La fenêtre n'envoie que des clés opaques, par lots de 64 au plus, sans chemin.
    const cles = await clesDemandees(page);
    expect(cles.length).toBe(19);
    for (const c of cles) expect(c).toMatch(/^programme:/);
    expect(cles.join(" ")).not.toMatch(/[A-Za-z]:\\/);
  });

  test("Démarrage, Mises à jour et Bilan : vignettes, pilotes en icônes de classe, pile du bilan", async ({ page }) => {
    await page.goto("/?scenario=icones#demarrage");
    await expect(page.locator(".entree__corps > .vignette")).toHaveCount(9);
    await expect(page.locator('.entree[data-id="hkcu-run:OneDrive"] .vignette')).toHaveAttribute("data-categorie", "stockage-en-ligne");
    // Demandées à l'approche de l'écran, après un court délai : attendre la demande avant de changer d'écran.
    await expect.poll(async () => (await clesDemandees(page)).some((c) => c.startsWith("demarrage:"))).toBe(true);
    await page.goto("/?scenario=icones#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    await page.locator('[data-action="chercher-pilotes"]').click();
    await expect(page.locator("#liste-logiciels .logiciel .vignette")).toHaveCount(6);
    await expect(page.locator('[data-id="VideoLAN.VLC"] .vignette')).toHaveAttribute("data-categorie", "video");
    await expect(page.locator("#liste-pilotes .pilote .vignette--icone svg")).toHaveCount(4);
    await expect.poll(async () => (await clesDemandees(page)).some((c) => c.startsWith("logiciel:"))).toBe(true);
    const cles = await clesDemandees(page);
    expect(cles.some((c) => c.startsWith("demarrage:"))).toBe(true);
    for (const c of cles) expect(c).toMatch(/^(programme|logiciel|demarrage):/);

    await page.goto("/");
    await page.getByRole("button", { name: "Chercher les mises à jour" }).click();
    const pile = page.locator("#bilan-maj .pile");
    await expect(pile).toHaveAttribute("aria-label", "6 logiciels à mettre à jour", { timeout: 10_000 });
    await expect(pile.locator(".vignette--icone")).toHaveCount(6);
  });

  test("le cœur ne répond pas : les icônes de catégorie restent, rien ne casse", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=icones-muettes#programmes");
    await expect(page.locator("#liste-programmes .programme__corps > .vignette")).toHaveCount(19);
    await page.waitForTimeout(300);
    await expect(page.locator(".vignette img")).toHaveCount(0);
    await expect(page.locator("#liste-programmes .programme__corps > .vignette--icone svg")).toHaveCount(19);
    expect(erreurs).toEqual([]);
  });

  test("passage de version : la partie qui change surlignée, le texte lu inchangé", async ({ page }) => {
    await page.goto("/#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    const zip = page.locator('[data-id="7zip.7zip"] .g-version');
    await expect(zip).toHaveText("24.07 vers 24.08");
    await expect(zip.locator("mark.g-version__change")).toHaveText("08");
    await expect(page.locator('[data-id="Mozilla.Firefox"] mark.g-version__change')).toHaveText("133.0.3");
  });

  test("pilotes : la rangée de chiffres, les badges avec leur icône, les titres avec leur tuile", async ({ page }) => {
    await page.goto("/#maj");
    await expect(page.locator("#titre-logiciels .tuile-icone svg")).toHaveCount(1);
    await expect(page.locator("#titre-pilotes .tuile-icone svg")).toHaveCount(1);
    await page.locator('[data-action="chercher-pilotes"]').click();
    const chiffres = page.locator("#liste-pilotes .chiffres");
    await expect(chiffres.locator(".chiffres__un")).toHaveCount(3);
    await expect(chiffres).toContainText("2 plus récents que les vôtres");
    await expect(page.locator("#liste-pilotes .pilote .ui-badge svg")).toHaveCount(4);
    await page.goto("/#journal");
    await expect(page.locator("#titre-corbeille .tuile-icone svg, #titre-historique .tuile-icone svg")).toHaveCount(2);
  });
});

test.describe("Vocabulaire (spec 016)", () => {
  const ANCIENS = [
    "Ce qui se vide",
    "Tout le disque",
    "Ce qui occupe le disque",
    "Voir ce qui peut partir",
    "Voir ce qui part",
    "Cocher tout ce qui se recrée seul",
    "Garder les restes",
    "Ce qui reste dans votre profil",
    "Ce qui se lance",
    "Ce qui sera lancé",
    "Ce qui sera arrêté",
    "Retirer ce qui ne sert plus",
    "Ce que Clean ne fait pas",
    "Tout ce que winget connaît",
    "À garder",
    "À vider",
    "Restes de ",
  ];

  test("aucun ancien libellé, et aucun titre ni bouton qui commence par « Ce qui » ou « Ce que »", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/");
    const textes: string[] = [];
    const debuts: string[] = [];
    for (const ecran of ["bilan", "vider", "disque", "programmes", "vitesse", "demarrage", "maj", "journal", "reglages"]) {
      await page.goto(`/#${ecran}`);
      await expect(page.locator(`#ecran-${ecran}`)).toBeVisible();
      await page.waitForTimeout(400);
      if (ecran === "maj") {
        await page.locator('[data-action="chercher-logiciels"]').click();
        await expect(page.locator("#liste-logiciels .logiciel").first()).toBeVisible();
      }
      textes.push(
        await page.evaluate(() =>
          [
            document.body.textContent ?? "",
            ...[...document.querySelectorAll("[aria-label], [title]")].map(
              (e) => `${e.getAttribute("aria-label") ?? ""} ${e.getAttribute("title") ?? ""}`,
            ),
          ].join("\n"),
        ),
      );
      debuts.push(
        ...(await page.evaluate(() =>
          [...document.querySelectorAll("h1, h2, h3, h4, button, a, [role=tab], summary, .ui-badge")]
            .map((e) => (e.textContent ?? "").trim())
            .filter((t) => /^Ce (qui|que)\b/.test(t)),
        )),
      );
    }
    const tout = textes.join("\n");
    expect(ANCIENS.filter((a) => tout.includes(a))).toEqual([]);
    expect(debuts).toEqual([]);
  });
});

for (const largeur of [320, 390, 820, 1440]) {
  for (const theme of ["light", "dark"] as const) {
    test(`entretien, ${largeur} px, thème ${theme === "light" ? "clair" : "sombre"} : accessible, sans débordement`, async ({ page }) => {
      // Sept écrans, chacun passé à axe : une vingtaine de secondes seul, davantage en parallèle.
      test.slow();
      const erreurs = erreursConsole(page);
      await page.setViewportSize({ width: largeur, height: 900 });
      await page.emulateMedia({ colorScheme: theme });

      await page.goto("/?scenario=disque-alerte");
      await expect(page.locator("#bilan-disques")).toContainText("Sauvegardez");
      await expect(page.locator("#bilan-programmes")).toContainText("19");
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);

      await page.goto("/#programmes");
      await expect(page.locator(".programme__taille").first()).not.toBeEmpty();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);
      await page.getByRole("button", { name: "Désinstaller Éditeur de code (pour vous)" }).click();
      await page.getByRole("button", { name: "Ouvrir l’assistant" }).click();
      await expect(page.locator("#desinstaller-corps input[data-reste]")).toHaveCount(3);
      await expect(page.locator("#desinstaller-corps input[data-reste]").first()).toBeChecked();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page, "#dlg-desinstaller")).toEqual([]);
      await page.keyboard.press("Escape");

      await page.goto("/#vitesse");
      await expect(page.locator(".constat").first()).toBeVisible();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);
      // Spec 020 : la durée du démarrage lue, les conseils et les points en ordre dépliés.
      await page.locator('[data-action="lire-duree"]').click();
      await expect(page.locator("#duree-demarrage .g-colonnes")).toBeVisible();
      await page.locator(".constats__en-ordre summary").click();
      for (const conseil of await page.locator(".conseil summary").all()) await conseil.click();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);
      await page.locator('[data-geste="plan-equilibre"]').click();
      await expect(page.locator("#dlg-geste")).toBeVisible();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page, "#dlg-geste")).toEqual([]);
      await page.keyboard.press("Escape");

      await page.goto("/#demarrage");
      await expect(page.getByRole("switch").first()).toBeVisible();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);

      await page.goto("/#maj");
      await page.locator('[data-action="chercher-logiciels"]').click();
      await page.locator('[data-action="chercher-pilotes"]').click();
      await expect(page.locator("#liste-pilotes .pilote")).toHaveCount(4);
      await expect(page.locator("#liste-logiciels .logiciel")).toHaveCount(6);
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);
      await page.getByRole("button", { name: "Mettre à jour 4 programmes" }).click();
      await expect(page.locator("#dlg-maj")).toBeVisible();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page, "#dlg-maj")).toEqual([]);
      await page.keyboard.press("Escape");

      if (largeur < 900) {
        await page.getByRole("button", { name: "Plus", exact: true }).click();
        await expect(page.locator("#dlg-plus")).toBeVisible();
        expect(await axe(page, "#dlg-plus")).toEqual([]);
      }
      expect(erreurs).toEqual([]);
    });
  }
}

test.describe("Entrées de démarrage orphelines (spec 032)", () => {
  test("retirer : aperçu, un identifiant envoyé, puis « Remettre l’entrée »", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=demarrage-orphelines#demarrage");
    const ligne = page.locator('.entree[data-id="hkcu-run:Ancien lecteur"]');
    await expect(ligne).toContainText("Programme introuvable");
    await ligne.getByRole("button", { name: "Retirer l’entrée…" }).click();
    // Confirmé dans la ligne, sans fenêtre (spec 038).
    const dlg = ligne.locator("[data-confirmer]");
    await expect(dlg).toBeVisible();
    await expect(page.locator("dialog[open]")).toHaveCount(0);
    await expect(dlg).toContainText("Clean garde de quoi la remettre");
    await expect(dlg).toContainText("lecteur.exe");
    await expect(dlg.getByRole("button", { name: "Retirer l’entrée", exact: true })).toBeFocused();
    expect(await axe(page, "#liste-demarrage")).toEqual([]);
    await dlg.getByRole("button", { name: "Retirer l’entrée", exact: true }).click();
    await expect(page.locator("#statut-demarrage")).toContainText("Clean garde de quoi la remettre");
    await expect(page.locator('.entree[data-id="hkcu-run:Ancien lecteur"]')).toHaveCount(0);
    expect((await appels(page)).find((a) => a.commande === "retirer_demarrage")?.args).toEqual({ id: "hkcu-run:Ancien lecteur" });
    const carte = page.locator("#carte-retirees");
    await expect(carte).toBeVisible();
    await carte.getByRole("button", { name: "Remettre l’entrée" }).click();
    await expect(page.locator("#statut-demarrage")).toContainText("remise au démarrage");
    await expect(carte).toBeHidden();
    await expect(page.locator('.entree[data-id="hkcu-run:Ancien lecteur"]')).toBeVisible();
    expect(erreurs).toEqual([]);
  });

  test("programme revenu : rien n’est retiré, l’écran dit pourquoi", async ({ page }) => {
    await page.goto("/?scenario=demarrage-orphelines#demarrage");
    const ligne = page.locator('.entree[data-id="hkcu-run:Outil revenu"]');
    await ligne.getByRole("button", { name: "Retirer l’entrée…" }).click();
    await ligne.getByRole("button", { name: "Retirer l’entrée", exact: true }).click();
    await expect(ligne).toContainText("Le programme est de nouveau là");
    await expect(ligne).toBeVisible();
  });

  test("tout le PC et tâches : la commande seulement, à copier ; un disque débranché n’est jamais introuvable", async ({ page, context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await page.goto("/?scenario=demarrage-orphelines#demarrage");
    const pilote = page.locator('.entree[data-id="hklm-run:Pilote ancien"]');
    await expect(pilote.getByRole("button", { name: "Retirer l’entrée…" })).toHaveCount(0);
    await pilote.getByText("Voir la commande").click();
    await expect(pilote).toContainText("ouvert en administrateur");
    await expect(pilote.locator("pre")).toContainText("/v 'Pilote ancien' /f");
    await pilote.getByRole("button", { name: "Copier la commande" }).click();
    await expect(pilote.getByRole("button", { name: "Copié" })).toBeVisible();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toContain("reg export");
    const tache = page.locator('.entree[data-id="tache:\\\\Editeur\\\\Mise a jour"]');
    await tache.getByText("Voir la commande").click();
    await expect(tache.locator("pre")).toContainText("schtasks /Delete /TN");
    const usb = page.locator('.entree[data-id="hkcu-run:Sauvegarde USB"]');
    await expect(usb).not.toContainText("Programme introuvable");
    await expect(usb).toContainText("disque absent");
    await expect(usb.getByRole("button", { name: "Retirer l’entrée…" })).toHaveCount(0);
    expect(await commandes(page)).not.toContain("retirer_demarrage");
  });

  for (const largeur of [320, 1440]) {
    test(`orphelines, ${largeur} px : accessible, sans débordement`, async ({ page }) => {
      await page.setViewportSize({ width: largeur, height: 900 });
      await page.goto("/?scenario=demarrage-orphelines#demarrage");
      await expect(page.locator('.entree[data-id="hklm-run:Pilote ancien"]')).toBeVisible();
      await page.locator(".entree__retrait summary").first().click();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page, "#ecran-demarrage")).toEqual([]);
    });
  }
});

test.describe("Dépôts git (specs 033 et 038)", () => {
  test("toutes les sortes d’état : tout ce qui est fusionné coché d’office, le reste replié avec sa raison", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=depots#depots");
    const liste = page.locator("#liste-depots");
    await expect(liste.locator(".depot")).toHaveCount(3);
    await expect(page.locator("#resume-depots")).toContainText("3 dépôts");
    await expect(page.getByLabel("Cocher tache-rapide")).toBeChecked();
    await expect(page.getByLabel("Cocher export-pdf")).toBeChecked();
    await expect(page.getByLabel("Cocher ancienne-tache")).toBeChecked();
    await expect(page.getByLabel("Cocher la branche claude/menu-mobile")).toBeChecked();
    await expect(page.getByLabel("Cocher brouillon")).toHaveCount(0);
    await expect(page.getByLabel("Cocher refonte")).toHaveCount(0);
    await expect(page.getByLabel("Cocher la branche codex/tri-liste")).toHaveCount(0);
    const nonProposes = page.locator('[data-depot] .depot__non-proposes').filter({ hasText: "Non proposés (4)" });
    await expect(nonProposes).toHaveCount(1);
    await nonProposes.locator("summary").click();
    await expect(nonProposes).toContainText("3 fichiers modifiés");
    await expect(nonProposes).toContainText("Verrouillée par git worktree lock");
    await expect(liste).toContainText("En cours\u00a0: touchée");
    await expect(page.locator(".depots__en-ordre > summary")).toContainText("Dépôts en ordre (1)");
    await expect(liste).toContainText("Pas de branche par défaut trouvée");
    // Les dépôts à retirer d'abord, par place à rendre.
    await expect(liste.locator(":scope > .depot h2")).toHaveText(["projet-b", "projet-a"]);
    await expect(page.locator("#depots-barre")).toContainText("5 éléments cochés");
    expect(await axe(page)).toEqual([]);
    expect(erreurs).toEqual([]);
  });

  test("barre de sélection, filtres, par dépôt, recherche, réinitialiser ; choix retenus", async ({ page }) => {
    await page.goto("/?scenario=depots#depots");
    const barre = page.locator("#depots-barre");
    await barre.getByRole("button", { name: "Tout décocher" }).click();
    await expect(barre).toContainText("0 élément coché");
    await expect(barre.getByRole("button", { name: "Retirer les copies et branches" })).toBeDisabled();
    await page.getByRole("checkbox", { name: "Cocher tout le dépôt projet-a" }).check();
    await expect(barre).toContainText("3 éléments cochés");
    await page.getByRole("button", { name: /^Branches/ }).click();
    await expect(page.getByRole("button", { name: /^Branches/ })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByLabel("Cocher tache-rapide")).toHaveCount(0);
    await barre.getByRole("button", { name: "Tout cocher" }).click();
    await expect(barre).toContainText("4 éléments cochés");
    await page.getByRole("button", { name: /^Tout/ }).first().click();
    await page.getByLabel("Chercher un dépôt").fill("projet-b");
    await expect(page.locator("#liste-depots > .depot")).toHaveCount(1);
    await page.getByLabel("Chercher un dépôt").fill("");
    // Retenus d'une lecture à l'autre.
    await page.getByRole("button", { name: "Relire les dépôts" }).click();
    await expect(page.getByLabel("Cocher export-pdf")).not.toBeChecked();
    await expect(barre).toContainText("4 éléments cochés");
    await barre.getByRole("button", { name: "Réinitialiser" }).click();
    await expect(barre).toContainText("5 éléments cochés");
    await expect(barre.getByRole("button", { name: "Réinitialiser" })).toBeDisabled();
  });

  test("aperçu dans l’écran, sans fenêtre ; navigation libre ; retrait suivi dans Activités ; « Remettre la branche »", async ({ page }) => {
    await page.goto("/?scenario=depots#depots");
    await page.getByLabel("Cocher ancienne-tache").uncheck();
    await page.getByLabel("Cocher export-pdf").uncheck();
    await page.getByLabel("Cocher la branche claude/export-pdf").uncheck();
    await page.locator("#depots-barre").getByRole("button", { name: "Retirer les copies et branches" }).click();
    const apercu = page.locator("#apercu-depots");
    await expect(apercu).toBeVisible();
    await expect(page.locator("dialog[open]")).toHaveCount(0);
    await expect(apercu.getByRole("heading")).toHaveText("Retirer 2 éléments, 412\u00a0Mo");
    await expect(apercu.getByRole("heading")).toBeFocused();
    await expect(apercu).toContainText("tache-rapide");
    await expect(apercu).toContainText("Branche claude/menu-mobile de projet-a, dernier commit 3f9a1c2e");
    await expect(page.locator("#depots-barre")).toBeHidden();
    expect(await axe(page, "#ecran-depots")).toEqual([]);
    // Une case changée met l'aperçu à jour.
    await page.getByLabel("Cocher la branche claude/menu-mobile").uncheck();
    await expect(apercu.getByRole("heading")).toHaveText("Retirer 1 élément, 412\u00a0Mo");
    await page.getByLabel("Cocher la branche claude/menu-mobile").check();
    // Changer d'écran puis revenir : l'aperçu est là.
    await page.locator('nav.nav a[data-ecran="bilan"]').first().click();
    await page.locator('nav.nav a[data-ecran="depots"]').first().click();
    await expect(apercu).toBeVisible();
    await apercu.getByRole("button", { name: "Retirer les éléments cochés" }).click();
    await expect(page.locator('#activites [data-activite="depots"]')).toContainText("Fait");
    await expect(apercu).toContainText("Dossier mis à la corbeille");
    await expect(apercu).toContainText("git branch -d");
    const envoi = (await appels(page)).find((a) => a.commande === "nettoyer_depots")?.args as { cles: string[] };
    expect(envoi.cles).toHaveLength(2);
    expect(envoi.cles.every((c) => /^(copie|branche)\|/.test(c))).toBe(true);
    await apercu.getByRole("button", { name: "Fermer" }).click();
    await expect(apercu).toBeHidden();
    await expect(page.getByLabel("Cocher tache-rapide")).toHaveCount(0);
    const carte = page.locator("#carte-branches-retirees");
    await expect(carte).toBeVisible();
    await carte.getByRole("button", { name: "Remettre la branche" }).click();
    await expect(page.locator("#statut-depots")).toContainText("remise au commit 3f9a1c2e");
    await expect(page.getByLabel("Cocher la branche claude/menu-mobile")).toBeVisible();

    // Le Bilan reprend la dernière lecture : export-pdf et l’inscription disparue restent.
    await page.locator('nav.nav a[data-ecran="bilan"]').first().click();
    await expect(page.locator("#bilan-depots")).toContainText("2 copies de travail fusionnées, 1,2\u00a0Go");
    await page.locator("#bilan-ouvrir-depots").click();
    await expect(page.locator("#titre-depots")).toBeFocused();
  });

  test("git absent : l’écran le dit, rien n’est proposé", async ({ page }) => {
    await page.goto("/?scenario=git-absent#depots");
    await expect(page.locator("#liste-depots")).toContainText("git est introuvable");
    await expect(page.locator("#depots-barre")).toBeHidden();
    expect(await axe(page)).toEqual([]);
  });

  for (const largeur of [320, 1440]) {
    test(`dépôts, ${largeur} px : sans débordement, accessible`, async ({ page }) => {
      await page.setViewportSize({ width: largeur, height: 900 });
      await page.goto("/?scenario=depots#depots");
      await expect(page.locator("#liste-depots .depot")).toHaveCount(3);
      expect(await deborde(page)).toBe(false);
      await page.locator("#depots-barre").getByRole("button", { name: "Retirer les copies et branches" }).click();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);
    });
  }
});

test.describe("Sécurité (specs 034, 037 et 039)", () => {
  test("résumé en tête, « Tout vérifier » suivi dans Activités, tuiles vers les cartes", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=securite#securite");
    const tuiles = page.locator("#tuiles-securite");
    await expect(tuiles.locator(".securite-tuile")).toHaveCount(3);
    await expect(tuiles).toContainText("Pas encore lu");
    await page.getByRole("button", { name: "Tout vérifier" }).click();
    await expect(page.locator('#activites [data-activite="securite"]')).toContainText("À regarder");
    await expect(page.locator('#activites [data-activite="securite"]')).toContainText("3 secrets à protéger, 2 secrets à surveiller, 2 programmes à vérifier parmi les ports.");
    await expect(tuiles).toContainText("3 à protéger");
    await expect(tuiles).toContainText("2 à vérifier");
    await expect(page.locator("dialog[open]")).toHaveCount(0);
    await tuiles.getByRole("button", { name: /Ports en écoute/ }).click();
    await expect(page.locator("#titre-ports")).toBeFocused();
    expect(await axe(page)).toEqual([]);
    expect(erreurs).toEqual([]);
  });

  test("secrets : lignes courtes, « Que faire », filtres, cases et script copié, jamais de valeur ; le Bilan compte", async ({ page, context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=securite#securite");
    await expect(page.locator("#etat-defender")).toContainText("Active");
    await page.getByRole("button", { name: "Chercher les secrets" }).click();
    const liste = page.locator("#liste-secrets");
    await expect(liste).toContainText("À protéger (3)");
    await expect(liste).toContainText("À surveiller (2)");
    // « Attendu » masqué par « Masquer ce qui est normal ».
    await expect(liste).not.toContainText("Attendu (1)");
    await expect(page.getByRole("button", { name: "Attendu (1)" })).toBeVisible();
    const jeton = liste.locator('[data-trouvaille="s0"]');
    await expect(jeton.locator(".securite__quefaire")).not.toHaveAttribute("open", "");
    await jeton.getByText("Que faire").click();
    await expect(jeton).toContainText("Fichier suivi par git");
    await expect(jeton).toContainText("Changez-le chez son fournisseur (GitHub)");
    await expect(jeton.locator("pre")).toContainText("rm --cached");
    await page.locator("#outils-secrets").getByRole("button", { name: "Tout déplier" }).click();
    await expect(liste.locator(".securite__quefaire[open]")).toHaveCount(5);
    await jeton.getByRole("button", { name: "Ouvrir le dossier" }).click();
    expect((await appels(page)).find((a) => a.commande === "ouvrir_dossier_securite")?.args).toEqual({ cle: "s0" });
    await expect(liste.locator('[data-trouvaille="s4"]').getByRole("button", { name: "Voir dans le Nettoyage" })).toBeVisible();
    // Filtre « À surveiller ».
    await page.getByRole("button", { name: "À surveiller (2)" }).click();
    await expect(liste.locator(".securite__ligne")).toHaveCount(2);
    await page.locator("#outils-secrets").getByRole("button", { name: "Tout", exact: true }).click();
    // Les secrets « À protéger » cochés d'office ; un seul script.
    const barre = page.locator("#barre-secrets");
    await expect(barre).toContainText("3 secrets cochés");
    await page.getByLabel(/Cocher Clé privée sans phrase de passe/).uncheck();
    await expect(barre).toContainText("2 secrets cochés");
    await barre.getByRole("button", { name: "Copier les commandes cochées" }).click();
    await expect(barre.getByRole("button", { name: "Copié (2)" })).toBeVisible();
    const script = await page.evaluate(() => navigator.clipboard.readText());
    expect(script).toContain("# Clean ne lance jamais ces commandes");
    expect(script).toContain("rm --cached");
    expect(script).not.toContain("ssh-keygen");
    expect(await axe(page)).toEqual([]);
    await page.locator('nav.nav a[data-ecran="bilan"]').first().click();
    await expect(page.locator("#bilan-securite")).toHaveText("3 secrets à protéger.");
    expect(erreurs).toEqual([]);
  });

  test("« Ne plus signaler » puis « Signaler de nouveau » ; un secret à protéger ne se masque pas", async ({ page }) => {
    await page.goto("/?scenario=securite#securite");
    await page.getByRole("button", { name: "Tout vérifier" }).click();
    await expect(page.locator("#liste-ports .securite__ligne").first()).toBeVisible();
    await expect(page.locator('#liste-secrets [data-trouvaille="s0"]').getByRole("button", { name: "Ne plus signaler" })).toHaveCount(0);
    await page.locator('#liste-secrets [data-trouvaille="s3"]').getByRole("button", { name: "Ne plus signaler" }).click();
    await expect(page.locator('#liste-secrets [data-trouvaille="s3"]')).toHaveCount(0);
    await page.locator('#liste-ports [data-ecoute="p0"]').getByRole("button", { name: "Ne plus signaler" }).click();
    await expect(page.locator("#tuiles-securite")).toContainText("1 à vérifier");
    const carte = page.locator("#carte-masques");
    await expect(carte.getByRole("heading")).toHaveText("Signalements masqués (2)");
    // Retenu d'un lancement à l'autre.
    await page.reload();
    await page.getByRole("button", { name: "Tout vérifier" }).click();
    await expect(page.locator('#liste-ports [data-ecoute="p0"]')).toHaveCount(0);
    await carte.getByRole("button", { name: "Signaler de nouveau" }).first().click();
    await carte.getByRole("button", { name: "Signaler de nouveau" }).first().click();
    await expect(carte).toBeHidden();
    await expect(page.locator('#liste-secrets [data-trouvaille="s3"]')).toBeVisible();
    await expect(page.locator('#liste-ports [data-ecoute="p0"]')).toBeVisible();
  });

  test("Defender : exclusions classées, cochées d’office, commandes copiées ; invite refusée : rien n’est lu", async ({ page, context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await page.goto("/?scenario=securite#securite");
    await page.getByRole("button", { name: "Lire les exclusions…" }).click();
    const l = page.locator("#liste-exclusions");
    await expect(l.locator(".securite__ligne")).toHaveCount(4);
    await expect(l.locator(".securite__ligne").first()).toContainText("Large");
    await l.locator(".securite__ligne").first().getByText("Que faire").click();
    await expect(l.locator("pre").first()).toContainText("Remove-MpPreference -ExclusionPath");
    await expect(l).toContainText("Chemin absent");
    const barre = page.locator("#barre-exclusions");
    await expect(barre).toContainText("3 exclusions cochées");
    await barre.getByRole("button", { name: "Copier les commandes cochées" }).click();
    const script = await page.evaluate(() => navigator.clipboard.readText());
    expect(script.match(/Remove-MpPreference/g)).toHaveLength(3);
    await expect(page.locator("#tuiles-securite")).toContainText("2 exclusions larges");
    expect(await axe(page)).toEqual([]);

    await page.goto("/?scenario=exclusions-refusees#securite");
    await page.getByRole("button", { name: "Lire les exclusions…" }).click();
    await expect(page.locator("#liste-exclusions")).toHaveText("Invite refusée\u00a0: rien n’a été lu.");
  });

  test("ports : une ligne par programme, avis, filtres, ce qui est normal masqué, outils de Windows, rien de fermé (specs 037 et 039)", async ({ page }) => {
    await page.goto("/?scenario=securite#securite");
    await page.getByRole("button", { name: "Lister les ports" }).click();
    await expect(page.locator("#resume-ports")).toHaveText("2 programmes à vérifier · 2 attendus · 3 de Windows, normaux");
    const lignes = page.locator("#liste-ports .securite__ligne");
    await expect(lignes).toHaveCount(4);
    expect(await lignes.evaluateAll((l) => l.map((e) => (e as HTMLElement).dataset.verdict))).toEqual(["a-verifier", "a-verifier", "attendu", "attendu"]);
    await expect(page.locator("#liste-ports")).toContainText("3 écoutes normales de Windows masquées");
    const inconnu = page.locator('[data-ecoute="p0"]');
    await expect(inconnu).toContainText("À vérifier");
    await expect(inconnu).toContainText("ports TCP 8080, TCP 8443");
    await expect(inconnu).toContainText("éditeur\u00a0: Exemple Logiciels");
    await inconnu.getByText("Que faire").click();
    await expect(inconnu.locator(".securite__conseils li")).toHaveCount(2);
    await expect(inconnu).toContainText("Clean ne ferme jamais un programme de force");
    const bureau = page.locator('[data-ecoute="p6"]');
    await expect(bureau).toContainText("Services Bureau à distance");
    await bureau.getByRole("button", { name: "Ouvrir les Services" }).click();
    await page.getByRole("button", { name: "Ouvrir Pare-feu Windows" }).click();
    expect((await appels(page)).filter((a) => a.commande === "ouvrir_outil").map((a) => a.args)).toEqual([{ outil: "services" }, { outil: "pare-feu" }]);
    expect((await commandes(page)).some((c) => /fermer|arreter|stop/i.test(c))).toBe(false);
    // Filtre « Normal », puis l'interrupteur.
    await page.getByRole("button", { name: "Normal (3)" }).click();
    await expect(lignes).toHaveCount(3);
    await page.locator("#outils-ports").getByRole("button", { name: "Tout", exact: true }).click();
    await page.getByRole("switch", { name: "Masquer ce qui est normal" }).uncheck();
    await expect(lignes).toHaveCount(7);
    expect(await axe(page, "#liste-ports")).toEqual([]);
    // Les liens vers les autres écrans.
    await inconnu.getByRole("button", { name: "Voir dans Programmes" }).click();
    await expect(page).toHaveURL(/#programmes$/);
    await expect(page.locator("#cherche-programme")).toHaveValue("Serveur local");
    await page.goto("/?scenario=securite#securite");
    await page.getByRole("button", { name: "Lister les ports" }).click();
    await page.locator('[data-ecoute="p0"]').getByRole("button", { name: "Voir dans Démarrage" }).click();
    await expect(page).toHaveURL(/#demarrage$/);
    await expect(page.locator('#liste-demarrage .entree[data-id="hkcu-run:Messagerie"]')).toBeVisible();
  });

  test("rien à signaler : états vides", async ({ page }) => {
    await page.goto("/?scenario=securite-vide#securite");
    await page.getByRole("button", { name: "Chercher les secrets" }).click();
    await expect(page.locator("#liste-secrets")).toContainText("Aucun secret en clair");
    await expect(page.locator("#resume-secrets")).toContainText("Ajoutez vos dossiers de projets");
    await page.getByRole("button", { name: "Lire les exclusions…" }).click();
    await expect(page.locator("#liste-exclusions")).toContainText("Aucune exclusion");
    await expect(page.locator("#tuiles-securite")).toContainText("Rien à protéger");
  });

  for (const largeur of [320, 1440]) {
    test(`sécurité, ${largeur} px : sans débordement, accessible`, async ({ page }) => {
      await page.setViewportSize({ width: largeur, height: 900 });
      await page.goto("/?scenario=securite#securite");
      await page.getByRole("button", { name: "Tout vérifier" }).click();
      await page.getByRole("button", { name: "Lire les exclusions…" }).click();
      await expect(page.locator("#liste-exclusions .securite__ligne")).toHaveCount(4);
      await expect(page.locator("#liste-secrets .securite__ligne").first()).toBeVisible();
      await page.locator("#outils-secrets").getByRole("button", { name: "Tout déplier" }).click();
      expect(await deborde(page)).toBe(false);
      expect(await axe(page)).toEqual([]);
    });
  }
});

test.describe("Compteurs de la navigation (spec 040)", () => {
  test("un compteur par écran, une fois le compte connu, nommé pour les lecteurs d’écran", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=depots#depots");
    const nav = page.locator(".laterale");
    await expect(nav.locator('[data-nav-compte="depots"]')).toBeVisible();
    await expect(nav.locator('[data-nav-compte="depots"]')).toContainText("dépôt");
    await expect(nav.locator('[data-nav-compte="vider"]')).toBeVisible();
    await expect(nav.locator('[data-nav-compte="vider"]')).toContainText("à nettoyer");
    await expect(nav.locator('[data-nav-compte="maj"]')).toBeHidden();
    await page.goto("/#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    await expect(page.locator(".laterale [data-nav-compte='maj'] [aria-hidden]")).toHaveText("6");
    await expect(page.locator(".laterale [data-nav-compte='maj']")).toHaveAttribute("title", "6 mises à jour proposées");
    expect((await new AxeBuilder({ page }).include(".laterale").analyze()).violations).toEqual([]);
    expect(erreurs).toEqual([]);
  });
});

test.describe("Progression dans la navigation (spec 040)", () => {
  test("pendant le vidage, le compteur du Journal montre la progression, puis disparaît", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=vidage-lent#journal");
    await page.locator('#ecran-journal [data-action="vider-corbeille"]').click();
    await page.locator("#vider-valider").click();
    const badge = page.locator('.laterale [data-nav-compte="journal"]');
    await expect(badge).toBeVisible();
    await expect(badge).toHaveClass(/nav-progres/);
    await expect(badge.locator("[aria-hidden]")).toHaveText(/^(…|\d+\s%)$/);
    await expect(badge).toHaveAttribute("title", /Vidage de la corbeille/);
    await expect(badge).toBeHidden({ timeout: 20_000 });
    expect(erreurs).toEqual([]);
  });

  test("pendant la recherche des mises à jour, puis le compte", async ({ page }) => {
    await page.goto("/?scenario=maj-lente#maj");
    await page.locator('[data-action="chercher-logiciels"]').click();
    const badge = page.locator('.laterale [data-nav-compte="maj"]');
    await expect(badge).toHaveClass(/nav-progres/);
    await expect(badge).toHaveAttribute("title", /Recherche/);
    await expect(badge).not.toHaveClass(/nav-progres/, { timeout: 20_000 });
    await expect(badge.locator("[aria-hidden]")).toHaveText(/^\d+$/);
  });
});

test.describe("Tout analyser (spec 040)", () => {
  test("depuis le Bilan : toutes les analyses locales, suivies dans « Activités », sans réseau ni invite", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#bilan");
    await page.getByRole("button", { name: "Tout analyser" }).click();
    const activite = page.locator('[data-activite="tout-analyser"]');
    await expect(activite).toBeVisible();
    await expect(page.getByRole("button", { name: "Tout analyser" })).toBeDisabled();
    await expect(activite.locator(".activite__titre strong")).toContainText("Tout est analysé", { timeout: 60_000 });
    await expect(page.getByRole("button", { name: "Tout analyser" })).toBeEnabled();
    await expect(page.locator('.laterale [data-nav-compte="doublons"]')).toBeVisible();
    await expect(page.locator('.laterale [data-nav-compte="vitesse"]')).toBeVisible();
    // Jamais de réseau (winget, Windows Update) ni d'invite (exclusions de Defender).
    const commandes = (await appels(page)).map((a) => a.commande);
    expect(commandes).not.toContain("chercher_logiciels");
    expect(commandes).not.toContain("chercher_pilotes");
    expect(commandes).not.toContain("lire_exclusions");
    expect((await new AxeBuilder({ page }).include("#activites").analyze()).violations).toEqual([]);
    expect(erreurs).toEqual([]);
  });
});

test.describe("Barre commune et aperçu dans l'écran (spec 041)", () => {
  test("Nettoyage : barre commune toujours là, aperçu dans l'écran, navigation libre, Échap", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#vider");
    const barre = page.locator("#barre-action");
    await expect(barre).toBeVisible();
    await barre.getByRole("button", { name: "Tout décocher" }).click();
    await expect(barre.getByRole("button", { name: "Lancer le nettoyage" })).toBeDisabled();
    await barre.getByRole("button", { name: "Réinitialiser" }).click();
    await barre.getByRole("button", { name: "Lancer le nettoyage" }).click();
    const apercu = page.locator("#dlg-apercu");
    await expect(apercu).toBeVisible();
    expect(await page.locator("dialog[open]").count()).toBe(0);
    // Un seul bouton principal par zone : la barre, puis le panneau.
    await page.evaluate(() => (location.hash = "#depots"));
    await expect(page.locator("#ecran-depots")).toBeVisible();
    await page.evaluate(() => (location.hash = "#vider"));
    await expect(apercu).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(apercu).toBeVisible();
    await apercu.getByRole("button", { name: "Modifier la sélection" }).click();
    await expect(apercu).toBeHidden();
    expect(erreurs).toEqual([]);
  });

  test("Mises à jour : aperçu dans l'écran, sans fenêtre, et libellés complets des deux recherches", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#maj");
    await expect(page.getByRole("button", { name: "Chercher les mises à jour des logiciels" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Chercher les mises à jour des pilotes" })).toBeVisible();
    await page.getByRole("button", { name: "Chercher les mises à jour des logiciels" }).click();
    await page.getByRole("button", { name: /^Mettre à jour \d+ programmes?$/ }).first().click();
    await expect(page.locator("#dlg-maj")).toBeVisible();
    expect(await page.locator("dialog[open]").count()).toBe(0);
    expect(await page.locator("#dlg-maj").evaluate((el) => el.closest("#ecran-maj") !== null)).toBe(true);
    await page.locator("#dlg-maj").getByRole("button", { name: "Modifier la sélection" }).click();
    await expect(page.locator("#dlg-maj")).toBeHidden();
    expect(erreurs).toEqual([]);
  });
});
