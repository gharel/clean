// Écran « Vitesse » (spec 015). Clean mesure et explique ; il ne change aucun réglage de Windows.
// Chaque bouton ouvre un outil de Windows (liste fermée du cœur) ou un autre écran de Clean.
// Les mesures passent l'une après l'autre : le bilan (sans le processeur) et l'écran (avec)
// ne se marchent pas dessus.
import { api } from "./api";
import { $ } from "./etat";
import { echapper, pluriel, taille } from "./format";
import { I } from "./icones";
import type { ConstatVitesse, VerdictVitesse, VitesseVue } from "./types";

let vue: VitesseVue | null = null;
let enCours: Promise<VitesseVue | null> | null = null;
let file: Promise<unknown> = Promise.resolve();
let auChargement: (v: VitesseVue) => void = () => {};

const VERDICTS: Record<VerdictVitesse, { texte: string; badge: string; icone: string }> = {
  "a-regler": { texte: "À régler", badge: "ui-badge--warning", icone: I.alerte },
  "a-vous-de-voir": { texte: "À vous de voir", badge: "ui-badge--secondary", icone: I.info },
  "non-lu": { texte: "Non lu", badge: "ui-badge--outline", icone: I.info },
  "en-ordre": { texte: "En ordre", badge: "ui-badge--success", icone: I.coche },
};

/** Une mesure à la fois, dans l'ordre des demandes. */
function enFile(processus: boolean): Promise<VitesseVue> {
  const suivante = file.catch(() => {}).then(() => api.mesurerVitesse(processus));
  file = suivante;
  return suivante;
}

function heure(secondes: number): string {
  const d = new Date(secondes * 1000);
  return `${d.getHours()} h ${String(d.getMinutes()).padStart(2, "0")}`;
}

function statut(html: string) {
  $("#statut-vitesse").innerHTML = html;
}

function bouton(c: ConstatVitesse): string {
  if (!c.action) return "";
  const { libelle, outil } = c.action;
  const cible = outil.startsWith("ecran:") ? `data-aller="${echapper(outil.slice(6))}"` : `data-outil="${echapper(outil)}"`;
  return `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" ${cible}>${echapper(libelle)}</button>`;
}

function programmes(c: ConstatVitesse): string {
  if (!c.programmes.length) return "";
  const valeur = (p: ConstatVitesse["programmes"][number]) =>
    c.id === "processeur" ? `${Math.round(p.processeur)} %` : taille(p.memoire);
  const titre = c.id === "processeur" ? "Les plus actifs pendant la mesure" : "Les plus gros en mémoire";
  return `<p class="ui-note">${titre}&nbsp;:</p><ul class="constat__programmes">${c.programmes
    .map(
      (p) =>
        `<li><span class="mono">${echapper(p.nom)}</span><span class="ui-note">${p.processus} ${pluriel(p.processus, "processus", "processus")}</span><span>${valeur(p)}</span></li>`,
    )
    .join("")}</ul>`;
}

function constat(c: ConstatVitesse): string {
  const v = VERDICTS[c.verdict];
  return `<li class="constat constat--${c.verdict}" data-constat="${echapper(c.id)}">
    <div class="constat__tete"><h2 class="constat__nom">${echapper(c.nom)}</h2><span class="ui-badge ${v.badge}">${v.icone}${v.texte}</span></div>
    <p class="constat__valeur">${echapper(c.valeur)}</p>
    ${c.phrase ? `<p>${echapper(c.phrase)}</p>` : ""}
    ${programmes(c)}
    <p class="ui-note constat__seuil">Seuil de Clean&nbsp;: ${echapper(c.seuil)}</p>
    ${bouton(c) ? `<div>${bouton(c)}</div>` : ""}
  </li>`;
}

function rendre() {
  if (!vue) return;
  const v = vue;
  const visibles = v.constats.filter((c) => c.verdict !== "en-ordre");
  const enOrdre = v.constats.filter((c) => c.verdict === "en-ordre");
  const voir = v.constats.filter((c) => c.verdict === "a-vous-de-voir").length;
  const resume = v.a_regler
    ? `${v.a_regler} ${pluriel(v.a_regler, "point à régler", "points à régler")}`
    : "Aucun point à régler";
  $("#resume-vitesse").textContent = `${resume}${voir ? `, ${voir} à voir` : ""}. Mesuré à ${heure(v.date)}.`;
  $("#liste-vitesse").innerHTML = `${visibles.length ? `<ul class="constats">${visibles.map(constat).join("")}</ul>` : ""}
    ${
      enOrdre.length
        ? `<details class="ui-card constats__en-ordre"${visibles.length ? "" : " open"}><summary>${enOrdre.length} ${pluriel(enOrdre.length, "point en ordre", "points en ordre")}</summary><ul class="constats">${enOrdre.map(constat).join("")}</ul></details>`
        : ""
    }`;
}

/** Mesure pour l'écran (avec le processeur). */
export function chargerVitesse(): Promise<VitesseVue | null> {
  if (enCours) return enCours;
  enCours = (async () => {
    statut(
      `<div class="vitesse__attente"><p class="ui-note">Mesure de la mémoire, du processeur et des disques (une dizaine de secondes)…</p><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-action="annuler-vitesse">Annuler la mesure</button></div>`,
    );
    $<HTMLButtonElement>('[data-action="mesurer-vitesse"]').disabled = true;
    try {
      vue = await enFile(true);
      statut("");
      rendre();
      auChargement(vue);
      return vue;
    } catch (e) {
      const texte = String(e);
      statut(
        texte.includes("annulée")
          ? `<p class="ui-note">Mesure annulée. ${vue ? "Les points affichés viennent de la mesure précédente." : ""}</p>`
          : `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Mesure impossible</p><p class="ui-alert__description">${echapper(texte)}</p></div>`,
      );
      return null;
    } finally {
      $<HTMLButtonElement>('[data-action="mesurer-vitesse"]').disabled = false;
      enCours = null;
    }
  })();
  return enCours;
}

/** L'heure de la dernière mesure de l'écran (secondes depuis 1970), s'il y en a une. */
export const dateVitesse = () => (vue?.processus ? vue.date : null);

/** Pour le bilan : la dernière mesure de l'écran, sinon une mesure sans le processeur. */
export async function vitessePourBilan(): Promise<VitesseVue> {
  if (vue) return vue;
  if (enCours) {
    const v = await enCours;
    if (v) return v;
  }
  return enFile(false);
}

export function brancherVitesse(apresMesure: (v: VitesseVue) => void) {
  auChargement = apresMesure;
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("button");
    if (b?.dataset.action === "mesurer-vitesse") void chargerVitesse();
    if (b?.dataset.action === "annuler-vitesse") {
      b.disabled = true;
      void api.annulerVitesse();
    }
  });
}
