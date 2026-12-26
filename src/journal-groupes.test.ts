// Fuseau fixé avant toute date : le jour du recul de l'heure (25 oct. 2026, Paris) est testé.
(globalThis as unknown as { process: { env: Record<string, string> } }).process.env.TZ = "Europe/Paris";
import { describe, expect, it } from "vitest";
import { grouperParMinute, heureMinute, nombreMinutes, placeGroupe, resultat, resultatGroupe, resumeGroupe } from "./journal-groupes";
import type { EntreeJournal } from "./types";

const GO = 1024 ** 3;
const maintenant = new Date(2026, 11, 6, 15, 0);

function e(horodatage: number, o: Partial<EntreeJournal> = {}): EntreeJournal {
  return { horodatage, regle: "r", nom: "n", action: "corbeille", detail: null, deplace: 0, saute: 0, libere: 0, ...o };
}
const a = (j: number, h: number, m: number, s = 0) => new Date(2026, 11, j, h, m, s).getTime() / 1000;

describe("grouperParMinute (journal, spec 030)", () => {
  it("une minute = un groupe ; deux minutes voisines jamais fusionnées ; ordre décroissant", () => {
    const jours = grouperParMinute(
      [e(a(6, 14, 32, 5), { nom: "A" }), e(a(6, 14, 32, 50), { nom: "B" }), e(a(6, 14, 33, 1), { nom: "C" }), e(a(6, 14, 31, 59), { nom: "D" })],
      maintenant,
    );
    expect(jours).toHaveLength(1);
    expect(jours[0].titre).toBe("Aujourd’hui");
    expect(jours[0].groupes.map((g) => g.entrees.map((x) => x.nom))).toEqual([["C"], ["B", "A"], ["D"]]);
    expect(heureMinute(jours[0].groupes[1].cle)).toBe("14\u00a0h\u00a032");
  });

  it("compte les nettoyages, pas les emplacements", () => {
    const vidage = [1, 2, 3, 4, 5, 6, 7, 8].map((s) => e(a(6, 14, 32, s)));
    expect(nombreMinutes(vidage)).toBe(1);
    expect(nombreMinutes([...vidage, e(a(6, 9, 0))])).toBe(2);
  });

  it("intertitres : aujourd’hui, hier, puis la date", () => {
    const jours = grouperParMinute([e(a(6, 9, 0)), e(a(5, 23, 59)), e(a(1, 10, 0)), e(a(5, 8, 0))], maintenant);
    expect(jours.map((j) => [j.titre, j.groupes.length])).toEqual([
      ["Aujourd’hui", 1],
      ["Hier", 2],
      ["1er\u00a0déc.", 1],
    ]);
  });

  it("le jour du recul de l’heure : deux « 2 h 15 » restent deux groupes, rien de perdu", () => {
    const ete = Date.UTC(2026, 9, 25, 0, 15) / 1000; // 2 h 15 heure d'été
    const hiver = Date.UTC(2026, 9, 25, 1, 15) / 1000; // 2 h 15 heure d'hiver
    const jours = grouperParMinute([e(ete, { nom: "été" }), e(hiver, { nom: "hiver" })], maintenant);
    expect(jours).toHaveLength(1);
    const g = jours[0].groupes;
    expect(g.map((x) => x.entrees[0].nom)).toEqual(["hiver", "été"]);
    expect(g.map((x) => heureMinute(x.cle))).toEqual(["02\u00a0h\u00a015", "02\u00a0h\u00a015"]);
  });
});

describe("résumé et résultat d’un groupe (spec 030)", () => {
  it("compte chaque type d’action, au singulier et au pluriel", () => {
    const t = a(6, 14, 32);
    const nettoyage = Array.from({ length: 15 }, () => e(t, { deplace: GO }));
    expect(resumeGroupe(nettoyage)).toBe("15 emplacements mis à la corbeille");
    expect(resumeGroupe([e(t, { deplace: GO }), e(t, { action: "compacte", libere: GO })])).toBe(
      "1 emplacement mis à la corbeille, 1 disque compacté",
    );
    const demarrage = [
      e(t, { action: "demarrage-desactive" }),
      e(t, { action: "demarrage-desactive" }),
      e(t, { action: "demarrage-desactive" }),
      e(t, { action: "demarrage-reactive" }),
    ];
    expect(resumeGroupe(demarrage)).toBe("3 entrées du démarrage désactivées, 1 réactivée");
    expect(resumeGroupe([e(t, { action: "definitif", libere: GO }), e(t, { action: "geste", detail: "Fait." })])).toBe(
      "Données Docker retirées, 1 geste de Vitesse",
    );
  });

  it("un échec est toujours visible, avec le nombre", () => {
    const t = a(6, 14, 32);
    const majs = [
      ...Array.from({ length: 5 }, () => e(t, { action: "mis-a-jour", detail: "1.0 → 2.0" })),
      e(t, { action: "mis-a-jour", detail: "1.0 → 2.0 : échec, droits administrateur requis." }),
    ];
    expect(resumeGroupe(majs)).toBe("5 logiciels mis à jour, 1 échec");
    expect(resultatGroupe(majs)).toBe("1 échec");
    expect(resultatGroupe([...majs, e(t, { deplace: GO })])).toBe("1 échec");
  });

  it("la place du groupe égale la somme des lignes dépliées ; sinon le mot court, sinon « Fait »", () => {
    const t = a(6, 14, 32);
    const g = [e(t, { deplace: 2 * GO }), e(t, { action: "compacte", libere: GO }), e(t, { action: "desinstalle" })];
    expect(placeGroupe(g)).toBe(3 * GO);
    expect(resultatGroupe(g)).toBe("3,0\u00a0Go");
    expect(resultatGroupe([e(t, { action: "desinstalle" }), e(t, { action: "desinstalle" })])).toBe("Désinstallé");
    expect(resultatGroupe([e(t, { action: "desinstalle" }), e(t, { action: "demarrage-reactive" })])).toBe("Fait");
    expect(resultat(e(t, { action: "geste", detail: "Échec : refusé." }))).toBe("Échec");
  });
});
