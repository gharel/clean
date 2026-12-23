// La page de présentation (site/index.html) : le compte d'emplacements vient du catalogue, et la
// politique de sécurité autorise exactement les scripts écrits dans la page.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const page = readFileSync("site/index.html", "utf8").replace(/\r\n/g, "\n");

describe("page de présentation", () => {
  it("annonce le nombre d’emplacements du catalogue", () => {
    const regles = readdirSync("catalogue").filter((f) => f.endsWith(".toml")).length;
    const annonces = [...page.matchAll(/(\d+) emplacements/g)].map((m) => Number(m[1]));
    expect(annonces.length).toBeGreaterThan(0);
    expect(new Set(annonces)).toEqual(new Set([regles]));
    const readme = readFileSync("README.md", "utf8");
    expect(/\*\*Nettoyage\*\* : (\d+) emplacements/.exec(readme)?.[1]).toBe(String(regles));
  });

  it("ne porte aucun numéro de version visible, qui prendrait du retard", () => {
    const visible = page.replace(/<!--[\s\S]*?-->/g, "");
    expect(visible).not.toMatch(/Clean \d+\.\d+/);
  });

  it("n’autorise que ses propres scripts en ligne", () => {
    const csp = /http-equiv="Content-Security-Policy" content="([^"]+)"/.exec(page)?.[1] ?? "";
    const scripts = /script-src ([^;]+)/.exec(csp)?.[1].split(" ") ?? [];
    const enLigne = [...page.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(
      (m) => `'sha256-${createHash("sha256").update(m[1]).digest("base64")}'`,
    );
    expect(scripts.sort()).toEqual(["'self'", ...enLigne].sort());
    expect(csp).toContain("default-src 'self'");
    expect(csp).toContain("object-src 'none'");
    expect(csp).toContain("base-uri 'self'");
  });
});
