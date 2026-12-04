// Thème commun des outils (`skazy-outils:theme`) : le bouton à trois états de l'en-tête et le
// réglage « Thème » de l'écran Réglages restent d'accord.
import { $ } from "./etat";
import { I } from "./icones";

const CLE = "skazy-outils:theme";
export type Theme = "light" | "dark" | null;

const racine = document.documentElement;
const abonnes: ((t: Theme) => void)[] = [];

function lire(): Theme {
  try {
    const t = JSON.parse(localStorage.getItem(CLE) ?? "null");
    return t === "light" || t === "dark" ? t : null;
  } catch {
    return null;
  }
}

let courant: Theme = lire();
export const themeCourant = () => courant;

/** `f` est appelée à chaque changement de thème, d'où qu'il vienne. */
export function surTheme(f: (t: Theme) => void) {
  abonnes.push(f);
}

function appliquer(t: Theme) {
  courant = t;
  if (t) racine.dataset.theme = t;
  else delete racine.dataset.theme;
  const bouton = $<HTMLButtonElement>("#bouton-theme");
  const nom = t === "light" ? "clair" : t === "dark" ? "sombre" : "celui du système";
  bouton.innerHTML = t === "light" ? I.soleil : t === "dark" ? I.lune : I.systemeTheme;
  bouton.setAttribute("aria-label", `Thème\u00a0: ${nom}. Changer de thème`);
  const couleur = getComputedStyle(racine).getPropertyValue("--theme-color").trim();
  $('meta[name="theme-color"]').setAttribute("content", couleur || "#ffffff");
  for (const f of abonnes) f(t);
}

export function choisirTheme(t: Theme) {
  try {
    if (t) localStorage.setItem(CLE, JSON.stringify(t));
    else localStorage.removeItem(CLE);
  } catch {
    /* stockage indisponible : le thème vaut pour cette session */
  }
  appliquer(t);
}

export function brancherTheme() {
  appliquer(courant);
  $<HTMLButtonElement>("#bouton-theme").addEventListener("click", () => {
    choisirTheme(courant === null ? "light" : courant === "light" ? "dark" : null);
  });
  window.addEventListener("storage", (e) => {
    if (e.key === CLE) appliquer(lire());
  });
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => appliquer(courant));
}
