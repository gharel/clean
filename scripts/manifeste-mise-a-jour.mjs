// Manifeste de la mise à jour de Clean (spec 024, ADR 0012), joint à la Release sous le nom
// latest.json : la version, ses nouveautés, l'adresse de l'installateur et sa signature.
//   node scripts/manifeste-mise-a-jour.mjs <version> <installateur.exe.sig> > latest.json
import { readFileSync } from "node:fs";
import { nouveautesDe } from "./changelog.mjs";

const [version, signature] = process.argv.slice(2);
if (!version || !signature) throw new Error("usage : manifeste-mise-a-jour.mjs <version> <installateur.exe.sig>");
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`version invalide : ${version}`);
const sig = readFileSync(signature, "utf8").trim();
if (!sig) throw new Error(`signature vide : ${signature}`);

const plateforme = {
  signature: sig,
  url: `https://github.com/gharel/clean/releases/download/v${version}/Clean_${version}_x64-setup.exe`,
};
const manifeste = {
  version,
  notes: nouveautesDe(version),
  pub_date: new Date().toISOString().replace(/\.\d{3}Z$/, "Z"),
  platforms: { "windows-x86_64": plateforme, "windows-x86_64-nsis": plateforme },
};
process.stdout.write(`${JSON.stringify(manifeste, null, 2)}\n`);
