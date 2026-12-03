import { describe, expect, it } from "vitest";
import { carte, sous } from "./carte";

const zone = { x: 0, y: 0, w: 600, h: 400 };

describe("carte de l’espace", () => {
  it("les aires sont proportionnelles aux tailles et couvrent la zone", () => {
    const tailles = [500, 250, 120, 80, 30, 15, 5];
    const cases = carte(tailles, (t) => t, zone);
    const total = tailles.reduce((s, t) => s + t, 0);
    expect(cases).toHaveLength(tailles.length);
    for (const c of cases) {
      expect(c.w * c.h).toBeCloseTo((c.element / total) * zone.w * zone.h, 3);
      expect(c.x).toBeGreaterThanOrEqual(-1e-6);
      expect(c.y).toBeGreaterThanOrEqual(-1e-6);
      expect(c.x + c.w).toBeLessThanOrEqual(zone.w + 1e-6);
      expect(c.y + c.h).toBeLessThanOrEqual(zone.h + 1e-6);
    }
    expect(cases.reduce((s, c) => s + c.w * c.h, 0)).toBeCloseTo(zone.w * zone.h, 3);
  });

  it("aucun chevauchement, et des rectangles pas trop allongés", () => {
    const tailles = Array.from({ length: 60 }, (_, i) => 1000 / (i + 1));
    const cases = carte(tailles, (t) => t, zone);
    for (let i = 0; i < cases.length; i++) {
      for (let j = i + 1; j < cases.length; j++) {
        const a = cases[i]!;
        const b = cases[j]!;
        const dx = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
        const dy = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
        expect(dx > 1e-6 && dy > 1e-6).toBe(false);
      }
    }
    const plusGros = cases[0]!;
    expect(Math.max(plusGros.w / plusGros.h, plusGros.h / plusGros.w)).toBeLessThan(3);
  });

  it("ignore les tailles nulles et les zones vides", () => {
    expect(carte([0, 0], (t) => t, zone)).toEqual([]);
    expect(carte([5], (t) => t, { x: 0, y: 0, w: 0, h: 10 })).toEqual([]);
    expect(carte([3, 0, 1], (t) => t, zone)).toHaveLength(2);
  });

  it("retrouve la case sous la souris", () => {
    const cases = carte([3, 1], (t) => t, zone);
    expect(sous(cases, 10, 10)?.element).toBe(3);
    expect(sous(cases, 599, 399)?.element).toBe(1);
    expect(sous(cases, 700, 10)).toBeUndefined();
  });

  it("5 000 éléments se rangent en moins de 16 ms", () => {
    const tailles = Array.from({ length: 5000 }, (_, i) => ((i * 7919) % 10007) + 1);
    const debut = performance.now();
    const cases = carte(tailles, (t) => t, zone);
    expect(performance.now() - debut).toBeLessThan(16);
    expect(cases).toHaveLength(5000);
  });
});
