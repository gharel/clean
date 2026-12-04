// Contrôles avant publication (spec 004), lancés par l'intégration continue de version :
//   node scripts/verifier-publication.mjs reseau
//   node scripts/verifier-publication.mjs fichiers <installateur> <portable> [autres fichiers publiés…]
// Échoue (code 1) au premier problème : aucune version ne sort avec une donnée personnelle,
// un installateur qui demande les droits administrateur, ou une bibliothèque réseau.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const echecs = [];
const echec = (message) => echecs.push(message);

/** Noms de dossiers d'utilisateur permis dans un fichier publié (exemples anonymisés). */
const PERMIS = new Set(["utilisateur", "public", "default", "all users", "~"]);

/** Cherche `X:\Users\<nom>` en ASCII et en UTF-16, et le nom de la session qui construit. */
function confidentialite(chemin) {
  const octets = readFileSync(chemin);
  const textes = [octets.toString("latin1"), octets.toString("utf16le"), octets.subarray(1).toString("utf16le")];
  const motif = /[A-Za-z]:[\\/]+Users[\\/]+([^\\/\0"'<>|*?\r\n]{1,64})/gi;
  const trouves = new Set();
  for (const texte of textes) {
    for (const m of texte.matchAll(motif)) {
      const nom = m[1].trim().toLowerCase();
      if (!PERMIS.has(nom) && !nom.startsWith("%") && !nom.startsWith("<")) trouves.add(m[1].trim());
    }
  }
  const session = (process.env.USERNAME ?? "").toLowerCase();
  if (session.length >= 4) {
    for (const texte of textes) if (texte.toLowerCase().includes(`\\${session}\\`)) trouves.add(session);
  }
  if (trouves.size) echec(`${chemin} : chemins personnels trouvés (${[...trouves].join(", ")})`);
}

function reseau() {
  const arbre = execFileSync("cargo", ["tree", "-p", "clean-app", "-e", "normal", "--prefix", "none"], { encoding: "utf8" });
  const interdites = ["reqwest", "hyper", "ureq", "native-tls", "rustls", "curl", "tauri-plugin-updater", "tauri-plugin-http", "tauri-plugin-websocket"];
  for (const ligne of arbre.split("\n")) {
    const nom = ligne.trim().split(" ")[0];
    if (interdites.includes(nom)) echec(`bibliothèque réseau dans l'application : ${nom}`);
  }
  const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  if (conf.plugins?.updater) echec("greffon de mise à jour automatique configuré");
  const csp = conf.app?.security?.csp ?? "";
  if (/https?:\/\/(?!ipc\.localhost)/.test(csp)) echec(`la politique de contenu autorise le réseau : ${csp}`);

  // ADR 0006 : aucune feature réseau de la crate `windows`, ni d'arrêt du système (spec 013).
  const manifestes = ["crates/clean-core/Cargo.toml", "crates/clean-cli/Cargo.toml", "src-tauri/Cargo.toml"];
  for (const m of manifestes) {
    for (const [, feature] of readFileSync(m, "utf8").matchAll(/"((?:Win32_)?(?:Web|Networking|System_Shutdown)[A-Za-z_]*)"/g)) {
      echec(`feature interdite de la crate windows dans ${m} : ${feature}`);
    }
  }
  const sources = (dossier) =>
    readdirSync(dossier, { withFileTypes: true }).flatMap((e) =>
      e.isDirectory() ? sources(join(dossier, e.name)) : e.name.endsWith(".rs") ? [join(dossier, e.name)] : [],
    );
  for (const f of ["crates/clean-core/src", "crates/clean-cli/src", "src-tauri/src"].flatMap(sources)) {
    const texte = readFileSync(f, "utf8");
    for (const appel of ["ExitWindowsEx", "InitiateSystemShutdown", "InitiateShutdown", "shutdown.exe", `"QuietUninstallString"`]) {
      if (texte.includes(appel)) echec(`appel interdit dans ${f} : ${appel}`);
    }
  }
}

function fichiers([installateur, portable, ...autres]) {
  if (!installateur || !portable) throw new Error("usage : fichiers <installateur> <portable> [autres…]");
  const taille = statSync(installateur).size;
  if (taille >= 10 * 1024 * 1024) echec(`installateur de ${(taille / 1024 / 1024).toFixed(1)} Mo : 10 Mo au plus`);
  // L'installateur ne demande jamais les droits administrateur.
  const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  if (conf.bundle?.windows?.nsis?.installMode !== "currentUser") echec("installMode doit valoir currentUser");
  const nsi = readFileSync("target/release/nsis/x64/installer.nsi", "utf8");
  if (!/!define INSTALLMODE "currentUser"/.test(nsi)) echec("installer.nsi : INSTALLMODE n'est pas currentUser");
  if (/RequestExecutionLevel\s+admin/i.test(nsi) && !/!if "\$\{INSTALLMODE\}" == "perMachine"/.test(nsi)) echec("installer.nsi demande les droits");
  const manifeste = readFileSync(installateur).toString("latin1");
  if (!/requestedExecutionLevel level="asInvoker"/.test(manifeste)) echec("le manifeste de l'installateur ne dit pas asInvoker");
  for (const f of [installateur, portable, ...autres]) confidentialite(f);
}

const [commande, ...args] = process.argv.slice(2);
if (commande === "reseau") reseau();
else if (commande === "fichiers") fichiers(args);
else throw new Error("commande : reseau | fichiers");

if (echecs.length) {
  for (const e of echecs) console.error(`ÉCHEC : ${e}`);
  process.exit(1);
}
console.log(`Contrôles « ${commande} » : tout est en ordre.`);
