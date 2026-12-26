// Écran « Journal et corbeille », rappel de la corbeille et son vidage (définitif).
import { api } from "./api";
import { demarrer } from "./activite";
import { $, $$, etat } from "./etat";
import { accord, echapper, nombre, pluriel, taille } from "./format";
import { colonnes, jauge } from "./graphiques";
import { I } from "./icones";
import { placeParJour } from "./journal-jours";
import { type GroupeMinute, grouperParMinute, heureMinute, nombreMinutes, resultat, resultatGroupe, resumeGroupe } from "./journal-groupes";
import type { EntreeJournal } from "./types";

let entrees: EntreeJournal[] = [];
let jeton: number | null = null;
let apresVidage: () => Promise<void> = async () => {};
/** Les groupes dépliés (clés de minute), retenus pendant la session seulement (spec 030). */
const ouverts = new Set<number>();
/** Les groupes montrés : les 50 plus récents, puis par 50. */
const PAR_PAGE = 50;
let montres = PAR_PAGE;

export async function chargerCorbeille() {
  etat.corbeille = await api.etatCorbeille().catch(() => null);
  rendreCorbeille();
}

export async function chargerJournal() {
  entrees = await api.journal().catch(() => []);
  rendreJournal();
}

export function rendreCorbeille() {
  const c = etat.corbeille;
  const occupee = c?.occupee ?? 0;
  for (const e of $$("[data-corbeille]")) e.textContent = c ? taille(occupee) : "";
  // Le nom accessible commence par le texte visible (WCAG 2.5.3).
  $("#bouton-corbeille").setAttribute(
    "aria-label",
    c ? `${taille(occupee)} dans la corbeille, ouvrir le journal` : "Corbeille, ouvrir le journal",
  );
  for (const b of $$<HTMLButtonElement>('[data-action="vider-corbeille"]')) b.disabled = !c || occupee === 0;
  // Au Journal, une corbeille vide est dite, plutôt qu'un bouton grisé (spec 022).
  const vide = !!c && occupee === 0;
  $<HTMLButtonElement>('#ecran-journal [data-action="vider-corbeille"]').hidden = vide;
  $("#corbeille-vide").hidden = !vide;
  const part = c?.max ? occupee / c.max : 0;
  $("#jauge-corbeille").innerHTML = c
    ? jauge({
        parts: [{ part, ton: part >= 0.9 ? "attention" : "marque" }],
        nom: `Corbeille\u00a0: ${taille(occupee)} sur ${taille(c.max)} au plus${part >= 0.9 ? ", presque pleine" : ""}`,
        epaisse: true,
      })
    : "";
  $("#capacite-corbeille").textContent = c
    ? `${part >= 0.9 ? "Presque pleine. " : ""}Sur ${taille(c.max)} au plus${c.max_par_defaut ? " (valeur par défaut de Windows)" : ""}. La place ne se libère qu’au vidage.${c.desactivee ? " Attention\u00a0: cette corbeille est désactivée." : ""}`
    : "État de la corbeille illisible.";
  // Le texte seul : la tuile d'icône du titre reste (spec 018).
  const titre = $("#titre-corbeille");
  const texte = c ? `Corbeille de ${c.volume.replace(/\\$/, "")}` : "Corbeille";
  if (titre.lastChild?.nodeType === Node.TEXT_NODE) titre.lastChild.textContent = texte;
  else titre.append(texte);
}

/** Ce qui s'est passé, sous le nom : le détail, la note de compactage, les fichiers laissés. */
function precisions(e: EntreeJournal): string {
  const notes = [
    e.detail ?? "",
    e.action === "compacte" ? "Compacté, aucune donnée retirée." : "",
    e.action === "definitif" ? "Retiré par Docker, définitif." : "",
    e.saute ? `${taille(e.saute)} laissés\u00a0: fichiers en cours d’utilisation` : "",
  ].filter(Boolean);
  return notes.map((n) => `<br><small class="ui-note">${echapper(n)}</small>`).join("");
}

function colonnesJournal(): string {
  const points = placeParJour(entrees);
  return points ? colonnes({ points, nom: "Place retirée par jour sur 30 jours" }) : "";
}

/** Une ligne d'entrée : seule dans sa minute (avec l'heure), ou dépliée sous son groupe (sans). */
function ligneEntree(e: EntreeJournal, quand: string, attributs = ""): string {
  return `<tr${attributs}><td>${quand}</td><td class="tableau__quoi">${echapper(e.nom)}${precisions(e)}</td><td class="chiffre">${resultat(e)}</td></tr>`;
}

/** Un groupe d'une minute (spec 030) : la ligne repliée avec son résumé, puis ses entrées. */
function groupe(g: GroupeMinute): string {
  const h = heureMinute(g.cle);
  if (g.entrees.length === 1) return `<tbody>${ligneEntree(g.entrees[0], h)}</tbody>`;
  const ouvert = ouverts.has(g.cle);
  const echec = /échec/i.test(resultatGroupe(g.entrees));
  return `<tbody class="journal-groupe"><tr><td><button type="button" class="deplier journal-groupe__bouton" data-groupe="${g.cle}" aria-expanded="${ouvert}" aria-label="Voir le détail de ${h}">${I.chevron}${h}</button></td><td class="tableau__quoi">${echapper(resumeGroupe(g.entrees))}<br><small class="ui-note">${nombre(g.entrees.length)} ${pluriel(g.entrees.length, "entrée", "entrées")}</small></td><td class="chiffre${echec ? " journal-echec" : ""}">${resultatGroupe(g.entrees)}</td></tr>${g.entrees
    .map((e) => ligneEntree(e, "", ` class="journal-detail" data-de="${g.cle}"${ouvert ? "" : " hidden"}`))
    .join("")}</tbody>`;
}

export function rendreJournal() {
  const corbeille = entrees.filter((e) => (e.action ?? "corbeille") === "corbeille");
  const total = corbeille.reduce((s, e) => s + e.deplace, 0);
  const fois = nombreMinutes(corbeille);
  const compacte = entrees.filter((e) => e.action === "compacte").reduce((s, e) => s + e.libere, 0);
  $("#total-libere").textContent =
    (corbeille.length
      ? `${taille(total)} mis à la corbeille par Clean en ${nombre(fois)} ${pluriel(fois, "nettoyage", "nettoyages")}.`
      : "Rien n’a encore été mis à la corbeille.") +
    (compacte ? ` ${taille(compacte)} rendus à Windows en compactant des disques virtuels.` : "");
  $("#journal-colonnes").innerHTML = colonnesJournal();
  if (!entrees.length) {
    $("#historique").innerHTML = `<div class="vide">${I.historique}<span>Aucun nettoyage pour l’instant. Cochez des emplacements dans «\u00a0Nettoyage\u00a0».</span></div>`;
    return;
  }
  const jours = grouperParMinute(entrees);
  const nbGroupes = jours.reduce((s, j) => s + j.groupes.length, 0);
  const depliables = jours.some((j) => j.groupes.some((g) => g.entrees.length > 1));
  let reste = montres;
  const corps = jours
    .map((j) => {
      if (reste <= 0) return "";
      const groupes = j.groupes.slice(0, reste);
      reste -= groupes.length;
      return `<tbody><tr class="journal-jour"><th scope="colgroup" colspan="3">${echapper(j.titre)}</th></tr></tbody>${groupes.map(groupe).join("")}`;
    })
    .join("");
  const actions = depliables
    ? `<div class="journal-actions"><button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-journal="deplier">Tout déplier</button><button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-journal="replier">Tout replier</button></div>`
    : "";
  const plus =
    nbGroupes > montres
      ? `<div class="journal-plus"><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-journal="plus">Voir les plus anciens</button></div>`
      : "";
  $("#historique").innerHTML = `${actions}<div class="defile-tableau" tabindex="0" role="region" aria-label="Tableau de l’historique"><table class="tableau tableau--journal"><thead><tr><th scope="col">Quand</th><th scope="col">Quoi</th><th scope="col">Résultat</th></tr></thead>${corps}</table></div>${plus}`;
}

/** Déplie ou replie un groupe sans tout redessiner : le focus reste sur son bouton. */
function basculer(bouton: HTMLElement, ouvert: boolean) {
  const cle = Number(bouton.dataset.groupe);
  bouton.setAttribute("aria-expanded", String(ouvert));
  if (ouvert) ouverts.add(cle);
  else ouverts.delete(cle);
  for (const l of $$<HTMLElement>(`#historique [data-de="${cle}"]`)) l.hidden = !ouvert;
}

async function ouvrirVidage() {
  const dialogue = $<HTMLDialogElement>("#dlg-vider");
  const valider = $<HTMLButtonElement>("#vider-valider");
  jeton = null;
  valider.disabled = true;
  try {
    const demande = await api.demanderVidage();
    jeton = demande.jeton;
    $("#vider-titre").textContent = `Vider la corbeille de ${demande.volume.replace(/\\$/, "")} ?`;
    $("#vider-texte").textContent = `${taille(demande.taille)} seront supprimés définitivement, y compris les fichiers que d’autres programmes y ont mis. Deux gestes de Clean ne s’annulent pas\u00a0: celui-ci, et le retrait des données inutilisées de Docker.`;
    valider.disabled = demande.taille === 0;
  } catch (e) {
    $("#vider-texte").textContent = `État de la corbeille illisible\u00a0: ${String(e)}`;
  }
  dialogue.showModal();
  $<HTMLButtonElement>("#dlg-vider [data-fermer]").focus();
}

/** Vide la corbeille. Le dialogue ne sert qu'à confirmer : le vidage se suit dans le panneau
 * des activités, sans bloquer la navigation (spec 025). */
async function vider() {
  if (jeton === null) return;
  const j = jeton;
  jeton = null;
  $<HTMLDialogElement>("#dlg-vider").close();
  const boutons = $$<HTMLButtonElement>('[data-action="vider-corbeille"]');
  for (const b of boutons) b.disabled = true;
  const activite = demarrer("vidage", "Vidage de la corbeille");
  activite.avancer({ action: "Windows supprime les fichiers de la corbeille…" });
  let message: string;
  try {
    const recupere = await api.viderCorbeille(j, (a) =>
      activite.avancer({ fait: a.fait, total: a.total, action: a.total ? `${taille(a.fait)} sur ${taille(a.total)}` : "" }),
    );
    const titre = `${taille(recupere)} ${accord(recupere, "récupéré", "récupérés")}`;
    activite.terminer({ titre, resume: "La corbeille est vide." });
    // Le bilan du nettoyage n'a plus rien à proposer : la place est libérée.
    for (const s of $$("[data-activite='corbeille'] [data-suite]")) s.remove();
    message = `<div class="ui-alert ui-alert--info">${I.coche}<p class="ui-alert__title">${titre}</p><p class="ui-alert__description">La corbeille est vide.</p></div>`;
  } catch (e) {
    // Vidée en partie (spec 040) : le reste se retente d'un clic, sans tout recommencer.
    const partiel = String(e).startsWith("Corbeille vidée en partie");
    const titre = partiel ? "Corbeille vidée en partie" : "Corbeille non vidée";
    activite.terminer({
      titre,
      ton: "erreur",
      resume: String(e),
      actions: `<button type="button" class="ui-btn ui-btn--sm" data-reessayer-vidage>Réessayer</button>`,
    });
    activite.element.querySelector("[data-reessayer-vidage]")?.addEventListener("click", () => {
      activite.fermer();
      void ouvrirVidage();
    });
    message = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">${titre}</p><p class="ui-alert__description">${echapper(String(e))} Fermez le programme qui l’utilise, puis videz de nouveau.</p></div>`;
  }
  for (const b of boutons) b.disabled = false;
  const zone = etat.ecran === "journal" ? $("#statut-journal") : $("#statut-vider");
  zone.innerHTML = message;
  zone.dataset.message = "1";
  await apresVidage();
}

export function brancherJournal(rafraichir: () => Promise<void>) {
  apresVidage = rafraichir;
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button");
    if (!b) return;
    if (b.dataset.action === "vider-corbeille") void ouvrirVidage();
    else if (b.dataset.action === "ouvrir-corbeille") void api.ouvrirCorbeille();
  });
  $("#vider-valider").addEventListener("click", () => void vider());
  $("#historique").addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button");
    if (!b) return;
    if (b.dataset.groupe) basculer(b, b.getAttribute("aria-expanded") !== "true");
    else if (b.dataset.journal === "deplier" || b.dataset.journal === "replier")
      for (const g of $$<HTMLElement>("#historique [data-groupe]")) basculer(g, b.dataset.journal === "deplier");
    else if (b.dataset.journal === "plus") {
      montres += PAR_PAGE;
      rendreJournal();
    }
  });
}
