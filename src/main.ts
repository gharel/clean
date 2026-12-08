// Démarrage de la fenêtre : dernière mesure tout de suite, nouvelle mesure au fil de l'eau.
import "./styles/app.css";
import { api } from "./api";
import {
  brancherBilan,
  chargerBilan,
  rendreDemarrageBilan,
  rendreMisesAJourBilan,
  rendreProgrammesBilan,
  rendreVitesseBilan,
} from "./bilan";
import { brancherDemarrage, chargerDemarrage } from "./demarrage";
import { brancherVitesse, chargerVitesse, dateVitesse } from "./vitesse";
import { brancherAnalyses } from "./analyses";
import { $, $$, chargerSelection, etat } from "./etat";
import { I } from "./icones";
import { brancherMisesAJour } from "./majs";
import { brancherProgrammes, chargerProgrammes } from "./programmes";
import type { Outil } from "./types";
import { brancherDisque, chargerVolumes, rendreDisque, scanRapideOuverture } from "./disque";
import { brancherDoublons } from "./doublons";
import { brancherJournal, chargerCorbeille, chargerJournal } from "./journal";
import { brancherReglages, chargerReglages } from "./reglages";
import { brancherTheme } from "./theme";
import { brancherVirtuels } from "./virtuels";
import {
  brancherVider,
  chargerDerniereMesure,
  mesurer,
  montrerRegle,
  preparerDepuisBilan,
  rendreAction,
  rendreVider,
} from "./vider";
import { brancherMajClean, lancerMajClean } from "./maj-clean";
import { brancherCopie } from "./copier";
import { brancherDepots, chargerDepots } from "./depots";
import { brancherSecurite, chargerSecurite } from "./securite";

for (const v of $$("[data-version]")) v.textContent = __VERSION__;

// ---------- Navigation ----------
const ECRANS = ["bilan", "vider", "disque", "doublons", "depots", "programmes", "vitesse", "demarrage", "maj", "securite", "journal", "reglages"] as const;
/** Les écrans rangés sous « Plus » dans les onglets du bas. */
const SOUS_PLUS = ["disque", "doublons", "depots", "vitesse", "demarrage", "securite", "journal", "reglages"];
/** L'écran « Vitesse » remesure à l'ouverture si sa mesure a plus de 5 minutes. */
const VITESSE_PERIMEE = 5 * 60;
/** Un réglage a changé la mesure du nettoyage : nouvelle mesure au retour. */
let remesurer = false;

/** Le focus va au titre de l'écran ouvert, sauf au lancement (spec 022). */
function focaliserTitre(cible: string) {
  const titre = document.querySelector<HTMLElement>(`#ecran-${cible} h1`);
  if (!titre) return;
  titre.tabIndex = -1;
  titre.focus({ preventScroll: true });
}

function aller(ecran: string, focus = true) {
  const cible = (ECRANS as readonly string[]).includes(ecran) ? (ecran as (typeof ECRANS)[number]) : "bilan";
  etat.ecran = cible;
  for (const s of $$(".ecran")) s.hidden = s.id !== `ecran-${cible}`;
  for (const a of $$("[data-ecran]")) {
    if (a.dataset.ecran === cible) a.setAttribute("aria-current", "page");
    else a.removeAttribute("aria-current");
  }
  const plus = $("#bouton-plus");
  if (SOUS_PLUS.includes(cible)) plus.setAttribute("aria-current", "page");
  else plus.removeAttribute("aria-current");
  if (location.hash !== `#${cible}`) history.replaceState(null, "", `#${cible}`);
  if (cible === "bilan") void chargerBilan();
  if (cible === "programmes") void chargerProgrammes();
  if (cible === "demarrage") void chargerDemarrage();
  if (cible === "depots") void chargerDepots();
  if (cible === "securite") void chargerSecurite();
  if (cible === "vitesse" && Date.now() / 1000 - (dateVitesse() ?? 0) > VITESSE_PERIMEE) void chargerVitesse();
  if (cible === "journal") void chargerJournal();
  if (cible === "reglages") void chargerReglages();
  if (cible === "vider" && remesurer) {
    remesurer = false;
    void mesurer();
  }
  if (cible === "disque" || cible === "doublons") {
    rendreDisque();
    void chargerVolumes();
  }
  rendreAction();
  window.scrollTo(0, 0);
  if (focus) focaliserTitre(cible);
}
window.addEventListener("hashchange", () => aller(location.hash.slice(1)));
document.addEventListener("click", (e) => {
  const b = (e.target as HTMLElement).closest<HTMLElement>("[data-aller]");
  if (b?.dataset.aller) aller(b.dataset.aller);
  const f = (e.target as HTMLElement).closest<HTMLElement>("[data-fermer]");
  f?.closest("dialog")?.close();
  const o = (e.target as HTMLElement).closest<HTMLElement>("[data-outil]");
  if (o?.dataset.outil) void api.ouvrirOutil(o.dataset.outil as Outil).catch(() => {});
  if ((e.target as HTMLElement).closest("#bouton-plus")) {
    const d = $<HTMLDialogElement>("#dlg-plus");
    d.showModal();
    d.querySelector<HTMLElement>("[aria-current='page']")?.focus();
  }
  // « Aller au contenu » : sans changer d'écran (l'adresse sert à la navigation).
  if ((e.target as HTMLElement).closest("[data-evitement]")) {
    e.preventDefault();
    focaliserTitre(etat.ecran);
  }
  const n = (e.target as HTMLElement).closest<HTMLElement>("[data-ne-fait-pas]");
  if (n) {
    e.preventDefault();
    aller("reglages");
    const section = $("#ne-fait-pas");
    section.scrollIntoView();
    section.focus();
  }
});

// Un corps de dialogue qui défile se prend au clavier (pour défiler sans souris), s'il n'a rien
// d'autre de focusable (spec 022 : seul le corps défile, le pied reste visible).
const FOCUSABLES = "a[href], button:not([disabled]), input:not([disabled]), select, textarea, summary, [tabindex]";
let corpsAVerifier = 0;
function verifierCorps() {
  cancelAnimationFrame(corpsAVerifier);
  corpsAVerifier = requestAnimationFrame(() => {
    for (const c of $$<HTMLElement>("dialog[open] .dialogue__corps")) {
      const defile = c.scrollHeight > c.clientHeight + 1;
      const propre = c.getAttribute("tabindex") === "0" && c.dataset.defile === "oui";
      const autres = [...c.querySelectorAll(FOCUSABLES)].some((x) => x !== c);
      if (defile && !autres) {
        c.tabIndex = 0;
        c.dataset.defile = "oui";
      } else if (propre) {
        c.removeAttribute("tabindex");
        delete c.dataset.defile;
      }
    }
  });
}
// Le corps change de taille à l'ouverture du dialogue, ses blocs quand leur contenu change.
const tailles = new ResizeObserver(verifierCorps);
for (const c of $$<HTMLElement>(".dialogue__corps")) {
  tailles.observe(c);
  for (const e of c.children) tailles.observe(e);
}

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
  if (etat.ecran === "bilan") void chargerBilan();
}

async function apresVidage() {
  await Promise.all([chargerCorbeille(), chargerEspace()]);
  rendreVider();
}

// ---------- Démarrage ----------
async function demarrer() {
  brancherTheme();
  brancherCopie();
  brancherAnalyses();
  chargerSelection();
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
  brancherProgrammes(rendreProgrammesBilan);
  // Les tuiles d'icônes des titres (spec 018), remplies depuis le jeu d'icônes.
  for (const t of $$<HTMLElement>("[data-tuile]")) t.innerHTML = I[t.dataset.tuile as keyof typeof I] ?? "";
  brancherDemarrage(rendreDemarrageBilan);
  brancherDepots();
  brancherSecurite(() => void chargerBilan());
  brancherVitesse(rendreVitesseBilan);
  brancherMisesAJour(rendreMisesAJourBilan);
  brancherBilan(() => {
    aller("vider");
    preparerDepuisBilan();
  });
  brancherMajClean();
  aller(location.hash.slice(1) || "bilan", false);
  // Mises à jour de Clean (spec 024) : la question du premier lancement, ou la vérification acceptée.
  void lancerMajClean();
  // Le bilan compte les programmes et le démarrage : lectures locales, sans réseau.
  void chargerProgrammes();
  void chargerDemarrage();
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
  if (etat.ecran === "bilan") void chargerBilan();
}

void demarrer();
