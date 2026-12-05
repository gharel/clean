// Calculs des activités (spec 025), sans DOM : temps écoulé, temps restant estimé, pourcentage,
// regroupement des refus de Windows.
import { NB, taille } from "./format";

/** « 12 s », « 3 min 05 s », « 1 h 02 min ». */
export function temps(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  if (s < 60) return `${s}${NB}s`;
  const min = Math.floor(s / 60);
  if (min < 60) return `${min}${NB}min${NB}${String(s % 60).padStart(2, "0")}${NB}s`;
  return `${Math.floor(min / 60)}${NB}h${NB}${String(min % 60).padStart(2, "0")}${NB}min`;
}

/** Pourcentage entier, borné à 0..100 ; `null` sans total connu. */
export function pourcentage(fait: number, total: number | null | undefined): number | null {
  if (!total || total <= 0) return null;
  return Math.max(0, Math.min(100, Math.floor((fait / total) * 100)));
}

/** Recul minimal avant d'estimer le temps restant. */
export const RECUL_MS = 3000;

/**
 * Temps restant estimé, en millisecondes, au rythme moyen depuis le début ; `null` tant qu'il
 * n'y a pas assez de recul (moins de 3 s, rien de fait) ou sans total.
 */
export function restant(ecouleMs: number, fait: number, total: number | null | undefined): number | null {
  if (!total || total <= 0 || fait <= 0 || ecouleMs < RECUL_MS) return null;
  if (fait >= total) return 0;
  return (ecouleMs * (total - fait)) / fait;
}

/** « moins de 10 s », « environ 40 s », « environ 3 min », « environ 1 h 10 min ». */
export function restantTexte(ms: number | null): string {
  if (ms === null) return "estimation…";
  const s = Math.round(ms / 1000);
  if (s < 10) return "moins de 10" + NB + "s";
  if (s < 60) return `environ ${Math.round(s / 5) * 5}${NB}s`;
  const min = Math.round(s / 60);
  if (min < 60) return `environ ${min}${NB}min`;
  return `environ ${Math.floor(min / 60)}${NB}h${NB}${String(min % 60).padStart(2, "0")}${NB}min`;
}

export interface Refus {
  chemin: string;
  taille: number;
  raison: string;
}

export interface GroupeRefus {
  raison: string;
  nombre: number;
  taille: number;
  chemins: string[];
  /** Explication en clair, quand la raison est connue. */
  explication: string | null;
}

const EXPLICATIONS: [RegExp, string][] = [
  [
    /en cours d’utilisation/,
    "Des programmes ouverts les utilisent (navigateur, miniatures de l’Explorateur, applis en arrière-plan)\u00a0: ils partiront au prochain nettoyage, une fois ces programmes fermés.",
  ],
  [/accès refusé/, "Windows protège ces fichiers\u00a0: Clean ne force jamais."],
  [/chemin trop long/, "La corbeille de Windows n’accepte pas ces chemins trop longs."],
  [/remplacé|lien|jonction/, "Changés depuis l’aperçu\u00a0: Clean ne les a pas touchés, par sécurité."],
];

/** Les refus regroupés par raison, du plus lourd au plus léger. */
export function regrouperRefus(refus: Refus[]): GroupeRefus[] {
  const groupes = new Map<string, GroupeRefus>();
  for (const r of refus) {
    // « refusé par Windows (0x…) » : un groupe par code.
    const g = groupes.get(r.raison) ?? {
      raison: r.raison,
      nombre: 0,
      taille: 0,
      chemins: [],
      explication: EXPLICATIONS.find(([motif]) => motif.test(r.raison))?.[1] ?? null,
    };
    g.nombre += 1;
    g.taille += r.taille;
    g.chemins.push(r.chemin);
    groupes.set(r.raison, g);
  }
  return [...groupes.values()].sort((a, b) => b.taille - a.taille || b.nombre - a.nombre);
}

/** « 412 éléments, 98 Mo ». */
export function resumeGroupe(g: GroupeRefus): string {
  const n = g.nombre > 1 ? `${g.nombre} éléments` : "1 élément";
  return g.taille ? `${n}, ${taille(g.taille)}` : n;
}
