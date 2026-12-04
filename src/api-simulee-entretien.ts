// Faux cœur de l'entretien du PC (specs 010 à 014) pour le mode « essai ». Données inventées,
// sans rapport avec un vrai PC : rien n'est désinstallé, réglé ni mis à jour. Scénarios :
// conditions (winget demande d'accepter ses sources), winget-absent, desinstaller-annule
// (l'assistant est annulé), pc-gere (PC géré par une organisation), disque-alerte (Windows
// signale un disque), sante-illisible, et pour la vitesse : vitesse-en-ordre, vitesse-illisible
// (Windows ne répond à rien), vitesse-lente (la mesure attend qu'on l'annule).
import type {
  Api,
  ApercuVue,
  BilanVue,
  Categorie,
  DemarrageVue,
  EntreeDemarrage,
  EntreeJournal,
  EtatCorbeille,
  LogicielVue,
  LogicielsVue,
  Pilote,
  ProgrammeVue,
  ReglagesVue,
  ResteVue,
  ResumeMisesAJour,
  VitesseVue,
} from "./types";

const GO = 1024 ** 3;
const MO = 1024 ** 2;
const P = String.raw`C:\Users\Utilisateur`;
const attendre = (ms: number) => new Promise((r) => setTimeout(r, ms));
const maintenant = () => Math.floor(Date.now() / 1000);

export interface Contexte {
  scenario: string;
  noter: (commande: string, args?: unknown) => void;
  journal: EntreeJournal[];
  reglages: ReglagesVue;
  corbeille: EtatCorbeille;
  /** Enregistre un aperçu (« restes:<id> » et ses clés) que `executer` consommera. */
  nouvelApercu: (choix: [string, string[]][]) => number;
  /** Ce que la dernière mesure du catalogue trouve à vider, et quand. */
  derniereMesure: () => { recuperable: number; se_recree: number; horodatage: number } | null;
}

// ---------- Catégories (spec 019) ----------

/** Ce que les règles du cœur donnent pour les exemples ci-dessous (test de `categories.rs`). */
const CATEGORIES_SIMULEES: Record<string, Categorie> = {
  "hklm:7-Zip": "utilitaire",
  "hklm:VLC media player": "video",
  "hklm:Mozilla Firefox": "navigateur",
  "hkcu:Editeur de code": "developpement",
  "hklm:Notepad++": "developpement",
  "hklm:GIMP-2_is1": "photo",
  "hklm:{11111111-2222-3333-4444-555555555555}": "bureautique",
  "hklm:{22222222-3333-4444-5555-666666666666}": "composant-windows",
  "hkcu:Clean": "utilitaire",
  "hklm:Microsoft EdgeWebView": "composant-windows",
  "hklm:Pilote audio": "pilote",
  "hklm:Outil ancien": "pilote",
  "hklm:Steam App 400": "jeux",
  "msix:Exemple.Podcasts_1.4.2.0_x64__abc": "audio",
  "msix:Microsoft.WindowsStore": "composant-windows",
  "msix:Microsoft.DesktopAppInstaller": "composant-windows",
  "hkcu-run:Steam": "jeux",
  "hkcu-run:Messagerie": "communication",
  "hkcu-dossier:Notes.lnk": "bureautique",
  "hkcu-run:Ancien": "utilitaire",
  "hkcu-run:OneDrive": "stockage-en-ligne",
  "hklm-run:SecurityHealth": "securite",
  "hklm-run:Audio": "pilote",
  "Mozilla.Firefox": "navigateur",
  "7zip.7zip": "utilitaire",
  "VideoLAN.VLC": "video",
  "Notepad++.Notepad++": "developpement",
  "Microsoft.VCRedist.2015+.x64": "composant-windows",
  "Microsoft.AppInstaller": "composant-windows",
};
const categorieDe = (id: string): Categorie => CATEGORIES_SIMULEES[id] ?? "autre";

// ---------- Programmes ----------

type Faux = ProgrammeVue & { mesure: number | null; restes: Omit<ResteVue, "cle">[] };

function programme(
  id: string,
  nom: string,
  editeur: string | null,
  version: string | null,
  date: string,
  portee: ProgrammeVue["portee"],
  declaree: number | null,
  geste: string | null,
  options: Partial<Faux> = {},
): Faux {
  return {
    id,
    nom,
    editeur,
    version,
    date,
    date_approximative: false,
    portee,
    taille_declaree: declaree,
    mesurable: true,
    geste,
    refus: null,
    protection: null,
    lanceur: null,
    categorie: categorieDe(id),
    mesure: null,
    restes: [],
    ...options,
  };
}

const PROGRAMMES: Faux[] = [
  programme("hklm:7-Zip", "7-Zip 24.08 (x64)", "Igor Pavlov", "24.08", "2024-09-12", "tous", 5.9 * MO, String.raw`C:\Program Files\7-Zip\Uninstall.exe`, {
    mesure: 6.1 * MO,
  }),
  programme("hklm:VLC media player", "VLC media player", "VideoLAN", "3.0.20", "2024-02-03", "tous", 165 * MO, String.raw`C:\Program Files\VideoLAN\VLC\uninstall.exe`, {
    mesure: 172 * MO,
    restes: [
      { chemin: String.raw`${P}\AppData\Roaming\vlc`, coche: false, deplacable: true, donnees: true, taille: 2.4 * MO },
      { chemin: String.raw`${P}\AppData\Local\VideoLAN`, coche: false, deplacable: true, donnees: false, taille: 38 * MO },
      { chemin: String.raw`C:\ProgramData\VideoLAN`, coche: false, deplacable: false, donnees: false, taille: 1.1 * MO },
    ],
  }),
  programme("hklm:Mozilla Firefox", "Mozilla Firefox (x64 fr)", "Mozilla", "132.0", "2024-11-02", "tous", 240 * MO, String.raw`C:\Program Files\Mozilla Firefox\uninstall\helper.exe`, {
    mesure: 251 * MO,
  }),
  programme("hkcu:Editeur de code", "Éditeur de code (pour vous)", "Exemple Logiciels", "1.95.3", "2024-11-14", "pour-vous", null, String.raw`${P}\AppData\Local\Programs\Editeur de code\unins000.exe`, {
    mesure: 412 * MO,
    restes: [
      { chemin: String.raw`${P}\AppData\Local\Programs\Editeur de code`, coche: true, deplacable: true, donnees: false, taille: 96 * MO },
      { chemin: String.raw`${P}\AppData\Roaming\Editeur de code`, coche: false, deplacable: true, donnees: true, taille: 310 * MO },
      { chemin: String.raw`${P}\.editeur-de-code`, coche: false, deplacable: true, donnees: true, taille: 85 * MO },
    ],
  }),
  programme("hklm:Notepad++", "Notepad++ (64-bit x64)", "Notepad++ Team", "8.6.9", "2024-07-20", "tous", 14 * MO, String.raw`C:\Program Files\Notepad++\uninstall.exe`, {
    mesure: 15 * MO,
  }),
  programme("hklm:GIMP-2_is1", "GIMP 2.10.38", "The GIMP Team", "2.10.38", "2024-05-05", "tous", 390 * MO, String.raw`C:\Program Files\GIMP 2\uninst\unins000.exe`, {
    mesure: 402 * MO,
  }),
  programme("hklm:{11111111-2222-3333-4444-555555555555}", "LibreOffice 24.8", "The Document Foundation", "24.8.3.2", "2024-12-01", "tous", 620 * MO, String.raw`C:\Windows\System32\msiexec.exe /x {11111111-2222-3333-4444-555555555555}`, {
    mesure: 655 * MO,
  }),
  programme(
    "hklm:{22222222-3333-4444-5555-666666666666}",
    "Microsoft Visual C++ 2015-2022 Redistributable (x64)",
    "Microsoft Corporation",
    "14.40.33810.0",
    "2024-06-11",
    "tous",
    20 * MO,
    String.raw`C:\Windows\System32\msiexec.exe /x {22222222-3333-4444-5555-666666666666}`,
    { protection: "partage", mesurable: false },
  ),
  programme("hkcu:Clean", "Clean", "gharel", "0.4.0", "2026-12-04", "pour-vous", 12 * MO, null, {
    protection: "necessaire-a-clean",
    refus: "Clean en a besoin",
    mesure: 11 * MO,
  }),
  programme("hklm:Microsoft EdgeWebView", "Microsoft Edge WebView2 Runtime", "Microsoft Corporation", "131.0.2903.70", "2024-12-02", "tous", null, null, {
    protection: "necessaire-a-clean",
    refus: "Clean en a besoin",
    mesure: 640 * MO,
  }),
  programme("hklm:Pilote audio", "Pilote audio Exemple", "Exemple Audio", "6.0.9600", "2023-03-14", "tous", 210 * MO, null, {
    protection: "bloquee-par-l-editeur",
    refus: "l'éditeur bloque la désinstallation",
    mesurable: false,
  }),
  programme("hklm:Outil ancien", "Outil de numérisation", "Exemple Matériel", "2.1", "2021-10-08", "tous", null, null, {
    refus: "aucune commande de désinstallation déclarée",
    mesurable: false,
    date_approximative: true,
  }),
  programme("hklm:Steam App 400", "Jeu de plateformes", "Exemple Studio", null, "2024-01-15", "tous", 8.2 * GO, "Désinstallation par Steam", {
    lanceur: "Steam",
    mesure: 8.4 * GO,
  }),
  programme("msix:Exemple.Podcasts_1.4.2.0_x64__abc", "Podcasts", "Exemple Studio", "1.4.2.0", "2024-08-30", "store", null, "Retrait de l'appli par Windows, pour vous seulement", {
    mesure: 48 * MO,
    restes: [],
  }),
  programme("msix:Microsoft.WindowsStore", "Microsoft Store", "Microsoft Corporation", "22411.1401.5.0", "2024-11-20", "store", null, null, {
    protection: "partie-de-windows",
    refus: "fait partie de Windows",
    mesurable: false,
  }),
  programme("msix:Microsoft.DesktopAppInstaller", "App Installer", "Microsoft Corporation", "1.24.25200.0", "2024-11-28", "store", null, null, {
    protection: "necessaire-a-clean",
    refus: "Clean en a besoin",
    mesurable: false,
  }),
];

/** Le programme dont l'assistant vient d'être ouvert. */
let enAttente: string | null = null;
const restesDonnes = new Map<string, { programme: Faux; restes: ResteVue[] }>();

// ---------- Démarrage ----------

function entree(e: Partial<EntreeDemarrage> & Pick<EntreeDemarrage, "id" | "source" | "nom" | "commande" | "niveau" | "conseil">): EntreeDemarrage {
  return {
    nom_affiche: e.nom,
    cible: null,
    cible_existe: true,
    script_inconnu: false,
    editeur: null,
    etat: "activee",
    systeme: false,
    declencheurs: [],
    pour_tous: false,
    reglable: e.source === "hkcu-run" || e.source === "hkcu-dossier",
    reactive_seul: false,
    ailleurs: null,
    categorie: categorieDe(e.id),
    ...e,
  };
}

const DEMARRAGE: EntreeDemarrage[] = [
  entree({
    id: "hkcu-run:Steam",
    source: "hkcu-run",
    nom: "Steam",
    commande: String.raw`"C:\Program Files (x86)\Steam\steam.exe" -silent`,
    editeur: "Valve Corporation",
    niveau: "desactivable",
    conseil: "Steam s’ouvre de lui-même quand vous lancez un jeu.",
    reactive_seul: true,
  }),
  entree({
    id: "hkcu-run:Messagerie",
    source: "hkcu-run",
    nom: "Messagerie",
    commande: String.raw`"${P}\AppData\Local\Messagerie\Update.exe" --processStart Messagerie.exe`,
    editeur: "Exemple Logiciels",
    niveau: "desactivable",
    conseil: "La messagerie s’ouvre quand vous la lancez ; vous ne recevez plus ses notifications avant.",
  }),
  entree({
    id: "hkcu-dossier:Notes.lnk",
    source: "hkcu-dossier",
    nom: "Notes.lnk",
    nom_affiche: "Notes",
    commande: String.raw`C:\Program Files\Notes\notes.exe`,
    niveau: "desactivable",
    conseil: "Les notes s’ouvrent quand vous en avez besoin.",
    etat: "desactivee",
  }),
  entree({
    id: "hkcu-run:demarre",
    source: "hkcu-run",
    nom: "demarre",
    commande: String.raw`${P}\outils\demarre.cmd`,
    niveau: "a-vous-de-voir",
    conseil: "Désactivez-le si vous ne vous en servez pas dès l’ouverture de session ; réactivable en un clic.",
    script_inconnu: true,
  }),
  entree({
    id: "hkcu-run:Ancien",
    source: "hkcu-run",
    nom: "Ancien outil",
    commande: String.raw`"C:\Program Files\Ancien outil\outil.exe" /tray`,
    niveau: "desactivable",
    conseil: "Ne lance plus rien : le programme n’existe plus.",
    cible_existe: false,
  }),
  entree({
    id: "hkcu-run:OneDrive",
    source: "hkcu-run",
    nom: "OneDrive",
    commande: String.raw`"${P}\AppData\Local\Microsoft\OneDrive\OneDrive.exe" /background`,
    editeur: "Microsoft Corporation",
    niveau: "a-garder",
    conseil: "Sans lui, vos fichiers OneDrive ne se synchronisent plus.",
  }),
  entree({
    id: "hklm-run:SecurityHealth",
    source: "hklm-run",
    nom: "SecurityHealth",
    nom_affiche: "Sécurité Windows",
    commande: String.raw`%windir%\system32\SecurityHealthSystray.exe`,
    editeur: "Microsoft Corporation",
    niveau: "a-garder",
    conseil: "L’icône de Sécurité Windows vous prévient d’une menace.",
    systeme: true,
    pour_tous: true,
    ailleurs: "gestionnaire",
  }),
  entree({
    id: "hklm-run:Audio",
    source: "hklm-run",
    nom: "Pilote audio Exemple",
    commande: String.raw`"C:\Program Files\Exemple Audio\console.exe" /hide`,
    editeur: "Exemple Audio",
    niveau: "a-garder",
    conseil: "Le matériel audio peut perdre ses réglages sans lui.",
    pour_tous: true,
    ailleurs: "gestionnaire",
  }),
  entree({
    id: "tache:\\Exemple\\MiseAJour",
    source: "tache",
    nom: "Mise à jour Exemple",
    commande: String.raw`"C:\Program Files (x86)\Exemple\Update\update.exe" /ua`,
    editeur: "Exemple Logiciels",
    niveau: "a-garder",
    conseil: "Garde le programme à jour ; il se met à jour moins vite sans elle.",
    declencheurs: ["ouverture de session", "chaque jour"],
    pour_tous: true,
    ailleurs: "planificateur",
  }),
];

function vueDemarrage(): DemarrageVue {
  const entrees = DEMARRAGE.map((e) => ({ ...e }));
  return {
    entrees,
    erreur_taches: null,
    actives: entrees.filter((e) => e.etat === "activee").length,
    desactivables: entrees.filter((e) => e.etat === "activee" && e.niveau === "desactivable").length,
  };
}

// ---------- Mises à jour ----------

function logiciel(nom: string, id: string, version: string, disponible: string, options: Partial<LogicielVue> = {}): LogicielVue {
  return {
    nom,
    nom_tronque: false,
    id,
    version,
    disponible,
    source: "winget",
    coche: true,
    ouvert: false,
    a_cocher_soi_meme: false,
    explicite: false,
    categorie: categorieDe(id),
    ...options,
  };
}

const LOGICIELS: LogicielVue[] = [
  logiciel("Mozilla Firefox (x64 fr)", "Mozilla.Firefox", "132.0", "133.0.3"),
  logiciel("7-Zip 24.08 (x64)", "7zip.7zip", "24.07", "24.08"),
  logiciel("VLC media player", "VideoLAN.VLC", "3.0.20", "3.0.21", { coche: false, ouvert: true }),
  logiciel("Notepad++ (64-bit x64)", "Notepad++.Notepad++", "8.6.9", "8.7.4"),
  logiciel("Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.40.3381", "Microsoft.VCRedist.2015+.x64", "14.40.33810.0", "14.42.34433.0", {
    nom_tronque: true,
    coche: false,
    a_cocher_soi_meme: true,
  }),
  logiciel("App Installer", "Microsoft.AppInstaller", "1.24.25200.0", "1.24.25210.0"),
];
const EN_DERNIER = ["Microsoft.AppInstaller", "gharel.Clean"];
let logicielsCherches: number | null = null;
let annuleLogiciels = false;
let annulePilotes = false;
let arretFile = false;

const PILOTES: Pilote[] = [
  {
    titre: "Exemple Graphics - Display - 31.0.101.5590",
    classe: "Affichage",
    fabricant: "Exemple Graphics",
    modele: "Exemple Xe Graphics",
    date: "2024-06-10",
    version_titre: "31.0.101.5590",
    taille: 380 * MO,
    installe: { peripherique: "Exemple Xe Graphics", version: "31.0.101.4502", date: "2023-06-21" },
    installe_le: null,
    comparaison: "plus-recent",
    micrologiciel: false,
    avertissement: null,
  },
  {
    titre: "Exemple Portables - Firmware - 1.37.0.0",
    classe: "Micrologiciel (programme interne du matériel)",
    fabricant: "Exemple Portables",
    modele: "Système",
    date: "2024-09-02",
    version_titre: "1.37.0.0",
    taille: 24 * MO,
    installe: { peripherique: "Micrologiciel du système", version: "1.31.0.0", date: "2023-11-08" },
    installe_le: null,
    comparaison: "plus-recent",
    micrologiciel: true,
    avertissement: "À installer depuis Windows Update, PC branché sur secteur ; il peut demander la clé de récupération BitLocker.",
  },
  {
    titre: "Exemple Réseau - Net - 10.68.815.2023",
    classe: "Réseau",
    fabricant: "Exemple Réseau",
    modele: null,
    date: "2023-08-15",
    version_titre: "10.68.815.2023",
    taille: 2.4 * MO,
    installe: { peripherique: "Carte réseau sans fil Exemple", version: "10.68.815.2023", date: "2023-08-15" },
    installe_le: null,
    comparaison: "meme-date",
    micrologiciel: false,
    avertissement: null,
  },
  {
    titre: "Exemple Audio - Extension - 6.0.9500",
    classe: "Extension de pilote",
    fabricant: "Exemple Audio",
    modele: null,
    date: "2022-04-01",
    version_titre: "6.0.9500",
    taille: 1.2 * MO,
    installe: { peripherique: "Pilote audio Exemple", version: "6.0.9600", date: "2023-03-14" },
    installe_le: null,
    comparaison: "plus-ancien",
    micrologiciel: false,
    avertissement: "Plus ancien que le vôtre : inutile.",
  },
];

// ---------- Le faux cœur ----------

type Entretien = Pick<
  Api,
  | "bilan"
  | "santeDisques"
  | "programmes"
  | "mesurerProgrammes"
  | "desinstallerProgramme"
  | "verifierProgramme"
  | "restesProgramme"
  | "preparerRestes"
  | "demarrage"
  | "reglerDemarrage"
  | "chercherLogiciels"
  | "annulerLogiciels"
  | "nePlusProposer"
  | "mettreAJourLogiciels"
  | "arreterMisesAJour"
  | "chercherPilotes"
  | "annulerPilotes"
  | "mesurerVitesse"
  | "annulerVitesse"
  | "ouvrirOutil"
  | "icones"
>;

/** Icônes synthétiques (formes simples), jamais le logo d'un vrai logiciel ; une sur trois manque. */
const FORMES = [
  (c: string) => `<rect x="8" y="8" width="48" height="48" rx="12" fill="${c}"/>`,
  (c: string) => `<circle cx="32" cy="32" r="26" fill="${c}"/>`,
  (c: string) => `<path d="M32 4 60 32 32 60 4 32z" fill="${c}"/>`,
];
const TEINTES = ["#3b82f6", "#f97316", "#14b8a6", "#eab308"];

function iconeSimulee(cle: string): string | null {
  let h = 7;
  for (const c of cle) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  if (h % 3 === 0) return null;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">${FORMES[h % 3](TEINTES[(h >>> 3) % 4])}</svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}


const vueProgramme = ({ mesure: _m, restes: _r, ...p }: Faux): ProgrammeVue => p;

export function entretienSimule(c: Contexte): Entretien & { restes: (programmeId: string, cles: string[]) => number } {
  const { scenario, noter, journal, reglages } = c;
  return {
    async bilan(): Promise<BilanVue> {
      noter("bilan");
      const m = c.derniereMesure();
      return {
        volumes: [
          { volume: "C:", libre: 180.3 * GO, total: 924 * GO },
          { volume: "D:", libre: 1.1 * 1024 * GO, total: 1.8 * 1024 * GO },
        ],
        recuperable: m?.recuperable ?? null,
        se_recree: m?.se_recree ?? null,
        mesure_le: m?.horodatage ?? null,
        corbeille: c.corbeille.occupee || null,
        total_retire: journal.reduce((s, e) => s + e.deplace + e.libere, 0),
        logiciels_cherches_le: logicielsCherches,
      };
    },
    async santeDisques() {
      noter("sante_disques");
      await attendre(300);
      if (scenario === "sante-illisible") throw "Windows n’a pas répondu.";
      const alerte = scenario === "disque-alerte";
      return [
        { volume: "C:", support: "SSD", etat: "sain", phrase: "Windows ne signale aucun problème. Cela ne remplace pas une sauvegarde.", alerte: false },
        alerte
          ? { volume: "D:", support: "Disque dur", etat: "avertissement", phrase: "Windows signale un problème sur ce disque. Sauvegardez vos fichiers dès maintenant.", alerte: true }
          : { volume: "D:", support: "Disque dur", etat: "sain", phrase: "Windows ne signale aucun problème. Cela ne remplace pas une sauvegarde.", alerte: false },
      ];
    },
    async icones(cles) {
      noter("icones", { cles });
      // `?scenario=icones-muettes` : le cœur ne répond jamais ; les icônes de catégorie restent.
      if (scenario === "icones-muettes") return new Promise<(string | null)[]>(() => {});
      await attendre(80);
      // Par défaut, aucune icône (comme un programme sans icône lisible) : les captures publiques
      // ne montrent que des icônes de catégorie. `?scenario=icones` : des formes synthétiques.
      return cles.map((c, i) =>
        scenario === "icones" && i < 64 && /^(programme|logiciel|demarrage):/.test(c) ? iconeSimulee(c) : null,
      );
    },
    async programmes() {
      noter("programmes");
      await attendre(150);
      return { programmes: PROGRAMMES.map(vueProgramme), erreur_store: null };
    },
    async mesurerProgrammes(surTaille) {
      noter("mesurer_programmes");
      for (const p of PROGRAMMES) {
        if (p.mesure === null) continue;
        await attendre(15);
        surTaille({ id: p.id, taille: Math.floor(p.mesure) });
      }
    },
    async desinstallerProgramme(id) {
      noter("desinstaller_programme", { id });
      const p = PROGRAMMES.find((x) => x.id === id);
      if (!p) throw "Ce programme n’est plus installé. Relisez la liste.";
      if (p.refus) throw `Refusé : ${p.refus}.`;
      await attendre(300);
      if (p.lanceur) return { lancement: { genre: "adresse", adresse: "steam://uninstall/400" }, code: null, message: null, encore_installe: true };
      if (scenario === "desinstaller-annule") {
        return { lancement: { genre: "assistant" }, code: 1602, message: "annulé par l’utilisateur", encore_installe: true };
      }
      enAttente = id;
      PROGRAMMES.splice(PROGRAMMES.indexOf(p), 1);
      restesDonnes.set(id, { programme: p, restes: [] });
      journal.push({ horodatage: maintenant(), regle: "programmes", nom: p.nom, action: "desinstalle", detail: "Assistant de l’éditeur terminé.", deplace: 0, saute: 0, libere: 0 });
      return {
        lancement: p.portee === "store" ? { genre: "retiree" } : { genre: "assistant" },
        code: p.portee === "store" ? null : 0,
        message: null,
        encore_installe: false,
      };
    },
    async verifierProgramme(id) {
      noter("verifier_programme", { id });
      return PROGRAMMES.some((p) => p.id === id);
    },
    async restesProgramme(id) {
      noter("restes_programme", { id });
      await attendre(150);
      const d = restesDonnes.get(id);
      if (!d || enAttente !== id) throw "Ce programme est encore installé : rien à chercher.";
      d.restes = d.programme.restes.map((r, i) => ({ ...r, taille: Math.floor(r.taille), cle: `reste-${i}` }));
      return d.restes;
    },
    async preparerRestes(id, cles) {
      noter("preparer_restes", { id, cles });
      await attendre(120);
      const d = restesDonnes.get(id);
      if (!d) throw "Cherchez d’abord les fichiers laissés.";
      const choisis = cles.map((k) => {
        const r = d.restes.find((x) => x.cle === k);
        if (!r) throw "Ce reste n’existe plus. Relancez la recherche.";
        if (!r.deplacable) throw `${r.chemin} est montré seulement : Clean ne le déplace pas.`;
        return r;
      });
      if (!choisis.length) throw "Aucun reste coché.";
      const groupes = choisis.map((r) => ({
        regle: "restes",
        nom: `Fichiers laissés par ${d.programme.nom}`,
        emplacement: r.chemin,
        elements: [{ chemin: r.chemin, taille: r.taille, fichiers: 40, dossier: true }],
        laisses: [],
        taille: r.taille,
        refus: null,
      }));
      const taille = groupes.reduce((s, g) => s + g.taille, 0);
      const vue: ApercuVue = {
        id: c.nouvelApercu([[`restes:${id}`, cles]]),
        groupes,
        taille,
        fichiers: 40 * groupes.length,
        elements: groupes.length,
        programmes: [],
        corbeille: { ...c.corbeille },
        agrandir: null,
        blocages: [],
        avertissements: [],
      };
      return vue;
    },
    /** Appelé par `executer` : met les restes à la corbeille (pour de faux) et rend la taille. */
    restes(programmeId: string, cles: string[]) {
      const d = restesDonnes.get(programmeId);
      if (!d) return 0;
      let total = 0;
      for (const k of cles) {
        const r = d.restes.find((x) => x.cle === k);
        if (r) total += r.taille;
      }
      d.restes = d.restes.filter((r) => !cles.includes(r.cle));
      journal.push({ horodatage: maintenant(), regle: "restes", nom: `Fichiers laissés par ${d.programme.nom}`, action: "corbeille", deplace: total, saute: 0, libere: 0 });
      return total;
    },
    async demarrage() {
      noter("demarrage");
      await attendre(120);
      return vueDemarrage();
    },
    async reglerDemarrage(id, activer) {
      noter("regler_demarrage", { id, activer });
      await attendre(100);
      const e = DEMARRAGE.find((x) => x.id === id);
      if (!e) throw "Cette entrée n’existe plus. Relisez la liste.";
      if (!e.reglable) throw "Cette entrée se règle dans les outils de Windows.";
      e.etat = activer ? "activee" : "desactivee";
      e.reactive_seul = false;
      journal.push({
        horodatage: maintenant(),
        regle: "demarrage",
        nom: e.nom_affiche,
        action: activer ? "demarrage-reactive" : "demarrage-desactive",
        detail: activer ? "Se lance de nouveau à l’ouverture de session." : "Ne se lance plus à l’ouverture de session.",
        deplace: 0,
        saute: 0,
        libere: 0,
      });
      return e.etat;
    },
    async chercherLogiciels(accepterSources) {
      noter("chercher_logiciels", { accepter_sources: accepterSources });
      annuleLogiciels = false;
      await attendre(400);
      if (annuleLogiciels) throw "Recherche annulée.";
      const date = maintenant();
      const vide: LogicielsVue = { logiciels: [], ecartes: [], illisibles: 0, illisible: false, versions_inconnues: null, date, conditions: false, winget_absent: null };
      if (scenario === "winget-absent") return { ...vide, winget_absent: "winget est introuvable : App Installer n’est pas installé" };
      if (scenario === "conditions" && !accepterSources) return { ...vide, conditions: true };
      if (scenario === "winget-illisible") return { ...vide, illisible: true };
      logicielsCherches = date;
      const ecarte = (l: LogicielVue) => reglages.ne_plus_proposer.includes(l.id);
      return {
        ...vide,
        logiciels: LOGICIELS.filter((l) => !ecarte(l)).map((l) => ({ ...l })),
        ecartes: LOGICIELS.filter(ecarte).map((l) => ({ ...l, coche: false })),
        versions_inconnues: 3,
      };
    },
    async annulerLogiciels() {
      noter("annuler_logiciels");
      annuleLogiciels = true;
    },
    async nePlusProposer(id, oui) {
      noter("ne_plus_proposer", { id, oui });
      const l = reglages.ne_plus_proposer;
      if (oui && !l.includes(id)) l.push(id);
      if (!oui && l.includes(id)) l.splice(l.indexOf(id), 1);
      l.sort();
    },
    async mettreAJourLogiciels(ids, accepterLicences, surEtape): Promise<ResumeMisesAJour> {
      noter("mettre_a_jour_logiciels", { ids, accepter_licences: accepterLicences });
      if (!accepterLicences) throw "Acceptez les conditions de licence : rien n’a été lancé.";
      arretFile = false;
      const file = ids
        .map((id) => LOGICIELS.find((l) => l.id === id))
        .filter((l): l is LogicielVue => !!l)
        .sort((a, b) => Number(EN_DERNIER.includes(a.id)) - Number(EN_DERNIER.includes(b.id)));
      if (!file.length) throw "Aucune mise à jour cochée n’est encore proposée. Relancez la recherche.";
      const resume: ResumeMisesAJour = { faites: 0, redemarrage: 0, ouverts: [], echecs: 0, non_lancees: 0, redemarre: false };
      const total = file.length;
      for (const [i, l] of file.entries()) {
        if (arretFile) {
          resume.non_lancees += 1;
          surEtape({ id: l.id, etat: "non-lancee", message: null, fait: i, total });
          continue;
        }
        surEtape({ id: l.id, etat: "en-cours", message: null, fait: i, total });
        await attendre(250);
        let etat: "faite" | "redemarrage" | "echec" = "faite";
        let message: string | null = null;
        if (l.ouvert) {
          etat = "echec";
          message = `${l.nom} est ouvert : fermez-le, puis réessayez`;
          resume.ouverts.push(l.id);
        } else if (l.id === "Notepad++.Notepad++") {
          etat = "redemarrage";
          message = "redémarrez le PC pour terminer";
          resume.redemarrage += 1;
        } else resume.faites += 1;
        if (etat !== "echec") LOGICIELS.splice(LOGICIELS.indexOf(l), 1);
        journal.push({
          horodatage: maintenant(),
          regle: "mises-a-jour",
          nom: l.nom,
          action: "mis-a-jour",
          detail: `${l.version} → ${l.disponible} : ${etat === "faite" ? "faite" : etat === "redemarrage" ? "à finir au redémarrage" : "échec"}`,
          deplace: 0,
          saute: 0,
          libere: 0,
        });
        surEtape({ id: l.id, etat, message, fait: i + 1, total });
      }
      return resume;
    },
    async arreterMisesAJour() {
      noter("arreter_mises_a_jour");
      arretFile = true;
    },
    async chercherPilotes() {
      noter("chercher_pilotes");
      annulePilotes = false;
      await attendre(500);
      if (annulePilotes) throw "Recherche annulée.";
      const gere = scenario === "pc-gere";
      return {
        pilotes: PILOTES.map((p) => ({ ...p })),
        gere,
        note: gere ? "Votre organisation gère les mises à jour de ce PC : ce que Windows Update propose peut être limité." : null,
      };
    },
    async annulerPilotes() {
      noter("annuler_pilotes");
      annulePilotes = true;
    },
    async mesurerVitesse(processus) {
      noter("mesurer_vitesse", { processus });
      annuleVitesse = false;
      if (scenario === "vitesse-lente") {
        while (!annuleVitesse) await attendre(50);
      } else {
        await attendre(processus ? 600 : 250);
      }
      if (annuleVitesse) throw "Mesure annulée.";
      return vitesseSimulee(scenario, processus);
    },
    async annulerVitesse() {
      noter("annuler_vitesse");
      annuleVitesse = true;
    },
    async ouvrirOutil(outil) {
      noter("ouvrir_outil", { outil });
    },
  };
}

// ---------- Vitesse (spec 015) ----------
let annuleVitesse = false;

const SEUILS: Record<string, string> = {
  redemarrage: "À régler quand une mise à jour de Windows attend un redémarrage\u00a0; à vous de voir à partir de 30\u00a0jours sans redémarrage.",
  memoire: "À régler à partir de 85\u00a0% de mémoire occupée et moins de 3\u00a0Go disponibles.",
  processeur: "Mesuré pendant 3\u00a0secondes\u00a0: jamais «\u00a0À régler\u00a0» sur un instantané\u00a0; à vous de voir au-dessus de 25\u00a0% pour un programme.",
  disque: "À régler sous 10\u00a0Go libres, ou sous 10\u00a0% du volume et 50\u00a0Go\u00a0; à vous de voir sur un disque dur.",
  optimisation: "Optimisation planifiée désactivée\u00a0: à régler sur un disque dur, à vous de voir sur un SSD.",
  alimentation: "À vous de voir quand le PC est branché en mode d’économie.",
  echange: "À régler sans fichier d’échange (à vous de voir avec 32\u00a0Go de mémoire ou plus), ou quand le pic atteint 90\u00a0% d’une taille fixe.",
  antivirus: "À régler sans antivirus actif, ou avec plusieurs antivirus actifs\u00a0; à vous de voir si l’un d’eux n’a plus donné signe de vie depuis 30\u00a0jours.",
  demarrage: "À vous de voir dès qu’un programme désactivable se lance à l’ouverture de session.",
};

const NOMS: Record<string, string> = {
  redemarrage: "Redémarrage",
  memoire: "Mémoire",
  processeur: "Processeur",
  disque: "Disque de Windows",
  optimisation: "Optimisation des disques",
  alimentation: "Mode d’alimentation",
  echange: "Fichier d’échange",
  antivirus: "Antivirus",
  demarrage: "Démarrage",
};

const ACTIONS: Record<string, { libelle: string; outil: string } | null> = {
  redemarrage: null,
  memoire: { libelle: "Ouvrir le Gestionnaire des tâches", outil: "gestionnaire-processus" },
  processeur: { libelle: "Ouvrir le Gestionnaire des tâches", outil: "gestionnaire-processus" },
  disque: null,
  optimisation: { libelle: "Ouvrir Optimiser les lecteurs", outil: "optimiser-lecteurs" },
  alimentation: { libelle: "Ouvrir Alimentation", outil: "alimentation" },
  echange: { libelle: "Ouvrir les options de performances", outil: "options-performances" },
  antivirus: { libelle: "Ouvrir Sécurité Windows", outil: "securite" },
  demarrage: { libelle: "Ouvrir Démarrage", outil: "ecran:demarrage" },
};

const ORDRE = ["a-regler", "a-vous-de-voir", "non-lu", "en-ordre"];

/** Les jauges du cœur (spec 017) : mémoire 9,8 sur 16 Go ; C: 180,3 Go libres sur 924, minimum 50 Go. */
const JAUGES: Record<string, { part: number; seuil: number | null }> = {
  memoire: { part: 9.8 / 16, seuil: 0.85 },
  disque: { part: 1 - 180.3 / 924, seuil: 1 - 50 / 924 },
};

function vitesseSimulee(scenario: string, processus: boolean): VitesseVue {
  const programmes = [
    { nom: "navigateur", processus: 24, memoire: 2.4 * GO, processeur: 6.2 },
    { nom: "editeur-de-code", processus: 9, memoire: 1.3 * GO, processeur: 2.1 },
    { nom: "messagerie", processus: 5, memoire: 640 * MO, processeur: 0.8 },
    { nom: "Memory Compression", processus: 1, memoire: 410 * MO, processeur: 0 },
    { nom: "svchost", processus: 88, memoire: 380 * MO, processeur: 1.1 },
  ];
  type Ligne = [string, ConstatSimule["verdict"], string, string];
  type ConstatSimule = VitesseVue["constats"][number];
  let lignes: Ligne[];
  if (scenario === "vitesse-illisible") {
    lignes = Object.keys(NOMS).map((id) => [id, "non-lu", `${NOMS[id]}\u00a0: non communiqué par Windows.`, ""]);
  } else {
    const enOrdre = scenario === "vitesse-en-ordre";
    lignes = [
      enOrdre
        ? ["redemarrage", "en-ordre", "Dernier démarrage il y a 2\u00a0jours.", ""]
        : ["redemarrage", "a-regler", "Dernier démarrage il y a 12\u00a0jours.", "Des mises à jour de Windows s’appliqueront au prochain redémarrage. Avec le démarrage rapide, «\u00a0Arrêter\u00a0» ne remet pas Windows à zéro\u00a0; «\u00a0Redémarrer\u00a0», si."],
      ["memoire", "en-ordre", "Mémoire utilisée\u00a0: 9,8\u00a0Go sur 16,0\u00a0Go (61\u00a0%).", ""],
      ["processeur", "en-ordre", "Processeur occupé à 12\u00a0% pendant la mesure.", ""],
      ["disque", "en-ordre", "180,3\u00a0Go libres sur C: (20\u00a0%), sur un SSD.", ""],
      ["optimisation", "en-ordre", "L’optimisation planifiée de Windows est active. Dernière fois le 2\u00a0décembre\u00a02026.", ""],
      enOrdre
        ? ["alimentation", "en-ordre", "Mode\u00a0: Équilibré, sur secteur.", ""]
        : ["alimentation", "a-vous-de-voir", "Mode\u00a0: Économie d’énergie, sur secteur.", "Branché, ce mode bride le processeur pour économiser l’énergie."],
      ["echange", "en-ordre", "Géré par Windows, qui l’agrandit au besoin.", ""],
      enOrdre
        ? ["antivirus", "en-ordre", "Antivirus actif\u00a0: Microsoft Defender.", ""]
        : ["antivirus", "a-vous-de-voir", "Windows signale 2\u00a0antivirus actifs\u00a0: Microsoft Defender, Antivirus Exemple.", "Antivirus Exemple n’a plus donné signe de vie depuis le 24\u00a0octobre\u00a02025\u00a0: c’est peut-être un reste de désinstallation. Vérifiez dans Programmes, ou avec l’outil de retrait de son éditeur."],
      enOrdre
        ? ["demarrage", "en-ordre", "Aucun programme désactivable ne se lance à l’ouverture de session.", ""]
        : ["demarrage", "a-vous-de-voir", "3\u00a0programmes désactivables se lancent à l’ouverture de session.", "Ils peuvent retarder l’affichage du bureau et occuper de la mémoire toute la journée."],
    ];
  }
  const constats: ConstatSimule[] = lignes
    .filter(([id]) => processus || id !== "processeur")
    .map(([id, verdict, valeur, phrase]) => ({
      id,
      nom: NOMS[id],
      verdict,
      valeur,
      phrase,
      seuil: SEUILS[id],
      action: id === "redemarrage" && verdict === "a-regler" ? { libelle: "Ouvrir Windows Update", outil: "windows-update-accueil" } : ACTIONS[id],
      programmes:
        scenario === "vitesse-illisible" || !processus
          ? []
          : id === "memoire"
            ? programmes
            : id === "processeur"
              ? [...programmes].filter((p) => p.processeur >= 0.5).sort((a, b) => b.processeur - a.processeur)
              : [],
      jauge: scenario === "vitesse-illisible" ? null : (JAUGES[id] ?? null),
    }))
    .sort((a, b) => ORDRE.indexOf(a.verdict) - ORDRE.indexOf(b.verdict));
  return { constats, a_regler: constats.filter((c) => c.verdict === "a-regler").length, processus, date: maintenant() };
}
