// Calculs des activités (spec 025), sans DOM : temps écoulé, temps restant estimé, pourcentage,
// regroupement des refus de Windows.
import { NB, taille } from "./format";
import type { ApercuVue, ErreurNettoyage } from "./types";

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
  [/en cours d’utilisation/, "Des programmes ouverts les utilisent (navigateur, miniatures de l’Explorateur, applis en arrière-plan)\u00a0: ils partiront au prochain nettoyage, une fois ces programmes fermés."],
  [/^utilisé par /, "Ce programme tourne encore, parfois sans fenêtre\u00a0: quittez-le (icône près de l’horloge ou Gestionnaire des tâches), puis cliquez sur «\u00a0Vérifier à nouveau\u00a0». Clean ne le ferme jamais de force."],
  [/^laissé de côté/, "Vous avez choisi de garder ce programme ouvert\u00a0: ces éléments partiront à un prochain nettoyage."],
  [/accès refusé/, "Windows protège ces fichiers et Clean ne force jamais\u00a0: ils appartiennent souvent à un autre compte ou à un service. Ouvrez le dossier pour voir de quoi il s’agit."],
  [/chemin trop long/, "La corbeille de Windows n’accepte pas ces chemins trop longs\u00a0: supprimez-les vous-même depuis l’Explorateur si vous le souhaitez."],
  [/disparu/, "Déjà retirés par leur programme entre l’aperçu et la corbeille\u00a0: rien à faire."],
  [/refusé par Windows/, "Windows a refusé de les déplacer sans dire pourquoi\u00a0: réessayez plus tard ou après un redémarrage."],
  [/garde-fous/, "Juste avant de les déplacer, Clean les a revérifiés et les a jugés risqués\u00a0: ils restent en place, par sécurité."],
  [/non traité/, "Le nettoyage s’est arrêté avant d’y arriver\u00a0: relancez-le pour les traiter."],
  [/illisible/, "Clean n’a pas pu les lire (droits ou disque occupé)\u00a0: rien n’a été touché."],
  [/protégé/, "Cet emplacement fait partie de ceux que Clean ne touche jamais (système, synchronisation, clés, jeux)."],
  [/terminé par un point/, "La corbeille de Windows ne sait pas traiter ces noms\u00a0: renommez-les ou supprimez-les depuis l’Explorateur."],
  [/exclu par la règle/, "Cette règle écarte volontairement cet élément\u00a0: il reste en place."],
  [/remplacé|lien|jonction/, "Changés depuis l’aperçu\u00a0: Clean ne les a pas touchés, par sécurité."],
];

/** L'explication en clair d'une raison de refus, avec le geste à faire quand il y en a un. */
export function expliquerRefus(raison: string): string | null {
  return EXPLICATIONS.find(([motif]) => motif.test(raison))?.[1] ?? null;
}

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
      explication: expliquerRefus(r.raison),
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

/** L'erreur d'un nettoyage, typée (spec 031) ; une simple phrase devient une erreur générale. */
export function erreurNettoyage(e: unknown): ErreurNettoyage {
  if (e && typeof e === "object" && "message" in e && "genre" in e) {
    const x = e as Partial<ErreurNettoyage>;
    return { genre: x.genre ?? "general", message: String(x.message ?? ""), cle: x.cle ?? null };
  }
  return { genre: "general", message: String(e), cle: null };
}

/** Au plus trois relances par nettoyage (spec 031). */
export const RELANCES_MAX = 3;

/** Une relance peut repartir sans redemander : l'erreur la permet, et il en reste. */
export function relancable(e: ErreurNettoyage, relances: number): boolean {
  return relances < RELANCES_MAX && (e.genre === "expire" || e.cle !== null);
}

/** Le nouvel aperçu ne fait que retirer (spec 031) : aucun chemin absent de l'aperçu validé, une
 * taille inférieure ou égale, rien qui bloque. Sinon, l'aperçu se rouvre pour validation. */
export function sousEnsemble(nouveau: ApercuVue, valide: ApercuVue): boolean {
  const montres = new Set(valide.groupes.flatMap((g) => g.elements.map((e) => e.chemin)));
  return (
    nouveau.blocages.length === 0 &&
    // La corbeille s'est remplie entre-temps : le débordement se valide (spec 042).
    (!nouveau.corbeilles.some((c) => c.alerte) || valide.corbeilles.some((c) => c.alerte)) &&
    nouveau.taille <= valide.taille &&
    nouveau.groupes.every((g) => g.elements.every((e) => montres.has(e.chemin)))
  );
}
