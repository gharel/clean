import { describe, expect, it } from "vitest";
import { accord, age, date, depuis, echapper, nombre, quand, taille } from "./format";

describe("format", () => {
  it("donne les tailles comme le cœur", () => {
    expect(taille(0)).toBe("0\u00a0octet");
    expect(taille(1)).toBe("1\u00a0octet");
    expect(taille(2)).toBe("2\u00a0octets");
    expect(`${taille(0)} ${accord(0, "occupé", "occupés")}`).toBe("0\u00a0octet occupé");
    expect(accord(2048, "occupé", "occupés")).toBe("occupés");
    expect(taille(2048)).toBe("2\u00a0Ko");
    expect(taille(312 * 1024 * 1024)).toBe("312\u00a0Mo");
    expect(taille(Math.floor(39.1 * 1024 ** 3))).toBe("39,1\u00a0Go");
  });

  it("sépare les milliers par une espace fine", () => {
    expect(nombre(3103932)).toBe("3 103 932");
    expect(nombre(42)).toBe("42");
  });

  it("date en français", () => {
    const maintenant = new Date(2026, 11, 4);
    expect(date(new Date(2026, 11, 1).getTime() / 1000, maintenant)).toBe("1er\u00a0déc.");
    expect(date(new Date(2025, 2, 9).getTime() / 1000, maintenant)).toBe("9\u00a0mars\u00a02025");
  });

  it("dit depuis quand", () => {
    const t = 1_800_000_000_000;
    expect(depuis(t / 1000 - 10, t)).toBe("à l’instant");
    expect(depuis(t / 1000 - 600, t)).toBe("il y a 10\u00a0min");
    expect(depuis(t / 1000 - 86400 * 3, t)).toBe("il y a 3\u00a0jours");
    expect(age(t / 1000 - 86400 * 30, t)).toBeNull();
    expect(age(t / 1000 - 86400 * 400, t)).toBe("Inutilisé depuis plus d’un an");
  });

  it("échappe le HTML", () => {
    expect(echapper(`<a href="x">'&'</a>`)).toBe("&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;");
  });

  it("date une analyse de la même façon partout (spec 026)", () => {
    const m = new Date(2026, 11, 6, 12, 0, 0).getTime();
    const il = (s: number) => m / 1000 - s;
    expect(quand(il(20), m)).toBe("à l’instant");
    expect(quand(il(60), m)).toBe("il y a 1\u00a0minute");
    expect(quand(il(3 * 60), m)).toBe("il y a 3\u00a0minutes");
    expect(quand(il(2 * 3600), m)).toBe("il y a 2\u00a0heures");
    expect(quand(il(30 * 3600), m)).toBe("hier");
    expect(quand(il(4 * 86400), m)).toBe("il y a 4\u00a0jours");
    expect(quand(new Date(2026, 10, 28).getTime() / 1000, m)).toBe("le 28\u00a0nov.");
    expect(quand(new Date(2025, 10, 28).getTime() / 1000, m)).toBe("le 28\u00a0nov.\u00a02025");
  });
});
