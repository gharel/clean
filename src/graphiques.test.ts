// Les visuels sont du HTML en chaîne : on les lit par expressions régulières (pas de DOM dans Vitest).
import { describe, expect, it } from "vitest";
import { barre, borne, colonnes, frise, jauge, segments, version } from "./graphiques";

const tous = (html: string, re: RegExp) => [...html.matchAll(re)].map((m) => m[1]);
const compte = (html: string, re: RegExp) => [...html.matchAll(re)].length;
const nom = (html: string) => /aria-label="([^"]*)"/.exec(html)?.[1];

describe("graphiques (spec 017)", () => {
  it("borne les parts entre 0 et 1, une valeur absurde vaut 0", () => {
    expect([borne(-1), borne(0.25), borne(2), borne(Number.NaN), borne(Number.POSITIVE_INFINITY)]).toEqual([0, 0.25, 1, 0, 0]);
  });

  it("jauge : les parts ne dépassent jamais la piste, le seuil est placé, le nom est échappé", () => {
    const h = jauge({ parts: [{ part: 0.7 }, { part: 0.6, ton: "attention" }], seuil: 0.85, nom: "Mémoire <b>" });
    expect(tous(h, /g-jauge__part" style="width:([\d.]+%)/g)).toEqual(["70%", "30%"]);
    expect(tous(h, /g-jauge__seuil" style="left:([\d.]+%)/g)).toEqual(["85%"]);
    expect(h).toContain('role="img"');
    expect(nom(h)).toBe("Mémoire &lt;b&gt;");
    expect(h).not.toContain("<b>");
  });

  it("jauge sans seuil : aucun repère ; une part absurde ne dessine rien", () => {
    expect(jauge({ parts: [{ part: 0.5 }], seuil: null, nom: "x" })).not.toContain("g-jauge__seuil");
    expect(jauge({ parts: [{ part: Number.NaN }], nom: "x" })).not.toContain("g-jauge__part");
  });

  it("barre : une petite part reste visible, une part nulle ne dessine rien", () => {
    expect(tous(barre(0.001), /width:([\d.]+%)/g)).toEqual(["2%"]);
    expect(tous(barre(0), /width:([\d.]+%)/g)).toEqual(["0%"]);
    expect(barre(0.5)).toContain('aria-hidden="true"');
  });

  it("segments : une part nulle ne dessine rien mais reste dans la légende et le nom accessible", () => {
    const h = segments({
      nom: "Disque C:",
      parts: [
        { nom: "Libre", valeur: 30, couleur: "var(--muted)", texte: "30 Go" },
        { nom: "Vide", valeur: 0, couleur: "red", texte: "0 Go" },
        { nom: "Plein", valeur: 70, couleur: "var(--primary)", texte: "70 Go" },
      ],
    });
    expect(compte(h, /<i style="flex-grow/g)).toBe(2);
    expect(compte(h, /<li>/g)).toBe(3);
    expect(nom(h)).toBe("Disque C:\u00a0: Libre 30 Go, Vide 0 Go, Plein 70 Go");
  });

  it("segments d'un total nul : aucun bloc, aucune division par zéro", () => {
    const h = segments({ nom: "x", parts: [{ nom: "a", valeur: 0, couleur: "red", texte: "0" }] });
    expect(h).not.toContain("flex-grow");
    expect(h).not.toContain("NaN");
  });

  it("colonnes : seule la plus haute porte son chiffre ; le nom accessible ne cite que les jours actifs", () => {
    const h = colonnes({
      nom: "Par jour",
      points: [
        { etiquette: "1er déc.", valeur: 0, texte: "0" },
        { etiquette: "2 déc.", valeur: 5, texte: "5 Go" },
        { etiquette: "3 déc.", valeur: 10, texte: "10 Go" },
      ],
    });
    expect(tous(h, /g-colonnes__chiffre">([^<]*)</g)).toEqual(["10 Go"]);
    expect(nom(h)).toBe("Par jour\u00a0: 2 déc. 5 Go, 3 déc. 10 Go");
    expect(tous(h, /height:([\d.]+%)/g)).toEqual(["0%", "50%", "100%"]);
    expect(colonnes({ nom: "Vide", points: [{ etiquette: "a", valeur: 0, texte: "0" }] })).toContain("Vide\u00a0: rien");
  });

  it("frise : étapes faites cochées, une seule étape courante, aucune quand le parcours s'arrête", () => {
    const h = frise(["Cocher", "Aperçu", "Corbeille"], 1, "Étapes");
    expect(compte(h, /g-frise__etape--fait/g)).toBe(1);
    expect(tous(h, /aria-current="step">.*?g-frise__nom">([^<]*)</g)).toEqual(["Aperçu"]);
    const fin = frise(["Cocher", "Aperçu", "Corbeille"], 2, "Étapes", false);
    expect(compte(fin, /g-frise__etape--fait/g)).toBe(2);
    expect(fin).not.toContain("aria-current");
  });

  it("version : la flèche est décorative, le lecteur d'écran entend « vers »", () => {
    const h = version("1.2", "1.3 <x>", { avant: "Installé", apres: "Proposé" });
    expect(h.replace(/<svg[\s\S]*?<\/svg>/, "").replace(/<[^>]+>/g, "")).toBe("Installé1.2 vers Proposé1.3 &lt;x&gt;");
    expect(h).toContain('<svg class="ico" viewBox="0 0 24 24" aria-hidden="true">');
  });
});
