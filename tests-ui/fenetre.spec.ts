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
  await expect(page.locator('#ecran-vider [data-quand="nettoyage"]')).toHaveText("Dernière analyse\u00a0: à l’instant", { timeout: 10_000 });
}

/** Attend la fin des transitions CSS en cours (pas des animations sans fin) : axe lirait sinon une couleur
 * intermédiaire, par exemple un bouton qui passe de « principal » à « destructif ». */
async function finDesTransitions(page: Page) {
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((a) => a instanceof CSSTransition)
        .map((a) => a.finished.catch(() => undefined)),
    ),
  );
}

/** Les projets dormants sont cochés d'office : on part d'une sélection vide. */
async function toutDecocher(page: Page) {
  await page.locator("#barre-action").getByRole("button", { name: "Tout décocher" }).click();
  await expect(page.locator("#barre-action").getByRole("button", { name: "Lancer le nettoyage" })).toBeDisabled();
}

test("affiche la dernière mesure tout de suite, puis la nouvelle au fil de l’eau", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/#vider");
  await expect(page.locator('#ecran-vider [data-quand="nettoyage"]')).toContainText(/il y a 3\u00a0jours|Analyse en cours/);
  await expect(page.locator(".ligne").first()).toBeVisible();
  await expect(page.locator("#note-vider")).toContainText("analyse en cours");
  await finDeMesure(page);
  await expect(page.locator('.ligne[data-id="rust-target"] .ligne__taille')).toHaveText("91,4 Go");
  await expect(page.locator("#disque-libre")).toContainText("180,3 Go");
  expect(erreurs).toEqual([]);
});

test("premier lancement : l’analyse remplit l’écran", async ({ page }) => {
  await page.goto("/?scenario=premier#vider");
  await expect(page.locator("#note-vider")).toContainText(/analyse en cours|analysés en/);
  await finDeMesure(page);
  // 24 règles, dont deux vides (pnpm, Windows.old), masquées par défaut (spec 026).
  await expect(page.locator(".ligne")).toHaveCount(22);
  await expect(page.locator(".familles__caches")).toHaveText("2 éléments vides masqués (0\u00a0octet).");
});

test("parcours complet : cocher, voir l’aperçu, corbeille, journal, vidage", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/#vider");
  await finDeMesure(page);
  await toutDecocher(page);

  await page.getByLabel("Cocher Cache npm").check();
  await page.getByLabel("Cocher Fichiers temporaires").check();
  await expect(page.locator("#barre-action")).toBeVisible();
  await expect(page.locator("#barre-action .selection__compte")).toContainText("2 emplacements");

  await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
  const dialogue = page.locator("#dlg-apercu");
  await expect(dialogue).toBeVisible();
  await expect(dialogue.locator("#apercu-titre")).toContainText("à la corbeille ?");
  await expect(dialogue).toContainText("Laissé en place : exclu par la règle");
  const valider = dialogue.locator("#apercu-valider");
  await expect(valider).toBeEnabled();
  await valider.click();
  // Spec 025 : le dialogue se ferme, la mise à la corbeille se suit dans le panneau des activités.
  await expect(dialogue).toBeHidden();
  const activite = page.locator('[data-activite="corbeille"]');
  await expect(activite.locator(".activite__titre strong")).toContainText("dans la corbeille");
  await expect(activite.locator("[data-resume]")).toHaveText("4 éléments mis à la corbeille, 312\u00a0Mo non retirés.");
  // Le détail est replié : un clic le déplie.
  await activite.getByRole("button", { name: "Voir le détail" }).click();
  await expect(activite).toContainText("312\u00a0Mo non retirés");
  // Refus regroupés par raison, expliqués, à déplier ; le fichier déjà parti est compté à part.
  await expect(activite.locator("details summary")).toHaveText("Fichier en cours d’utilisation\u00a0: 2 éléments, 312\u00a0Mo");
  await expect(activite).toContainText("une fois ces programmes fermés");
  await expect(activite).toContainText("1 élément était déjà supprimé par son programme");
  await activite.locator("details summary").click();
  await expect(activite.locator("details li")).toHaveCount(2);
  await expect(activite.locator('.activite__etapes [data-etat="fait"]')).toHaveCount(2);
  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await finDesTransitions(page);
    expect((await new AxeBuilder({ page }).include("#activites").analyze()).violations).toEqual([]);
  }
  await activite.getByRole("button", { name: "Fermer" }).click();
  await expect(page.locator("#activites")).toBeHidden();
  await expect(page.locator("#barre-action").getByRole("button", { name: "Lancer le nettoyage" })).toBeDisabled();

  // La fenêtre n'a envoyé que des noms de règles et un identifiant d'aperçu.
  const liste = await appels(page);
  const preparer = liste.find((a) => a.commande === "preparer");
  expect(preparer?.args).toEqual({ regles: ["npm", "temp"], laisser: false });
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
  // Corbeille vide : dit en clair, plutôt qu'un bouton grisé (spec 022).
  await expect(vider).toBeHidden();
  await expect(page.locator("#corbeille-vide")).toHaveText("Corbeille vide");
  expect(erreurs).toEqual([]);
});

test("vidage en partie : le reste se retente d’un clic (spec 040)", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/?scenario=vidage-partiel#journal");
  await page.locator('#ecran-journal [data-action="vider-corbeille"]').click();
  await page.locator("#vider-valider").click();
  const activite = page.locator('[data-activite="vidage"]');
  await expect(activite.locator(".activite__titre strong")).toContainText("Corbeille vidée en partie");
  await expect(page.locator("#statut-journal")).toContainText("Fermez le programme qui l’utilise");
  await activite.getByRole("button", { name: "Réessayer" }).click();
  await expect(page.locator("#dlg-vider")).toBeVisible();
  await page.locator("#vider-valider").click();
  await expect(page.locator("#statut-journal")).toContainText("récupérés");
  expect(erreurs).toEqual([]);
});

test("vider la corbeille : progression dans le panneau, navigation libre (spec 025)", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/?scenario=vidage-lent#journal");
  const vider = page.locator('#ecran-journal [data-action="vider-corbeille"]');
  await expect(vider).toBeEnabled();
  await vider.click();
  await page.locator("#vider-valider").click();
  await expect(page.locator("#dlg-vider")).toBeHidden();
  const activite = page.locator('[data-activite="vidage"]');
  await expect(activite.getByRole("progressbar")).toBeVisible();
  await expect(activite.locator(".activite__pourcent")).toHaveText(/^\d+ %$/);
  await expect(activite.locator(".activite__temps")).toContainText("Écoulé");
  await expect(activite.locator(".activite__temps")).toContainText("Reste");
  // La navigation reste libre : aucun dialogue modal ouvert.
  await page.locator('.laterale [data-ecran="vider"]').click();
  await expect(page.locator("#ecran-vider")).toBeVisible();
  await expect(activite).toBeVisible();
  expect(await page.locator("dialog[open]").count()).toBe(0);
  await expect(activite.locator(".activite__titre strong")).toContainText("récupérés", { timeout: 20_000 });
  expect((await new AxeBuilder({ page }).include("#activites").analyze()).violations).toEqual([]);
  expect(erreurs).toEqual([]);
});

test("un programme lancé depuis la cible bloque l’action", async ({ page }) => {
  await page.goto("/?scenario=programme#vider");
  await finDeMesure(page);
  await toutDecocher(page);
  await page.getByLabel("Cocher Outils lancés par npx").check();
  await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
  const blocages = page.locator("#apercu-blocages");
  await expect(blocages).toContainText("Des programmes ouverts utilisent ces fichiers");
  await expect(blocages).toContainText("node.exe");
  // node.exe n'a pas de fenêtre : Clean ne propose pas de le fermer, seulement de laisser de côté.
  await expect(blocages).toContainText("À fermer vous-même");
  await expect(blocages.getByRole("button", { name: /Fermer/ })).toHaveCount(0);
  await expect(blocages.getByRole("button", { name: "Laisser ces éléments de côté" })).toBeVisible();
  await expect(page.locator("#apercu-valider")).toBeDisabled();
  await expect(page.locator("#apercu-raison")).toHaveText("Fermez d’abord : node.exe (18 fois).");
});

test("programmes qui bloquent : fermer poliment celui qui a une fenêtre, laisser de côté l’autre (spec 023)", async ({
  page,
}) => {
  const erreurs = erreursConsole(page);
  await page.goto("/?scenario=programme#vider");
  await finDeMesure(page);
  await toutDecocher(page);
  await page.getByLabel("Cocher Outils lancés par npx").check();
  await page.getByLabel("Cocher Cache npm").check();
  await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
  const blocages = page.locator("#apercu-blocages");
  await expect(blocages.locator(".bloquants__liste li")).toHaveCount(2);
  await expect(blocages).toContainText("ne force jamais");
  for (const theme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await finDesTransitions(page);
    expect((await new AxeBuilder({ page }).include("#dlg-apercu").analyze()).violations).toEqual([]);
  }

  await blocages.getByRole("button", { name: "Fermer le programme" }).click();
  await expect(blocages).toContainText("Fermé à votre demande : Editeur.exe");
  await expect(blocages.locator(".bloquants__liste li")).toHaveCount(1);
  const ferme = (await appels(page)).find((a) => a.commande === "fermer_bloquants")?.args as { id: number };
  expect(typeof ferme.id).toBe("number");

  await blocages.getByRole("button", { name: "Laisser ces éléments de côté" }).click();
  await expect(blocages).toContainText("Fichiers des programmes ouverts laissés en place");
  await expect(page.locator("#apercu-groupes")).toContainText("utilisé par node.exe");
  await expect(page.locator("#apercu-valider")).toBeEnabled();
  const preparations = (await appels(page)).filter((a) => a.commande === "preparer").map((a) => (a.args as { laisser: boolean }).laisser);
  // Spec 025 : laisser de côté ne remesure pas ; il reprend l'aperçu par son numéro.
  expect(preparations).toEqual([false, false]);
  const laisse = (await appels(page)).find((a) => a.commande === "laisser_de_cote")?.args as { id: number };
  expect(typeof laisse.id).toBe("number");
  expect(erreurs).toEqual([]);
});

test("préparation de l’aperçu : barre et pourcentage qui ne reculent pas (spec 023)", async ({ page }) => {
  await page.goto("/?scenario=apercu-lent#vider");
  await finDeMesure(page);
  await toutDecocher(page);
  await page.locator('[data-deplier="rust-target"]').click();
  await page.getByLabel("Cocher projet-b").check();
  await page.getByLabel("Cocher Cache npm").check();
  await page.locator("#barre-action").getByRole("button", { name: "Lancer le nettoyage" }).click();
  const barre = page.locator("#apercu-groupes").getByRole("progressbar", { name: "Préparation de l’aperçu" });
  await expect(barre).toBeVisible();
  await expect(page.locator("#apercu-groupes")).toContainText("fichiers mesurés");
  const valeurs: number[] = [];
  for (let i = 0; i < 6; i++) {
    if (!(await barre.count())) break;
    const v = await barre.getAttribute("aria-valuenow", { timeout: 1000 }).catch(() => null);
    if (v === null) break;
    valeurs.push(Number(v));
    await page.waitForTimeout(300);
  }
  expect(valeurs.length).toBeGreaterThan(1);
  expect(valeurs.every((v, i) => i === 0 || v >= valeurs[i - 1])).toBe(true);
  expect(Math.max(...valeurs)).toBeGreaterThan(0);
  await expect(page.locator("#apercu-valider")).toBeEnabled({ timeout: 60_000 });
});

test("une corbeille trop petite bloque l’action, et s’agrandit depuis l’aperçu", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/?scenario=trop-gros#vider");
  await finDeMesure(page);
  await toutDecocher(page);
  await page.getByLabel("Cocher Cache uv").check();
  await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
  await expect(page.locator("#apercu-blocages")).toContainText("Tout ne tient pas dans la corbeille");
  await expect(page.locator("#apercu-valider")).toBeDisabled();
  // Spec 022 : le bouton et la raison du blocage se voient sans défiler.
  await expect(page.locator("#apercu-raison")).toHaveText(/^Tout ne tient pas dans la corbeille\s?: .+\.$/);
  await expect(page.locator("#apercu-valider")).toBeInViewport();
  await expect(page.locator("#apercu-raison")).toBeInViewport();
  const agrandir = page.getByRole("button", { name: "Agrandir la corbeille à 48 Go" });
  await expect(page.locator("#apercu-blocages")).toContainText("ne réserve aucune place");
  await agrandir.click();
  // L'aperçu est refait : plus de blocage, et le cœur n'a reçu qu'une taille de la liste.
  await expect(page.locator("#apercu-valider")).toBeEnabled();
  await expect(page.locator("#apercu-blocages")).not.toContainText("Tout ne tient pas");
  await expect(page.locator("#apercu-raison")).toBeHidden();
  const demande = (await appels(page)).find((a) => a.commande === "agrandir_corbeille");
  expect(demande?.args).toEqual({ go: 48 });
  expect(erreurs).toEqual([]);
});

test("un refus du cœur est dit, et l’aperçu se refait", async ({ page }) => {
  await page.goto("/?scenario=refus#vider");
  await finDeMesure(page);
  await toutDecocher(page);
  await page.getByLabel("Cocher Cache npm").check();
  await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
  await page.locator("#apercu-valider").click();
  // Spec 025 : le refus est dit dans le panneau des activités, qui propose de revoir l’aperçu.
  const activite = page.locator('[data-activite="corbeille"]');
  await expect(activite.locator(".activite__titre strong")).toHaveText("Rien n’a été déplacé");
  await expect(activite).toContainText("fermez d’abord node.exe");
  await activite.getByRole("button", { name: "Revoir l’aperçu" }).click();
  await expect(page.locator("#dlg-apercu")).toBeVisible();
  await expect(activite).toBeHidden();
});

test("cochés d’office : ce qui se recrée seul et les projets dormants ; « Tout cocher » ne coche que les emplacements affichés", async ({ page }) => {
  await page.goto("/#vider");
  await finDeMesure(page);
  // Spec 028 : « Se recrée seul » coché d'office, « À vérifier » jamais.
  await expect(page.getByLabel("Cocher Cache npm")).toBeChecked();
  await expect(page.getByLabel("Cocher Cache uv")).toBeChecked();
  await expect(page.getByLabel("Cocher Modèles Hugging Face")).not.toBeChecked();
  // projet-b (151 jours) et projet-c (210 jours) dépassent les 90 jours par défaut.
  await expect(page.locator('.ligne[data-id="rust-target"] .ligne__meta')).toContainText("1 projet dormant, coché d’office");
  await page.locator('[data-deplier="rust-target"]').click();
  await expect(page.getByLabel("Cocher projet-b")).toBeChecked();
  await expect(page.getByLabel("Cocher projet-rust")).not.toBeChecked();
  // Décoché à la main, il le reste après une nouvelle mesure.
  await page.getByLabel("Cocher projet-b").uncheck();
  await page.getByRole("button", { name: "Relancer l’analyse" }).click();
  await finDeMesure(page);
  await expect(page.getByLabel("Cocher projet-b")).not.toBeChecked();
  await toutDecocher(page);
  await expect(page.locator(".case:checked")).toHaveCount(0);
  // Filtré sur « Se recrée seul » : « Tout cocher » ne coche que le vert.
  await page.locator('[data-niveau="se-recree"]').click();
  await page.getByRole("button", { name: "Tout cocher" }).click();
  await page.locator('[data-niveau="se-recree"]').click();
  await expect(page.getByLabel("Cocher Modèles Hugging Face")).not.toBeChecked();
  await expect(page.getByLabel("Cocher Cache uv")).toBeChecked();
  await page.getByRole("switch", { name: "Masquer les éléments vides" }).uncheck();
  await expect(page.getByLabel("Cocher Magasin pnpm")).toBeDisabled();
});

test.describe("Sélection retenue et éléments vides (spec 026)", () => {
  test("les cases cochées sont retenues au lancement suivant ; « Réinitialiser » reprend celles de l’ouverture", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await toutDecocher(page);
    await page.getByLabel("Cocher Cache uv").check();
    await page.reload();
    await finDeMesure(page);
    // Le projet dormant décoché le reste ; seule la case cochée revient.
    await expect(page.getByLabel("Cocher Cache uv")).toBeChecked();
    await expect(page.locator(".case:checked")).toHaveCount(1);
    const reinitialiser = page.getByRole("button", { name: "Réinitialiser" });
    await expect(reinitialiser).toBeDisabled();
    await page.getByLabel("Cocher Cache uv").uncheck();
    await page.getByLabel("Cocher Cache npm").check();
    await expect(reinitialiser).toBeEnabled();
    await reinitialiser.click();
    await expect(page.getByLabel("Cocher Cache uv")).toBeChecked();
    await expect(page.getByLabel("Cocher Cache npm")).not.toBeChecked();
    await expect(reinitialiser).toBeDisabled();
  });

  test("« Tout cocher » et « Tout décocher » agissent sur la famille affichée", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await toutDecocher(page);
    await page.locator('[data-famille="ia"]').click();
    await page.getByRole("button", { name: "Tout cocher" }).click();
    await page.locator('[data-famille="tout"]').click();
    await expect(page.getByLabel("Cocher Modèles Hugging Face")).toBeChecked();
    await expect(page.getByLabel("Cocher Cache uv")).not.toBeChecked();
    await page.getByRole("button", { name: "Tout décocher" }).click();
    await expect(page.locator(".case:checked")).toHaveCount(0);
  });

  test("case par catégorie : coche toute la famille, partielle si une ligne est décochée (spec 040)", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await toutDecocher(page);
    const ia = page.getByRole("checkbox", { name: "Cocher toute la catégorie Intelligence artificielle" });
    await expect(ia).not.toBeChecked();
    await ia.check();
    await expect(page.getByLabel("Cocher Modèles Hugging Face")).toBeChecked();
    await expect(page.getByLabel("Cocher Cache uv")).not.toBeChecked();
    await expect(page.locator("#barre-action")).toBeVisible();
    await page.getByLabel("Cocher Modèles Hugging Face").uncheck();
    await expect(ia).not.toBeChecked();
    expect(await ia.evaluate((c: HTMLInputElement) => c.indeterminate)).toBe(true);
    await ia.check();
    await expect(page.getByLabel("Cocher Modèles Hugging Face")).toBeChecked();
    await ia.uncheck();
    await expect(page.locator("#familles .ligne .case:checked")).toHaveCount(0);
    expect((await new AxeBuilder({ page }).include("#familles").analyze()).violations).toEqual([]);
  });

  test("l’interrupteur des éléments vides est retenu", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    const interrupteur = page.getByRole("switch", { name: "Masquer les éléments vides" });
    await expect(interrupteur).toBeChecked();
    await expect(page.locator('.ligne[data-id="pnpm"]')).toHaveCount(0);
    await interrupteur.uncheck();
    await expect(page.locator('.ligne[data-id="pnpm"]')).toContainText("Absent de ce PC");
    await page.reload();
    await finDeMesure(page);
    await expect(interrupteur).not.toBeChecked();
    await expect(page.locator('.ligne[data-id="pnpm"]')).toBeVisible();
  });

  test("dernière analyse au Bilan, et barre dans la carte pendant l’analyse", async ({ page }) => {
    await page.goto("/?scenario=lent#bilan");
    const carte = page.locator("#bilan-vider").locator("..");
    await expect(carte.locator('[data-progres="nettoyage"] [role="progressbar"]')).toBeVisible();
    await expect(carte.locator('[data-quand="nettoyage"]')).toHaveText("Analyse en cours…");
    await expect(carte.locator('[data-quand="nettoyage"]')).toHaveText("Dernière analyse\u00a0: à l’instant", { timeout: 20_000 });
    await expect(carte.locator('[data-progres="nettoyage"]')).toBeHidden();
    await expect(page.locator('#ecran-bilan [data-quand="logiciels"]')).toHaveText("Dernière recherche\u00a0: jamais");
    // Retenue au lancement suivant.
    await page.reload();
    await expect(page.locator('#ecran-bilan [data-quand="doublons"]')).toHaveText("Dernière recherche\u00a0: jamais");
  });
});

test("un seul emplacement : la fenêtre envoie une clé opaque, jamais un chemin", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/#vider");
  await finDeMesure(page);
  await toutDecocher(page);
  const ligne = page.locator('.ligne[data-id="rust-target"]');
  await expect(ligne.locator(".ligne__meta")).toContainText("1 projet dormant");
  await ligne.locator("[data-deplier]").click();
  await expect(ligne.locator(".enfant")).toHaveCount(2);
  await expect(ligne.locator(".enfant", { hasText: "projet-b" })).toContainText("Projet dormant");
  await page.getByLabel("Cocher projet-b").check();
  const caseRegle = page.getByLabel("Cocher Dossiers de build Rust (target)");
  expect(await caseRegle.evaluate((c: HTMLInputElement) => c.indeterminate)).toBe(true);
  await expect(page.locator("#barre-action .selection__compte")).toContainText("30,0 Go");
  await expect(page.locator("#barre-action .selection__compte")).toContainText("1 emplacement");
  await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
  await expect(page.locator("#apercu-groupes")).toContainText("projet-b");
  await expect(page.locator("#apercu-groupes")).not.toContainText("projet-rust");
  const preparer = (await appels(page)).find((a) => a.commande === "preparer");
  const choix = (preparer?.args as { regles: string[] }).regles;
  expect(choix).toHaveLength(1);
  expect(choix[0]).toMatch(/^rust-target\/[0-9a-f]+$/);
  await page.keyboard.press("Escape");
  // Spec 042 : la case de la règle décoche le projet dormant, puis le recoche ; jamais le projet en cours.
  await caseRegle.click();
  await expect(page.getByLabel("Cocher projet-b")).not.toBeChecked();
  await caseRegle.click();
  await expect(page.getByLabel("Cocher projet-b")).toBeChecked();
  await expect(page.getByLabel("Cocher projet-rust")).not.toBeChecked();
  expect(erreurs).toEqual([]);
});

test.describe("Projets en cours et corbeille qui déborde (spec 042)", () => {
  const actifs = ["Cocher projet-rust", "Cocher site", "Cocher chromium-1255", "Cocher chromium-1200"];
  const deplier = async (page: Page) => {
    for (const id of ["rust-target", "node-modules", "playwright", "playwright-anciennes"]) await page.locator(`[data-deplier="${id}"]`).click();
  };
  const aucunCoche = async (page: Page) => {
    for (const nom of actifs) await expect(page.getByLabel(nom, { exact: true })).not.toBeChecked();
  };

  test("« Tout cocher », la case d’une catégorie, celle d’une règle et l’interrupteur laissent les projets en cours", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#vider");
    await finDeMesure(page);
    await deplier(page);
    await expect(page.locator(".enfant", { hasText: "projet-rust" })).toContainText("Projet en cours");
    await expect(page.locator(".enfant", { hasText: "chromium-1255" })).toContainText("Sert à vos projets en cours");
    await expect(page.locator('.ligne[data-id="rust-target"] .ligne__meta')).toContainText("1 projet en cours, à cocher un par un");
    await aucunCoche(page);
    await page.getByRole("button", { name: "Tout cocher" }).click();
    await aucunCoche(page);
    await expect(page.getByLabel("Cocher Modèles Hugging Face")).toBeChecked();
    await toutDecocher(page);
    const dev = page.getByRole("checkbox", { name: "Cocher toute la catégorie Développement" });
    await dev.click();
    await expect(page.getByLabel("Cocher Cache npm")).toBeChecked();
    await expect(page.getByLabel("Cocher projet-c")).toBeChecked();
    await aucunCoche(page);
    // La même case décoche tout au clic suivant.
    await dev.click();
    await expect(page.locator("#familles .case:checked")).toHaveCount(0);
    await page.getByLabel("Cocher Dépendances des projets JavaScript").click();
    await expect(page.getByLabel("Cocher projet-c")).toBeChecked();
    await aucunCoche(page);
    const recree = page.locator("#cocher-recree");
    await recree.uncheck();
    await recree.check();
    await aucunCoche(page);
    // Une règle qui n'a que des projets en cours ne se coche pas en groupe.
    await expect(page.getByLabel("Cocher Navigateurs de Playwright")).toBeDisabled();
    expect((await new AxeBuilder({ page }).include("#familles").analyze()).violations).toEqual([]);
    expect(erreurs).toEqual([]);
  });

  test("un projet en cours se coche seul, part par sa clé, et n’est pas recoché au lancement suivant", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await toutDecocher(page);
    await deplier(page);
    await page.getByLabel("Cocher projet-rust").check();
    await page.getByLabel("Cocher projet-b").check();
    // Une nouvelle analyse garde ce choix fait à la main.
    await page.getByRole("button", { name: "Relancer l’analyse" }).click();
    await finDeMesure(page);
    await expect(page.getByLabel("Cocher projet-rust")).toBeChecked();
    await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
    await expect(page.locator("#apercu-groupes")).toContainText("projet-rust");
    const preparer = (await appels(page)).find((a) => a.commande === "preparer");
    const { regles } = preparer?.args as { regles: string[] };
    expect(regles).toHaveLength(2);
    for (const c of regles) expect(c).toMatch(/^rust-target\/[0-9a-f]+$/);
    await page.reload();
    await finDeMesure(page);
    await deplier(page);
    await expect(page.getByLabel("Cocher projet-b")).toBeChecked();
    await expect(page.getByLabel("Cocher projet-rust")).not.toBeChecked();
  });

  test("une sélection retenue d’une ancienne version ne recoche aucun projet en cours", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    // Ce que « Tout cocher » retenait avant la 0.17 : toutes les cases, projets en cours compris.
    await deplier(page);
    const cles = await page.locator("[data-cles]").evaluateAll((l) => l.flatMap((c) => ((c as HTMLElement).dataset.cles ?? "").split(" ")).filter(Boolean));
    await page.evaluate((coches) => localStorage.setItem("clean:selection", JSON.stringify({ coches, decoches: [] })), cles);
    await page.reload();
    await finDeMesure(page);
    await deplier(page);
    await aucunCoche(page);
    await expect(page.getByLabel("Cocher projet-c")).toBeChecked();
    // « Réinitialiser » non plus.
    await page.getByLabel("Cocher Cache npm").uncheck();
    await page.getByRole("button", { name: "Réinitialiser" }).click();
    await aucunCoche(page);
  });

  test("« Préparer le nettoyage » du Bilan laisse les projets en cours", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await page.locator("#cocher-recree").uncheck();
    await toutDecocher(page);
    await page.goto("/#bilan");
    await page.locator('[data-action="voir-a-vider"]').first().click();
    await expect(page.getByLabel("Cocher Cache npm")).toBeChecked();
    await deplier(page);
    await aucunCoche(page);
  });

  test("corbeille presque pleine : l’aperçu dit ce que Windows supprimerait définitivement", async ({ page }) => {
    await page.goto("/?scenario=corbeille-deborde#vider");
    await finDeMesure(page);
    await toutDecocher(page);
    await page.getByLabel("Cocher Cache npm").check();
    await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
    const blocages = page.locator("#apercu-blocages");
    await expect(blocages).toContainText("Suppression définitive à prévoir");
    await expect(blocages).toContainText("Windows supprimera définitivement ses éléments les plus anciens (environ 619\u00a0Mo)");
    await expect(page.locator("#apercu-alertes")).toContainText("une estimation");
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    expect((await new AxeBuilder({ page }).include("#dlg-apercu").analyze()).violations).toEqual([]);
    await page.getByRole("button", { name: "Agrandir la corbeille à 100 Go" }).click();
    await expect(blocages).not.toContainText("Suppression définitive");
  });

  test("Dépôts git : corbeille qui déborde ou illisible, dit dans l’aperçu", async ({ page }) => {
    for (const [scenario, texte] of [["corbeille-deborde", "va déborder"], ["corbeille-illisible", "n’a pas pu être lue"]]) {
      await page.goto(`/?scenario=${scenario}#depots`);
      await page.getByRole("button", { name: "Retirer les copies et branches" }).click();
      await expect(page.locator("#apercu-depots .ui-alert--attention")).toContainText(texte);
    }
  });
});

test("jeux et couches partagées : montrés, jamais cochables ; le bouton ouvre le lanceur", async ({ page }) => {
  await page.goto("/#vider");
  await finDeMesure(page);
  await toutDecocher(page);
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
  await expect(page.locator("#barre-action .selection__compte")).toContainText("2 emplacements");
});

test("le lanceur qui refuse de s’ouvrir est dit", async ({ page }) => {
  await page.goto("/?scenario=lien#vider");
  await finDeMesure(page);
  await page.locator('.ligne[data-id="steam"] [data-deplier]').click();
  await page.getByRole("button", { name: "Désinstaller avec Steam : Jeu de stratégie" }).click();
  await expect(page.locator("#statut-vider")).toContainText("Impossible d’ouvrir l’outil");
});

test("clavier seul : cocher, ouvrir l’aperçu, Échap le ferme", async ({ page }) => {
  await page.goto("/#vider");
  await finDeMesure(page);
  await toutDecocher(page);
  const caseNpm = page.getByLabel("Cocher Cache npm");
  await caseNpm.focus();
  await page.keyboard.press("Space");
  await expect(caseNpm).toBeChecked();
  await expect(caseNpm).toBeFocused();
  await page.getByRole("button", { name: "Lancer le nettoyage" }).focus();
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
      await page.goto("/#vider");
      await finDeMesure(page);
      await toutDecocher(page);
      await page.getByLabel("Cocher Cache npm").check();
      await page.locator('[data-deplier="rust-target"]').click();
      await page.locator('[data-deplier="steam"]').click();
      await page.getByLabel("Cocher projet-b").check();

      const deborde = () =>
        page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
      expect(await deborde()).toBe(false);
      const axe = await new AxeBuilder({ page }).analyze();
      expect(axe.violations.map((v) => `${v.id} : ${v.nodes.map((n) => n.target).join(" | ")}`)).toEqual([]);

      await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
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

      await page.goto("/#disque");
      await expect(page.locator("#accueil-disque")).toBeVisible();
      await page.locator('[data-action="scanner"]').click();
      await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 10_000 });
      await page.locator('#liste-espace [data-entrer]').first().click();
      await expect(page.locator("#fil-disque li")).toHaveCount(2);
      expect(await deborde()).toBe(false);
      const axeDisque = await new AxeBuilder({ page }).analyze();
      expect(axeDisque.violations.map((v) => `${v.id} : ${v.nodes.map((n) => n.target).join(" | ")}`)).toEqual([]);
      expect(erreurs).toEqual([]);
    });
  }
}

test.describe("Espace disque", () => {
  async function analyser(page: Page, scenario = "") {
    await page.goto(`/${scenario ? `?scenario=${scenario}` : ""}#disque`);
    await page.locator('[data-action="scanner"]').click();
    await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 15_000 });
  }
  const entrer = (page: Page, nom: string) =>
    page.locator("#liste-espace .rang", { hasText: nom }).locator("[data-entrer]").first().click();

  test("analyser, entrer dans les dossiers, remonter, Explorateur, règle du catalogue", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await analyser(page);
    await expect(page.locator("#note-disque")).toContainText("sur le disque");
    await expect(page.locator("#liste-espace .rang").first()).toContainText("Users");
    await expect(page.locator("#liste-espace")).toContainText("Lien, non suivi");
    await expect(page.locator("#liste-espace")).toContainText("Illisible sans droits");
    await entrer(page, "Users");
    await entrer(page, "Utilisateur");
    await entrer(page, "AppData");
    await entrer(page, "Local");
    await expect(page.locator("#fil-disque li")).toHaveCount(5);
    const npm = page.locator("#liste-espace .rang", { hasText: "npm-cache" });
    await npm.locator("[data-explorer]").click();
    // Le fil d'Ariane remonte.
    await page.locator("#fil-disque").getByRole("button", { name: "Users" }).click();
    await expect(page.locator("#fil-disque li")).toHaveCount(2);
    await entrer(page, "Utilisateur");
    await entrer(page, "AppData");
    await entrer(page, "Local");
    await page.getByRole("button", { name: "Voir npm-cache dans Nettoyage" }).click();
    await expect(page.locator("#ecran-vider")).toBeVisible();
    await expect(page.locator('.ligne[data-id="npm"] [data-deplier]')).toHaveAttribute("aria-expanded", "true");

    const liste = await appels(page);
    expect(liste.find((a) => a.commande === "scanner_disque")?.args).toEqual({ volume: "C:\\" });
    const explorer = liste.find((a) => a.commande === "ouvrir_explorateur");
    expect(Object.keys(explorer?.args as object)).toEqual(["generation", "noeud"]);
    expect(JSON.stringify(liste.filter((a) => a.commande !== "scanner_disque"))).not.toContain("Users");
    expect(erreurs).toEqual([]);
  });

  test("survol de la carte : nom, taille et part du parent", async ({ page }) => {
    await analyser(page);
    const carte = page.locator("#carte");
    const boite = (await carte.boundingBox())!;
    await page.mouse.move(boite.x + 20, boite.y + 20);
    await expect(page.locator("#bulle-carte")).toBeVisible();
    await expect(page.locator("#bulle-carte")).toContainText("Users");
    await expect(page.locator("#bulle-carte")).toContainText("%");
    // Spec 027 : familles en mots dans la bulle et la légende, pas seulement en couleur.
    await expect(page.locator("#bulle-carte")).toContainText("IA");
    await expect(page.locator("#legende-carte")).toBeVisible();
    await expect(page.locator("#legende-carte")).toContainText("Système");
    await expect(page.locator("#legende-carte")).toContainText("Autres");
    await expect(page.locator("#liste-disque")).toContainText("dont Synchronisation");
    await page.mouse.click(boite.x + 20, boite.y + 20);
    await expect(page.locator("#fil-disque li")).toHaveCount(2);
  });

  test("scan rapide : invite, table des fichiers, résultat daté et marqué", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#disque");
    const rapide = page.locator('[data-action="scan-rapide"]');
    await expect(rapide).toBeEnabled();
    await expect(page.locator("#aide-rapide")).toContainText("Windows vous demandera l’autorisation. Clean ne fera que lire le disque.");
    await rapide.click();
    await expect(page.locator("#avancee-texte")).toContainText("Table des fichiers lue à");
    await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 15_000 });
    await expect(page.locator("#note-disque")).toContainText("par le scan rapide, à ");
    expect((await appels(page)).find((a) => a.commande === "scan_rapide")?.args).toEqual({ volume: "C:\\" });
    expect(erreurs).toEqual([]);
  });

  test("scan rapide : invite refusée, rien ne change ; volume non NTFS, bouton désactivé", async ({ page }) => {
    await page.goto("/?scenario=uac-refusee#disque");
    await page.locator('[data-action="scanner"]').click();
    await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 15_000 });
    const note = await page.locator("#note-disque").textContent();
    await page.locator('[data-action="scan-rapide"]').click();
    await expect(page.locator('[data-action="scan-rapide"]')).toBeFocused();
    await expect(page.locator("#vue-disque")).toBeVisible();
    await expect(page.locator("#note-disque")).toHaveText(note ?? "");
    // Le refus est dit, avec l'analyse sans droits (spec 022).
    await expect(page.locator("#statut-disque")).toContainText("Scan rapide non lancé");
    await expect(page.locator("#note-disque")).not.toContainText(": :");
    await page.getByRole("button", { name: "Analyser C: sans droits" }).click();
    await expect(page.locator("#statut-disque")).toBeEmpty();
    await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 15_000 });
    await page.locator("#choix-volume").selectOption("D:\\");
    await expect(page.locator('[data-action="scan-rapide"]')).toBeDisabled();
    await expect(page.locator("#aide-rapide")).toContainText("D: n’est pas en NTFS");
  });

  test("scan rapide qui échoue : la cause est dite, avec l’analyse standard (spec 023)", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=mft-illisible#disque");
    await page.locator('[data-action="scan-rapide"]').click();
    const statut = page.locator("#statut-disque");
    await expect(statut).toContainText("Le scan rapide n’a pas abouti");
    await expect(statut).toContainText("MFT");
    await expect(statut).toContainText("L’analyse standard lit le même disque");
    await page.locator('[data-action="scanner-sans-droits"]').click();
    await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 15_000 });
    expect(erreurs).toEqual([]);
  });

  test("arrêter l’analyse garde la carte partielle", async ({ page }) => {
    await page.goto("/?scenario=lent#disque");
    await page.locator('[data-action="scanner"]').click();
    await expect(page.locator("#avancee-disque")).toBeVisible();
    await expect(page.locator("#avancee-texte")).toContainText("fichiers lus");
    await page.locator('[data-action="annuler-disque"]').click();
    await expect(page.locator("#statut-disque")).toContainText("Analyse arrêtée");
    await expect(page.locator("#vue-disque")).toBeVisible();
  });

  test("charge : 5 000 éléments, carte dessinée en moins de 16 ms, liste virtualisée", async ({ page }) => {
    await analyser(page, "charge");
    await entrer(page, "Users");
    await entrer(page, "Utilisateur");
    await entrer(page, "Gros dossier");
    await expect(page.locator("#total-niveau")).toContainText("5 000 éléments");
    // Dessin complet de la carte, sept fois : médiane sous 16 ms (une image à 60 Hz).
    const temps = await page.evaluate(() => {
      const redessiner = (window as unknown as { __redessinerCarte: () => number }).__redessinerCarte;
      return Array.from({ length: 7 }, () => redessiner()).sort((a, b) => a - b);
    });
    expect(temps[3]).toBeLessThan(16);
    // Le survol ne redessine que le contour.
    await page.locator("#carte").scrollIntoViewIfNeeded();
    const boite = (await page.locator("#carte").boundingBox())!;
    await page.mouse.move(boite.x + boite.width / 2, boite.y + boite.height / 2);
    await expect(page.locator("#bulle-carte")).toBeVisible();
    expect(await page.locator("#liste-espace .rang").count()).toBeLessThan(60);
    await page.locator("#liste-disque").evaluate((l) => (l.scrollTop = l.scrollHeight));
    await expect(page.locator('#liste-espace .rang[aria-posinset="5000"]')).toBeVisible();
  });
});

test.describe("Réglages", () => {
  test("dossiers ajoutés par le sélecteur et retirés par leur numéro, jamais un chemin envoyé", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#reglages");
    await expect(page.locator("#titre-reglages")).toBeVisible();
    const projets = page.locator("#liste-projets li");
    await expect(projets).toHaveCount(1);
    await expect(projets.first()).toContainText("Toujours cherché");
    await page.getByRole("button", { name: "Ajouter un dossier de projets" }).click();
    await expect(projets).toHaveCount(2);
    await expect(projets.nth(1)).toContainText("D:\\Projets");
    await expect(page.getByRole("button", { name: "Ajouter un dossier de projets" })).toBeFocused();

    await expect(page.locator("#liste-exclus")).toContainText("Aucun dossier exclu");
    await page.getByRole("button", { name: "Ajouter un dossier à exclure" }).click();
    await expect(page.locator("#liste-exclus")).toContainText("Vidéos");
    await page.getByRole("button", { name: "Ajouter un dossier à exclure" }).click();
    await expect(page.locator("#liste-exclus li")).toHaveCount(2);
    await page.getByRole("button", { name: "Retirer C:\\Users\\Utilisateur\\Vidéos" }).click();
    await expect(page.locator("#liste-exclus li")).toHaveCount(1);
    await expect(page.locator("#liste-exclus")).toContainText("D:\\Sauvegardes");

    for (const a of await appels(page)) {
      if (["ajouter_dossier", "retirer_dossier"].includes(a.commande)) {
        // Une liste nommée et un numéro, rien d'autre.
        for (const v of Object.values(a.args as Record<string, unknown>)) {
          expect(typeof v === "number" || v === "projets" || v === "exclus").toBe(true);
        }
      }
    }
    expect(erreurs).toEqual([]);
  });

  test("un dossier refusé en projets est dit ; le sélecteur fermé ne change rien", async ({ page }) => {
    await page.goto("/?scenario=dossier-refuse#reglages");
    await page.getByRole("button", { name: "Ajouter un dossier de projets" }).click();
    await expect(page.locator("#statut-reglages")).toContainText("ne peut pas servir de dossier de projets");
    await expect(page.locator("#liste-projets li")).toHaveCount(1);
    await page.goto("/?scenario=selecteur-annule#reglages");
    await page.getByRole("button", { name: "Ajouter un dossier à exclure" }).click();
    await expect(page.locator("#liste-exclus")).toContainText("Aucun dossier exclu");
    await expect(page.locator("#statut-reglages")).toBeEmpty();
  });

  test("délai dormant : la mesure suivante suit le réglage", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await expect(page.locator('.ligne[data-id="node-modules"] .ligne__meta')).toContainText("1 projet dormant");
    await page.getByRole("link", { name: "Réglages" }).first().click();
    await page.getByLabel("Signaler un projet comme dormant après").selectOption({ label: "1 an" });
    await expect(page.getByLabel("Signaler un projet comme dormant après")).toHaveValue("365");
    await page.getByRole("link", { name: "Nettoyage" }).first().click();
    await finDeMesure(page);
    await expect(page.locator('.ligne[data-id="node-modules"] .ligne__meta')).not.toContainText("projet dormant");
  });

  test("corbeille : valeur par défaut dite, tailles proposées, la taille choisie marquée", async ({ page }) => {
    await page.goto("/#reglages");
    await expect(page.locator("#note-taille")).toContainText("valeur par défaut");
    const choix = page.locator("#choix-taille button");
    await expect(choix).toHaveText(["48 Go", "100 Go", "250 Go"]);
    // 924 Go : les trois tailles restent sous 30 % du disque (les bornes sont testées dans le cœur).
    for (const i of [0, 1, 2]) await expect(choix.nth(i)).toBeEnabled();
    await choix.nth(1).click();
    await expect(choix.nth(1)).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator("#note-taille")).toContainText("Réglée à 100,0 Go");
  });

  test("thème : le réglage et le bouton de l’en-tête restent d’accord", async ({ page }) => {
    await page.goto("/#reglages");
    await expect(page.getByRole("radio", { name: "Celui du système" })).toBeChecked();
    await page.getByRole("radio", { name: "Sombre" }).check();
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await expect(page.locator("#bouton-theme")).toHaveAttribute("aria-label", /sombre/);
    await page.locator("#bouton-theme").click();
    await expect(page.getByRole("radio", { name: "Celui du système" })).toBeChecked();
  });

  test("scan rapide à l’ouverture : désactivé par défaut, et lancé au démarrage quand il est choisi", async ({ page }) => {
    await page.goto("/#reglages");
    await expect(page.getByLabel("Lancer le scan rapide à l’ouverture")).not.toBeChecked();
    await page.getByLabel("Lancer le scan rapide à l’ouverture").check();
    expect((await appels(page)).some((a) => a.commande === "regler_scan_ouverture")).toBe(true);
    await page.goto("/?scenario=rapide-ouverture#disque");
    await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 15_000 });
    await expect(page.locator("#note-disque")).toContainText("par le scan rapide");
  });

  test("À propos : version, licence, dépôt sans lien qui s’ouvre, rien ne quitte le PC", async ({ page }) => {
    await page.goto("/#reglages");
    const propos = page.locator('section[aria-labelledby="titre-a-propos"]');
    await expect(propos).toContainText("licence MIT");
    await expect(propos).toContainText("github.com/gharel/clean");
    await expect(propos.locator("a")).toHaveCount(0);
    await expect(propos).toContainText("Clean n’envoie aucune donnée.");
    await expect(propos).toContainText("seulement quand vous cliquez");
    await expect(propos).toContainText("Si vous l’avez accepté, il demande aussi à GitHub");
  });

  for (const largeur of [320, 390, 820, 1440]) {
    for (const theme of ["light", "dark"] as const) {
      test(`${largeur} px, thème ${theme === "light" ? "clair" : "sombre"} : accessible, sans débordement`, async ({ page }) => {
        const erreurs = erreursConsole(page);
        await page.setViewportSize({ width: largeur, height: 900 });
        await page.emulateMedia({ colorScheme: theme });
        await page.goto("/#reglages");
        await page.getByRole("button", { name: "Ajouter un dossier de projets" }).click();
        await expect(page.locator("#liste-projets li")).toHaveCount(2);
        await page.getByRole("button", { name: "Ajouter un dossier à exclure" }).click();
        await expect(page.locator("#liste-exclus")).toContainText("Vidéos");
        const deborde = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
        expect(deborde).toBe(false);
        const axe = await new AxeBuilder({ page }).analyze();
        expect(axe.violations.map((v) => `${v.id} : ${v.nodes.map((n) => n.target).join(" | ")}`)).toEqual([]);
        expect(erreurs).toEqual([]);
      });
    }
  }
});

test.describe("Disques virtuels (WSL, Docker)", () => {
  test("WSL : pas de case, estimation dite, aperçu complet, compacté une seule fois", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#vider");
    await finDeMesure(page);
    const ligne = page.locator('.ligne[data-id="wsl"]');
    await expect(ligne.locator(".case")).toHaveCount(0);
    await expect(ligne.locator(".ligne__meta")).toContainText("aucune donnée retirée");
    await page.locator('[data-deplier="wsl"]').click();
    await expect(ligne).toContainText("Utilisé à l’intérieur");
    await expect(ligne).toContainText("récupérables (estimation)");

    await page.getByRole("button", { name: "Compacter Ubuntu" }).click();
    const dlg = page.locator("#dlg-virtuel");
    await expect(dlg.locator("#virtuel-titre")).toHaveText("Compacter Ubuntu ?");
    await expect(dlg).toContainText("Aucune donnée retirée");
    await expect(dlg).toContainText("Toutes les distributions WSL");
    await expect(dlg).toContainText("python3 (Ubuntu)");
    await expect(dlg).toContainText("Durée probable");
    await expect(dlg).toContainText("secteur");
    // Le long chemin du disque de WSL passe à la ligne : rien ne déborde du dialogue.
    expect(await dlg.evaluate((d) => d.scrollWidth <= d.clientWidth)).toBe(true);
    // Préparer n'a rien lancé d'autre.
    expect((await appels(page)).some((a) => a.commande === "compacter")).toBe(false);

    await page.getByRole("button", { name: "Arrêter WSL et compacter" }).click();
    await expect(dlg.locator("#virtuel-titre")).toContainText("rendus à Windows");
    await expect(dlg).toContainText("Après (mesuré)");
    await expect(dlg).toContainText("mode creux");
    for (const a of await appels(page)) {
      if (["preparer_compactage", "compacter"].includes(a.commande)) {
        expect(JSON.stringify(a.args)).not.toMatch(/[A-Za-z]:\\/);
      }
    }
    await page.getByRole("button", { name: "Fermer" }).click();
    await expect(dlg).toBeHidden();

    // Jamais deux fois de suite (la ligne est restée dépliée).
    await page.getByRole("button", { name: "Compacter Ubuntu" }).click();
    await expect(dlg).toContainText("déjà été compacté");
    await expect(page.locator("#virtuel-valider")).toBeDisabled();
    await page.locator("#dlg-virtuel [data-fermer]").click();

    // Le journal garde une ligne « compacté », à part.
    await page.getByRole("link", { name: "Journal" }).first().click();
    await expect(page.locator("#historique")).toContainText("Compacté, aucune donnée retirée");
    await expect(page.locator("#total-libere")).toContainText("rendus à Windows");
    expect(erreurs).toEqual([]);
  });

  test("mode creux refusé : compactage classique, dit dans le rapport", async ({ page }) => {
    await page.goto("/?scenario=creux-refuse#vider");
    await finDeMesure(page);
    await page.locator('[data-deplier="wsl"]').click();
    await page.getByRole("button", { name: "Compacter Ubuntu" }).click();
    await page.getByRole("button", { name: "Arrêter WSL et compacter" }).click();
    await expect(page.locator("#dlg-virtuel")).toContainText("compactage classique");
  });

  test("Docker Desktop ouvert : compactage bloqué ; retrait définitif, jamais les volumes", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=docker-ouvert#vider");
    await finDeMesure(page);
    await page.locator('[data-deplier="docker"]').click();
    await page.getByRole("button", { name: "Compacter Docker Desktop" }).click();
    const dlg = page.locator("#dlg-virtuel");
    await expect(dlg).toContainText("Quit Docker Desktop");
    await expect(page.locator("#virtuel-valider")).toBeDisabled();
    await page.locator("#dlg-virtuel [data-fermer]").click();

    await page.getByRole("button", { name: "Retirer les données Docker inutilisées" }).click();
    await expect(dlg).toContainText("Définitif");
    await expect(dlg).toContainText("Les volumes, qui contiennent des données, n’en font jamais partie.");
    await expect(dlg.locator("code")).toHaveText(["docker system prune --force", "docker builder prune --force"]);
    await expect(dlg).not.toContainText("--volumes");
    await page.locator("#virtuel-valider").click();
    await expect(dlg.locator("#virtuel-titre")).toContainText("retirés par Docker");
    await expect(dlg).toContainText("qu’après un compactage");
    await expect(dlg.getByRole("button", { name: "Compacter Docker Desktop…" })).toBeVisible();
    expect(erreurs).toEqual([]);
  });

  test("Docker arrêté : rien à retirer, le bouton reste désactivé", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await page.locator('[data-deplier="docker"]').click();
    await expect(page.locator('.ligne[data-id="docker"]')).toContainText("inconnu tant que Docker Desktop est quitté");
    await page.getByRole("button", { name: "Retirer les données Docker inutilisées" }).click();
    await expect(page.locator("#dlg-virtuel")).toContainText("Docker ne répond pas");
    await expect(page.locator("#virtuel-valider")).toBeDisabled();
  });

  for (const largeur of [320, 1440]) {
    for (const theme of ["light", "dark"] as const) {
      test(`dialogue de compactage, ${largeur} px, thème ${theme === "light" ? "clair" : "sombre"} : accessible, sans débordement`, async ({ page }) => {
        await page.setViewportSize({ width: largeur, height: 900 });
        await page.emulateMedia({ colorScheme: theme });
        await page.goto("/?scenario=docker-ouvert#vider");
        await finDeMesure(page);
        await page.locator('[data-deplier="wsl"]').click();
        await page.locator('[data-deplier="docker"]').click();
        const deborde = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
        expect(deborde).toBe(false);
        await page.getByRole("button", { name: "Compacter Ubuntu" }).click();
        await expect(page.locator("#dlg-virtuel")).toContainText("Quit Docker Desktop");
        await finDesTransitions(page);
        const axe = await new AxeBuilder({ page }).analyze();
        expect(axe.violations.map((v) => `${v.id} : ${v.nodes.map((n) => n.target).join(" | ")}`)).toEqual([]);
        await page.locator("#dlg-virtuel [data-fermer]").click();
        await page.getByRole("button", { name: "Retirer les données Docker inutilisées" }).click();
        await expect(page.locator("#dlg-virtuel")).toContainText("Définitif");
        await finDesTransitions(page);
        const axe2 = await new AxeBuilder({ page }).analyze();
        expect(axe2.violations.map((v) => `${v.id} : ${v.nodes.map((n) => n.target).join(" | ")}`)).toEqual([]);
      });
    }
  }
});

test.describe("Plus gros fichiers et doublons (spec 009)", () => {
  async function analyser(page: Page, scenario = "") {
    await page.goto(`/${scenario ? `?scenario=${scenario}` : ""}#disque`);
    await page.locator('[data-action="scanner"]').click();
    await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 15_000 });
  }
  /** Sans recharger la page : l'analyse du disque reste celle de la session. */
  async function allerA(page: Page, ecran: string) {
    await page.evaluate((e) => {
      location.hash = `#${e}`;
    }, ecran);
    await expect(page.locator(`#ecran-${ecran}`)).toBeVisible();
  }
  async function chercher(page: Page) {
    await allerA(page, "doublons");
    await page.getByRole("button", { name: "Chercher les doublons" }).click();
    await expect(page.locator("#doublons-resultat .doublon").first()).toBeVisible({ timeout: 10_000 });
  }
  const groupe = (page: Page, nom: string) => page.locator(".doublon", { hasText: nom });
  const modeleCoche = (page: Page) => groupe(page, "modele.gguf").locator(".copie", { hasText: ".cache" }).locator("input");

  test("les plus gros fichiers suivent l’analyse, renvoient au catalogue et à l’Explorateur", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await analyser(page);
    await expect(page.locator("#titre-gros")).toHaveText(/^Les \d+ plus gros fichiers$/);
    // Le cache de Google Drive (synchronisation) d'abord, puis le modèle : du plus gros au plus petit.
    await expect(page.locator("#gros-espace .rang").first()).toContainText("Synchronisation");
    const modele = page.locator("#gros-espace .rang", { hasText: "modele.gguf" });
    await expect(modele).toContainText("IA");
    await modele.locator("[data-explorer]").click();
    await page.getByRole("button", { name: "Voir modele.gguf dans Nettoyage" }).click();
    await expect(page.locator("#ecran-vider")).toBeVisible();
    await expect(page.locator('.ligne[data-id="huggingface"] [data-deplier]')).toHaveAttribute("aria-expanded", "true");
    const liste = await appels(page);
    expect(Object.keys(liste.find((a) => a.commande === "gros_fichiers")?.args as object)).toEqual(["generation", "nombre"]);
    expect(liste.find((a) => a.commande === "gros_fichiers")?.args).toMatchObject({ nombre: 100 });
    expect(erreurs).toEqual([]);
  });

  test("doublons : copies protégées sans case, les fichiers retéléchargeables cochés, la dernière copie gardée", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await analyser(page);
    await chercher(page);
    await expect(page.locator("#doublons-resultat .doublon")).toHaveCount(3);
    await expect(page.locator("#doublons-resultat")).toContainText("récupérables en gardant une copie de chaque fichier, 3 groupes");
    // Le plus rentable d'abord.
    await expect(page.locator(".doublon__nom")).toHaveText(["modele.gguf", "export-final.mp4", "data.pak"]);
    // Synchronisé et jeu : montrés, jamais cochables, avec leur raison.
    const protegees = page.locator(".copie--protegee");
    await expect(protegees).toHaveCount(2);
    await expect(protegees.locator("input")).toHaveCount(0);
    await expect(groupe(page, "modele.gguf")).toContainText("Dossier synchronisé");
    await expect(groupe(page, "data.pak")).toContainText("Fichier d’un jeu");
    // La copie du cache Hugging Face est proposée d'office, pas celle des Documents.
    const modele = groupe(page, "modele.gguf");
    await expect(modele.locator("[data-copie]:checked")).toHaveCount(1);
    await expect(modele.locator(".copie", { hasText: ".cache" })).toContainText("Se retélécharge");
    await expect(modele.locator(".copie", { hasText: ".cache" }).locator("input")).toBeChecked();
    await expect(modele.locator(".copie", { hasText: "projet-b" }).locator("input")).not.toBeChecked();
    // Cocher une copie de la vidéo : l'autre devient la dernière, gardée.
    const video = groupe(page, "export-final.mp4");
    await video.locator(".copie", { hasText: "Vidéos" }).locator("input").check();
    const derniere = video.locator(".copie", { hasText: "Downloads" });
    await expect(derniere.locator("input")).toBeDisabled();
    await expect(derniere).toContainText("la dernière copie ne part jamais");
    await expect(page.locator("#doublons-selection .selection__compte")).toContainText("2 copies cochées");
    expect(erreurs).toEqual([]);
  });

  test("doublons : barre commune, case par groupe, jamais toutes les copies, aperçu dans l’écran (spec 041)", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await analyser(page);
    await chercher(page);
    const barre = page.locator("#doublons-selection");
    await expect(barre).toBeVisible();
    const video = groupe(page, "export-final.mp4");
    const caseVideo = video.getByRole("checkbox", { name: /Cocher toutes les copies de export-final\.mp4/ });
    await caseVideo.check();
    // Une copie reste : le groupe n'est jamais entièrement coché.
    await expect(video.locator("[data-copie]:checked")).toHaveCount(1);
    await expect(video.locator("[data-copie]:not(:checked)")).toHaveCount(1);
    await caseVideo.uncheck();
    await expect(video.locator("[data-copie]:checked")).toHaveCount(0);
    await barre.getByRole("button", { name: "Tout cocher" }).click();
    for (const g of await page.locator(".doublon").all()) {
      expect(await g.locator("[data-copie]:not(:checked)").count() + (await g.locator(".copie--protegee").count())).toBeGreaterThan(0);
    }
    await barre.getByRole("button", { name: "Tout décocher" }).click();
    await expect(barre.getByRole("button", { name: "Retirer les doublons" })).toBeDisabled();
    await barre.getByRole("button", { name: "Réinitialiser" }).click();
    await expect(modeleCoche(page)).toBeChecked();
    // Aperçu dans l'écran, jamais une fenêtre ; il survit à la navigation.
    await barre.getByRole("button", { name: "Retirer les doublons" }).click();
    const apercu = page.locator("#dlg-apercu");
    await expect(apercu).toBeVisible();
    expect(await page.locator("dialog[open]").count()).toBe(0);
    expect(await apercu.evaluate((el) => el.closest("#ecran-doublons") !== null)).toBe(true);
    await allerA(page, "vider");
    await allerA(page, "doublons");
    await expect(apercu).toBeVisible();
    await apercu.getByRole("button", { name: "Modifier la sélection" }).click();
    await expect(apercu).toBeHidden();
    expect(erreurs).toEqual([]);
  });

  test("doublons : aperçu par clés opaques, corbeille, puis liste allégée et recherche à refaire", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await analyser(page);
    await chercher(page);
    await groupe(page, "export-final.mp4").locator(".copie", { hasText: "Vidéos" }).locator("input").check();
    await page.getByRole("button", { name: "Retirer les doublons" }).click();
    const dlg = page.locator("#dlg-apercu");
    await expect(dlg).toContainText("Doublons : modele.gguf");
    await expect(dlg).toContainText("Doublons : export-final.mp4");
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    await page.locator("#apercu-valider").click();
    await expect(dlg).toBeHidden();
    await expect(page.locator('[data-activite="corbeille"] .activite__titre strong')).toContainText("dans la corbeille");
    // La vidéo n'a plus de doublon ; le modèle garde deux copies.
    await expect(page.locator("#doublons-resultat .doublon")).toHaveCount(2);
    await expect(groupe(page, "modele.gguf").locator(".copie")).toHaveCount(2);
    await expect(page.locator("#doublons-resultat")).toContainText("relancez la recherche");
    await page.getByRole("button", { name: "Relancer la recherche" }).click();
    await expect(page.locator(".doublon__nom")).toHaveText(["modele.gguf", "data.pak"]);
    // Aucun chemin n'est jamais envoyé : des clés seulement.
    for (const a of await appels(page)) {
      if (["chercher_doublons", "preparer_doublons", "executer"].includes(a.commande)) {
        expect(JSON.stringify(a.args)).not.toMatch(/[A-Za-z]:\\|Users|Downloads/);
      }
    }
    const preparer = (await appels(page)).find((a) => a.commande === "preparer_doublons")?.args as { copies: string[] };
    expect(preparer.copies).toHaveLength(2);
    expect(erreurs).toEqual([]);
  });

  test("doublons : clavier seul, la case garde le focus ; une nouvelle analyse remet à zéro", async ({ page }) => {
    await analyser(page);
    await allerA(page, "doublons");
    await page.getByRole("button", { name: "Chercher les doublons" }).focus();
    await page.keyboard.press("Enter");
    await expect(page.locator("#doublons-resultat .doublon")).toHaveCount(3, { timeout: 10_000 });
    const caseVideo = groupe(page, "export-final.mp4").locator(".copie", { hasText: "Downloads" }).locator("input");
    await caseVideo.focus();
    await page.keyboard.press("Space");
    await expect(caseVideo).toBeChecked();
    await expect(caseVideo).toBeFocused();
    await page.keyboard.press("Space");
    await expect(caseVideo).not.toBeChecked();
    await allerA(page, "disque");
    await page.locator('[data-action="scanner"]').click();
    await expect(page.locator("#vue-disque")).toBeVisible({ timeout: 15_000 });
    await allerA(page, "doublons");
    await expect(page.getByRole("button", { name: "Chercher les doublons" })).toBeVisible();
    await expect(page.locator("#doublons-resultat .doublon")).toHaveCount(0);
  });

  test("écran Doublons sans analyse : le disque d’abord, puis la recherche ; la date est retenue", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#doublons");
    await expect(page.locator("#doublons-intro")).toContainText("il analyse d’abord C:");
    await expect(page.locator('#ecran-doublons [data-quand="doublons"]')).toHaveText("Dernière recherche\u00a0: jamais");
    await page.getByRole("button", { name: "Chercher les doublons" }).click();
    await expect(page.locator("#doublons-resultat .doublon")).toHaveCount(3, { timeout: 20_000 });
    await expect(page.locator('#ecran-doublons [data-quand="doublons"]')).toHaveText("Dernière recherche\u00a0: à l’instant");
    expect((await appels(page)).map((a) => a.commande)).toEqual(expect.arrayContaining(["scanner_disque", "chercher_doublons"]));
    await page.reload();
    await expect(page.locator('#ecran-doublons [data-quand="doublons"]')).toHaveText("Dernière recherche\u00a0: à l’instant");
    expect(erreurs).toEqual([]);
  });

  test("doublons : la recherche arrêtée garde les groupes trouvés ; aucun doublon est dit", async ({ page }) => {
    // Scénario lent : l'analyse du disque aussi ; arrêtée, sa carte partielle suffit.
    await page.goto("/?scenario=lent#disque");
    await page.locator('[data-action="scanner"]').click();
    await expect(page.locator("#avancee-texte")).toContainText("fichiers lus");
    await page.locator('[data-action="annuler-disque"]').click();
    await expect(page.locator("#vue-disque")).toBeVisible();
    await allerA(page, "doublons");
    await page.getByRole("button", { name: "Chercher les doublons" }).click();
    await expect(page.locator("#doublons-avancee")).toBeVisible();
    await expect(page.locator("#doublons-avancee-texte")).toContainText("lus sur");
    await expect(page.locator('[data-action="annuler-doublons"]')).toBeFocused();
    await page.getByRole("button", { name: "Arrêter la recherche" }).click();
    await expect(page.locator("#statut-doublons")).toContainText("Recherche arrêtée");
    await expect(page.locator("#doublons-resultat .doublon")).toHaveCount(1);

    await analyser(page, "doublons-vide");
    await allerA(page, "doublons");
    await page.getByRole("button", { name: "Chercher les doublons" }).click();
    await expect(page.locator("#doublons-resultat")).toContainText("Aucun doublon de plus de 100");
    await expect(page.locator("#doublons-selection")).toBeHidden();
  });

  for (const largeur of [320, 390, 820, 1440]) {
    for (const theme of ["light", "dark"] as const) {
      test(`doublons, ${largeur} px, thème ${theme === "light" ? "clair" : "sombre"} : accessible, sans débordement`, async ({ page }) => {
        const erreurs = erreursConsole(page);
        await page.setViewportSize({ width: largeur, height: 900 });
        await page.emulateMedia({ colorScheme: theme });
        await analyser(page);
        await chercher(page);
        await groupe(page, "export-final.mp4").locator(".copie", { hasText: "Vidéos" }).locator("input").check();
        const deborde = () =>
          page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
        expect(await deborde()).toBe(false);
        const axe = await new AxeBuilder({ page }).analyze();
        expect(axe.violations.map((v) => `${v.id} : ${v.nodes.map((n) => n.target).join(" | ")}`)).toEqual([]);
        await page.getByRole("button", { name: "Retirer les doublons" }).click();
        await expect(page.locator("#apercu-valider")).toBeEnabled();
        expect(await deborde()).toBe(false);
        const axeDialogue = await new AxeBuilder({ page }).include("#dlg-apercu").analyze();
        expect(axeDialogue.violations.map((v) => v.id)).toEqual([]);
        expect(erreurs).toEqual([]);
      });
    }
  }
});

test.describe("Rappel (spec 009)", () => {
  test("désactivé par défaut ; l’activer crée la tâche, le retirer l’enlève", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/#reglages");
    const rappel = page.getByLabel("Prévenir quand le disque C: dépasse 90 %");
    await expect(rappel).not.toBeChecked();
    await rappel.check();
    await expect(rappel).toBeChecked();
    await expect(rappel).toBeEnabled();
    await expect(rappel).toBeFocused();
    await rappel.uncheck();
    await expect(rappel).not.toBeChecked();
    const liste = (await appels(page)).filter((a) => a.commande === "regler_rappel").map((a) => a.args);
    expect(liste).toEqual([{ actif: true }, { actif: false }]);
    expect(erreurs).toEqual([]);
  });

  test("une tâche refusée est dite, l’interrupteur revient", async ({ page }) => {
    await page.goto("/?scenario=rappel-refuse#reglages");
    const rappel = page.getByLabel("Prévenir quand le disque C: dépasse 90 %");
    await rappel.click();
    await expect(page.locator("#ecran-reglages")).toContainText("Le rappel n’a pas changé");
    await expect(page.locator("#ecran-reglages")).toContainText("Planificateur de tâches");
    await expect(rappel).not.toBeChecked();
  });
});

test("clavier : « Aller au contenu » en tête, et le focus va au titre de l’écran ouvert (spec 022)", async ({ page }) => {
  await page.goto("/#programmes");
  await page.keyboard.press("Tab");
  const evitement = page.getByRole("link", { name: "Aller au contenu" });
  await expect(evitement).toBeFocused();
  await expect(evitement).toBeInViewport();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "Programmes" })).toBeFocused();
  expect(new URL(page.url()).hash).toBe("#programmes");
  await page.locator('.laterale [data-ecran="journal"], .onglets-bas [data-ecran="journal"]').first().click();
  await expect(page.locator("#ecran-journal h1")).toBeFocused();
});

test.describe("Mises à jour de Clean (spec 024)", () => {
  const verifications = async (page: Page) =>
    (await appels(page)).filter((a) => a.commande === "verifier_mise_a_jour_clean").map((a) => a.args);

  test("premier lancement : la question, rien ne part avant la réponse", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=maj-clean-question");
    const d = page.locator("#dlg-maj-clean");
    await expect(d).toBeVisible();
    await expect(d).toContainText("Aucune donnée de Clean ne part");
    await expect(d.getByRole("button", { name: "Vérifier à chaque ouverture" })).toBeFocused();
    expect((await new AxeBuilder({ page }).include("#dlg-maj-clean").analyze()).violations).toEqual([]);
    expect(await verifications(page)).toEqual([]);
    await d.getByRole("button", { name: "Ne pas vérifier" }).click();
    await expect(d).toBeHidden();
    expect((await appels(page)).find((a) => a.commande === "regler_verif_maj_clean")?.args).toEqual({ actif: false });
    expect(await verifications(page)).toEqual([]);
    // Une autre adresse : la page se recharge et le faux cœur repart de zéro (question sans réponse).
    await page.goto("/?scenario=maj-clean-question&n=2#reglages");
    await expect(page.locator("#dlg-maj-clean")).toBeVisible();
    await page.getByRole("button", { name: "Vérifier à chaque ouverture" }).click();
    await expect(page.locator("#verif-maj-clean")).toBeChecked();
    await expect.poll(() => verifications(page)).toEqual([{ ouverture: true }]);
    expect(erreurs).toEqual([]);
  });

  test("sans accord, aucune vérification à l’ouverture", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#dlg-maj-clean")).toBeHidden();
    await page.waitForTimeout(600);
    expect(await verifications(page)).toEqual([]);
    await expect(page.locator("#maj-clean")).toBeHidden();
  });

  test("nouvelle version : bandeau, nouveautés, téléchargement suivi", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=maj-clean");
    const bandeau = page.locator("#maj-clean");
    await expect(bandeau).toContainText("Clean 9.9.0 est disponible");
    // Le bandeau ne bloque rien : la navigation reste utilisable.
    await page.locator('[data-ecran="programmes"]').first().click();
    await expect(page.locator("#ecran-programmes")).toBeVisible();
    await expect(bandeau).toBeVisible();
    await bandeau.getByText("Voir les nouveautés").click();
    await expect(bandeau.locator(".maj-clean__notes li")).toHaveCount(2);
    expect((await new AxeBuilder({ page }).include("#maj-clean").analyze()).violations).toEqual([]);
    await bandeau.getByRole("button", { name: "Mettre à jour et relancer" }).click();
    const barre = bandeau.getByRole("progressbar");
    await expect(barre).toBeVisible();
    await expect(bandeau).toContainText("Installation… Clean va se relancer.", { timeout: 10_000 });
    await expect(barre).toHaveAttribute("aria-valuenow", "100");
    expect((await appels(page)).filter((a) => a.commande === "installer_mise_a_jour_clean")).toHaveLength(1);
    expect(erreurs).toEqual([]);
  });

  test("« Plus tard » referme le bandeau ; version portable : la page de la version", async ({ page }) => {
    await page.goto("/?scenario=maj-clean");
    await page.locator("#maj-clean").getByRole("button", { name: "Plus tard" }).click();
    await expect(page.locator("#maj-clean")).toBeHidden();
    await page.goto("/?scenario=maj-clean-portable");
    const bandeau = page.locator("#maj-clean");
    await expect(bandeau).toContainText("version portable");
    await expect(bandeau.getByRole("button", { name: "Mettre à jour et relancer" })).toHaveCount(0);
    await bandeau.getByRole("button", { name: "Ouvrir la page de la version" }).click();
    expect((await appels(page)).some((a) => a.commande === "ouvrir_page_version")).toBe(true);
  });

  test("Réglages : interrupteur et « Vérifier maintenant »", async ({ page }) => {
    await page.goto("/#reglages");
    const carte = page.locator('section[aria-labelledby="titre-maj-clean"]');
    await expect(carte.getByRole("switch", { name: "Vérifier à chaque ouverture" })).not.toBeChecked();
    await carte.getByRole("button", { name: "Vérifier maintenant" }).click();
    await expect(page.locator("#statut-maj-clean")).toContainText("est à jour");
    expect(await verifications(page)).toEqual([{ ouverture: false }]);
    await carte.getByRole("switch").check();
    expect((await appels(page)).find((a) => a.commande === "regler_verif_maj_clean")?.args).toEqual({ actif: true });
  });
});

test.describe("Retours d'usage n° 4 (spec 027)", () => {
  test("journal : long détail sous le nom, résultat court et visible à 320 px", async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 800 });
    await page.goto("/?scenario=journal-rempli#journal");
    const ligne = page.locator("#historique tr", { hasText: "Appli d’exemple" });
    await expect(ligne.locator("td").nth(1)).toContainText("droits administrateur requis");
    await expect(ligne.locator("td").nth(2)).toHaveText("Échec");
    await expect(page.locator("#historique tr", { hasText: "Outil B" }).locator("td").nth(2)).toHaveText("Désinstallé");
    const zone = page.locator("#historique .defile-tableau");
    const [vue, contenu] = await zone.evaluate((z) => [z.clientWidth, z.scrollWidth]);
    expect(contenu).toBeLessThanOrEqual(vue + 1);
  });

  test("Bilan en colonnes : pas de trou sous une carte courte", async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto("/#bilan");
    const cartes = page.locator(".bilan > .bilan__carte");
    await expect(cartes).toHaveCount(6);
    const boites = await cartes.evaluateAll((l) => l.map((c) => c.getBoundingClientRect()).map((r) => ({ x: Math.round(r.x), y: r.y, b: r.bottom })));
    const colonnes = new Map<number, { y: number; b: number }[]>();
    for (const r of boites) colonnes.set(r.x, [...(colonnes.get(r.x) ?? []), r]);
    expect(colonnes.size).toBe(2);
    for (const col of colonnes.values()) for (let i = 1; i < col.length; i++) expect(col[i]!.y - col[i - 1]!.b).toBeLessThan(20);
  });
});

test.describe("Retours d'usage n° 5 (spec 028)", () => {
  test("programme sans fenêtre : expliqué, puis « Vérifier à nouveau » débloque sans remesurer", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await page.goto("/?scenario=arriere-plan#vider");
    await finDeMesure(page);
    await toutDecocher(page);
    await page.getByLabel("Cocher Cache npm").check();
    await page.getByRole("button", { name: "Lancer le nettoyage" }).click();
    const blocages = page.locator("#apercu-blocages");
    await expect(blocages).toContainText("Navigateur.exe");
    await expect(blocages).toContainText("Tourne sans fenêtre, en arrière-plan");
    await expect(blocages).toContainText("Continuer à exécuter les applications en arrière-plan");
    await expect(blocages.getByRole("button", { name: /^Fermer/ })).toHaveCount(0);
    await blocages.getByRole("button", { name: "Ouvrir le Gestionnaire des tâches" }).click();
    expect((await appels(page)).find((x) => x.commande === "ouvrir_outil")?.args).toEqual({ outil: "gestionnaire-processus" });
    await expect(page.locator("#apercu-valider")).toBeDisabled();
    await blocages.getByRole("button", { name: "Vérifier à nouveau" }).click();
    await expect(blocages).toContainText("Plus aucun programme ne bloque");
    await expect(page.locator("#apercu-valider")).toBeEnabled();
    const commandes = (await appels(page)).map((a) => a.commande);
    expect(commandes.filter((c) => c === "preparer")).toHaveLength(1);
    expect(commandes).toContain("reverifier_apercu");
    expect(erreurs).toEqual([]);
  });

  test("les règles disent ce qu’elles sont", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await expect(page.locator('.ligne[data-id="caches-applis"] .ligne__explication')).toContainText("Chromium");
  });
});


test("icône dossier : ouvre l’emplacement par sa règle et sa clé, jamais par son chemin (spec 028)", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/#vider");
  await finDeMesure(page);
  const npm = page.locator('.ligne[data-id="npm"]');
  await npm.locator("[data-deplier]").click();
  const bouton = npm.getByRole("button", { name: /^Ouvrir le dossier de / }).first();
  await expect(bouton).toBeVisible();
  await bouton.click();
  const appel = (await appels(page)).find((a) => a.commande === "ouvrir_emplacement");
  expect(appel?.args).toMatchObject({ regle: "npm" });
  expect(Object.keys(appel?.args ?? {}).sort()).toEqual(["cle", "regle"]);
  expect(JSON.stringify(appel?.args)).not.toContain("\\\\");
  expect(erreurs).toEqual([]);
});

test("interrupteur « Cocher ce qui se recrée seul » : décoche puis recoche, retenu au lancement suivant (spec 028)", async ({ page }) => {
  const erreurs = erreursConsole(page);
  await page.goto("/#vider");
  await finDeMesure(page);
  const interrupteur = page.getByRole("switch", { name: "Cocher ce qui se recrée seul" });
  await expect(interrupteur).toBeChecked();
  await expect(page.getByLabel("Cocher Cache npm")).toBeChecked();
  await interrupteur.uncheck();
  await expect(page.getByLabel("Cocher Cache npm")).not.toBeChecked();
  await page.reload();
  await finDeMesure(page);
  await expect(page.getByRole("switch", { name: "Cocher ce qui se recrée seul" })).not.toBeChecked();
  await expect(page.getByLabel("Cocher Cache npm")).not.toBeChecked();
  await page.getByRole("switch", { name: "Cocher ce qui se recrée seul" }).check();
  await expect(page.getByLabel("Cocher Cache npm")).toBeChecked();
  expect(erreurs).toEqual([]);
});

test.describe("Nettoyage sans tout arrêter (spec 031)", () => {
  async function lancer(page: Page, scenario: string) {
    await page.goto(`/?scenario=${scenario}#vider`);
    await finDeMesure(page);
    await toutDecocher(page);
    await page.getByLabel("Cocher Cache npm").check();
    await page.getByLabel("Cocher Fichiers temporaires").check();
    await page.locator("#barre-action").getByRole("button", { name: "Lancer le nettoyage" }).click();
    await expect(page.locator("#apercu-valider")).toBeEnabled();
  }
  const activite = (page: Page) => page.locator('[data-activite="corbeille"]');

  test("emplacement disparu : écarté et nommé dans l’aperçu, les autres partent, la case reste cochée", async ({ page }) => {
    const erreurs = erreursConsole(page);
    await lancer(page, "emplacement-disparu");
    const ecartes = page.locator("#apercu-blocages .ecartes");
    await expect(ecartes.locator(".ui-alert__title")).toHaveText("1 élément écarté");
    await ecartes.getByText("Voir la raison").click();
    await expect(ecartes).toContainText("Fichiers temporaires");
    await expect(ecartes).toContainText("n’existe plus depuis l’analyse");
    await expect(ecartes.getByRole("button", { name: "Relancer l’analyse" })).toBeVisible();
    expect(await new AxeBuilder({ page }).include("#dlg-apercu").analyze().then((r) => r.violations)).toEqual([]);
    await page.locator("#apercu-valider").click();
    await expect(activite(page).locator("[data-resume]")).toHaveText("2 éléments mis à la corbeille, 1 laissé de côté.");
    await expect(activite(page).locator(".activite__titre strong")).toContainText("dans la corbeille");
    await activite(page).getByRole("button", { name: "Fermer" }).click();
    await expect(page.getByLabel("Cocher Fichiers temporaires")).toBeChecked();
    expect(erreurs).toEqual([]);
  });

  test("programme rouvert : ce qu’il retient reste, le reste part ; pas d’échec", async ({ page }) => {
    await lancer(page, "programme-rouvert");
    await page.locator("#apercu-valider").click();
    const a = activite(page);
    await expect(a.locator("[data-resume]")).toContainText("1 laissé de côté");
    await expect(a.locator(".activite__titre strong")).toContainText("dans la corbeille");
    await a.getByRole("button", { name: "Voir le détail" }).click();
    await expect(a).toContainText("Editeur.exe s’est rouvert depuis l’aperçu");
    await expect(a).not.toContainText("Rien n’a été déplacé");
  });

  test("aperçu expiré : refait sans rien ajouter, puis la mise à la corbeille repart seule", async ({ page }) => {
    await lancer(page, "apercu-expire");
    await page.locator("#apercu-valider").click();
    const a = activite(page);
    await expect(a.locator(".activite__titre strong")).toContainText("dans la corbeille");
    await a.getByRole("button", { name: "Voir le détail" }).click();
    await expect(a).toContainText("Aperçu refait sans rien ajouter");
    await expect(page.locator("#dlg-apercu")).toBeHidden();
    const liste = (await appels(page)).map((x) => x.commande);
    expect(liste.filter((c) => c === "executer")).toHaveLength(2);
    expect(liste.filter((c) => c === "preparer")).toHaveLength(2);
  });

  test("erreur sur un élément : relancé sans lui, qui reste coché pour la prochaine fois", async ({ page }) => {
    await lancer(page, "erreur-element");
    await page.locator("#apercu-valider").click();
    const a = activite(page);
    await expect(a.locator(".activite__titre strong")).toContainText("dans la corbeille");
    await a.getByRole("button", { name: "Voir le détail" }).click();
    await expect(a).toContainText("Relancé sans Fichiers temporaires");
    // La relance ne demande que des choix de l'aperçu validé, moins l'élément en cause.
    const preparations = (await appels(page)).filter((x) => x.commande === "preparer").map((x) => (x.args as { regles: string[] }).regles);
    expect(preparations).toEqual([["npm", "temp"], ["npm"]]);
    for (const largeur of [320, 1440]) {
      await page.setViewportSize({ width: largeur, height: 900 });
      await finDesTransitions(page);
      expect((await new AxeBuilder({ page }).include("#activites").analyze()).violations).toEqual([]);
      expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth)).toBe(false);
    }
    await a.getByRole("button", { name: "Fermer" }).click();
    await expect(page.getByLabel("Cocher Fichiers temporaires")).toBeChecked();
  });
});

test.describe("Catalogue : IA, téléchargements, système (spec 035)", () => {
  test("distribution WSL : en information, dernière utilisation, commandes à copier, jamais lancées", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    const wsl = page.locator('.ligne[data-id="wsl-distributions"]');
    await expect(wsl.locator("input")).toHaveCount(0);
    await wsl.locator("[data-deplier]").click();
    await expect(wsl).toContainText("Dernière utilisation le");
    await expect(wsl).toContainText("Inutilisée depuis plus de 90\u00a0jours");
    await wsl.locator(".enfant__commandes summary").click();
    await expect(wsl.locator(".enfant__commandes pre")).toContainText("wsl --unregister Debian");
    expect((await appels(page)).some((a) => JSON.stringify(a).includes("unregister"))).toBe(false);
  });

  test("conversations des IA : proposées, la durée de conservation se règle", async ({ page }) => {
    await page.goto("/#vider");
    await finDeMesure(page);
    await expect(page.locator('.ligne[data-id="claude-conversations"]')).toBeVisible();
    await page.goto("/#reglages");
    const choix = page.getByLabel("Garder les conversations de Claude Code et de Codex");
    await expect(choix).toHaveValue("30");
    await choix.selectOption("90");
    const appel = (await appels(page)).find((a) => a.commande === "regler_conservation");
    expect(appel?.args).toEqual({ jours: 90 });
  });
});
