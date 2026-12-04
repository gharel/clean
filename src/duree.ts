// Durée des démarrages (spec 020, lot D, ADR 0009) : le rendu, sans DOM ni appel au cœur.
import { date, echapper } from "./format";
import { barre, colonnes } from "./graphiques";
import { I } from "./icones";
import type { DureeDemarrage } from "./types";

/** « 48 s », « 9,1 s ». */
export function secondes(ms: number): string {
  const s = ms / 1000;
  return `${s >= 10 ? Math.round(s) : String(Math.round(s * 10) / 10).replace(".", ",")}\u00a0s`;
}

const GENRES: Record<DureeDemarrage["ralentisseurs"][number]["genre"], string> = {
  programme: "programme",
  pilote: "pilote",
  service: "service",
  peripherique: "périphérique",
  "arret-service": "service, à l’arrêt",
};

export const BOUTON_DUREE = (texte: string) =>
  `<div><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-action="lire-duree" title="Windows demande les droits administrateur">${I.bouclier}${texte}<span class="sr-only"> (droits administrateur)</span></button></div>`;

/** Médiane d'une liste non vide. */
export function mediane(x: number[]): number {
  const t = [...x].sort((a, b) => a - b);
  const m = Math.floor(t.length / 2);
  return t.length % 2 ? t[m] : (t[m - 1] + t[m]) / 2;
}

export function duree(d: DureeDemarrage): string {
  if (!d.demarrages.length && !d.ralentisseurs.length) {
    return `<p>Windows n’a noté aucun démarrage chronométré depuis 90\u00a0jours.</p>${BOUTON_DUREE("Lire de nouveau…")}`;
  }
  const morceaux: string[] = [];
  const dernier = d.demarrages[0];
  if (dernier) {
    const med = d.demarrages.length > 1 ? ` Médiane des ${d.demarrages.length}\u00a0derniers\u00a0: ${secondes(mediane(d.demarrages.map((x) => x.duree_ms)))}.` : "";
    morceaux.push(
      `<p class="duree__resume">Dernier démarrage\u00a0: <strong>${secondes(dernier.duree_ms)}</strong>, dont ${secondes(dernier.apres_session_ms)} après l’ouverture de session.${med}</p>`,
    );
    const points = d.demarrages
      .slice(0, 10)
      .reverse()
      .map((x) => ({ etiquette: date(x.date), valeur: x.duree_ms, texte: secondes(x.duree_ms) }));
    if (points.length > 1) morceaux.push(colonnes({ points, nom: "Durée des derniers démarrages" }));
  }
  if (d.arrets[0]) morceaux.push(`<p class="ui-note">Dernier arrêt\u00a0: ${secondes(d.arrets[0].duree_ms)}.</p>`);
  if (d.ralentisseurs.length) {
    const max = Math.max(...d.ralentisseurs.map((r) => r.retard_ms));
    morceaux.push(
      `<h3 class="duree__titre">Ralentisseurs nommés par Windows</h3><ul class="constat__programmes">${d.ralentisseurs
        .map(
          (r) =>
            `<li><span class="constat__prog-nom"><span class="mono">${echapper(r.nom)}</span><span class="ui-note">${GENRES[r.genre]}, ${r.fois}\u00a0fois</span></span>${barre(max ? r.retard_ms / max : 0)}<span class="chiffre">${secondes(r.retard_ms)}</span></li>`,
        )
        .join("")}</ul><p class="ui-note">Retard total sur 90\u00a0jours. Un programme se désactive dans Démarrage\u00a0; un pilote se met à jour par Windows Update ou le site du fabricant.</p>`,
    );
  }
  morceaux.push(BOUTON_DUREE("Lire de nouveau…"));
  return morceaux.join("");
}
