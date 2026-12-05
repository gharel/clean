// Contrôles avant publication (spec 004), lancés par l'intégration continue de version :
//   node scripts/verifier-publication.mjs reseau
//   node scripts/verifier-publication.mjs fichiers <installateur> <portable> [autres fichiers publiés…]
// Échoue (code 1) au premier problème : aucune version ne sort avec une donnée personnelle,
// un installateur qui demande les droits administrateur, ou une bibliothèque réseau autre que
// celle du greffon de mise à jour de Clean (ADR 0012), qui ne lit qu'une adresse fixe.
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

/** Adresse unique du manifeste de mise à jour (ADR 0012). */
const MANIFESTE = "https://github.com/gharel/clean/releases/latest/download/latest.json";
const RESEAU = ["reqwest", "hyper", "ureq", "native-tls", "rustls", "curl"];

const arbre = (args) =>
  execFileSync("cargo", ["tree", "-e", "normal", "--prefix", "none", ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] })
    .split("\n")
    .map((l) => l.trim().split(" ")[0])
    .filter(Boolean);

function reseau() {
  // Le cœur et la ligne de commande : aucune bibliothèque réseau.
  for (const paquet of ["clean-core", "clean-cli"]) {
    for (const nom of arbre(["-p", paquet])) if (RESEAU.includes(nom)) echec(`bibliothèque réseau dans ${paquet} : ${nom}`);
  }
  // L'application : le réseau seulement par le greffon de mise à jour ; ni http, ni websocket, ni shell.
  for (const nom of arbre(["-p", "clean-app"])) {
    if (["tauri-plugin-http", "tauri-plugin-websocket", "tauri-plugin-shell", "tauri-plugin-opener"].includes(nom)) echec(`greffon interdit : ${nom}`);
  }
  // L'arbre de l'application sans le greffon de mise à jour ne contient aucune bibliothèque réseau.
  for (const nom of arbre(["-p", "clean-app", "--prune", "tauri-plugin-updater"])) {
    if (RESEAU.includes(nom)) echec(`bibliothèque réseau hors du greffon de mise à jour : ${nom}`);
  }
  const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  const maj = conf.plugins?.updater;
  if (!maj?.pubkey) echec("greffon de mise à jour sans clé publique");
  if (JSON.stringify(maj?.endpoints) !== JSON.stringify([MANIFESTE])) echec(`adresse de mise à jour inattendue : ${JSON.stringify(maj?.endpoints)}`);
  if (Object.keys(conf.plugins ?? {}).join() !== "updater") echec(`greffons configurés : ${Object.keys(conf.plugins ?? {}).join(", ")}`);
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
