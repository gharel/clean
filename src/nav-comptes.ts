// Compteurs de la navigation (spec 040) : combien d'éléments attendent dans chaque écran
// (emplacements à nettoyer, dépôts, doublons, mises à jour…), et, pendant une analyse ou un geste,
// sa progression (« 6/13 », « 42 % »). Dans la barre latérale, les onglets du bas et le menu
// « Plus » ; seulement quand c'est connu et non nul ; le nom accessible dit ce qu'il compte.
import { nombre } from "./format";

export type EcranCompte =
  | "vider"
  | "disque"
  | "doublons"
  | "depots"
  | "programmes"
  | "vitesse"
  | "demarrage"
  | "maj"
  | "securite"
  | "journal";

const comptes = new Map<EcranCompte, { n: number; texte: string }>();
/** Les progressions en cours, par écran puis par source (plusieurs analyses sur un écran). */
const progres = new Map<EcranCompte, Map<string, { fait: number; total: number | null; nom: string }>>();

/** Note le compte d'un écran ; `n` nul ou absent : le compteur disparaît. `texte` : « 3 dépôts à nettoyer ». */
export function compterNav(ecran: EcranCompte, n: number | null, texte = "") {
  if (n && n > 0) comptes.set(ecran, { n, texte });
  else comptes.delete(ecran);
  rendreNav(ecran);
}

/** Une analyse ou un geste avance : le compteur de l'écran montre la progression à la place du compte. */
export function progresNav(ecran: EcranCompte, source: string, nom: string, fait: number, total: number | null) {
  const p = progres.get(ecran) ?? new Map();
  p.set(source, { fait, total, nom });
  progres.set(ecran, p);
  rendreNav(ecran);
}

/** Fin d'une progression : le compteur reprend le compte. */
export function finProgresNav(ecran: EcranCompte, source: string) {
  const p = progres.get(ecran);
  if (!p?.delete(source)) return;
  if (!p.size) progres.delete(ecran);
  rendreNav(ecran);
}

/** « 6/13 » pour un compte d'éléments, « 42 % » pour des octets ou un grand total, « … » sans total. */
export function texteProgres(fait: number, total: number | null): string {
  if (!total) return "…";
  const f = Math.min(fait, total);
  return total > 999 ? `${Math.floor((f / total) * 100)}\u00a0%` : `${f}/${total}`;
}

export function rendreNav(ecran: EcranCompte) {
  const c = comptes.get(ecran);
  const p = progres.get(ecran)?.values().next().value;
  for (const b of document.querySelectorAll<HTMLElement>(`[data-nav-compte="${ecran}"]`)) {
    // La file des mises à jour (« 2/5 ») a son propre compteur, prioritaire.
    const file = b.parentElement?.querySelector<HTMLElement>("[data-file-maj]:not([hidden])");
    b.hidden = (!c && !p) || !!file;
    b.classList.toggle("nav-progres", !!p);
    if (p) {
      const t = texteProgres(p.fait, p.total);
      b.innerHTML = `<span aria-hidden="true">${t}</span><span class="sr-only">, ${p.nom} en cours</span>`;
      b.title = `${p.nom}\u00a0: ${t === "…" ? "en cours" : t}`;
    } else {
      b.innerHTML = c ? `<span aria-hidden="true">${c.n > 99 ? "99+" : nombre(c.n)}</span><span class="sr-only">, ${c.texte}</span>` : "";
      b.title = c?.texte ?? "";
    }
  }
}
