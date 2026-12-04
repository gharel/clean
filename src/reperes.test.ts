// Repères de la spec 018, lus en chaîne (pas de DOM dans Vitest).
import { describe, expect, it } from "vitest";
import { version } from "./graphiques";
import { I } from "./icones";
import { badge, chiffres, ecart, iconeClasse, initiale, pile, vignette } from "./reperes";

describe("initiale et vignette (spec 018)", () => {
  it("prend la première lettre ou le premier chiffre, en capitale", () => {
    expect(initiale("7-Zip 24.08 (x64)")).toBe("7");
    expect(initiale("éditeur de code")).toBe("É");
    expect(initiale("  (x) Outil")).toBe("X");
    expect(initiale("")).toBe("?");
  });

  it("saute le nom de l'éditeur en tête du nom du programme", () => {
    expect(initiale("Exemple Lecteur Vidéo", "Exemple Corporation")).toBe("L");
    expect(initiale("Exemple® Pilote", "EXEMPLE")).toBe("P");
    expect(initiale("Exemple", "Exemple")).toBe("E");
    expect(initiale("Lecteur", "Exemple")).toBe("L");
    expect(initiale("Notepad++ (64-bit x64)", "Notepad++ Team")).toBe("N");
  });

  it("une vignette est décorative, échappée, et garde sa clé pour l'icône", () => {
    const h = vignette({ nom: "<b>Outil", cle: "programme:hkcu:<x>" });
    expect(h).toContain('aria-hidden="true"');
    expect(h).toContain('data-icone="programme:hkcu:&lt;x&gt;"');
    expect(h).toContain(">B<");
    expect(h).not.toContain("data-lue");
    expect(vignette({ nom: "Outil", cle: "programme:x", icone: null })).toContain("data-lue");
    expect(vignette({ nom: "Outil", cle: null, icone: "data:image/png;base64,AAAA" })).toMatch(
      /<img src="data:image\/png;base64,AAAA" alt="">/,
    );
  });

  it("une pile montre six vignettes au plus, puis le reste", () => {
    const v = Array.from({ length: 8 }, (_, i) => vignette({ nom: `P${i}`, cle: null }));
    const h = pile(v, "8 logiciels à mettre à jour");
    expect([...h.matchAll(/class="vignette"/g)]).toHaveLength(6);
    expect(h).toContain(">+2<");
    expect(h).toContain('aria-label="8 logiciels à mettre à jour"');
    expect(pile([], "rien")).toBe("");
  });
});

describe("écart entre deux versions (spec 018)", () => {
  it("coupe la nouvelle version au premier nombre qui change", () => {
    expect(ecart("24.07", "24.08")).toEqual({ commun: "24.", change: "08" });
    expect(ecart("132.0", "133.0.3")).toEqual({ commun: "", change: "133.0.3" });
    expect(ecart("14.40.33810.0", "14.42.34433.0")).toEqual({ commun: "14.", change: "42.34433.0" });
    expect(ecart("3.0.20", "3.0.21")).toEqual({ commun: "3.0.", change: "21" });
    expect(ecart("1.2", "1.2.1")).toEqual({ commun: "1.2.", change: "1" });
  });

  it("rien à mettre en évidence pour des versions égales ou qui ne se comparent pas", () => {
    expect(ecart("1.2.0", "1.2.0")).toEqual({ commun: "1.2.0", change: "" });
    expect(ecart("24.7", "24.07")).toEqual({ commun: "24.07", change: "" });
    expect(ecart("1.2", "1.2.0")).toEqual({ commun: "1.2.0", change: "" });
    expect(ecart("Unknown", "2.0")).toEqual({ commun: "2.0", change: "" });
    expect(ecart("< 1.2", "1.3")).toEqual({ commun: "1.3", change: "" });
    expect(ecart("v1.2", "v1.3")).toEqual({ commun: "v1.3", change: "" });
    expect(ecart("1.2-beta", "1.2-rc")).toEqual({ commun: "1.2-", change: "rc" });
  });

  it("le passage de version surligne la partie qui change, sans toucher au texte lu", () => {
    const h = version("24.07", "24.08");
    expect(h).toContain('24.<mark class="g-version__change">08</mark>');
    expect(h.replace(/<[^>]+>/g, "")).toBe("24.07 vers 24.08");
    expect(version("1.0", "1.0")).not.toContain("<mark");
  });
});

describe("icônes des pilotes, chiffres et badges (spec 018)", () => {
  it("chaque classe connue a son icône, les autres une puce", () => {
    expect(iconeClasse("Affichage")).toBe(I.ecran);
    expect(iconeClasse("Micrologiciel (programme interne du matériel)")).toBe(I.processeur);
    expect(iconeClasse("Réseau")).toBe(I.wifi);
    expect(iconeClasse("Extension de pilote")).toBe(I.piece);
    expect(iconeClasse("Inconnue42")).toBe(I.puce);
  });

  it("une rangée de chiffres saute les zéros et se tait sans rien", () => {
    const h = chiffres(
      [
        { icone: I.haut, n: 2, texte: "plus récents" },
        { icone: I.egal, n: 0, texte: "de même date" },
        { icone: I.bas, n: 1, texte: "plus ancien" },
      ],
      "Pilotes comparés",
    );
    expect([...h.matchAll(/class="chiffres__un"/g)]).toHaveLength(2);
    expect(h).not.toContain("même date");
    expect(chiffres([{ icone: I.bas, n: 0, texte: "x" }], "rien")).toBe("");
  });

  it("un badge porte son icône devant ses mots", () => {
    expect(badge("ui-badge--secondary", I.cadenas, "Nécessaire à Clean")).toMatch(
      /^<span class="ui-badge ui-badge--secondary"><svg[^]*<\/svg>Nécessaire à Clean<\/span>$/,
    );
  });
});
