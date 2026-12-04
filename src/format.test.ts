import { describe, expect, it } from "vitest";
import { age, date, depuis, echapper, nombre, taille } from "./format";

describe("format", () => {
  it("donne les tailles comme le cœur", () => {
    expect(taille(0)).toBe("0\u00a0octets");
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
});
