// Démarrage de la fenêtre : dernière mesure tout de suite, nouvelle mesure au fil de l'eau.
import "./styles/app.css";
import { api } from "./api";
import { $, $$, etat } from "./etat";
import { I } from "./icones";
import { brancherDisque, chargerVolumes, rendreDisque } from "./disque";
import { brancherJournal, chargerCorbeille, chargerJournal } from "./journal";
import { brancherVider, chargerDerniereMesure, mesurer, montrerRegle, rendreAction, rendreVider } from "./vider";

for (const v of $$("[data-version]")) v.textContent = __VERSION__;

// ---------- Navigation ----------
function aller(ecran: string) {
  const cible = ecran === "journal" || ecran === "disque" ? ecran : "vider";
  etat.ecran = cible;
  for (const s of $$(".ecran")) s.hidden = s.id !== `ecran-${cible}`;
  for (const a of $$("[data-ecran]")) {
    if (a.dataset.ecran === cible) a.setAttribute("aria-current", "page");
    else a.removeAttribute("aria-current");
  }
  if (location.hash !== `#${cible}`) history.replaceState(null, "", `#${cible}`);
  if (cible === "journal") void chargerJournal();
  if (cible === "disque") {
    rendreDisque();
    void chargerVolumes();
  }
  rendreAction();
  window.scrollTo(0, 0);
}
window.addEventListener("hashchange", () => aller(location.hash.slice(1)));
document.addEventListener("click", (e) => {
  const b = (e.target as HTMLElement).closest<HTMLElement>("[data-aller]");
  if (b?.dataset.aller) aller(b.dataset.aller);
  const f = (e.target as HTMLElement).closest<HTMLElement>("[data-fermer]");
  f?.closest("dialog")?.close();
});

// ---------- Thème (règle commune des outils) ----------
const CLE = "skazy-outils:theme";
type Theme = "light" | "dark" | null;
const racine = document.documentElement;
const boutonTheme = $<HTMLButtonElement>("#bouton-theme");
function lireTheme(): Theme {
  try {
    const t = JSON.parse(localStorage.getItem(CLE) ?? "null");
    return t === "light" || t === "dark" ? t : null;
  } catch {
    return null;
  }
}
let theme = lireTheme();
function appliquerTheme(t: Theme) {
  theme = t;
  if (t) racine.dataset.theme = t;
  else delete racine.dataset.theme;
  const nom = t === "light" ? "clair" : t === "dark" ? "sombre" : "celui du système";
  boutonTheme.innerHTML = t === "light" ? I.soleil : t === "dark" ? I.lune : I.systemeTheme;
  boutonTheme.setAttribute("aria-label", `Thème\u00a0: ${nom}. Changer de thème`);
  const couleur = getComputedStyle(racine).getPropertyValue("--theme-color").trim();
  $('meta[name="theme-color"]').setAttribute("content", couleur || "#ffffff");
}
boutonTheme.addEventListener("click", () => {
  const suivant: Theme = theme === null ? "light" : theme === "light" ? "dark" : null;
  try {
    if (suivant) localStorage.setItem(CLE, JSON.stringify(suivant));
    else localStorage.removeItem(CLE);
  } catch {
    /* stockage indisponible : le thème vaut pour cette session */
  }
  appliquerTheme(suivant);
});
window.addEventListener("storage", (e) => {
  if (e.key === CLE) appliquerTheme(lireTheme());
});
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => appliquerTheme(theme));

// ---------- Rafraîchissements ----------
async function chargerEspace() {
  etat.espace = await api.espace().catch(() => null);
}

async function apresAction() {
  await Promise.all([chargerCorbeille(), chargerEspace(), chargerJournal()]);
  rendreVider();
  await mesurer();
  await chargerEspace();
  rendreVider();
}

async function apresVidage() {
  await Promise.all([chargerCorbeille(), chargerEspace()]);
  rendreVider();
}

// ---------- Démarrage ----------
async function demarrer() {
  appliquerTheme(theme);
  brancherVider(apresAction);
  brancherJournal(apresVidage);
  brancherDisque((regle) => {
    aller("vider");
    montrerRegle(regle);
  });
  aller(location.hash.slice(1) || "vider");
  etat.regles = await api.catalogue();
  await Promise.all([chargerDerniereMesure(), chargerEspace(), chargerCorbeille()]);
  rendreVider();
  await mesurer();
  await chargerEspace();
  rendreVider();
}

void demarrer();
