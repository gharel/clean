import { describe, expect, it } from "vitest";
import {
  erreurNettoyage,
  expliquerRefus,
  pourcentage,
  RELANCES_MAX,
  regrouperRefus,
  relancable,
  restant,
  restantTexte,
  resumeGroupe,
  sousEnsemble,
  temps,
} from "./activite-calcul";
import type { ApercuVue, GroupeApercu } from "./types";

const MO = 1024 * 1024;

describe("activités : temps et pourcentage (spec 025)", () => {
  it("écrit le temps écoulé", () => {
    expect(temps(12_400)).toBe("12\u00a0s");
    expect(temps(185_000)).toBe("3\u00a0min\u00a005\u00a0s");
    expect(temps(3_720_000)).toBe("1\u00a0h\u00a002\u00a0min");
  });

  it("borne le pourcentage et le refuse sans total", () => {
    expect(pourcentage(1, 4)).toBe(25);
    expect(pourcentage(9, 4)).toBe(100);
    expect(pourcentage(1, 0)).toBeNull();
    expect(pourcentage(1, null)).toBeNull();
  });

  it("estime le temps restant au rythme moyen, seulement avec du recul", () => {
    expect(restant(2_000, 1, 4)).toBeNull();
    expect(restant(10_000, 0, 4)).toBeNull();
    expect(restant(10_000, 1, null)).toBeNull();
    expect(restant(10_000, 1, 4)).toBe(30_000);
    expect(restant(10_000, 4, 4)).toBe(0);
    expect(restantTexte(null)).toBe("estimation…");
    expect(restantTexte(4_000)).toBe("moins de 10\u00a0s");
    expect(restantTexte(38_000)).toBe("environ 40\u00a0s");
    expect(restantTexte(170_000)).toBe("environ 3\u00a0min");
    expect(restantTexte(4_200_000)).toBe("environ 1\u00a0h\u00a010\u00a0min");
  });
});

describe("refus de Windows regroupés (spec 025)", () => {
  it("regroupe par raison, du plus lourd au plus léger, avec l’explication", () => {
    const groupes = regrouperRefus([
      { chemin: "A/data_0", taille: 40 * MO, raison: "fichier en cours d’utilisation" },
      { chemin: "A/x.tmp", taille: 1 * MO, raison: "refusé par Windows (0x80004005)" },
      { chemin: "B/index", taille: 60 * MO, raison: "fichier en cours d’utilisation" },
    ]);
    expect(groupes.map((g) => g.raison)).toEqual(["fichier en cours d’utilisation", "refusé par Windows (0x80004005)"]);
    expect(groupes[0].nombre).toBe(2);
    expect(resumeGroupe(groupes[0])).toBe("2 éléments, 100\u00a0Mo");
    expect(groupes[0].explication).toContain("une fois ces programmes fermés");
    expect(groupes[1].explication).toContain("redémarrage");
  });
});

describe("refus expliqués (spec 028)", () => {
  it("chaque raison du cœur a une explication, avec le geste quand il y en a un", () => {
    const raisons = [
      "fichier en cours d’utilisation",
      "accès refusé",
      "disparu entre-temps",
      "chemin trop long pour la corbeille",
      "refusé par Windows (0x80070005)",
      "refusé au dernier moment par les garde-fous",
      "non traité (opération interrompue)",
      "illisible : erreur",
      "utilisé par Navigateur.exe",
      "laissé de côté : Navigateur.exe est ouvert",
      "exclu par la règle",
      "protégé : dossier système",
    ];
    for (const r of raisons) expect(expliquerRefus(r), r).toBeTruthy();
    expect(expliquerRefus("utilisé par Navigateur.exe")).toContain("Vérifier à nouveau");
    expect(expliquerRefus("raison inconnue")).toBeNull();
  });
});

describe("relance d’un nettoyage (spec 031)", () => {
  const groupe = (chemins: [string, number][]): GroupeApercu => ({
    regle: "r",
    nom: "R",
    emplacement: "C:/x",
    elements: chemins.map(([chemin, taille]) => ({ chemin, taille, fichiers: 1, dossier: false })),
    laisses: [],
    taille: chemins.reduce((s, [, t]) => s + t, 0),
    refus: null,
  });
  const apercu = (groupes: GroupeApercu[], blocages: string[] = []): ApercuVue => ({
    id: 1,
    ecartes: [],
    groupes,
    taille: groupes.reduce((s, g) => s + g.taille, 0),
    fichiers: 0,
    elements: 0,
    programmes: [],
    corbeille: null,
    agrandir: null,
    blocages,
    bloquants: [],
    laisser: false,
    avertissements: [],
  });

  it("un sous-ensemble repart seul ; un chemin nouveau, une taille plus grande ou un blocage rouvrent l’aperçu", () => {
    const valide = apercu([groupe([["a", 10], ["b", 20]]), groupe([["c", 5]])]);
    expect(sousEnsemble(apercu([groupe([["a", 10]])]), valide)).toBe(true);
    expect(sousEnsemble(valide, valide)).toBe(true);
    expect(sousEnsemble(apercu([groupe([["a", 10], ["d", 1]])]), valide)).toBe(false);
    expect(sousEnsemble(apercu([groupe([["a", 40]])]), valide)).toBe(false);
    expect(sousEnsemble(apercu([groupe([["a", 10]])], ["Fermez d’abord : x."]), valide)).toBe(false);
  });

  it("l’erreur typée : expiré ou élément nommé, au plus trois relances", () => {
    expect(erreurNettoyage("Rien n’a été déplacé.")).toEqual({ genre: "general", message: "Rien n’a été déplacé.", cle: null });
    const expire = erreurNettoyage({ genre: "expire", message: "Trop ancien.", cle: null });
    expect(relancable(expire, 0)).toBe(true);
    expect(relancable(expire, RELANCES_MAX)).toBe(false);
    expect(relancable(erreurNettoyage({ genre: "general", message: "x", cle: "pip" }), 2)).toBe(true);
    expect(relancable(erreurNettoyage({ genre: "general", message: "x", cle: null }), 0)).toBe(false);
  });
});
