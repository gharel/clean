// Notes d'une Release (spec 004) : la section de CHANGELOG.md écrite à la main pour cette version,
// puis l'empreinte SHA-256 de chaque fichier publié.
//   node scripts/notes-de-version.mjs <version> <fichier>… > notes.md
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { basename } from "node:path";

const [version, ...fichiers] = process.argv.slice(2);
if (!version || !fichiers.length) throw new Error("usage : notes-de-version.mjs <version> <fichier>…");

const journal = readFileSync("CHANGELOG.md", "utf8").replace(/\r\n/g, "\n");
const debut = journal.indexOf(`\n## ${version} `);
if (debut < 0) throw new Error(`CHANGELOG.md n'a pas de section « ## ${version} ».`);
const suite = journal.indexOf("\n## ", debut + 1);
const section = journal.slice(debut + 1, suite < 0 ? undefined : suite).trim();
const corps = section.split("\n").slice(1).join("\n").trim();

const avecLigneDeCommande = fichiers.some((f) => basename(f) === "clean.exe");
const lignes = fichiers.map((f) => {
  const empreinte = createHash("sha256").update(readFileSync(f)).digest("hex");
  return `| \`${basename(f)}\` | \`${empreinte}\` |`;
});

process.stdout.write(`${corps}

## Installer

- **Installateur** (\`Clean_${version}_x64-setup.exe\`) : s'installe pour votre compte seulement, sans droits administrateur.
- **Exécutable portable** (\`Clean_${version}_x64.exe\`) : se lance sans installation.
${avecLigneDeCommande ? "- **Ligne de commande** (`clean.exe`) : pour un terminal ou un script, `clean --help` décrit chaque commande.\n" : ""}
Clean n'est pas encore signé : au premier lancement, Windows SmartScreen affiche « Windows a protégé votre ordinateur ». Cliquez sur **Informations complémentaires**, puis **Exécuter quand même**. Vérifiez d'abord l'empreinte du fichier téléchargé, dans PowerShell :

\`\`\`powershell
Get-FileHash .\\Clean_${version}_x64-setup.exe -Algorithm SHA256
\`\`\`

**Antivirus** : Microsoft Defender peut signaler une nouvelle version à tort comme un cheval de Troie (« Trojan… ») : un programme récent, non signé, qui lit tout le disque lui paraît suspect. Si l'empreinte est identique à celle du tableau ci-dessous, autorisez le fichier dans Sécurité Windows (**Historique de protection**, **Actions**, **Autoriser sur l'appareil**) et signalez le faux positif sur [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/wdsi/filesubmission). Ne désactivez jamais l'antivirus. Si l'empreinte diffère, ne lancez pas le fichier.

## Empreintes SHA-256

| Fichier | SHA-256 |
| --- | --- |
${lignes.join("\n")}
`);
