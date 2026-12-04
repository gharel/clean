// Repères des specs 018 et 019, lus en chaîne (pas de DOM dans Vitest).
import { describe, expect, it } from "vitest";
import { version } from "./graphiques";
import { I } from "./icones";
import { badge, CATEGORIES, chiffres, ecart, iconeClasse, pile, vignetteCategorie } from "./reperes";
import type { Categorie } from "./types";

describe("vignettes de catégorie (spec 019)", () => {
  it("chaque catégorie a un nom et une icône, toutes différentes", () => {
    const toutes = Object.entries(CATEGORIES);
    expect(toutes).toHaveLength(16);
    for (const [, c] of toutes) {
      expect(c.nom).toMatch(/^[\p{Lu}\p{N}]/u);
      expect(c.icone).toMatch(/^<svg/);
    }
    expect(new Set(toutes.map(([, c]) => c.icone)).size).toBe(16);
    expect(CATEGORIES.video.nom).toBe("Vidéo");
    expect(CATEGORIES.photo.nom).toBe("Photo et dessin");
  });

  it("une vignette est décorative, porte l'icône de sa catégorie, et « Autre » à défaut", () => {
    const h = vignetteCategorie("video");
    expect(h).toContain('aria-hidden="true"');
    expect(h).toContain('data-categorie="video"');
    expect(h).toContain(I.video);
    expect(h).not.toContain("<img");
    expect(vignetteCategorie("inconnue" as Categorie)).toContain(I.grille);
  });

  it("une pile montre six vignettes au plus, puis le reste", () => {
    const v = Array.from({ length: 8 }, () => vignetteCategorie("utilitaire"));
    const h = pile(v, "8 logiciels à mettre à jour");
    expect([...h.matchAll(/class="vignette vignette--icone"/g)]).toHaveLength(6);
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
