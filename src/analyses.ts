// Dernière analyse ou recherche de chaque écran, et leur avancée (spec 026) : une seule façon de
// les dater, reprise au Bilan. Les éléments `[data-quand="id"]` reçoivent la date, les éléments
// `[data-progres="id"]` une barre pendant l'analyse.
import { type EcranCompte, finProgresNav, progresNav } from "./nav-comptes";
import { pourcentage, temps } from "./activite-calcul";
import { quand } from "./format";
import { ecrire, lire } from "./memoire";

export type IdAnalyse =
  | "nettoyage"
  | "disque"
  | "doublons"
  | "logiciels"
  | "pilotes"
  | "vitesse"
  | "programmes"
  | "demarrage"
  | "secrets"
  | "exclusions"
  | "ports";

/** Une analyse lit ce PC ; une recherche compare ou interroge (spec 026). */
const RECHERCHES: IdAnalyse[] = ["doublons", "logiciels", "pilotes", "secrets"];

const CLE = "clean:analyses";
const dates: Partial<Record<IdAnalyse, number>> = lire(CLE, {});
const enCours = new Map<IdAnalyse, { debut: number; fait: number; total: number | null }>();

const mot = (id: IdAnalyse) => (RECHERCHES.includes(id) ? "recherche" : "analyse");

export const derniere = (id: IdAnalyse): number | null => dates[id] ?? null;
export const estEnCours = (id: IdAnalyse) => enCours.has(id);

/** « Dernière analyse : il y a 3 minutes », « Recherche en cours… », « Dernière recherche : jamais ». */
export function texteQuand(id: IdAnalyse, maintenant = Date.now()): string {
  const m = mot(id);
  if (enCours.has(id)) return `${m === "analyse" ? "Analyse" : "Recherche"} en cours…`;
  const d = dates[id];
  return `Dernière ${m}\u00a0: ${d ? quand(d, maintenant) : "jamais"}`;
}

/** La date d'une analyse finie (secondes depuis 1970 ; par défaut, maintenant). */
export function noter(id: IdAnalyse, secondes = Date.now() / 1000) {
  dates[id] = Math.round(secondes);
  ecrire(CLE, dates);
  rendre(id);
}

/** L'écran de chaque analyse, pour son compteur dans la navigation (spec 040). */
const ECRAN: Record<IdAnalyse, EcranCompte> = {
  nettoyage: "vider",
  disque: "disque",
  doublons: "doublons",
  logiciels: "maj",
  pilotes: "maj",
  vitesse: "vitesse",
  programmes: "programmes",
  demarrage: "demarrage",
  secrets: "securite",
  exclusions: "securite",
  ports: "securite",
};
const nomNav = (id: IdAnalyse) => (mot(id) === "analyse" ? "Analyse" : "Recherche");

export function commencer(id: IdAnalyse) {
  enCours.set(id, { debut: Date.now(), fait: 0, total: null });
  progresNav(ECRAN[id], id, nomNav(id), 0, null);
  rendre(id);
}

/** L'avancée : `total` à `null` s'il n'est pas connu (barre animée et temps écoulé). */
export function avancer(id: IdAnalyse, fait: number, total: number | null) {
  const e = enCours.get(id);
  if (!e) return;
  e.fait = Math.max(e.fait, fait);
  e.total = total;
  progresNav(ECRAN[id], id, nomNav(id), e.fait, total);
  rendre(id);
}

/** Fin : la date n'est notée que si l'analyse a abouti. */
export function finir(id: IdAnalyse, abouti: boolean, secondes?: number) {
  enCours.delete(id);
  finProgresNav(ECRAN[id], id);
  if (abouti) noter(id, secondes);
  else rendre(id);
}

/** Suit une promesse : commencée, puis finie (notée si elle a abouti). */
export async function suivre<T>(id: IdAnalyse, promesse: Promise<T>): Promise<T> {
  commencer(id);
  try {
    const r = await promesse;
    finir(id, true);
    return r;
  } catch (e) {
    finir(id, false);
    throw e;
  }
}

function nomProgres(id: IdAnalyse) {
  return `${mot(id) === "analyse" ? "Analyse" : "Recherche"} en cours`;
}

function rendre(id: IdAnalyse) {
  const texte = texteQuand(id);
  for (const n of document.querySelectorAll<HTMLElement>(`[data-quand="${id}"]`)) {
    if (n.textContent !== texte) n.textContent = texte;
  }
  const e = enCours.get(id);
  const p = e ? pourcentage(e.fait, e.total) : null;
  for (const n of document.querySelectorAll<HTMLElement>(`[data-progres="${id}"]`)) {
    n.hidden = !e;
    if (!e) {
      n.textContent = "";
      continue;
    }
    // La barre se crée une fois par mode (connu ou non) ; ensuite seuls sa largeur et le texte changent.
    const mode = p === null ? "indetermine" : "determine";
    if (n.dataset.mode !== mode || !n.firstElementChild) {
      n.dataset.mode = mode;
      n.innerHTML = `<div class="progression${p === null ? " progression--indeterminee" : ""}" role="progressbar" aria-label="${nomProgres(id)}"${p === null ? "" : ' aria-valuemin="0" aria-valuemax="100"'}><i></i></div><span class="progres__texte"></span>`;
    }
    const barre = n.querySelector<HTMLElement>(".progression");
    const t = n.querySelector<HTMLElement>(".progres__texte");
    if (p !== null && barre) {
      barre.setAttribute("aria-valuenow", String(p));
      (barre.firstElementChild as HTMLElement).style.width = `${p}%`;
    }
    const txt = p === null ? `Écoulé\u00a0: ${temps(Date.now() - e.debut)}` : `${p}\u00a0%`;
    if (t && t.textContent !== txt) t.textContent = txt;
  }
}

const TOUTES: IdAnalyse[] = ["nettoyage", "disque", "doublons", "logiciels", "pilotes", "vitesse", "programmes", "demarrage"];

/** Remplit tous les éléments (après un rendu qui en a créé), et les tient à jour chaque seconde. */
export function rendreAnalyses() {
  for (const id of TOUTES) rendre(id);
}

let minuteur = 0;
export function brancherAnalyses() {
  rendreAnalyses();
  window.clearInterval(minuteur);
  minuteur = window.setInterval(rendreAnalyses, 1000);
}
