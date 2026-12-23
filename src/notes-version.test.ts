import { describe, expect, it } from "vitest";
import { NOTES } from "./notes-version";

describe("notes de version", () => {
  it("commencent par la version du projet, avec une entrée par version", () => {
    expect(NOTES[0].version).toBe(__VERSION__);
    expect(new Set(NOTES.map((n) => n.version)).size).toBe(NOTES.length);
    expect(NOTES.length).toBeLessThanOrEqual(10);
    for (const n of NOTES) {
      expect(n.points.length).toBeGreaterThan(0);
      expect(n.points.length).toBeLessThanOrEqual(8);
    }
  });
});
