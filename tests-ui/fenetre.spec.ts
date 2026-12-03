// La fenêtre de Clean, avec le faux cœur (src/api-simulee.ts) : parcours complet, garde-fous de
// l'interface, accessibilité, largeurs et thèmes.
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

async function finDeMesure(page: Page) {
  await expect(page.locator("#note-vider")).toContainText("mesuré à l’instant", { timeout: 10_000 });
}

test("affiche la dernière mesure tout de suite, puis la nouvelle au fil de l’eau", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/");
  await expect(page.locator("#note-vider")).toContainText(/il y a 3 jours|analyse en cours/);
  await expect(page.locator(".ligne").first()).toBeVisible();
  await expect(page.locator("#note-vider")).toContainText("analyse en cours");
  await finDeMesure(page);
  await expect(page.locator('.ligne[data-id="rust-target"] .ligne__taille')).toHaveText("91,4 Go");
  await expect(page.locator("#disque-libre")).toContainText("180,3 Go");
  expect(erreurs).toEqual([]);
});

test("premier lancement : l’analyse remplit l’écran", async ({ page }) => {
  await page.goto("/?scenario=premier");
  await expect(page.locator("#note-vider")).toContainText(/analyse en cours|mesuré à l’instant/);
  await finDeMesure(page);
  await expect(page.locator(".ligne")).toHaveCount(16);
});

test("parcours complet : cocher, voir ce qui part, corbeille, journal, vidage", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/");
  await finDeMesure(page);
  await expect(page.locator("#barre-action")).toBeHidden();

  await page.getByLabel("Cocher Cache npm").check();
  await page.getByLabel("Cocher Fichiers temporaires").check();
  await expect(page.locator("#barre-action")).toBeVisible();
  await expect(page.locator("#action-texte")).toContainText("2 emplacements");

  await page.getByRole("button", { name: "Voir ce qui part" }).click();
  const dialogue = page.locator("#dlg-apercu");
  await expect(dialogue).toBeVisible();
  await expect(dialogue.locator("#apercu-titre")).toContainText("à la corbeille ?");
  await expect(dialogue).toContainText("Laissé en place : exclu par la règle");
  const valider = dialogue.locator("#apercu-valider");
  await expect(valider).toBeEnabled();
  await valider.click();
  await expect(dialogue.locator("#apercu-titre")).toContainText("dans la corbeille");
  await expect(dialogue).toContainText("312 Mo non retirés");
  await expect(valider).toHaveText("Fermer");
  await expect(dialogue.locator("[data-fermer]")).toBeHidden();
  await valider.click();
  await expect(dialogue).toBeHidden();
  await expect(page.locator("#barre-action")).toBeHidden();

  // La fenêtre n'a envoyé que des noms de règles et un identifiant d'aperçu.
  const liste = await appels(page);
  const preparer = liste.find((a) => a.commande === "preparer");
  expect(preparer?.args).toEqual({ regles: ["npm", "temp"] });
  const executer = liste.find((a) => a.commande === "executer");
  expect(Object.keys(executer?.args as object)).toEqual(["id"]);
  expect(JSON.stringify(liste)).not.toContain("\\\\");

  await page.locator('.laterale [data-ecran="journal"], .onglets-bas [data-ecran="journal"]').first().click();
  await expect(page.locator("#historique")).toContainText("Cache npm");
  await expect(page.locator("#historique")).toContainText("Fichiers temporaires");

  const vider = page.locator('#ecran-journal [data-action="vider-corbeille"]');
  await expect(vider).toBeEnabled();
  await vider.click();
  const confirmation = page.locator("#dlg-vider");
  await expect(confirmation).toContainText("supprimés définitivement");
  await confirmation.locator("#vider-valider").click();
  await expect(page.locator("#statut-journal")).toContainText("récupérés");
  await expect(vider).toBeDisabled();
  expect(erreurs).toEqual([]);
});

test("un programme lancé depuis la cible bloque l’action", async ({ page }) => {
  await page.goto("/?scenario=programme");
  await finDeMesure(page);
  await page.getByLabel("Cocher Outils lancés par npx").check();
  await page.getByRole("button", { name: "Voir ce qui part" }).click();
  await expect(page.locator("#apercu-alertes")).toContainText("Fermez d’abord : node.exe (18 fois)");
  await expect(page.locator("#apercu-valider")).toBeDisabled();
});

test("une corbeille trop petite bloque l’action", async ({ page }) => {
  await page.goto("/?scenario=trop-gros");
  await finDeMesure(page);
  await page.getByLabel("Cocher Cache uv").check();
  await page.getByRole("button", { name: "Voir ce qui part" }).click();
  await expect(page.locator("#apercu-alertes")).toContainText("Tout ne tient pas dans la corbeille");
  await expect(page.locator("#apercu-valider")).toBeDisabled();
});

test("un refus du cœur est dit, et l’aperçu se refait", async ({ page }) => {
  await page.goto("/?scenario=refus");
  await finDeMesure(page);
  await page.getByLabel("Cocher Cache npm").check();
  await page.getByRole("button", { name: "Voir ce qui part" }).click();
  await page.locator("#apercu-valider").click();
  await expect(page.locator("#apercu-alertes")).toContainText("Rien n’a été déplacé");
  await expect(page.locator("#apercu-valider")).toHaveText("Revoir l’aperçu");
});

test("aucune case n’est cochée d’office ; « Cocher tout ce qui se recrée seul » ne coche que le vert", async ({ page }) => {
  await page.goto("/");
  await finDeMesure(page);
  await expect(page.locator(".case:checked")).toHaveCount(0);
  await page.getByRole("button", { name: "Cocher tout ce qui se recrée seul" }).click();
  await expect(page.getByLabel("Cocher Modèles Hugging Face")).not.toBeChecked();
  await expect(page.getByLabel("Cocher Cache uv")).toBeChecked();
  await expect(page.getByLabel("Cocher Magasin pnpm")).toBeDisabled();
});

test("un seul emplacement : la fenêtre envoie une clé opaque, jamais un chemin", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/");
  await finDeMesure(page);
  const ligne = page.locator('.ligne[data-id="rust-target"]');
  await expect(ligne.locator(".ligne__meta")).toContainText("1 projet dormant");
  await ligne.locator("[data-deplier]").click();
  await expect(ligne.locator(".enfant")).toHaveCount(2);
  await expect(ligne.locator(".enfant", { hasText: "projet-b" })).toContainText("Projet dormant");
  await page.getByLabel("Cocher projet-b").check();
  const caseRegle = page.getByLabel("Cocher Dossiers de build Rust (target)");
  expect(await caseRegle.evaluate((c: HTMLInputElement) => c.indeterminate)).toBe(true);
  await expect(page.locator("#action-texte")).toContainText("30,0 Go");
  await expect(page.locator("#action-texte")).toContainText("1 emplacement");
  await page.getByRole("button", { name: "Voir ce qui part" }).click();
  await expect(page.locator("#apercu-groupes")).toContainText("projet-b");
  await expect(page.locator("#apercu-groupes")).not.toContainText("projet-rust");
  const preparer = (await appels(page)).find((a) => a.commande === "preparer");
  const choix = (preparer?.args as { regles: string[] }).regles;
  expect(choix).toHaveLength(1);
  expect(choix[0]).toMatch(/^rust-target\/[0-9a-f]+$/);
  await page.keyboard.press("Escape");
  // Cocher la règle entière coche ses deux projets, et l'envoie comme « rust-target ».
  await caseRegle.check();
  await expect(page.getByLabel("Cocher projet-rust")).toBeChecked();
  expect(erreurs).toEqual([]);
});

test("jeux et couches partagées : montrés, jamais cochables ; le bouton ouvre le lanceur", async ({ page }) => {
  await page.goto("/");
  await finDeMesure(page);
  const steam = page.locator('.ligne[data-id="steam"]');
  await expect(steam.locator("input")).toHaveCount(0);
  await steam.locator("[data-deplier]").click();
  await expect(steam.locator("input")).toHaveCount(0);
  await expect(steam).toContainText("Dernière partie le");
  await page.getByRole("button", { name: "Désinstaller avec Steam : Jeu de course" }).click();
  const lien = (await appels(page)).find((a) => a.commande === "ouvrir_lien");
  expect((lien?.args as { regle: string }).regle).toBe("steam");
  expect(JSON.stringify(lien?.args)).not.toContain("\\\\");
  const ollama = page.locator('.ligne[data-id="ollama"]');
  await ollama.locator("[data-deplier]").click();
  await expect(ollama.locator(".enfant", { hasText: "Couches partagées" }).locator("input")).toHaveCount(0);
  await expect(page.getByLabel("Cocher Modèle A")).toBeEnabled();
  // Les caches d'une même appli tiennent sur une ligne, cochée d'un coup.
  const applis = page.locator('.ligne[data-id="caches-applis"]');
  await applis.locator("[data-deplier]").click();
  await expect(applis.locator(".enfant")).toHaveCount(3);
  await expect(applis.locator(".enfant", { hasText: "Claude" })).toContainText("Cache, Code Cache");
  await page.getByLabel("Cocher Claude", { exact: true }).check();
  await expect(page.locator("#action-texte")).toContainText("2 emplacements");
});

test("le lanceur qui refuse de s’ouvrir est dit", async ({ page }) => {
  await page.goto("/?scenario=lien");
  await finDeMesure(page);
  await page.locator('.ligne[data-id="steam"] [data-deplier]').click();
  await page.getByRole("button", { name: "Désinstaller avec Steam : Jeu de stratégie" }).click();
  await expect(page.locator("#statut-vider")).toContainText("Impossible d’ouvrir l’outil");
});

test("clavier seul : cocher, ouvrir l’aperçu, Échap le ferme", async ({ page }) => {
  await page.goto("/");
  await finDeMesure(page);
  const caseNpm = page.getByLabel("Cocher Cache npm");
  await caseNpm.focus();
  await page.keyboard.press("Space");
  await expect(caseNpm).toBeChecked();
  await expect(caseNpm).toBeFocused();
  await page.getByRole("button", { name: "Voir ce qui part" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#dlg-apercu")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("#dlg-apercu")).toBeHidden();
});

for (const largeur of [320, 390, 820, 1440]) {
  for (const theme of ["light", "dark"] as const) {
    test(`${largeur} px, thème ${theme === "light" ? "clair" : "sombre"} : accessible, sans débordement`, async ({ page }) => {
      const erreurs = erreursConsole(page);
      await page.setViewportSize({ width: largeur, height: 900 });
      await page.emulateMedia({ colorScheme: theme });
      await page.goto("/");
      await finDeMesure(page);
      await page.getByLabel("Cocher Cache npm").check();
      await page.locator('[data-deplier="rust-target"]').click();
      await page.locator('[data-deplier="steam"]').click();
      await page.getByLabel("Cocher projet-b").check();

      const deborde = () =>
        page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
      expect(await deborde()).toBe(false);
      const axe = await new AxeBuilder({ page }).analyze();
      expect(axe.violations.map((v) => `${v.id} : ${v.nodes.map((n) => n.target).join(" | ")}`)).toEqual([]);

      await page.getByRole("button", { name: "Voir ce qui part" }).click();
      await expect(page.locator("#apercu-valider")).toBeEnabled();
      expect(await deborde()).toBe(false);
      const axeDialogue = await new AxeBuilder({ page }).include("#dlg-apercu").analyze();
      expect(axeDialogue.violations.map((v) => v.id)).toEqual([]);
      await page.keyboard.press("Escape");

      await page.goto("/#journal");
      await expect(page.locator("#titre-journal")).toBeVisible();
      expect(await deborde()).toBe(false);
      const axeJournal = await new AxeBuilder({ page }).analyze();
      expect(axeJournal.violations.map((v) => v.id)).toEqual([]);
      expect(erreurs).toEqual([]);
    });
  }
}
