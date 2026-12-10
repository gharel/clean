// Compteurs de la navigation (spec 040) : combien d'éléments attendent dans chaque écran
// (emplacements à nettoyer, dépôts, doublons, mises à jour…), dans la barre latérale, les onglets
// du bas et le menu « Plus ». Seulement quand le compte est connu et non nul ; le nom accessible
// dit ce qu'il compte. Rien n'y dépend du cœur.
import { nombre } from "./format";

export type EcranCompte = "vider" | "doublons" | "depots" | "programmes" | "vitesse" | "demarrage" | "maj" | "securite";

const comptes = new Map<EcranCompte, { n: number; texte: string }>();

/** Note le compte d'un écran ; `n` nul ou absent : le compteur disparaît. `texte` : « 3 dépôts à nettoyer ». */
export function compterNav(ecran: EcranCompte, n: number | null, texte = "") {
  if (n && n > 0) comptes.set(ecran, { n, texte });
  else comptes.delete(ecran);
  rendreNav(ecran);
}

export function rendreNav(ecran: EcranCompte) {
  const c = comptes.get(ecran);
  for (const b of document.querySelectorAll<HTMLElement>(`[data-nav-compte="${ecran}"]`)) {
    // La file des mises à jour (« 2/5 ») a la priorité sur le compte.
    const file = b.parentElement?.querySelector<HTMLElement>("[data-file-maj]:not([hidden])");
    b.hidden = !c || !!file;
    b.innerHTML = c ? `<span aria-hidden="true">${c.n > 99 ? "99+" : nombre(c.n)}</span><span class="sr-only">, ${c.texte}</span>` : "";
    b.title = c?.texte ?? "";
  }
}

