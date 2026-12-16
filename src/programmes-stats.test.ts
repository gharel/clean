import { describe, expect, it } from "vitest";
import { correspond, parCategorie, parMois, parUtilisation, resumer, utilisation } from "./programmes-stats";
import type { ProgrammeVue } from "./types";

const MAINTENANT = new Date(2026, 11, 6, 12).getTime();
const S = Math.floor(MAINTENANT / 1000);
const JOUR = 86_400;

function p(o: Partial<ProgrammeVue>): ProgrammeVue {
  return {
    id: o.nom ?? "x",
    nom: "x",
    editeur: null,
    version: null,
    date: null,
    date_approximative: false,
    portee: "tous",
    taille_declaree: null,
    mesurable: true,
    geste: null,
    refus: null,
    protection: null,
    lanceur: null,
    categorie: "autre",
    ancienne: null,
    dossier: null,
    emplacement: null,
    derniere_utilisation: null,
    lancements: null,
    source_utilisation: null,
    composant: false,
    role: null,
    conseil: null,
    ...o,
  };
}

describe("usage des logiciels (spec 029)", () => {
  it("dit la dernière utilisation, jamais devinée", () => {
    expect(utilisation(p({ derniere_utilisation: S - 3 * JOUR, source_utilisation: "menu" }), MAINTENANT)).toBe("Utilisé le 3 déc.");
    expect(utilisation(p({ derniere_utilisation: S - 3 * JOUR, source_utilisation: "approximative" }), MAINTENANT)).toBe("Utilisé vers le 3 déc.");
    expect(utilisation(p({ derniere_utilisation: S - 300 * JOUR, source_utilisation: "menu" }), MAINTENANT)).toBe("Pas utilisé depuis 10 mois");
    expect(utilisation(p({}), MAINTENANT)).toBeNull();
    expect(utilisation(p({ composant: true, derniere_utilisation: S - 900 * JOUR }), MAINTENANT)).toBe("Utilisé par d’autres programmes");
  });

  it("filtre et trie sans confondre inconnu et ancien", () => {
    const vieux = p({ nom: "vieux", derniere_utilisation: S - 400 * JOUR });
    const recent = p({ nom: "recent", derniere_utilisation: S - JOUR });
    const inconnu = p({ nom: "inconnu" });
    const composant = p({ nom: "composant", composant: true, derniere_utilisation: S - 900 * JOUR });
    const conseil = p({ nom: "conseil", conseil: { genre: "doublon", titre: "Fait doublon", raison: "x." } });
    const garder = p({ nom: "garder", conseil: { genre: "garder", titre: "Utile à d’autres programmes", raison: "x." } });
    const tous = [vieux, recent, inconnu, composant, conseil, garder];
    expect(tous.filter((x) => correspond(x, "12", MAINTENANT)).map((x) => x.nom)).toEqual(["vieux"]);
    expect(tous.filter((x) => correspond(x, "conseil", MAINTENANT)).map((x) => x.nom)).toEqual(["conseil"]);
    expect(tous.filter((x) => correspond(x, "tous", MAINTENANT))).toHaveLength(6);
    expect([inconnu, vieux, recent].sort(parUtilisation).map((x) => x.nom)).toEqual(["recent", "vieux", "inconnu"]);
    const r = resumer(tous, MAINTENANT);
    expect(r).toMatchObject({ nombre: 6, inutilises: 1, conseils: 1, datesConnues: 2 });
  });

  it("compte la place par catégorie et les installations par mois", () => {
    const liste = [
      p({ nom: "a", categorie: "photo", taille_declaree: 300 }),
      p({ nom: "b", categorie: "autre", taille_declaree: 900 }),
      p({ nom: "c", categorie: "photo", taille_declaree: 100, date: "2026-11-02" }),
      p({ nom: "d", categorie: "jeux", taille_declaree: 500, date: "2026-11-20", date_approximative: true }),
    ];
    const parts = parCategorie(liste, (x) => x.taille_declaree ?? 0);
    expect(parts.map((x) => [x.categorie, x.taille, x.nombre])).toEqual([["jeux", 500, 1], ["photo", 400, 2], ["autre", 900, 1]]);
    const m = parMois(liste, new Date(MAINTENANT), 3);
    expect(m.points.map((x) => x.valeur)).toEqual([0, 2, 0]);
    expect(m.points[1].etiquette).toBe("nov. 2026");
    expect(m.approximatives).toBe(1);
    const court = parMois(liste, new Date(MAINTENANT), 24, 4);
    expect(court.points).toHaveLength(4);
    expect(court.points.map((x) => x.valeur)).toEqual([0, 0, 2, 0]);
    expect(court.points[2].court).toBe("2");
    expect(parMois([], new Date(MAINTENANT)).points).toHaveLength(6);
  });
});
