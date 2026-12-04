import { describe, expect, it } from "vitest";
import { placeParJour } from "./journal-jours";
import type { EntreeJournal } from "./types";

const maintenant = new Date(2026, 11, 4, 15, 30);
const GO = 1024 ** 3;

/** Une entrée datée de `jours` jours avant `maintenant`, à l'heure donnée. */
function e(jours: number, o: Partial<EntreeJournal>, heure = 10): EntreeJournal {
  const d = new Date(maintenant);
  d.setDate(d.getDate() - jours);
  d.setHours(heure, 0, 0, 0);
  return { horodatage: d.getTime() / 1000, regle: "r", nom: "n", action: "corbeille", detail: null, deplace: 0, saute: 0, libere: 0, ...o };
}

describe("placeParJour (journal, spec 017)", () => {
  it("rien sous deux jours actifs", () => {
    expect(placeParJour([], maintenant)).toBeNull();
    expect(placeParJour([e(1, { deplace: GO }), e(1, { deplace: GO }, 18)], maintenant)).toBeNull();
  });

  it("30 jours, aujourd'hui en dernier, les entrées d'un même jour s'additionnent", () => {
    const p = placeParJour([e(0, { deplace: GO }), e(0, { deplace: GO }, 23), e(3, { deplace: 2 * GO })], maintenant);
    expect(p).toHaveLength(30);
    expect(p?.[29]).toMatchObject({ etiquette: "4\u00a0déc.", valeur: 2 * GO });
    expect(p?.[26].valeur).toBe(2 * GO);
    expect(p?.filter((x) => x.valeur > 0)).toHaveLength(2);
  });

  it("le bord de la fenêtre : il y a 29 jours compte, il y a 30 jours non", () => {
    const p = placeParJour([e(29, { deplace: GO }), e(30, { deplace: 5 * GO }), e(0, { deplace: GO })], maintenant);
    expect(p?.[0].valeur).toBe(GO);
    expect(p?.reduce((s, x) => s + x.valeur, 0)).toBe(2 * GO);
  });

  it("compactage et Docker comptent ce qu'ils ont rendu ; l'entretien du PC ne compte pas", () => {
    const p = placeParJour(
      [
        e(2, { action: "compacte", libere: 3 * GO }),
        e(5, { action: "definitif", libere: GO }),
        e(1, { action: "desinstalle", deplace: 9 * GO, libere: 9 * GO }),
        e(1, { action: "mis-a-jour", libere: 9 * GO }),
      ],
      maintenant,
    );
    expect(p?.[27].valeur).toBe(3 * GO);
    expect(p?.[24].valeur).toBe(GO);
    expect(p?.[28].valeur).toBe(0);
  });
});
