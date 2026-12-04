import { describe, expect, it } from "vitest";
import { duree, mediane, secondes } from "./duree";
import type { DureeDemarrage } from "./types";

const JOUR = 86_400;

describe("durée du démarrage (spec 020, lot D)", () => {
  it("écrit les secondes à la française", () => {
    expect(secondes(48_400)).toBe("48\u00a0s");
    expect(secondes(9_140)).toBe("9,1\u00a0s");
    expect(secondes(2_000)).toBe("2\u00a0s");
  });

  it("prend la médiane, paire ou impaire", () => {
    expect(mediane([3, 1, 2])).toBe(2);
    expect(mediane([4, 1, 3, 2])).toBe(2.5);
  });

  it("résume le dernier démarrage, dessine les colonnes et classe les ralentisseurs", () => {
    const d: DureeDemarrage = {
      demarrages: [
        { date: 30 * JOUR, duree_ms: 48_000, apres_session_ms: 14_000 },
        { date: 20 * JOUR, duree_ms: 40_000, apres_session_ms: 9_000 },
        { date: 10 * JOUR, duree_ms: 61_000, apres_session_ms: 20_000 },
      ],
      arrets: [{ date: 29 * JOUR, duree_ms: 9_100 }],
      ralentisseurs: [
        { nom: "Service <Exemple>", genre: "service", retard_ms: 18_400, fois: 4, derniere: 28 * JOUR },
        { nom: "pilote-exemple.sys", genre: "pilote", retard_ms: 9_200, fois: 1, derniere: 25 * JOUR },
      ],
    };
    const html = duree(d);
    expect(html).toContain("Dernier démarrage\u00a0: <strong>48\u00a0s</strong>, dont 14\u00a0s après l’ouverture de session.");
    expect(html).toContain("Médiane des 3\u00a0derniers\u00a0: 48\u00a0s.");
    expect(html).toContain('class="g-colonnes"');
    expect(html).toContain("Dernier arrêt\u00a0: 9,1\u00a0s.");
    expect(html).toContain("Service &lt;Exemple&gt;");
    expect(html).toContain("service, 4\u00a0fois");
    expect(html).toContain("pilote, 1\u00a0fois");
    expect(html.match(/class="g-barre/g)).toHaveLength(2);
    // Les colonnes vont du plus ancien au plus récent : la plus haute porte son chiffre.
    expect(html.indexOf("61\u00a0s")).toBeGreaterThan(-1);
    expect(html).toContain('data-action="lire-duree"');
  });

  it("le dit quand Windows n’a rien noté", () => {
    const html = duree({ demarrages: [], arrets: [], ralentisseurs: [] });
    expect(html).toContain("aucun démarrage chronométré depuis 90\u00a0jours");
    expect(html).not.toContain("g-colonnes");
  });
});
