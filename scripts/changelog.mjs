// La section de CHANGELOG.md écrite à la main pour une version (notes de version, spec 004 ;
// nouveautés de la mise à jour de Clean, spec 024).
import { readFileSync } from "node:fs";

export function nouveautesDe(version) {
  const journal = readFileSync("CHANGELOG.md", "utf8").replace(/\r\n/g, "\n");
  const debut = journal.indexOf(`\n## ${version} `);
  if (debut < 0) throw new Error(`CHANGELOG.md n'a pas de section « ## ${version} ».`);
  const suite = journal.indexOf("\n## ", debut + 1);
  const section = journal.slice(debut + 1, suite < 0 ? undefined : suite).trim();
  return section.split("\n").slice(1).join("\n").trim();
}
