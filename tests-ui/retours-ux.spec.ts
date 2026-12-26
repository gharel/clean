// Retours UX du 23 décembre 2026 (spec 043) : aperçu accordé à la sélection, gestes toujours en
// vue, suite du nettoyage, fenêtre étroite, notes de version. Toujours le faux cœur.
import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";

const appels = (page: Page) =>
  page.evaluate(() => (window as unknown as { __appels: { commande: string; args: unknown }[] }).__appels);
const deborde = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
const lancerNettoyage = (page: Page) => page.locator("#barre-action").getByRole("button", { name: "Lancer le nettoyage" });

async function nettoyage(page: Page, scenario = "") {
  await page.goto(`/${scenario}#vider`);
  await expect(page.locator('#ecran-vider [data-quand="nettoyage"]')).toHaveText("Dernière analyse\u00a0: à l’instant", { timeout: 10_000 });
}

/** Deux caches seulement : la sélection d'office ne tient pas dans la corbeille du faux cœur. */
async function petiteSelection(page: Page) {
  await page.locator("#barre-action").getByRole("button", { name: "Tout décocher" }).click();
  for (const nom of ["Cache npm", "Fichiers temporaires"]) await page.getByLabel(`Cocher ${nom}`).check();
}

async function doublons(page: Page) {
  await page.goto("/#doublons");
  await page.getByRole("button", { name: "Chercher les doublons" }).click();
  await expect(page.locator("#doublons-resultat .doublon").first()).toBeVisible({ timeout: 20_000 });
}

test.describe("aperçu accordé à la sélection", () => {
  test("Nettoyage : une case change, l’aperçu se referme et rien ne part", async ({ page }) => {
    await nettoyage(page);
    const npm = page.getByLabel("Cocher Cache npm");
    await petiteSelection(page);
    await lancerNettoyage(page).click();
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    await npm.scrollIntoViewIfNeeded();
    const avant = (await npm.boundingBox())?.y ?? 0;
    await npm.uncheck();
    await expect(page.locator("#dlg-apercu")).toBeHidden();
    // La ligne cliquée ne saute pas, et la barre de sélection reprend sa place.
    await expect(npm).toBeFocused();
    expect(Math.abs(((await npm.boundingBox())?.y ?? 0) - avant)).toBeLessThan(3);
    await expect(lancerNettoyage(page)).toBeVisible();
    expect((await appels(page)).filter((a) => a.commande === "executer")).toEqual([]);

    // Le nouvel aperçu ne contient plus l'élément décoché.
    await lancerNettoyage(page).click();
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    const demandes = (await appels(page)).filter((a) => a.commande === "preparer").map((a) => (a.args as { regles: string[] }).regles);
    expect(demandes).toHaveLength(2);
    expect(demandes[0]).toContain("npm");
    expect(demandes[1]).not.toContain("npm");
  });

  test("Nettoyage : un aperçu refermé pendant sa préparation ne revient pas", async ({ page }) => {
    await nettoyage(page, "?scenario=apercu-lent");
    await lancerNettoyage(page).click();
    await expect(page.locator("#apercu-groupes").getByRole("progressbar")).toBeVisible();
    await page.getByLabel("Cocher Cache npm").uncheck();
    await expect(page.locator("#dlg-apercu")).toBeHidden();
    // Un second aperçu part tout de suite : la réponse du premier, en retard, ne s'y affiche pas.
    await page.locator("#barre-action").getByRole("button", { name: "Tout décocher" }).click();
    await page.getByLabel("Cocher Fichiers temporaires").check();
    await lancerNettoyage(page).click();
    await expect(page.locator("#apercu-valider")).toBeEnabled({ timeout: 60_000 });
    await expect(page.locator("#apercu-groupes h3")).toHaveCount(1);
    await expect(page.locator("#apercu-groupes h3")).toContainText("Fichiers temporaires");
    await page.waitForTimeout(3000);
    await expect(page.locator("#apercu-groupes h3")).toHaveCount(1);
  });

  test("« Cocher ce qui se recrée seul » referme aussi l’aperçu ; changer d’écran ou de filtre, non", async ({ page }) => {
    await nettoyage(page);
    await petiteSelection(page);
    await lancerNettoyage(page).click();
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    await page.locator('.laterale [data-ecran="journal"]').click();
    await page.locator('.laterale [data-ecran="vider"]').click();
    await page.locator('#filtre-familles [data-famille="jeux"]').click();
    await page.locator('#filtre-familles [data-famille="tout"]').click();
    await expect(page.locator("#dlg-apercu")).toBeVisible();
    await page.locator("#cocher-recree").click();
    await expect(page.locator("#dlg-apercu")).toBeHidden();
  });

  test("Doublons : une copie décochée referme l’aperçu", async ({ page }) => {
    await doublons(page);
    await page.locator("#doublons-selection").getByRole("button", { name: "Retirer les doublons" }).click();
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    await expect(page.locator("#doublons-selection")).toBeHidden();
    await page.locator("[data-copie]:checked").first().click();
    await expect(page.locator("#dlg-apercu")).toBeHidden();
    await expect(page.locator("#doublons-selection")).toBeVisible();
    expect((await appels(page)).filter((a) => a.commande === "executer")).toEqual([]);
  });

  test("un aperçu resté ouvert dans Doublons laisse la place à celui du Nettoyage", async ({ page }) => {
    await doublons(page);
    await page.locator("#doublons-selection").getByRole("button", { name: "Retirer les doublons" }).click();
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    await page.locator('.laterale [data-ecran="vider"]').click();
    await lancerNettoyage(page).click();
    await expect(page.locator("#ecran-vider #dlg-apercu")).toBeVisible();
    await expect(page.locator("#barre-action")).toBeHidden();
  });
});

test.describe("aperçu accordé aux cases, autres écrans (0.18.1)", () => {
  const LICENCES = "J’accepte les conditions de licence de ces programmes";

  test("Mises à jour : une case change, l’aperçu se referme ; le nouveau ne lance que la sélection", async ({ page }) => {
    await page.goto("/#maj");
    await page.getByRole("button", { name: "Chercher les mises à jour des logiciels" }).click();
    await page.getByRole("button", { name: "Mettre à jour 4 programmes" }).click();
    const apercu = page.locator("#dlg-maj");
    await expect(apercu).toBeVisible();
    await apercu.getByLabel(LICENCES).check();
    // Accepter les licences n'est pas un choix de programme : l'aperçu reste.
    await expect(apercu).toBeVisible();
    const cases = page.locator("#liste-logiciels [data-logiciel]:checked");
    const retire = await cases.first().getAttribute("data-logiciel");
    const premiere = page.locator(`[data-logiciel="${retire}"]`);
    await premiere.uncheck();
    await expect(apercu).toBeHidden();
    await expect(premiere).toBeFocused();
    expect((await appels(page)).filter((a) => a.commande === "mettre_a_jour_logiciels")).toEqual([]);

    await page.getByRole("button", { name: "Mettre à jour 3 programmes" }).click();
    await expect(apercu.locator(".maj-confirmation li")).toHaveCount(3);
    await apercu.getByLabel(LICENCES).check();
    await apercu.locator("#maj-lancer").click();
    await expect(page.locator('[data-activite="maj"] .activite__titre strong')).toHaveText("Mises à jour terminées", { timeout: 15_000 });
    const lancees = JSON.stringify((await appels(page)).filter((a) => a.commande === "mettre_a_jour_logiciels").map((a) => a.args));
    expect(lancees).not.toBe("[]");
    expect(lancees).not.toContain(retire);
  });

  test("Mises à jour : la barre et « Ne plus proposer » referment aussi l’aperçu", async ({ page }) => {
    await page.goto("/#maj");
    await page.getByRole("button", { name: "Chercher les mises à jour des logiciels" }).click();
    const apercu = page.locator("#dlg-maj");
    await page.getByRole("button", { name: "Mettre à jour 4 programmes" }).click();
    await expect(apercu).toBeVisible();
    await page.locator("#action-logiciels").getByRole("button", { name: "Tout cocher" }).click();
    await expect(apercu).toBeHidden();
    await page.locator("#action-logiciels").getByRole("button", { name: "Réinitialiser" }).click();
    await page.getByRole("button", { name: "Mettre à jour 4 programmes" }).click();
    await expect(apercu).toBeVisible();
    const id = await page.locator("#liste-logiciels [data-logiciel]:checked").first().getAttribute("data-logiciel");
    await page.locator(`[data-ecarter="${id}"]`).click();
    await expect(apercu).toBeHidden();
    await expect(page.getByRole("button", { name: "Mettre à jour 3 programmes" })).toBeVisible();
  });

  test("Démarrage : un interrupteur change, l’aperçu du lot se referme sans rien régler d’autre", async ({ page }) => {
    await page.goto("/?scenario=demarrage-tout#demarrage");
    await page.getByRole("button", { name: "Désactiver les entrées conseillées (5)" }).click();
    const apercu = page.locator("#apercu-demarrage");
    await expect(apercu).toBeVisible();
    // Une entrée de votre compte : l'interrupteur agit tout de suite, sans invite.
    await page.locator(".entree--reglable:not(:has(.demarrage__droits)) [data-entree]").first().click();
    await expect(apercu).toBeHidden();
    await expect(page.locator(".entree__retour .entree__fait")).toHaveCount(1);
    expect((await appels(page)).filter((a) => a.commande === "lot_demarrage")).toEqual([]);
  });

  test("Dépôts git : une case change, l’aperçu se met à jour, et le retrait ne prend que les cases cochées", async ({ page }) => {
    await page.goto("/?scenario=depots#depots");
    await page.locator("#depots-barre").getByRole("button", { name: /^Retirer/ }).click();
    const lignes = page.locator("#apercu-depots .depots__apercu li");
    const avant = await lignes.count();
    expect(avant).toBeGreaterThan(1);
    await page.locator("#liste-depots [data-identite]:checked").first().click();
    await expect(lignes).toHaveCount(avant - 1);
    await page.locator("#apercu-depots").getByRole("button", { name: "Retirer les éléments cochés" }).click();
    await expect(page.locator('#activites [data-activite="depots"]')).toContainText("Fait");
    const envoi = (await appels(page)).find((a) => a.commande === "nettoyer_depots")?.args as { cles: string[] };
    expect(envoi.cles).toHaveLength(avant - 1);
  });
});

for (const [largeur, hauteur] of [[320, 640], [390, 844], [1280, 800]]) {
  test(`aperçu, ${largeur} px : les deux boutons restent en vue du haut au bas de la page`, async ({ page }) => {
    await page.setViewportSize({ width: largeur, height: hauteur });
    await nettoyage(page);
    await petiteSelection(page);
    await lancerNettoyage(page).click();
    const apercu = page.locator("#dlg-apercu");
    const valider = page.locator("#apercu-valider");
    await expect(valider).toBeEnabled();
    await expect(page.locator("#barre-action")).toBeHidden();
    for (const y of [0, 1200, 1e6]) {
      await page.evaluate((v) => window.scrollTo(0, v), y);
      await expect(valider).toBeInViewport({ ratio: 1 });
      await expect(apercu.getByRole("button", { name: "Modifier la sélection" })).toBeInViewport({ ratio: 1 });
    }
    // En bas de page, le pied ne couvre pas la dernière ligne.
    const pied = await apercu.locator(".apercu-ecran__pied").boundingBox();
    const fin = await page.locator("#familles").boundingBox();
    const onglets = page.locator(".onglets-bas");
    if (await onglets.isVisible()) expect((pied?.y ?? 0) + (pied?.height ?? 0)).toBeLessThanOrEqual((await onglets.boundingBox())?.y ?? 0);
    expect((fin?.y ?? 0) + (fin?.height ?? 0)).toBeLessThanOrEqual(pied?.y ?? 0);
    expect(await deborde(page)).toBe(false);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  });
}

test("après un nettoyage : la place se libère au vidage, qui est à un clic", async ({ page }) => {
  await nettoyage(page);
  await petiteSelection(page);
  await lancerNettoyage(page).click();
  await page.locator("#apercu-valider").click();
  const activite = page.locator('[data-activite="corbeille"]');
  await expect(activite.locator("[data-suite]")).toContainText("La place sera libérée quand vous viderez la corbeille.");
  expect((await new AxeBuilder({ page }).include("#activites").analyze()).violations).toEqual([]);
  await activite.getByRole("button", { name: "Vider la corbeille" }).click();
  // La même confirmation que partout ailleurs, qui nomme les deux gestes définitifs.
  await expect(page.locator("#vider-texte")).toContainText("Deux gestes de Clean ne s’annulent pas\u00a0: celui-ci, et le retrait des données inutilisées de Docker.");
  await page.locator("#vider-valider").click();
  await expect(page.locator('[data-activite="vidage"]')).toContainText("La corbeille est vide.");
  await expect(activite).toBeVisible();
  await expect(activite.locator("[data-suite]")).toHaveCount(0);
});

test("Sécurité : « Rien à signaler » seulement sans aucun secret à surveiller", async ({ page }) => {
  await page.goto("/#securite");
  await page.getByRole("button", { name: "Tout vérifier" }).click();
  const activite = page.locator('[data-activite="securite"]');
  await expect(activite.locator(".activite__titre strong")).toHaveText("2 secrets à surveiller");
  await expect(activite).toContainText("0 secret à protéger, 2 secrets à surveiller, 0 programme à vérifier parmi les ports.");
  await expect(page.locator("#tuiles-securite")).toContainText("2 à surveiller");

  await page.goto("/?scenario=securite-vide#securite");
  await page.getByRole("button", { name: "Tout vérifier" }).click();
  await expect(activite.locator(".activite__titre strong")).toHaveText("Rien à signaler pour les secrets et les ports");
  await expect(activite).toContainText("Les exclusions de Defender ne sont pas lues");
  await page.getByRole("button", { name: "Lire les exclusions…" }).click();
  await expect(page.locator("#liste-exclusions")).toContainText("Aucune exclusion");
  await page.getByRole("button", { name: "Tout vérifier" }).click();
  await expect(activite.locator(".activite__titre strong")).toHaveText("Rien à signaler");
});

test("Sécurité : une lecture en échec ou arrêtée n’est jamais « Rien à signaler » (spec 044)", async ({ page }) => {
  const activite = page.locator('[data-activite="securite"]');
  const titre = activite.locator(".activite__titre strong");
  const tuiles = page.locator("#tuiles-securite");

  await page.goto("/?scenario=securite-echec#securite");
  await page.getByRole("button", { name: "Tout vérifier" }).click();
  await expect(titre).toHaveText("Vérification incomplète");
  await expect(activite).toContainText("La recherche des secrets a échoué. Les ports n’ont pas pu être lus.");
  await expect(activite).not.toContainText("0 secret");
  await expect(tuiles).toContainText("Recherche impossible");
  await expect(tuiles).toContainText("Lecture impossible");
  await expect(tuiles.locator(".securite-tuile--bien")).toHaveCount(0);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);

  await page.goto("/?scenario=ports-echec#securite");
  await page.getByRole("button", { name: "Tout vérifier" }).click();
  await expect(titre).toHaveText("Vérification incomplète");
  await expect(activite).toContainText("0 secret à protéger");
  await expect(activite).toContainText("Les ports n’ont pas pu être lus.");

  await page.goto("/?scenario=secrets-lents#securite");
  await page.getByRole("button", { name: "Tout vérifier" }).click();
  await page.locator("[data-action='arreter-secrets']").click();
  await expect(titre).toHaveText("Vérification incomplète");
  await expect(activite).toContainText("La recherche des secrets a été arrêtée avant la fin.");
  await expect(tuiles).toContainText("Recherche arrêtée");
  await expect(page.locator("#liste-secrets")).toHaveText("Aucun secret trouvé avant l’arrêt\u00a0: le reste n’a pas été lu.");
  await expect(page.locator("#liste-secrets .vide--bien")).toHaveCount(0);
});

test("Sécurité : les fichiers non lus et les exclusions larges sont dits", async ({ page }) => {
  await page.goto("/?scenario=securite#securite");
  await page.getByRole("button", { name: "Tout vérifier" }).click();
  const activite = page.locator('[data-activite="securite"]');
  await expect(activite).toContainText("6 fichiers n’ont pas été lus.");
  await expect(page.locator("#resume-secrets")).toContainText("2 refusés par Windows");
  await page.getByRole("button", { name: "Lire les exclusions…" }).click();
  await expect(page.locator("#tuiles-securite")).toContainText("2 exclusions larges");
  await page.getByRole("button", { name: "Tout vérifier" }).click();
  await expect(activite).toContainText("2 exclusions larges de Defender.");
});

test("Bilan : « Tout analyser » ne dit pas « Tout est analysé » quand la Sécurité n’a pas pu être lue", async ({ page }) => {
  await page.goto("/?scenario=securite-echec#bilan");
  await page.locator("[data-action='tout-analyser']").first().click();
  await expect(page.locator('[data-activite="tout-analyser"]')).toContainText("2 analyses n’ont pas abouti", { timeout: 30_000 });
});

for (const largeur of [320, 360, 390]) {
  test(`${largeur} px : le Démarrage garde la largeur de ses textes, les gros fichiers leur chemin`, async ({ page }) => {
    await page.setViewportSize({ width: largeur, height: 844 });
    await page.goto("/#demarrage");
    const droits = page.locator(".demarrage__droits").first();
    await expect(droits).toBeVisible();
    const entree = page.locator(".entree--reglable", { has: page.locator(".demarrage__droits") }).first();
    const corps = await entree.locator(".entree__corps").boundingBox();
    const mention = await droits.boundingBox();
    expect(corps?.width ?? 0).toBeGreaterThan(largeur * 0.45);
    expect(mention?.y ?? 0).toBeGreaterThanOrEqual((corps?.y ?? 0) + (corps?.height ?? 0));
    expect(await deborde(page)).toBe(false);

    await page.goto("/#disque");
    await page.getByRole("button", { name: "Analyser C:" }).first().click();
    const rangs = page.locator("#gros-espace .rang--gros");
    await expect(rangs.first()).toBeVisible({ timeout: 20_000 });
    const etat = await rangs.evaluateAll((liste) =>
      liste.map((r, i) => {
        const coupes = [...r.querySelectorAll<HTMLElement>(".rang__nom, .rang__meta")].some((t) => t.scrollWidth > t.clientWidth + 1);
        const suivant = liste[i + 1]?.getBoundingClientRect().top ?? Infinity;
        const famille = r.querySelector(".rang__famille")?.getBoundingClientRect().right ?? 0;
        const bouton = r.querySelector("button")?.getBoundingClientRect().left ?? Infinity;
        return { coupes, chevauche: r.getBoundingClientRect().bottom > suivant + 1 || famille > bouton };
      }),
    );
    expect(etat.filter((e) => e.coupes || e.chevauche)).toEqual([]);
    expect(await deborde(page)).toBe(false);
  });
}

test("menu entier à la taille d’ouverture de la fenêtre (1200 × 820)", async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 820 });
  await page.goto("/#demarrage");
  const menu = page.locator(".laterale");
  await expect(menu).toContainText("Clean n’envoie rien.");
  await expect(menu).toContainText("Clean cherche sa nouvelle version sur GitHub à l’ouverture");
  expect(await menu.evaluate((n) => n.scrollHeight - n.clientHeight)).toBeLessThanOrEqual(0);
});

test("« 0 octet » au singulier dans le Journal et les Réglages", async ({ page }) => {
  await page.goto("/#journal");
  await expect(page.locator("#corbeille-vide")).toBeVisible();
  await expect(page.locator("#ecran-journal [data-corbeille]").first()).toHaveText("0\u00a0octet");
  await page.locator('.laterale [data-ecran="reglages"]').click();
  await expect(page.locator("#note-taille")).toContainText("dont 0\u00a0octet occupé.");
});

for (const [largeur, theme] of [[320, "light"], [390, "dark"], [1280, "light"]] as const) {
  test(`notes de version, ${largeur} px : ouvertes depuis les Réglages, la dernière d’abord`, async ({ page }) => {
    await page.setViewportSize({ width: largeur, height: 800 });
    await page.emulateMedia({ colorScheme: theme });
    await page.goto("/#reglages");
    const bouton = page.getByRole("button", { name: "Notes de version" });
    await bouton.click();
    const fenetre = page.getByRole("dialog", { name: "Notes de version" });
    await expect(fenetre).toBeVisible();
    const version = await page.locator("[data-version]").last().textContent();
    await expect(fenetre.locator(".notes-derniere h3")).toHaveText(`Version ${version}`);
    expect((await new AxeBuilder({ page }).include("dialog.notes-version").analyze()).violations).toEqual([]);
    expect(await fenetre.locator(".notes-corps").evaluate((n) => n.scrollWidth - n.clientWidth)).toBeLessThanOrEqual(0);
    await page.keyboard.press("Escape");
    await expect(fenetre).toHaveCount(0);
    await expect(bouton).toBeFocused();
  });
}
