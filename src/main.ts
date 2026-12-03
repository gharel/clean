// Démarrage de la fenêtre : dernière mesure tout de suite, nouvelle mesure au fil de l'eau.
import "./styles/app.css";
import { api } from "./api";
import { $$, etat } from "./etat";
import { brancherDisque, chargerVolumes, rendreDisque, scanRapideOuverture } from "./disque";
import { brancherDoublons } from "./doublons";
import { brancherJournal, chargerCorbeille, chargerJournal } from "./journal";
import { brancherReglages, chargerReglages } from "./reglages";
import { brancherTheme } from "./theme";
import { brancherVirtuels } from "./virtuels";
import { brancherVider, chargerDerniereMesure, mesurer, montrerRegle, rendreAction, rendreVider } from "./vider";

for (const v of $$("[data-version]")) v.textContent = __VERSION__;

// ---------- Navigation ----------
const ECRANS = ["vider", "disque", "journal", "reglages"] as const;
/** Un réglage a changé ce que mesure « Ce qui se vide » : nouvelle mesure au retour. */
let remesurer = false;

function aller(ecran: string) {
  const cible = (ECRANS as readonly string[]).includes(ecran) ? (ecran as (typeof ECRANS)[number]) : "vider";
  etat.ecran = cible;
  for (const s of $$(".ecran")) s.hidden = s.id !== `ecran-${cible}`;
  for (const a of $$("[data-ecran]")) {
    if (a.dataset.ecran === cible) a.setAttribute("aria-current", "page");
    else a.removeAttribute("aria-current");
  }
  if (location.hash !== `#${cible}`) history.replaceState(null, "", `#${cible}`);
  if (cible === "journal") void chargerJournal();
  if (cible === "reglages") void chargerReglages();
  if (cible === "vider" && remesurer) {
    remesurer = false;
    void mesurer();
  }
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
  brancherTheme();
  brancherVider(apresAction);
  brancherVirtuels(apresAction);
  brancherReglages(() => {
    remesurer = true;
  });
  brancherJournal(apresVidage);
  brancherDisque((regle) => {
    aller("vider");
    montrerRegle(regle);
  });
  brancherDoublons();
  aller(location.hash.slice(1) || "vider");
  // Scan rapide à l'ouverture (réglage) : l'invite UAC s'affiche, l'arbre se remplit à côté.
  void api
    .reglages()
    .then((r) => {
      if (r.scan_rapide_ouverture) void scanRapideOuverture();
    })
    .catch(() => {});
  etat.regles = await api.catalogue();
  await Promise.all([chargerDerniereMesure(), chargerEspace(), chargerCorbeille()]);
  rendreVider();
  await mesurer();
  await chargerEspace();
  rendreVider();
}

void demarrer();
