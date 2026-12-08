// Écran « Dépôts git » (spec 033, ADR 0014). Les copies de travail et les branches locales de vos
// dossiers de projets, avec leur état lu par git. Seul ce qui est fusionné et sans travail en cours
// est proposé ; l'aperçu liste tout avant d'agir ; la fenêtre n'envoie que des clés opaques.
import { api } from "./api";
import { $ } from "./etat";
import { date, echapper, nombre, pluriel, quand, taille } from "./format";
import { I } from "./icones";
import type { BrancheDepot, CopieDepot, DepotVue, DepotsVue, ResultatDepots } from "./types";

let vue: DepotsVue | null = null;
let enCours: Promise<void> | null = null;
/** Les clés cochées ; les copies fusionnées le sont d’office à chaque lecture. */
const cochees = new Set<string>();

function statut(html: string) {
  $("#statut-depots").innerHTML = html;
}

/** Pourquoi une copie n’est pas proposée, en clair. */
function raisonCopie(c: CopieDepot, d: DepotVue): string {
  switch (c.etat) {
    case "dossier-disparu":
      return "Dossier disparu\u00a0: seule son inscription dans le dépôt est retirée";
    case "fusionnee":
      return "Fusionnée, rien en cours";
    case "modifiee":
      return `Fusionnée ou pas, ${nombre(c.fichiers_modifies)} ${pluriel(c.fichiers_modifies, "fichier modifié", "fichiers modifiés")}`;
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

function caseACocher(cle: string, nom: string, proposee: boolean): string {
  if (!proposee) return `<span class="depot__sans-case" aria-hidden="true"></span>`;
  return `<input type="checkbox" class="ui-checkbox" data-cle="${echapper(cle)}" aria-label="Cocher ${echapper(nom)}"${cochees.has(cle) ? " checked" : ""}>`;
}

function ligneCopie(c: CopieDepot, d: DepotVue): string {
  const nom = c.chemin.split("\\").pop() ?? c.chemin;
  const badge = c.proposee
    ? `<span class="ui-badge ui-badge--secondary">${c.etat === "dossier-disparu" ? "Dossier disparu" : "Fusionnée"}</span>`
    : `<span class="ui-badge ui-badge--outline">${c.etat === "en-cours" ? "En cours" : c.etat === "modifiee" ? "Modifiée" : c.etat === "verrouillee" ? "Verrouillée" : "Non fusionnée"}</span>`;
  return `<li class="depot__ligne">
    ${caseACocher(c.cle, nom, c.proposee)}
    <div class="depot__corps"><span class="depot__nom">${echapper(nom)} ${badge}</span>
      <span class="depot__meta">${[c.branche ? `branche ${echapper(c.branche)}` : "tête détachée", echapper(raisonCopie(c, d))].join(" · ")}</span>
      <span class="depot__meta mono">${echapper(c.chemin)}</span></div>
    <span class="chiffre">${c.etat === "dossier-disparu" ? "" : taille(c.taille)}</span>
  </li>`;
}

function ligneBranche(b: BrancheDepot, d: DepotVue): string {
  return `<li class="depot__ligne">
    ${caseACocher(b.cle, `la branche ${b.nom}`, b.proposee)}
    <div class="depot__corps"><span class="depot__nom mono">${echapper(b.nom)}</span>
      <span class="depot__meta">${echapper(raisonBranche(b, d))} · <span class="mono">${echapper(b.sha)}</span> ${b.date ? `du ${date(b.date)}` : ""}${b.sujet ? ` · ${echapper(b.sujet)}` : ""}</span></div>
  </li>`;
}

function carteDepot(d: DepotVue, i: number): string {
  const synchro = d.synchronise_le ? `d’après la dernière synchronisation, ${quand(d.synchronise_le)}` : "jamais synchronisé avec un dépôt distant";
  const copies = d.copies.length
    ? `<h3 class="depot__titre">Copies de travail</h3><ul class="depot__liste">${d.copies.map((c) => ligneCopie(c, d)).join("")}</ul>`
    : "";
  const branches = d.branches.length
    ? `<h3 class="depot__titre">Branches locales</h3><ul class="depot__liste">${d.branches.map((b) => ligneBranche(b, d)).join("")}</ul>`
    : "";
  const vide = !d.copies.length && !d.branches.length ? `<p class="ui-note">Ni copie de travail, ni branche en plus de la branche par défaut.</p>` : "";
  const sansDefaut = d.defaut ? "" : `<p class="ui-note">Pas de branche par défaut trouvée (origin/HEAD, main ou master)\u00a0: rien n’est proposé dans ce dépôt.</p>`;
  const erreur = d.erreur ? `<p class="ui-note">Lecture incomplète\u00a0: ${echapper(d.erreur)}</p>` : "";
  return `<section class="ui-card depot" aria-labelledby="depot-${i}">
    <div class="ui-card__header"><h2 class="ui-card__title" id="depot-${i}">${I.dossier}<span>${echapper(d.nom)}</span></h2>
    <p class="ui-card__description"><span class="mono">${echapper(d.chemin)}</span> · branche par défaut ${echapper(d.defaut ?? "inconnue")} · ${synchro}</p></div>
    ${sansDefaut}${erreur}${copies}${branches}${vide}
  </section>`;
}

/** Toutes les lignes proposées, avec leur clé et ce que l’aperçu en dit. */
function proposees(v: DepotsVue) {
  const lignes: { cle: string; texte: string; taille: number }[] = [];
  for (const d of v.depots) {
    for (const c of d.copies.filter((x) => x.proposee))
      lignes.push({
        cle: c.cle,
        texte: c.etat === "dossier-disparu" ? `Inscription de ${c.chemin} (dossier disparu)` : `${c.chemin}${c.branche ? ` (branche ${c.branche})` : ""}`,
        taille: c.etat === "dossier-disparu" ? 0 : c.taille,
      });
    for (const b of d.branches.filter((x) => x.proposee))
      lignes.push({ cle: b.cle, texte: `Branche ${b.nom} de ${d.nom}, dernier commit ${b.sha}${b.date ? ` du ${date(b.date)}` : ""}`, taille: 0 });
  }
  return lignes;
}

function rendreAction() {
  if (!vue) return;
  const choisies = proposees(vue).filter((l) => cochees.has(l.cle));
  const total = choisies.reduce((s, l) => s + l.taille, 0);
  $("#depots-barre").hidden = choisies.length === 0;
  $("#depots-action-texte").textContent = `${nombre(choisies.length)} ${pluriel(choisies.length, "élément coché", "éléments cochés")}${total ? `, ${taille(total)}` : ""}`;
}

function rendre() {
  if (!vue) return;
  const v = vue;
  if (v.git_absent) {
    $("#resume-depots").textContent = "";
    $("#liste-depots").innerHTML = `<div class="ui-alert ui-alert--info">${I.info}<p class="ui-alert__title">git est introuvable</p><p class="ui-alert__description">Installez Git for Windows pour cet écran. Clean n’installe pas git et ne lit pas les dépôts sans lui.</p></div>`;
    $("#depots-barre").hidden = true;
  } else {
    const n = v.depots.length;
    $("#resume-depots").textContent = n
      ? `${nombre(n)} ${pluriel(n, "dépôt", "dépôts")} dans ${v.racines.join(", ")}. ${nombre(v.copies_proposees)} ${pluriel(v.copies_proposees, "copie de travail fusionnée", "copies de travail fusionnées")}${v.place_proposee ? ` (${taille(v.place_proposee)})` : ""} et ${nombre(v.branches_proposees)} ${pluriel(v.branches_proposees, "branche fusionnée", "branches fusionnées")} à retirer.`
      : `Aucun dépôt git dans ${v.racines.join(", ")}. Ajoutez vos dossiers de projets dans Réglages.`;
    $("#liste-depots").innerHTML = v.depots.map(carteDepot).join("");
    rendreAction();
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
      cochees.clear();
      for (const d of vue.depots) for (const c of d.copies) if (c.proposee) cochees.add(c.cle);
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

function ouvrirApercu() {
  if (!vue) return;
  const choisies = proposees(vue).filter((l) => cochees.has(l.cle));
  if (!choisies.length) return;
  const total = choisies.reduce((s, l) => s + l.taille, 0);
  $("#depots-apercu-titre").textContent = `Retirer ${nombre(choisies.length)} ${pluriel(choisies.length, "élément", "éléments")}\u00a0?`;
  $("#depots-apercu-corps").innerHTML = `<p>Les dossiers des copies de travail vont à la corbeille${total ? ` (${taille(total)})` : ""}, puis git retire leur inscription (git worktree prune). Chaque branche est notée au journal avec son dernier commit, puis retirée par git branch -d, qui refuse une branche non fusionnée.</p>
    <ul class="depots__apercu">${choisies.map((l) => `<li><span class="mono">${echapper(l.texte)}</span>${l.taille ? `<span class="chiffre">${taille(l.taille)}</span>` : ""}</li>`).join("")}</ul>
    <p class="ui-note">Juste avant, Clean relit chaque élément\u00a0: ce qui a changé est laissé de côté. Rien n’est envoyé sur Internet.</p>`;
  $("#depots-apercu-pied").innerHTML = `<button type="button" class="ui-btn ui-btn--outline" data-fermer>Annuler</button><button type="button" class="ui-btn" id="depots-valider">Retirer les éléments cochés</button>`;
  $<HTMLDialogElement>("#dlg-depots").showModal();
  $<HTMLButtonElement>("#dlg-depots [data-fermer]").focus();
}

function rendreResultat(r: ResultatDepots) {
  const faits = r.lignes.filter((l) => l.fait).length;
  $("#depots-apercu-titre").textContent = faits === r.lignes.length ? "Fait" : `${nombre(faits)} sur ${nombre(r.lignes.length)} retirés`;
  $("#depots-apercu-corps").innerHTML = `${r.libere ? `<p>${taille(r.libere)} mis à la corbeille. Noté dans le journal.</p>` : "<p>Noté dans le journal.</p>"}
    <ul class="depots__apercu">${r.lignes.map((l) => `<li>${l.fait ? I.coche : I.alerte}<span><strong>${echapper(l.nom)}</strong>\u00a0: ${echapper(l.message)}</span></li>`).join("")}</ul>`;
  $("#depots-apercu-pied").innerHTML = `<button type="button" class="ui-btn" data-fermer>Fermer</button>`;
  $<HTMLButtonElement>("#dlg-depots [data-fermer]").focus();
}

async function valider() {
  if (!vue) return;
  const cles = proposees(vue).filter((l) => cochees.has(l.cle)).map((l) => l.cle);
  const b = $<HTMLButtonElement>("#depots-valider");
  b.disabled = true;
  b.textContent = "En cours…";
  try {
    rendreResultat(await api.nettoyerDepots(cles));
  } catch (e) {
    $("#depots-apercu-corps").innerHTML = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Rien n’a été fait</p><p class="ui-alert__description">${echapper(String(e))}</p></div>`;
    $("#depots-apercu-pied").innerHTML = `<button type="button" class="ui-btn" data-fermer>Fermer</button>`;
  }
  await chargerDepots();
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

export function brancherDepots() {
  $("#ecran-depots").addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (!c.dataset.cle) return;
    if (c.checked) cochees.add(c.dataset.cle);
    else cochees.delete(c.dataset.cle);
    rendreAction();
  });
  $("#ecran-depots").addEventListener("click", (e) => {
    const t = e.target as HTMLElement;
    if (t.closest("[data-action='lire-depots']")) void chargerDepots();
    if (t.closest("#depots-ouvrir-apercu")) ouvrirApercu();
    const r = t.closest<HTMLButtonElement>("[data-remettre-branche]");
    if (r && !r.disabled) void remettre(r);
  });
  $("#dlg-depots").addEventListener("click", (e) => {
    if ((e.target as HTMLElement).closest("#depots-valider")) void valider();
  });
}
