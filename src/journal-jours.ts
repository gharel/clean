// La place retirée par jour, pour les colonnes du journal (spec 017). Sans DOM : testée par Vitest.
import { date, taille } from "./format";
import type { Colonne } from "./graphiques";
import type { EntreeJournal } from "./types";

/** Ce qu'une entrée a retiré du disque : la corbeille, un compactage, Docker ; rien pour l'entretien du PC. */
export function retire(e: EntreeJournal): number {
  const action = e.action ?? "corbeille";
  if (action === "corbeille") return e.deplace;
  if (action === "compacte" || action === "definitif") return e.libere;
  return 0;
}

/**
 * Une colonne par jour (heure locale) sur les `jours` derniers, aujourd'hui en dernier.
 * `null` sous deux jours actifs : une seule colonne ne montre rien qu'une phrase ne dise mieux.
 */
export function placeParJour(entrees: EntreeJournal[], maintenant = new Date(), jours = 30): Colonne[] | null {
  const cle = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  const parJour = new Map<string, number>();
  for (const e of entrees) {
    const v = retire(e);
    if (v <= 0) continue;
    const k = cle(new Date(e.horodatage * 1000));
    parJour.set(k, (parJour.get(k) ?? 0) + v);
  }
  const points = Array.from({ length: jours }, (_, i) => {
    // Midi : un changement d'heure ne fait jamais sauter ni doubler un jour.
    const d = new Date(maintenant);
    d.setHours(12, 0, 0, 0);
    d.setDate(d.getDate() - (jours - 1 - i));
    const valeur = parJour.get(cle(d)) ?? 0;
    return { etiquette: date(d.getTime() / 1000, maintenant), valeur, texte: taille(valeur) };
  });
  return points.filter((p) => p.valeur > 0).length < 2 ? null : points;
}
