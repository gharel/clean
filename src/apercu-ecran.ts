// Aperçu dans l'écran (spec 038) : un panneau de l'écran, jamais une fenêtre modale. La navigation
// reste libre à chaque étape ; le panneau garde son état quand vous revenez. Le geste validé se suit
// dans « Activités ».
import { echapper } from "./format";
import { frise } from "./graphiques";

export const ETAPES_APERCU = ["Choisir", "Aperçu", "En cours", "Fait"];

export interface Panneau {
  titre: string;
  /** 1 : aperçu, 2 : en cours, 3 : fait. */
  etape: 1 | 2 | 3;
  /** HTML déjà échappé. */
  corps: string;
  /** HTML : les boutons du pied. */
  pied: string;
}

/**
 * Montre le panneau `zone` (une `section` avec `data-apercu`). Au premier affichage, le titre prend
 * le focus et le panneau vient à l'écran ; ensuite, le contenu change sans voler le focus.
 */
export function montrerApercu(zone: HTMLElement, p: Panneau, nomFrise: string) {
  const id = `${zone.id}-titre`;
  const nouveau = zone.hidden;
  zone.setAttribute("aria-labelledby", id);
  zone.dataset.etape = String(p.etape);
  zone.innerHTML = `<div class="apercu-ecran__tete"><h2 class="ui-card__title" id="${id}" tabindex="-1">${echapper(p.titre)}</h2>
      ${frise(ETAPES_APERCU, p.etape === 3 ? 4 : p.etape, nomFrise)}</div>
    <div class="apercu-ecran__corps">${p.corps}</div>
    <div class="apercu-ecran__pied">${p.pied}</div>`;
  zone.hidden = false;
  if (nouveau) {
    zone.scrollIntoView({ block: "nearest" });
    document.getElementById(id)?.focus();
  }
}

export function cacherApercu(zone: HTMLElement) {
  zone.hidden = true;
  zone.innerHTML = "";
  delete zone.dataset.etape;
}

export function apercuOuvert(zone: HTMLElement): boolean {
  return !zone.hidden;
}

/** Un aperçu est ouvert dans cet écran : la barre de sélection y cède la place (specs 041 et 043). */
export const apercuDans = (ecran: string): boolean => document.querySelector(`#ecran-${ecran} .apercu-ecran:not([hidden])`) !== null;

/** Fait `action` sans que la case cliquée bouge à l'écran : refermer un aperçu ouvert plus haut
 * retire d'un coup plusieurs écrans de liste. La case peut être recréée, si elle garde le focus. */
export function sansSaut(cible: HTMLElement, action: () => void) {
  const avant = cible.getBoundingClientRect().top;
  action();
  const apres = cible.isConnected ? cible : document.activeElement;
  if (!apres || apres === document.body) return;
  const ecart = apres.getBoundingClientRect().top - avant;
  if (Math.abs(ecart) > 1) window.scrollBy({ top: ecart, behavior: "instant" });
}

/** À dire quand un aperçu s'ouvre ou se ferme, pour que les barres se redessinent. */
export const signalerApercu = () => document.dispatchEvent(new Event("apercu-etat"));
