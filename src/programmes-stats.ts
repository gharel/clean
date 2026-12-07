// Statistiques et dernière utilisation des programmes (spec 029). Sans DOM : testé par Vitest.
import { date, nombre } from "./format";
import type { Colonne } from "./graphiques";
import type { Categorie, ProgrammeVue } from "./types";

export const MOIS_S = 30 * 24 * 3600;
/** Six mois : au-delà, « Pas utilisé depuis longtemps » (même seuil que le cœur). */
export const SIX_MOIS_S = 183 * 24 * 3600;

const secondes = (maintenant: number) => Math.floor(maintenant / 1000);

/** La dernière utilisation en clair, ou `null` quand Windows ne la connaît pas. */
export function utilisation(p: ProgrammeVue, maintenant = Date.now()): string | null {
  if (p.composant) return "Utilisé par d’autres programmes";
  if (p.derniere_utilisation === null) return null;
  const age = secondes(maintenant) - p.derniere_utilisation;
  if (age > SIX_MOIS_S) return `Pas utilisé depuis ${Math.floor(age / MOIS_S)}\u00a0mois`;
  const quand = date(p.derniere_utilisation, new Date(maintenant));
  return p.source_utilisation === "approximative" ? `Utilisé vers le ${quand}` : `Utilisé le ${quand}`;
}

/** Filtre « Pas utilisés depuis… » (en mois) ou « Avec un conseil ». Une date inconnue n'est
 * jamais comptée comme ancienne ; un composant n'est jamais « pas utilisé ». */
export function correspond(p: ProgrammeVue, filtre: string, maintenant = Date.now()): boolean {
  if (filtre === "tous" || filtre === "") return true;
  if (filtre === "conseil") return p.conseil !== null && p.conseil.genre !== "garder";
  const mois = Number(filtre);
  if (!Number.isFinite(mois) || p.composant || p.derniere_utilisation === null) return false;
  return secondes(maintenant) - p.derniere_utilisation > mois * MOIS_S;
}

/** Tri par dernière utilisation : la plus récente d'abord, les dates inconnues à la fin. */
export function parUtilisation(a: ProgrammeVue, b: ProgrammeVue): number {
  const da = a.derniere_utilisation ?? -1;
  const db = b.derniere_utilisation ?? -1;
  return db - da || a.nom.localeCompare(b.nom, "fr");
}

export interface PartCategorie {
  categorie: Categorie;
  taille: number;
  nombre: number;
}

/** La place par catégorie, de la plus grosse à la plus petite ; « Autre » en dernier. */
export function parCategorie(liste: ProgrammeVue[], tailleDe: (p: ProgrammeVue) => number): PartCategorie[] {
  const parts = new Map<Categorie, PartCategorie>();
  for (const p of liste) {
    const part = parts.get(p.categorie) ?? { categorie: p.categorie, taille: 0, nombre: 0 };
    part.taille += tailleDe(p);
    part.nombre += 1;
    parts.set(p.categorie, part);
  }
  return [...parts.values()].sort(
    (a, b) => Number(a.categorie === "autre") - Number(b.categorie === "autre") || b.taille - a.taille || b.nombre - a.nombre,
  );
}

const MOIS_COURTS = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];

/** Les installations par mois sur les `mois` derniers, le mois en cours en dernier ; et combien
 * de dates sont approximatives. */
export function parMois(liste: ProgrammeVue[], maintenant = new Date(), mois = 24, minimum = 6): { points: Colonne[]; approximatives: number } {
  const compte = new Map<string, number>();
  let approximatives = 0;
  for (const p of liste) {
    if (!p.date) continue;
    const cle = p.date.slice(0, 7);
    compte.set(cle, (compte.get(cle) ?? 0) + 1);
    if (p.date_approximative) approximatives += 1;
  }
  const points: Colonne[] = [];
  for (let i = mois - 1; i >= 0; i--) {
    const d = new Date(maintenant.getFullYear(), maintenant.getMonth() - i, 15);
    const cle = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
    const n = compte.get(cle) ?? 0;
    points.push({
      etiquette: `${MOIS_COURTS[d.getMonth()]}\u00a0${d.getFullYear()}`,
      valeur: n,
      texte: `${nombre(n)} ${n > 1 ? "installations" : "installation"}`,
      court: nombre(n),
    });
  }
  // Les mois d'avant la première installation connue n'apprennent rien : on commence là (6 mois au moins).
  const premier = points.findIndex((x) => x.valeur > 0);
  return { points: premier < 0 ? points.slice(-minimum) : points.slice(Math.min(premier, points.length - minimum)), approximatives };
}

export interface Resume {
  nombre: number;
  store: number;
  inutilises: number;
  conseils: number;
  datesConnues: number;
}

/** Les chiffres de la bande : nombre, applis du Store, pas utilisés depuis 6 mois, à vous de voir. */
export function resumer(liste: ProgrammeVue[], maintenant = Date.now()): Resume {
  return {
    nombre: liste.length,
    store: liste.filter((p) => p.portee === "store").length,
    inutilises: liste.filter((p) => correspond(p, "6", maintenant)).length,
    conseils: liste.filter((p) => correspond(p, "conseil", maintenant)).length,
    datesConnues: liste.filter((p) => !p.composant && p.derniere_utilisation !== null).length,
  };
}
