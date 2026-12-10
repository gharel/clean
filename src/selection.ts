// Barre de sélection commune (spec 038) : « Tout cocher », « Tout décocher », « Réinitialiser »,
// le compte et le total, un seul bouton principal. Collée au bas de l'écran. Les filtres en
// pastilles (avec leur compte) vivent ici aussi. Rien n'y dépend du cœur.
import { echapper, nombre } from "./format";

export interface EtatBarre {
  /** Le texte du compte : « 3 éléments cochés, 2,4 Go ». */
  compte: string;
  /** Le texte du bouton principal, verbe + objet ; absent : pas de bouton principal. */
  principal?: string;
  /** L'icône du bouton principal (HTML d'une icône décorative). */
  icone?: string;
  /** Le bouton principal ne sert à rien (rien de coché). */
  principalInactif?: boolean;
  /** « Réinitialiser » a quelque chose à reprendre. */
  reinitialisable: boolean;
  /** Texte d'aide sous « Tout cocher » : sur quoi il agit. */
  portee?: string;
}

export interface ActionsBarre {
  toutCocher: () => void;
  toutDecocher: () => void;
  reinitialiser: () => void;
  principal?: () => void;
}

/** Rend la barre dans `zone` (un `div.selection`). */
export function rendreBarre(zone: HTMLElement, e: EtatBarre) {
  const portee = e.portee ? ` title="${echapper(e.portee)}"` : "";
  // Le bouton cliqué est recréé : le focus y revient (clavier).
  const actif = document.activeElement as HTMLElement | null;
  const garde = actif && zone.contains(actif) ? actif.dataset.selection : undefined;
  zone.innerHTML = `<div class="selection__outils">
      <button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-selection="tout-cocher"${portee}>Tout cocher</button>
      <button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-selection="tout-decocher"${portee}>Tout décocher</button>
      <button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-selection="reinitialiser" title="Reprend les cases cochées d’office"${e.reinitialisable ? "" : " disabled"}>Réinitialiser</button>
    </div>
    <span class="selection__compte chiffre" role="status">${echapper(e.compte)}</span>
    ${e.principal ? `<button type="button" class="ui-btn" data-selection="principal"${e.principalInactif ? " disabled" : ""}>${e.icone ?? ""}${echapper(e.principal)}</button>` : ""}`;
  if (garde) zone.querySelector<HTMLButtonElement>(`[data-selection="${garde}"]:not([disabled])`)?.focus({ preventScroll: true });
}

/** Branche une fois les boutons de la barre. */
export function brancherBarre(zone: HTMLElement, a: ActionsBarre) {
  zone.addEventListener("click", (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLButtonElement>("[data-selection]");
    if (!b || b.disabled) return;
    const quoi = b.dataset.selection;
    if (quoi === "tout-cocher") a.toutCocher();
    else if (quoi === "tout-decocher") a.toutDecocher();
    else if (quoi === "reinitialiser") a.reinitialiser();
    else if (quoi === "principal") a.principal?.();
  });
}

export interface Pastille {
  id: string;
  texte: string;
  compte?: number;
}

/** Des filtres en pastilles (boutons à bascule, un seul actif), avec leur compte. */
export function pastilles(nom: string, liste: Pastille[], actif: string, attribut = "data-filtre"): string {
  return `<div class="ui-tabs filtres-pastilles" role="group" aria-label="${echapper(nom)}">${liste
    .map(
      (p) =>
        `<button type="button" class="ui-tabs__trigger" ${attribut}="${echapper(p.id)}" aria-pressed="${p.id === actif}">${echapper(p.texte)}${p.compte === undefined ? "" : ` <span class="chiffre">(${nombre(p.compte)})</span>`}</button>`,
    )
    .join("")}</div>`;
}
