// Mise en forme française, identique à clean-core/src/format.rs : « 39,1 Go », espace insécable.

export const NB = "\u00a0";
const KO = 1024;
const MO = KO * 1024;
const GO = MO * 1024;

const virgule = (valeur: number, decimales: number) => valeur.toFixed(decimales).replace(".", ",");

export function taille(octets: number): string {
  if (octets >= GO) return `${virgule(octets / GO, 1)}${NB}Go`;
  if (octets >= MO) return `${virgule(octets / MO, 0)}${NB}Mo`;
  if (octets >= KO) return `${virgule(octets / KO, 0)}${NB}Ko`;
  return `${octets}${NB}${pluriel(octets, "octet", "octets")}`;
}

/** L'accord après une taille : « 0 octet occupé », « 12 Go occupés ». */
export const accord = (octets: number, un: string, plusieurs: string) => (octets < 2 ? un : plusieurs);

export function nombre(n: number): string {
  return String(Math.round(n)).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
}

const MOIS = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];

/** « 3 déc. », ou « 3 déc. 2025 » si ce n'est pas l'année en cours. */
export function date(secondes: number, maintenant = new Date()): string {
  const d = new Date(secondes * 1000);
  const jour = d.getDate() === 1 ? "1er" : String(d.getDate());
  const annee = d.getFullYear() !== maintenant.getFullYear() ? `${NB}${d.getFullYear()}` : "";
  return `${jour}${NB}${MOIS[d.getMonth()]}${annee}`;
}

/** « à l'instant », « il y a 5 min », « il y a 3 h », « hier », « il y a 2 jours ». */
export function depuis(secondes: number, maintenant = Date.now()): string {
  const ecart = Math.max(0, Math.round(maintenant / 1000 - secondes));
  if (ecart < 60) return "à l’instant";
  if (ecart < 3600) return `il y a ${Math.floor(ecart / 60)}${NB}min`;
  if (ecart < 86400) return `il y a ${Math.floor(ecart / 3600)}${NB}h`;
  const jours = Math.floor(ecart / 86400);
  return jours === 1 ? "hier" : `il y a ${jours}${NB}jours`;
}

/**
 * La date d'une analyse ou d'une recherche, la même partout (spec 026) : « à l’instant »,
 * « il y a 3 minutes », « il y a 2 heures », « hier », « il y a 4 jours », puis « le 3 déc. ».
 */
export function quand(secondes: number, maintenant = Date.now()): string {
  const ecart = Math.max(0, Math.round(maintenant / 1000 - secondes));
  if (ecart < 60) return "à l’instant";
  if (ecart < 3600) {
    const m = Math.floor(ecart / 60);
    return `il y a ${m}${NB}${pluriel(m, "minute", "minutes")}`;
  }
  if (ecart < 86400) {
    const h = Math.floor(ecart / 3600);
    return `il y a ${h}${NB}${pluriel(h, "heure", "heures")}`;
  }
  const jours = Math.floor(ecart / 86400);
  if (jours === 1) return "hier";
  if (jours < 7) return `il y a ${jours}${NB}jours`;
  return `le ${date(secondes, new Date(maintenant))}`;
}

/** « Inutilisé depuis 4 mois » au-delà de 90 jours, sinon rien. */
export function age(secondes: number, maintenant = Date.now()): string | null {
  const jours = Math.round((maintenant / 1000 - secondes) / 86400);
  if (jours < 90) return null;
  const mois = Math.round(jours / 30.4);
  return mois >= 12 ? "Inutilisé depuis plus d’un an" : `Inutilisé depuis ${mois}${NB}mois`;
}

export function duree(ms: number): string {
  return `${virgule(ms / 1000, 1)}${NB}s`;
}

const ENTITES: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
export const echapper = (s: string) => s.replace(/[&<>"']/g, (c) => ENTITES[c] ?? c);

export const pluriel = (n: number, un: string, plusieurs: string) => (n > 1 ? plusieurs : un);
