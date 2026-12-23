// Écran « Dépôts git » (spec 033, ADR 0014 ; refonte spec 038). Les copies de travail et les branches
// locales de vos dossiers de projets, avec leur état lu par git. Seul ce qui est fusionné et sans
// travail en cours est proposé, coché d'office ; l'aperçu se fait dans l'écran, sans fenêtre, et le
// geste se suit dans « Activités ». La fenêtre n'envoie que des clés opaques.
import { compterNav } from "./nav-comptes";
import { Activite } from "./activite";
import { cacherApercu, montrerApercu } from "./apercu-ecran";
import { api } from "./api";
import { $, $$ } from "./etat";
import { date, echapper, nombre, pluriel, quand, taille } from "./format";
import { I } from "./icones";
import { ecrire, lire } from "./memoire";
import { brancherBarre, pastilles, rendreBarre } from "./selection";
import type { BrancheDepot, CopieDepot, DepotVue, DepotsVue, ResultatDepots } from "./types";

let vue: DepotsVue | null = null;
let enCours: Promise<void> | null = null;

/** Vos choix, par identité stable (chemin de la copie, dépôt et nom de la branche) ; sinon, l'office. */
const CLE_CHOIX = "clean:depots-choix";
const choix = new Map<string, boolean>(Object.entries(lire<Record<string, boolean>>(CLE_CHOIX, {})));
type Filtre = "tout" | "copies" | "branches";
let filtre: Filtre = "tout";
let recherche = "";
/** L'aperçu montré dans l'écran : ouvert, en cours, ou le résultat. */
let panneau: { etape: "apercu" | "en-cours" | "fait"; resultat?: ResultatDepots } | null = null;

interface Element {
  cle: string;
  identite: string;
  genre: "copie" | "branche";
  depot: DepotVue;
  nom: string;
  texte: string;
  taille: number;
}

function statut(html: string) {
  $("#statut-depots").innerHTML = html;
}

function sauverChoix() {
  ecrire(CLE_CHOIX, Object.fromEntries(choix));
}

const identiteCopie = (c: CopieDepot) => `c:${c.chemin}`;
const identiteBranche = (b: BrancheDepot, d: DepotVue) => `b:${d.chemin}|${b.nom}`;

/** Tout ce qui est proposé : copies et branches fusionnées, et inscriptions de dossiers disparus. */
function proposes(v: DepotsVue): Element[] {
  const liste: Element[] = [];
  for (const d of v.depots) {
    for (const c of d.copies.filter((x) => x.proposee)) {
      const nom = c.chemin.split("\\").pop() ?? c.chemin;
      liste.push({
        cle: c.cle,
        identite: identiteCopie(c),
        genre: "copie",
        depot: d,
        nom,
        texte: c.etat === "dossier-disparu" ? `Inscription de ${c.chemin} (dossier disparu)` : `${c.chemin}${c.branche ? ` (branche ${c.branche})` : ""}`,
        taille: c.etat === "dossier-disparu" ? 0 : c.taille,
      });
    }
    for (const b of d.branches.filter((x) => x.proposee))
      liste.push({
        cle: b.cle,
        identite: identiteBranche(b, d),
        genre: "branche",
        depot: d,
        nom: b.nom,
        texte: `Branche ${b.nom} de ${d.nom}, dernier commit ${b.sha}${b.date ? ` du ${date(b.date)}` : ""}`,
        taille: 0,
      });
  }
  return liste;
}

const coche = (e: Element) => choix.get(e.identite) ?? true;

/** Ce que les filtres laissent voir (« Tout cocher » n'agit que là). */
function visible(e: Element): boolean {
  if (filtre === "copies" && e.genre !== "copie") return false;
  if (filtre === "branches" && e.genre !== "branche") return false;
  return !recherche || e.depot.nom.toLowerCase().includes(recherche);
}

/** Pourquoi une copie n’est pas proposée, en clair. */
function raisonCopie(c: CopieDepot, d: DepotVue): string {
  switch (c.etat) {
    case "dossier-disparu":
      return "Dossier disparu\u00a0: seule son inscription dans le dépôt est retirée";
    case "fusionnee":
      return "Fusionnée, rien en cours";
    case "modifiee":
      return `${nombre(c.fichiers_modifies)} ${pluriel(c.fichiers_modifies, "fichier modifié", "fichiers modifiés")}`;
    case "non-fusionnee":
      return `Des commits absents de ${d.defaut ?? "la branche par défaut"}`;
    case "en-cours":
      return `En cours\u00a0: touchée ${c.touchee_le ? quand(c.touchee_le) : "récemment"}`;
    case "verrouillee":
      return "Verrouillée par git worktree lock";
  }
}

function raisonBranche(b: BrancheDepot, d: DepotVue): string {
  switch (b.etat) {
    case "fusionnee":
      return `Fusionnée dans ${d.defaut ?? "la branche par défaut"}`;
    case "distante-disparue":
      return "Branche distante disparue, mais pas fusionnée";
    case "non-fusionnee":
      return "Non fusionnée";
  }
}

function caseACocher(e: Element, libelle: string): string {
  return `<input type="checkbox" class="ui-checkbox" data-identite="${echapper(e.identite)}" aria-label="Cocher ${echapper(libelle)}"${coche(e) ? " checked" : ""}>`;
}

function ligneCopieProposee(e: Element, c: CopieDepot, d: DepotVue): string {
  const badge = `<span class="ui-badge ui-badge--secondary">${c.etat === "dossier-disparu" ? "Dossier disparu" : "Fusionnée"}</span>`;
  return `<li class="depot__ligne">
    ${caseACocher(e, e.nom)}
    <div class="depot__corps"><span class="depot__nom">${echapper(e.nom)} ${badge}</span>
      <span class="depot__meta">${[c.branche ? `branche ${echapper(c.branche)}` : "tête détachée", echapper(raisonCopie(c, d))].join(" · ")}</span>
      <span class="depot__meta mono">${echapper(c.chemin)}</span></div>
    <span class="chiffre">${c.etat === "dossier-disparu" ? "" : taille(c.taille)}</span>
  </li>`;
}

function ligneBrancheProposee(e: Element, b: BrancheDepot, d: DepotVue): string {
  return `<li class="depot__ligne">
    ${caseACocher(e, `la branche ${b.nom}`)}
    <div class="depot__corps"><span class="depot__nom"><span class="mono">${echapper(b.nom)}</span> <span class="ui-badge ui-badge--secondary">Branche fusionnée</span></span>
      <span class="depot__meta">${echapper(raisonBranche(b, d))} · <span class="mono">${echapper(b.sha)}</span> ${b.date ? `du ${date(b.date)}` : ""}${b.sujet ? ` · ${echapper(b.sujet)}` : ""}</span></div>
  </li>`;
}

/** Une ligne de ce qui n'est pas proposé : sans case, avec sa raison. */
function ligneNonProposee(nom: string, badge: string, raison: string, chemin?: string): string {
  return `<li class="depot__ligne"><span class="depot__sans-case" aria-hidden="true"></span>
    <div class="depot__corps"><span class="depot__nom">${nom} <span class="ui-badge ui-badge--outline">${echapper(badge)}</span></span>
      <span class="depot__meta">${echapper(raison)}</span>${chemin ? `<span class="depot__meta mono">${echapper(chemin)}</span>` : ""}</div></li>`;
}

const BADGES: Record<CopieDepot["etat"], string> = {
  "en-cours": "En cours",
  modifiee: "Modifiée",
  verrouillee: "Verrouillée",
  "non-fusionnee": "Non fusionnée",
  fusionnee: "Fusionnée",
  "dossier-disparu": "Dossier disparu",
};

function carteDepot(d: DepotVue, i: number, elements: Element[]): string {
  const synchro = d.synchronise_le ? `d’après la dernière synchronisation, ${quand(d.synchronise_le)}` : "jamais synchronisé avec un dépôt distant";
  const lignes = elements
    .filter((e) => e.depot === d && visible(e))
    .map((e) => {
      const c = e.genre === "copie" ? d.copies.find((x) => x.cle === e.cle) : undefined;
      const b = e.genre === "branche" ? d.branches.find((x) => x.cle === e.cle) : undefined;
      return c ? ligneCopieProposee(e, c, d) : b ? ligneBrancheProposee(e, b, d) : "";
    })
    .join("");
  const nonProposes = [
    ...d.copies
      .filter((c) => !c.proposee && filtre !== "branches")
      .map((c) => ligneNonProposee(echapper(c.chemin.split("\\").pop() ?? c.chemin), BADGES[c.etat], raisonCopie(c, d), c.chemin)),
    ...d.branches
      .filter((b) => !b.proposee && filtre !== "copies")
      .map((b) => ligneNonProposee(`<span class="mono">${echapper(b.nom)}</span>`, "Branche", `${raisonBranche(b, d)} · ${b.sha}`)),
  ];
  const nombreProposes = elements.filter((e) => e.depot === d).length;
  // Une case par dépôt (spec 040), comme les catégories du Nettoyage : coche ou décoche ses lignes affichées.
  const outils = lignes
    ? `<label class="ligne__case depot__case"><input type="checkbox" class="case" data-depot-case="${i}" aria-label="Cocher tout le dépôt ${echapper(d.nom)}"></label>`
    : "";
  const sansDefaut = d.defaut ? "" : `<p class="ui-note">Pas de branche par défaut trouvée (origin/HEAD, main ou master)\u00a0: rien n’est proposé dans ce dépôt.</p>`;
  const erreur = d.erreur ? `<p class="ui-note">Lecture incomplète\u00a0: ${echapper(d.erreur)}</p>` : "";
  const vide = !nombreProposes && !nonProposes.length ? `<p class="ui-note">Ni copie de travail, ni branche en plus de la branche par défaut.</p>` : "";
  return `<section class="ui-card depot" aria-labelledby="depot-${i}" data-depot="${i}">
    <div class="depot__tete">${outils}<div class="ui-card__header"><h2 class="ui-card__title" id="depot-${i}">${I.dossier}<span>${echapper(d.nom)}</span></h2>
    <p class="ui-card__description"><span class="mono">${echapper(d.chemin)}</span> · branche par défaut ${echapper(d.defaut ?? "inconnue")} · ${synchro}</p></div></div>
    ${sansDefaut}${erreur}${lignes ? `<ul class="depot__liste">${lignes}</ul>` : ""}
    ${nonProposes.length ? `<details class="depot__non-proposes"><summary>Non proposés (${nombre(nonProposes.length)})</summary><ul class="depot__liste">${nonProposes.join("")}</ul></details>` : ""}${vide}
  </section>`;
}

function rendreBarreDepots(elements: Element[]) {
  const choisis = elements.filter(coche);
  const total = choisis.reduce((s, e) => s + e.taille, 0);
  const zone = $("#depots-barre");
  zone.hidden = elements.length === 0 || panneau !== null;
  rendreBarre(zone, {
    compte: `${nombre(choisis.length)} ${pluriel(choisis.length, "élément coché", "éléments cochés")}${total ? `, ${taille(total)}` : ""}`,
    principal: "Retirer les copies et branches",
    icone: I.branche,
    principalInactif: choisis.length === 0,
    reinitialisable: choix.size > 0,
    portee: "Agit sur les éléments affichés",
  });
}

function rendre() {
  if (!vue) return;
  const v = vue;
  if (v.git_absent) {
    $("#resume-depots").textContent = "";
    $("#filtres-depots").innerHTML = "";
    $("#liste-depots").innerHTML = `<div class="ui-alert ui-alert--info">${I.info}<p class="ui-alert__title">git est introuvable</p><p class="ui-alert__description">Installez Git for Windows pour cet écran. Clean n’installe pas git et ne lit pas les dépôts sans lui.</p></div>`;
    $("#depots-barre").hidden = true;
  } else {
    const elements = proposes(v);
    const n = v.depots.length;
    $("#resume-depots").textContent = n
      ? `${nombre(n)} ${pluriel(n, "dépôt", "dépôts")} dans ${v.racines.join(", ")}. ${nombre(v.copies_proposees)} ${pluriel(v.copies_proposees, "copie de travail fusionnée", "copies de travail fusionnées")}${v.place_proposee ? ` (${taille(v.place_proposee)})` : ""} et ${nombre(v.branches_proposees)} ${pluriel(v.branches_proposees, "branche fusionnée", "branches fusionnées")} à retirer.`
      : `Aucun dépôt git dans ${v.racines.join(", ")}. Ajoutez vos dossiers de projets dans Réglages.`;
    const copies = elements.filter((e) => e.genre === "copie").length;
    $("#filtres-depots").hidden = elements.length === 0;
    const pastillesHtml = pastilles(
      "Montrer",
      [
        { id: "tout", texte: "Tout", compte: elements.length },
        { id: "copies", texte: "Copies de travail", compte: copies },
        { id: "branches", texte: "Branches", compte: elements.length - copies },
      ],
      filtre,
    );
    const filtresZone = $("#filtres-depots");
    if (!filtresZone.querySelector("#cherche-depot"))
      filtresZone.innerHTML = `<div data-pastilles></div><div class="ui-field depots__cherche"><label class="ui-label" for="cherche-depot">Chercher un dépôt</label><input class="ui-input" type="search" id="cherche-depot" autocomplete="off"></div>`;
    $("[data-pastilles]", filtresZone).innerHTML = pastillesHtml;
    // Les dépôts à retirer d'abord, par place à rendre ; les autres réunis, repliés.
    const place = (d: DepotVue) => elements.filter((e) => e.depot === d).reduce((s, e) => s + e.taille + 1, 0);
    const indexes = v.depots.map((d, i) => ({ d, i })).filter(({ d }) => !recherche || d.nom.toLowerCase().includes(recherche));
    const aFaire = indexes.filter(({ d }) => place(d) > 0).sort((a, b) => place(b.d) - place(a.d));
    const enOrdre = indexes.filter(({ d }) => place(d) === 0);
    const cartes = aFaire.map(({ d, i }) => carteDepot(d, i, elements)).join("");
    const repli = enOrdre.length
      ? `<details class="depots__en-ordre"><summary><h2>Dépôts en ordre (${nombre(enOrdre.length)})</h2><span class="ui-note">Rien à retirer</span></summary>${enOrdre.map(({ d, i }) => carteDepot(d, i, elements)).join("")}</details>`
      : "";
    const rien = recherche && !indexes.length ? `<p class="ui-note">Aucun dépôt ne correspond à «\u00a0${echapper(recherche)}\u00a0».</p>` : "";
    $("#liste-depots").innerHTML = cartes + repli + rien;
    const depotsAFaire = new Set(proposes(v).map((e) => e.depot)).size;
    compterNav("depots", depotsAFaire, `${depotsAFaire} ${pluriel(depotsAFaire, "dépôt à nettoyer", "dépôts à nettoyer")}`);
    rendreBarreDepots(elements);
    majCasesDepots();
  }
  $("#carte-branches-retirees").hidden = v.retirees.length === 0;
  $("#liste-branches-retirees").innerHTML = v.retirees
    .map(
      (r) => `<li class="depot__ligne"><span class="depot__sans-case" aria-hidden="true"></span><div class="depot__corps"><span class="depot__nom mono">${echapper(r.nom)}</span><span class="depot__meta">${echapper(r.depot)} · retirée le ${date(r.horodatage)} · dernier commit <span class="mono">${echapper(r.sha.slice(0, 8))}</span></span></div>
        <button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-remettre-branche="${echapper(r.cle)}">Remettre la branche</button></li>`,
    )
    .join("");
}

export function chargerDepots(): Promise<void> {
  if (enCours) return enCours;
  enCours = (async () => {
    statut(`<p class="ui-note">Lecture des dépôts par git…</p>`);
    try {
      vue = await api.depots();
      // Garde-fou : un aperçu fait sur l'ancienne lecture ne vaut plus.
      if (panneau?.etape === "apercu") fermerApercu();
      statut("");
      rendre();
    } catch (e) {
      statut(`<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Lecture impossible</p><p class="ui-alert__description">${echapper(String(e))}</p></div>`);
    } finally {
      enCours = null;
    }
  })();
  return enCours;
}

// ---------- Aperçu dans l'écran ----------

const zoneApercu = () => $("#apercu-depots");

function choisis(): Element[] {
  return vue ? proposes(vue).filter(coche) : [];
}

/** Avant l'envoi (spec 042) : la corbeille d'un disque qui déborderait, ou dont la taille est illisible. */
function alertesCorbeille(v: DepotsVue, copies: Element[]): string {
  const lots = new Map<string, number>();
  for (const e of copies.filter((x) => x.taille > 0)) {
    const chemin = e.identite.slice(2).toLowerCase();
    const volume = v.corbeilles.find((c) => chemin.startsWith(c.volume.toLowerCase()))?.volume ?? "";
    lots.set(volume, (lots.get(volume) ?? 0) + e.taille);
  }
  return [...lots]
    .map(([volume, lot]) => {
      const c = v.corbeilles.find((x) => x.volume === volume);
      const texte = !c
        ? "La taille de la corbeille n’a pas pu être lue\u00a0: Clean ne peut pas dire si Windows y gardera ces dossiers."
        : c.desactivee
          ? `La corbeille de ${volume.replace(/\\$/, "")} est désactivée\u00a0: Clean laissera ces dossiers en place.`
          : c.occupee + lot > c.max
            ? `La corbeille de ${volume.replace(/\\$/, "")} garde ${taille(c.max)} au plus et va déborder\u00a0: Windows supprimera définitivement ses éléments les plus anciens (environ ${taille(c.occupee + lot - c.max)}). Videz-la d’abord, ou cochez moins à la fois.`
            : "";
      return texte ? `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Suppression définitive possible</p><p class="ui-alert__description">${echapper(texte)}</p></div>` : "";
    })
    .join("");
}

function rendreApercu() {
  if (!panneau) return;
  if (panneau.etape === "fait" && panneau.resultat) {
    const r = panneau.resultat;
    const faits = r.lignes.filter((l) => l.fait).length;
    montrerApercu(
      zoneApercu(),
      {
        titre: faits === r.lignes.length ? "Fait" : `${nombre(faits)} sur ${nombre(r.lignes.length)} retirés`,
        etape: 3,
        corps: `${r.libere ? `<p>${taille(r.libere)} mis à la corbeille. Noté dans le journal.</p>` : "<p>Noté dans le journal.</p>"}
          <ul class="depots__apercu">${r.lignes.map((l) => `<li>${l.fait ? I.coche : I.alerte}<span><strong>${echapper(l.nom)}</strong>\u00a0: ${echapper(l.message)}</span></li>`).join("")}</ul>`,
        pied: `<button type="button" class="ui-btn ui-btn--outline" data-apercu="fermer">Fermer</button>`,
      },
      "Étapes du retrait",
    );
    return;
  }
  if (panneau.etape === "en-cours") {
    montrerApercu(
      zoneApercu(),
      {
        titre: "Retrait en cours…",
        etape: 2,
        corps: `<p>Suivez-le dans «\u00a0Activités\u00a0»\u00a0; vous pouvez changer d’écran.</p>`,
        pied: "",
      },
      "Étapes du retrait",
    );
    return;
  }
  const liste = choisis();
  const total = liste.reduce((s, l) => s + l.taille, 0);
  montrerApercu(
    zoneApercu(),
    {
      titre: liste.length ? `Retirer ${nombre(liste.length)} ${pluriel(liste.length, "élément", "éléments")}${total ? `, ${taille(total)}` : ""}` : "Rien de coché",
      etape: 1,
      corps: `${vue ? alertesCorbeille(vue, liste) : ""}<p>Les dossiers des copies de travail vont à la corbeille, puis git retire leur inscription (git worktree prune). Chaque branche est notée au journal avec son dernier commit, puis retirée par git branch -d, qui refuse une branche non fusionnée.</p>
        <ul class="depots__apercu">${liste.map((l) => `<li><span class="mono">${echapper(l.texte)}</span>${l.taille ? `<span class="chiffre">${taille(l.taille)}</span>` : ""}</li>`).join("")}</ul>
        <p class="ui-note">Juste avant, Clean relit chaque élément\u00a0: ce qui a changé est laissé de côté. Rien n’est envoyé sur Internet. Une case changée dans la liste met cet aperçu à jour.</p>`,
      pied: `<button type="button" class="ui-btn" data-apercu="valider"${liste.length ? "" : " disabled"}>Retirer les éléments cochés</button><button type="button" class="ui-btn ui-btn--outline" data-apercu="modifier">Modifier la sélection</button>`,
    },
    "Étapes du retrait",
  );
}

function ouvrirApercu() {
  if (!vue || !choisis().length) return;
  panneau = { etape: "apercu" };
  rendreApercu();
  rendre();
}

function fermerApercu() {
  panneau = null;
  cacherApercu(zoneApercu());
  rendre();
}

async function valider() {
  if (!vue || panneau?.etape !== "apercu") return;
  const liste = choisis();
  if (!liste.length) return;
  panneau = { etape: "en-cours" };
  rendreApercu();
  const activite = new Activite("depots", "Dépôts git\u00a0: retrait");
  activite.avancer({ action: `${nombre(liste.length)} ${pluriel(liste.length, "élément", "éléments")}…`, total: null });
  try {
    const r = await api.nettoyerDepots(liste.map((l) => l.cle));
    const faits = r.lignes.filter((l) => l.fait).length;
    activite.terminer({
      titre: faits === r.lignes.length ? "Fait" : `${nombre(faits)} sur ${nombre(r.lignes.length)} retirés`,
      ton: faits === r.lignes.length ? "succes" : "info",
      resume: `${nombre(faits)} ${pluriel(faits, "élément retiré", "éléments retirés")}${r.libere ? `, ${taille(r.libere)} mis à la corbeille` : ""}.`,
      corps: `<ul>${r.lignes.map((l) => `<li><strong>${echapper(l.nom)}</strong>\u00a0: ${echapper(l.message)}</li>`).join("")}</ul>`,
    });
    panneau = { etape: "fait", resultat: r };
  } catch (e) {
    activite.terminer({ titre: "Rien n’a été fait", ton: "erreur", resume: String(e) });
    panneau = { etape: "apercu" };
    statut(`<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Rien n’a été fait</p><p class="ui-alert__description">${echapper(String(e))}</p></div>`);
  }
  await chargerDepots();
  rendreApercu();
}

async function remettre(b: HTMLButtonElement) {
  b.disabled = true;
  try {
    const message = await api.remettreBranche(b.dataset.remettreBranche ?? "");
    await chargerDepots();
    statut(`<p class="entree__fait">${I.coche}<span>${echapper(message)}</span></p>`);
  } catch (e) {
    b.disabled = false;
    statut(`<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Branche non remise</p><p class="ui-alert__description">${echapper(String(e))}</p></div>`);
  }
}

/** L'état de la case de chaque dépôt : cochée, partielle ou vide. */
function majCasesDepots() {
  if (!vue) return;
  const tous = proposes(vue);
  for (const c of $$<HTMLInputElement>("[data-depot-case]")) {
    const depot = vue.depots[Number(c.dataset.depotCase)];
    const dans = tous.filter((x) => x.depot === depot && visible(x));
    const n = dans.filter(coche).length;
    c.checked = n > 0 && n === dans.length;
    c.indeterminate = n > 0 && n < dans.length;
  }
}

/** Coche ou décoche une liste d'éléments, puis rend. */
function regler(elements: Element[], oui: boolean) {
  for (const e of elements) choix.set(e.identite, oui);
  sauverChoix();
  rendre();
  rendreApercu();
}

export function brancherDepots() {
  const ecran = $("#ecran-depots");
  ecran.addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (c.dataset.depotCase !== undefined && vue) {
      const depot = vue.depots[Number(c.dataset.depotCase)];
      regler(
        proposes(vue).filter((x) => x.depot === depot && visible(x)),
        c.checked,
      );
      $<HTMLInputElement>(`[data-depot-case="${c.dataset.depotCase}"]`, ecran)?.focus();
      return;
    }
    if (!c.dataset.identite) return;
    choix.set(c.dataset.identite, c.checked);
    sauverChoix();
    if (vue) rendreBarreDepots(proposes(vue));
    majCasesDepots();
    rendreApercu();
  });
  ecran.addEventListener("input", (e) => {
    const c = e.target as HTMLInputElement;
    if (c.id !== "cherche-depot") return;
    recherche = c.value.trim().toLowerCase();
    rendre();
  });
  ecran.addEventListener("click", (e) => {
    const t = e.target as HTMLElement;
    if (t.closest("[data-action='lire-depots']")) void chargerDepots();
    const f = t.closest<HTMLButtonElement>("[data-filtre]");
    if (f?.dataset.filtre) {
      filtre = f.dataset.filtre as Filtre;
      rendre();
      $<HTMLButtonElement>(`#filtres-depots [data-filtre="${filtre}"]`).focus();
    }
    const a = t.closest<HTMLButtonElement>("[data-apercu]");
    if (a?.dataset.apercu === "valider") void valider();
    else if (a?.dataset.apercu === "modifier" || a?.dataset.apercu === "fermer") {
      fermerApercu();
      $<HTMLElement>("#titre-depots").focus();
    }
    const r = t.closest<HTMLButtonElement>("[data-remettre-branche]");
    if (r && !r.disabled) void remettre(r);
  });
  brancherBarre($("#depots-barre"), {
    toutCocher: () => vue && regler(proposes(vue).filter(visible), true),
    toutDecocher: () => vue && regler(proposes(vue).filter(visible), false),
    reinitialiser: () => {
      choix.clear();
      sauverChoix();
      rendre();
      rendreApercu();
    },
    principal: ouvrirApercu,
  });
}
