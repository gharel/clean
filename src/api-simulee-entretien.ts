// Faux cœur de l'entretien du PC (specs 010 à 014) pour le mode « essai ». Données inventées,
// sans rapport avec un vrai PC : rien n'est désinstallé, réglé ni mis à jour. Scénarios :
// conditions (winget demande d'accepter ses sources), winget-absent, desinstaller-annule
// (l'assistant est annulé), pc-gere (PC géré par une organisation), disque-alerte (Windows
// signale un disque), sante-illisible, et pour la vitesse : vitesse-en-ordre, vitesse-illisible
// (Windows ne répond à rien), vitesse-lente (la mesure attend qu'on l'annule), vitesse-gestes (les
// trois gestes de la spec 020 proposés) ; uac-refusee refuse aussi TRIM et la durée du démarrage ;
// maj-lente (chaque mise à jour dure 3 secondes, spec 023) ; tache-refusee (Windows refuse de
// régler une tâche sans droits, spec 036).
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
  LotDemarrage,
  Pilote,
  ProgrammeVue,
  ReglagesVue,
  ResteVue,
  DureeDemarrage,
  GesteVitesse,
  GesteVue,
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
const JOUR = 86_400;
const ilYA = (jours: number) => Math.floor(Date.now() / 1000) - jours * JOUR;
const GARDER = { genre: "garder" as const, titre: "Utile à d’autres programmes", raison: "D’autres programmes en ont besoin pour fonctionner : il sert sans être lancé." };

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
  // Le dossier de l'exécutable de désinstallation, comme le ferait le cœur (spec 023).
  const dossier = portee !== "store" && geste && /^[A-Z]:\\/.test(geste) ? geste.replace(/\\[^\\]+$/, "") : null;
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
    ancienne: null,
    dossier,
    emplacement: portee === "store" ? `C:\\Program Files\\WindowsApps\\${id.slice("msix:".length)}` : dossier,
    derniere_utilisation: null,
    lancements: null,
    source_utilisation: null,
    composant: categorieDe(id) === "composant-windows",
    role: null,
    conseil: categorieDe(id) === "composant-windows" ? GARDER : null,
    mesure: null,
    restes: [],
    ...options,
  };
}

const PROGRAMMES: Faux[] = [
  programme("hklm:7-Zip", "7-Zip 24.08 (x64)", "Igor Pavlov", "24.08", "2024-09-12", "tous", 5.9 * MO, String.raw`C:\Program Files\7-Zip\Uninstall.exe`, {
    mesure: 6.1 * MO,
    derniere_utilisation: ilYA(12),
    lancements: 9,
    source_utilisation: "menu",
    role: "outil de compression",
  }),
  programme("hklm:VLC media player", "VLC media player", "VideoLAN", "3.0.20", "2024-02-03", "tous", 165 * MO, String.raw`C:\Program Files\VideoLAN\VLC\uninstall.exe`, {
    mesure: 172 * MO,
    derniere_utilisation: ilYA(300),
    lancements: 3,
    source_utilisation: "menu",
    role: "lecteur vidéo",
    conseil: { genre: "inutilise", titre: "Pas utilisé depuis longtemps", raison: "Pas lancé depuis 10 mois : à désinstaller si vous n’en avez plus besoin." },
    restes: [
      { chemin: String.raw`${P}\AppData\Roaming\vlc`, coche: false, deplacable: true, donnees: true, taille: 2.4 * MO },
      { chemin: String.raw`${P}\AppData\Local\VideoLAN`, coche: false, deplacable: true, donnees: false, taille: 38 * MO },
      { chemin: String.raw`C:\ProgramData\VideoLAN`, coche: false, deplacable: false, donnees: false, taille: 1.1 * MO },
    ],
  }),
  programme("hklm:Mozilla Firefox", "Mozilla Firefox (x64 fr)", "Mozilla", "132.0", "2024-11-02", "tous", 240 * MO, String.raw`C:\Program Files\Mozilla Firefox\uninstall\helper.exe`, {
    mesure: 251 * MO,
    derniere_utilisation: ilYA(0),
    lancements: 120,
    source_utilisation: "menu",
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
    ancienne: {
      recente_id: "hklm:GIMP-3_is1",
      recente: "GIMP 3.0.4",
      niveau: "a-verifier",
      conseil: "Une version plus récente est installée à côté. Vérifiez qu’aucun projet ni fichier ne demande encore celle-ci.",
    },
  }),
  programme("hklm:GIMP-3_is1", "GIMP 3.0.4", "The GIMP Team", "3.0.4", "2026-06-02", "tous", 420 * MO, String.raw`C:\Program Files\GIMP 3\uninst\unins000.exe`, {
    mesure: 431 * MO,
  }),
  programme("hklm:Atelier Photo 2026", "Atelier Photo Exemple 2026", "Exemple Logiciels", "27.11.1", "2025-10-14", "tous", 3.1 * GO, String.raw`C:\Program Files\Exemple\Atelier Photo 2026\Uninstall.exe`, {
    mesure: 3.2 * GO,
    ancienne: {
      recente_id: "hklm:Atelier Photo 2027",
      recente: "Atelier Photo Exemple 2027 28.0",
      niveau: "remplacee",
      conseil: "La suite garde l’ancienne version après une mise à jour ; la récente ouvre les mêmes fichiers et reprend vos préférences.",
    },
    restes: [
      { chemin: String.raw`${P}\AppData\Roaming\Exemple\Atelier Photo 2026`, coche: false, deplacable: true, donnees: false, taille: 120 * MO },
    ],
  }),
  programme("hklm:Atelier Photo 2027", "Atelier Photo Exemple 2027", "Exemple Logiciels", "28.0", "2026-11-20", "tous", 3.4 * GO, String.raw`C:\Program Files\Exemple\Atelier Photo 2027\Uninstall.exe`, {
    mesure: 3.5 * GO,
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
  const vous = e.source === "hkcu-run" || e.source === "hkcu-dossier";
  const pourTous = e.pour_tous ?? false;
  const base: EntreeDemarrage = {
    nom_affiche: e.nom,
    cible: null,
    cible_existe: true,
    script_inconnu: false,
    editeur: null,
    etat: "activee",
    systeme: false,
    declencheurs: [],
    pour_tous: false,
    reglable: false,
    reactive_seul: false,
    ailleurs: null,
    categorie: categorieDe(e.id),
    introuvable: false,
    retrait: vous ? "clean" : e.source === "strategie" ? "aucun" : "a-la-main",
    commandes_retrait: [],
    // Comme `Source::reglage` du cœur (ADR 0016).
    reglage: vous ? "clean" : e.source === "strategie" ? "aucun" : e.source === "tache" && !pourTous ? "tache" : "administrateur",
    verrouille: false,
    ...e,
  };
  base.reglable = base.reglage !== "aucun" && !base.systeme && !base.verrouille && base.etat !== "inconnu";
  base.ailleurs = base.reglable ? null : base.source === "tache" ? "planificateur" : vous ? null : "gestionnaire";
  return base;
}

/** Ce que Clean a désactivé (comme le journal du vrai cœur), pour « Tout réactiver ». */
const DESACTIVEES = new Set<string>();

function noterReglage(journal: EntreeJournal[], e: EntreeDemarrage, activer: boolean) {
  e.etat = activer ? "activee" : "desactivee";
  e.reactive_seul = false;
  if (activer) DESACTIVEES.delete(e.id);
  else DESACTIVEES.add(e.id);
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
}

const RUN_HKCU = String.raw`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`;
const RUN_HKLM = String.raw`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run`;
const SAUVEGARDE_REG = String.raw`"$env:USERPROFILE\Desktop\demarrage-sauvegarde.reg"`;
const commandesRun = (cle: string, nom: string) => [`reg export '${cle}' ${SAUVEGARDE_REG} /y`, `reg delete '${cle}' /v '${nom}' /f`];
const INTROUVABLE = "Ne lance plus rien\u00a0: le programme n'existe plus.";

/** `?scenario=demarrage-orphelines` (spec 032) : des entrées dont le programme a disparu. */
const ORPHELINES: EntreeDemarrage[] = [
  entree({
    id: "hkcu-run:Ancien lecteur",
    source: "hkcu-run",
    nom: "Ancien lecteur",
    commande: String.raw`"${P}\AppData\Local\Ancien lecteur\lecteur.exe" --tray`,
    cible: String.raw`${P}\AppData\Local\Ancien lecteur\lecteur.exe`,
    cible_existe: false,
    introuvable: true,
    niveau: "desactivable",
    conseil: INTROUVABLE,
    commandes_retrait: commandesRun(RUN_HKCU, "Ancien lecteur"),
  }),
  entree({
    id: "hkcu-run:Outil revenu",
    source: "hkcu-run",
    nom: "Outil revenu",
    commande: String.raw`"${P}\AppData\Local\Outil\outil.exe"`,
    cible: String.raw`${P}\AppData\Local\Outil\outil.exe`,
    cible_existe: false,
    introuvable: true,
    niveau: "desactivable",
    conseil: INTROUVABLE,
    commandes_retrait: commandesRun(RUN_HKCU, "Outil revenu"),
  }),
  entree({
    id: "hkcu-dossier:Ancienne note.lnk",
    source: "hkcu-dossier",
    nom: "Ancienne note.lnk",
    nom_affiche: "Ancienne note",
    commande: String.raw`"C:\Program Files\Ancienne note\note.exe"`,
    cible: String.raw`C:\Program Files\Ancienne note\note.exe`,
    cible_existe: false,
    introuvable: true,
    niveau: "desactivable",
    conseil: INTROUVABLE,
    commandes_retrait: [
      String.raw`Move-Item -LiteralPath '${P}\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\Ancienne note.lnk' -Destination "$env:USERPROFILE\Desktop"`,
    ],
  }),
  entree({
    id: "hklm-run:Pilote ancien",
    source: "hklm-run",
    nom: "Pilote ancien",
    commande: String.raw`"C:\Program Files\Pilote ancien\tray.exe"`,
    cible: String.raw`C:\Program Files\Pilote ancien\tray.exe`,
    cible_existe: false,
    introuvable: true,
    niveau: "desactivable",
    conseil: INTROUVABLE,
    pour_tous: true,
    ailleurs: "gestionnaire",
    commandes_retrait: commandesRun(RUN_HKLM, "Pilote ancien"),
  }),
  entree({
    id: String.raw`tache:\Editeur\Mise a jour`,
    source: "tache",
    nom: String.raw`\Editeur\Mise a jour`,
    nom_affiche: "Mise à jour de l’éditeur",
    commande: String.raw`"C:\Program Files\Editeur\maj.exe" /silencieux`,
    cible: String.raw`C:\Program Files\Editeur\maj.exe`,
    cible_existe: false,
    introuvable: true,
    niveau: "desactivable",
    conseil: INTROUVABLE,
    pour_tous: true,
    ailleurs: "planificateur",
    declencheurs: ["ouverture de session"],
    commandes_retrait: [
      String.raw`schtasks /Query /TN '\Editeur\Mise a jour' /XML | Out-File -Encoding unicode "$env:USERPROFILE\Desktop\tache-sauvegarde.xml"`,
      String.raw`schtasks /Delete /TN '\Editeur\Mise a jour' /F`,
    ],
  }),
  entree({
    id: "hkcu-run:Sauvegarde USB",
    source: "hkcu-run",
    nom: "Sauvegarde USB",
    commande: String.raw`"E:\Outils\sauvegarde.exe"`,
    cible: String.raw`E:\Outils\sauvegarde.exe`,
    cible_existe: false,
    niveau: "a-vous-de-voir",
    conseil: "Son programme est sur un disque absent, débranché, en réseau ou synchronisé\u00a0: Clean ne peut pas dire qu'il a disparu.",
  }),
];
/** Les entrées retirées dans la session du faux cœur. */
const RETIREES: { e: EntreeDemarrage; horodatage: number }[] = [];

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
    cible: String.raw`C:\Program Files\Ancien outil\outil.exe`,
    cible_existe: false,
    introuvable: true,
    commandes_retrait: commandesRun(RUN_HKCU, "Ancien outil"),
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
    verrouille: true,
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
  }),
];

/** `?scenario=demarrage-tout` (spec 036) : une entrée de tous les comptes et une tâche de votre compte, désactivables. */
const TOUT: EntreeDemarrage[] = [
  entree({
    id: "hklm-run:Lanceur",
    source: "hklm-run",
    nom: "Lanceur de jeux",
    commande: String.raw`"C:\Program Files\Lanceur\lanceur.exe" --minimized`,
    editeur: "Exemple Jeux",
    niveau: "desactivable",
    conseil: "Le lanceur s’ouvre quand vous lancez un jeu.",
    pour_tous: true,
  }),
  entree({
    id: "tache:\\Exemple\\Rappel",
    source: "tache",
    nom: String.raw`\Exemple\Rappel`,
    nom_affiche: "Rappel Exemple",
    commande: String.raw`"${P}\AppData\Local\Exemple\rappel.exe"`,
    niveau: "desactivable",
    conseil: "Ouvre une fenêtre de rappel à chaque session ; rien ne se perd sans elle.",
    declencheurs: ["ouverture de session"],
  }),
];

function listeDemarrage(scenario: string): EntreeDemarrage[] {
  const retirees = new Set(RETIREES.map((r) => r.e.id));
  return [...DEMARRAGE, ...(scenario === "demarrage-orphelines" ? ORPHELINES : []), ...(scenario === "demarrage-tout" || scenario === "tache-refusee" ? TOUT : [])].filter((e) => !retirees.has(e.id));
}

function vueDemarrage(scenario: string): DemarrageVue {
  const entrees = listeDemarrage(scenario).map((e) => ({ ...e }));
  return {
    entrees,
    erreur_taches: null,
    actives: entrees.filter((e) => e.etat === "activee").length,
    desactivables: entrees.filter((e) => e.etat === "activee" && e.niveau === "desactivable").length,
    retirees: RETIREES.map((r) => ({ id: r.e.id, nom: r.e.nom_affiche, horodatage: r.horodatage, remettable: r.e.source === "hkcu-run" })),
    a_reactiver: entrees.filter((e) => e.reglable && e.etat === "desactivee" && DESACTIVEES.has(e.id)).map((e) => e.id),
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
  | "ouvrirDossierProgramme"
  | "inscriptionsSecurite"
  | "verifierProgramme"
  | "restesProgramme"
  | "preparerRestes"
  | "demarrage"
  | "reglerDemarrage"
  | "reglerDemarrageEleve"
  | "lotDemarrage"
  | "retirerDemarrage"
  | "remettreDemarrage"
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
  | "faireGesteVitesse"
  | "lireDureeDemarrage"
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


// Une ancienne version ne l’est plus quand la récente a été désinstallée.
const vueProgramme = ({ mesure: _m, restes: _r, ...p }: Faux): ProgrammeVue => ({
  ...p,
  ancienne: p.ancienne && PROGRAMMES.some((x) => x.id === p.ancienne?.recente_id) ? p.ancienne : null,
});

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
    async inscriptionsSecurite() {
      noter("inscriptions_securite");
      await attendre(80);
      if (scenario === "sans-orpheline") return [{ genre: "antivirus", nom: "Microsoft Defender", etat: "Actif", chemin: null, orpheline: false, commande: null }];
      return [
        { genre: "antivirus", nom: "Microsoft Defender", etat: "Actif", chemin: null, orpheline: false, commande: null },
        {
          genre: "antivirus",
          nom: "Antivirus Exemple",
          etat: "Désactivé",
          chemin: String.raw`C:\Program Files\Antivirus Exemple\rapport.exe`,
          orpheline: true,
          commande: "Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct -Filter \"displayName='Antivirus Exemple'\" | Remove-CimInstance",
        },
      ];
    },
    async ouvrirDossierProgramme(id) {
      noter("ouvrir_dossier_programme", { id });
      const p = PROGRAMMES.find((x) => x.id === id);
      if (!p?.dossier) throw `Le dossier de ${p?.nom ?? "ce programme"} n’est pas connu.`;
    },
    async desinstallerProgramme(id) {
      noter("desinstaller_programme", { id });
      const p = PROGRAMMES.find((x) => x.id === id);
      if (!p) throw "Ce programme n’est plus installé. Relisez la liste.";
      if (p.refus) throw `Refusé : ${p.refus}.`;
      await attendre(300);
      if (p.lanceur) return { lancement: { genre: "adresse", adresse: "steam://uninstall/400" }, code: null, message: null, encore_installe: true };
      if (scenario === "desinstaller-annule") {
        return { lancement: { genre: "assistant" }, code: 1602, message: "annulée dans l’assistant", encore_installe: true };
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
        ecartes: [],
        groupes,
        taille,
        fichiers: 40 * groupes.length,
        elements: groupes.length,
        programmes: [],
        corbeilles: [{ ...c.corbeille, lot: taille, alerte: null }],
        agrandir: null,
        blocages: [],
        bloquants: [],
        laisser: false,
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
      return vueDemarrage(scenario);
    },
    async reglerDemarrage(id, activer) {
      noter("regler_demarrage", { id, activer });
      await attendre(100);
      const e = listeDemarrage(scenario).find((x) => x.id === id);
      if (!e) throw "Cette entrée n’existe plus. Relisez la liste.";
      if (!e.reglable) throw "Clean ne règle pas cette entrée.";
      if (e.reglage === "administrateur") throw "Cette entrée demande l’autorisation de Windows.";
      if (e.reglage === "tache" && scenario === "tache-refusee") throw "Windows a refusé\u00a0: Accès refusé.";
      noterReglage(journal, e, activer);
      return e.etat;
    },
    async reglerDemarrageEleve(ids, activer): Promise<LotDemarrage> {
      noter("regler_demarrage_eleve", { ids, activer });
      await attendre(300);
      const liste = listeDemarrage(scenario);
      const lot: LotDemarrage = { faits: [], refus: [], invite_refusee: scenario === "uac-refusee" };
      for (const id of ids) {
        const e = liste.find((x) => x.id === id);
        if (!e || !e.reglable || e.reglage === "clean") lot.refus.push({ id, nom: e?.nom_affiche ?? id, raison: "Clean ne règle pas cette entrée par l’invite de Windows." });
        else if (lot.invite_refusee) lot.refus.push({ id, nom: e.nom_affiche, raison: "Invite de Windows refusée\u00a0: rien n’a changé." });
        else {
          noterReglage(journal, e, activer);
          lot.faits.push(id);
        }
      }
      return lot;
    },
    async lotDemarrage(activer): Promise<LotDemarrage> {
      noter("lot_demarrage", { activer });
      await attendre(300);
      const choisies = listeDemarrage(scenario).filter(
        (e) => e.reglable && (activer ? e.etat === "desactivee" && DESACTIVEES.has(e.id) : e.etat === "activee" && e.niveau === "desactivable"),
      );
      const lot: LotDemarrage = { faits: [], refus: [], invite_refusee: false };
      for (const e of choisies) {
        const invite = e.reglage === "administrateur" || (e.reglage === "tache" && scenario === "tache-refusee");
        if (invite && scenario === "uac-refusee") {
          lot.invite_refusee = true;
          lot.refus.push({ id: e.id, nom: e.nom_affiche, raison: "Invite de Windows refusée\u00a0: rien n’a changé." });
        } else {
          noterReglage(journal, e, activer);
          lot.faits.push(e.id);
        }
      }
      return lot;
    },
    async retirerDemarrage(id) {
      noter("retirer_demarrage", { id });
      await attendre(150);
      const e = listeDemarrage(scenario).find((x) => x.id === id);
      if (!e) throw "L’entrée n’existe plus\u00a0: rien à retirer.";
      if (e.retrait !== "clean") throw "Clean ne retire pas cette entrée\u00a0: lancez vous-même la commande affichée.";
      if (!e.introuvable) throw "Clean ne peut pas dire que son programme a disparu\u00a0: l’entrée est gardée.";
      if (e.nom === "Outil revenu") throw "Le programme est de nouveau là\u00a0: l’entrée est gardée.";
      const horodatage = maintenant();
      RETIREES.push({ e, horodatage });
      const run = e.source === "hkcu-run";
      journal.push({
        horodatage,
        regle: "demarrage",
        nom: e.nom_affiche,
        action: "demarrage-retire",
        detail: run ? "Entrée retirée\u00a0: programme introuvable. «\u00a0Remettre l’entrée\u00a0» dans l’écran Démarrage" : "Raccourci mis à la corbeille\u00a0: programme introuvable",
        deplace: 0,
        saute: 0,
        libere: 0,
      });
      return run ? `${e.nom_affiche} est retirée du démarrage. Clean garde de quoi la remettre.` : `Le raccourci de ${e.nom_affiche} est dans la corbeille.`;
    },
    async remettreDemarrage(id) {
      noter("remettre_demarrage", { id });
      await attendre(100);
      const i = RETIREES.findIndex((r) => r.e.id === id);
      if (i < 0) throw "Cette entrée n’a pas été retirée par Clean, ou elle est déjà remise.";
      const { e } = RETIREES[i];
      if (e.source !== "hkcu-run") throw "Ce raccourci se remet depuis la corbeille.";
      RETIREES.splice(i, 1);
      journal.push({ horodatage: maintenant(), regle: "demarrage", nom: e.nom_affiche, action: "demarrage-remis", detail: "Entrée remise au démarrage, à l’identique", deplace: 0, saute: 0, libere: 0 });
      return `${e.nom_affiche} est remise au démarrage, à l’identique.`;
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
        // `?scenario=maj-lente` : une mise à jour de 3 secondes, pour voir la file avancer (spec 023).
        await attendre(scenario === "maj-lente" ? 3000 : 250);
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
    async faireGesteVitesse(geste) {
      noter("faire_geste_vitesse", { geste });
      await attendre(300);
      const g = GESTES[geste];
      const refuse = scenario === "uac-refusee" && g.droits;
      const message = refuse ? "Invite refusée\u00a0: rien n’a changé." : RESULTATS[geste];
      journal.push({
        horodatage: maintenant(),
        regle: "vitesse",
        nom: NOMS_JOURNAL[geste],
        action: "geste",
        detail: refuse ? `Échec\u00a0: ${message}` : message,
        deplace: 0,
        saute: 0,
        libere: 0,
      });
      if (refuse) throw message;
      gestesFaits.add(geste);
      return message;
    },
    async lireDureeDemarrage() {
      noter("lire_duree_demarrage");
      await attendre(400);
      return scenario === "uac-refusee" ? null : dureeSimulee();
    },
  };
}

// ---------- Vitesse (specs 015 et 020) ----------
let annuleVitesse = false;
/** Gestes faits pendant la session : la mesure suivante montre le point réglé. */
const gestesFaits = new Set<GesteVitesse>();

const SEUILS: Record<string, string> = {
  redemarrage: "À régler quand une mise à jour de Windows attend un redémarrage\u00a0; à vous de voir à partir de 30\u00a0jours sans redémarrage.",
  memoire:
    "À régler à partir de 85\u00a0% de mémoire occupée et moins de 3\u00a0Go disponibles, ou quand la mémoire réservée par les programmes atteint 90\u00a0% de ce que Windows peut donner\u00a0; à vous de voir quand Windows a fermé un programme faute de mémoire en 30\u00a0jours, lit plus de 1\u00a0000\u00a0pages par seconde sur le disque pendant la mesure, ou quand les pilotes occupent plus de 10\u00a0% de la mémoire.",
  processeur: "Mesuré pendant 3\u00a0secondes\u00a0: jamais «\u00a0À régler\u00a0» sur un instantané\u00a0; à vous de voir au-dessus de 25\u00a0% pour un programme.",
  activite:
    "Mesuré pendant 3\u00a0secondes\u00a0: jamais «\u00a0À régler\u00a0»\u00a0; à vous de voir à partir de 5\u00a0% du processeur en DPC ou en interruptions, 90\u00a0% d’activité pour un disque, 50\u00a0% du processeur graphique pour un programme.",
  disque: "À régler sous 10\u00a0Go libres, ou sous 10\u00a0% du volume et 50\u00a0Go\u00a0; à vous de voir sur un disque dur.",
  optimisation: "Optimisation planifiée désactivée\u00a0: à régler sur un disque dur, à vous de voir sur un SSD\u00a0; TRIM coupé sur le SSD de Windows\u00a0: à régler.",
  alimentation:
    "À régler quand le plan actif bride le processeur sur secteur (état maximal sous 100\u00a0%, ou boost coupé)\u00a0; à vous de voir quand le PC est branché en mode d’économie ou avec l’économiseur d’énergie.",
  bridage:
    "À vous de voir à partir de 5\u00a0signalements en 7\u00a0jours, PC branché. Clean n’affirme jamais une surchauffe\u00a0: Windows ne donne pas la température de façon fiable.",
  echange: "À régler sans fichier d’échange (à vous de voir avec 32\u00a0Go de mémoire ou plus), ou quand le pic atteint 90\u00a0% d’une taille fixe.",
  antivirus:
    "À régler sans antivirus actif, avec plusieurs antivirus actifs, ou avec des définitions de Microsoft Defender de plus de 7\u00a0jours\u00a0; à vous de voir si l’un d’eux n’a plus donné signe de vie depuis 30\u00a0jours, ou sans analyse rapide de Defender depuis 14\u00a0jours.",
  demarrage: "À vous de voir dès qu’un programme désactivable se lance à l’ouverture de session.",
  plantages: "À vous de voir dès qu’un programme plante ou se fige 3\u00a0fois en 30\u00a0jours, dès qu’un écran bleu est noté, ou à partir de 3\u00a0arrêts inattendus.",
  materiel:
    "À vous de voir quand plus de 25\u00a0% de la mémoire installée échappe à Windows. Vitesse de la mémoire et date du BIOS montrées sans verdict\u00a0: Windows ne permet pas d’en juger.",
  affichage: "À régler avec le pilote d’affichage de base de Microsoft\u00a0; à vous de voir quand un écran qui accepte 75\u00a0Hz ou plus tourne en dessous.",
  peripheriques: "À vous de voir dès qu’un périphérique branché signale une erreur à Windows (sauf un périphérique désactivé par vous).",
  "erreurs-disque": "À vous de voir dès qu’une erreur ou un réessai de disque est noté par Windows en 30\u00a0jours.",
  "demarrage-windows":
    "À régler quand le fichier d’échange est effacé à chaque arrêt\u00a0; à vous de voir à partir de 15\u00a0s passées dans le BIOS, ou avec un lecteur réseau injoignable.",
  jeux: "À vous de voir quand le Mode Jeu est coupé, ou quand la Game Bar enregistre en continu.",
  reseau:
    "À vous de voir avec un câble Ethernet relié à 100\u00a0Mb/s ou moins, ou avec un proxy réglé. Clean ne lit que les réglages de ce PC\u00a0: aucun test de débit.",
};

const NOMS: Record<string, string> = {
  redemarrage: "Redémarrage",
  memoire: "Mémoire",
  processeur: "Processeur",
  activite: "Pilotes, disques et graphismes",
  disque: "Disque de Windows",
  optimisation: "Optimisation des disques",
  alimentation: "Mode d’alimentation",
  bridage: "Bridage du processeur",
  echange: "Fichier d’échange",
  antivirus: "Antivirus",
  demarrage: "Démarrage",
  plantages: "Plantages et blocages",
  materiel: "Mémoire installée et BIOS",
  affichage: "Carte graphique et écran",
  peripheriques: "Périphériques",
  "erreurs-disque": "Erreurs des disques",
  "demarrage-windows": "Démarrage et arrêt de Windows",
  jeux: "Jeux",
  reseau: "Réseau",
};

const ACTIONS: Record<string, { libelle: string; outil: string } | null> = {
  redemarrage: null,
  memoire: { libelle: "Ouvrir le Gestionnaire des tâches", outil: "gestionnaire-processus" },
  processeur: { libelle: "Ouvrir le Gestionnaire des tâches", outil: "gestionnaire-processus" },
  activite: null,
  disque: null,
  optimisation: { libelle: "Ouvrir Optimiser les lecteurs", outil: "optimiser-lecteurs" },
  alimentation: { libelle: "Ouvrir Alimentation", outil: "alimentation" },
  bridage: null,
  echange: { libelle: "Ouvrir les options de performances", outil: "options-performances" },
  antivirus: { libelle: "Ouvrir Sécurité Windows", outil: "securite" },
  demarrage: { libelle: "Ouvrir Démarrage", outil: "ecran:demarrage" },
  plantages: { libelle: "Ouvrir le Moniteur de fiabilité", outil: "fiabilite" },
  materiel: null,
  affichage: null,
  peripheriques: { libelle: "Ouvrir le Gestionnaire de périphériques", outil: "gestionnaire-peripheriques" },
  "erreurs-disque": null,
  "demarrage-windows": null,
  jeux: null,
  reseau: null,
};

const GESTES: Record<GesteVitesse, GesteVue> = {
  "plan-equilibre": {
    id: "plan-equilibre",
    libelle: "Revenir au plan Équilibré",
    confirmation:
      "Clean active le plan Équilibré, livré avec Windows. Votre plan actuel reste installé\u00a0: vous pouvez le reprendre dans les options d’alimentation.",
    droits: false,
    commande: null,
  },
  "reactiver-trim": {
    id: "reactiver-trim",
    libelle: "Réactiver TRIM…",
    confirmation:
      "Windows signale de nouveau au SSD les blocs libérés, ce qui l’aide à garder sa vitesse. Rien n’est effacé, et TRIM peut être coupé de nouveau (la même commande, avec 1 au lieu de 0).",
    droits: true,
    commande: "fsutil behavior set DisableDeleteNotify NTFS 0",
  },
  "analyse-defender": {
    id: "analyse-defender",
    libelle: "Lancer une analyse rapide",
    confirmation:
      "Microsoft Defender analyse les emplacements où se cachent le plus souvent les logiciels malveillants, en arrière-plan (quelques minutes). Sécurité Windows donne le résultat.",
    droits: false,
    commande: "MpCmdRun.exe -Scan -ScanType 1",
  },
};

const RESULTATS: Record<GesteVitesse, string> = {
  "plan-equilibre": "Plan Équilibré activé. L’ancien plan reste installé\u00a0: les options d’alimentation permettent de le reprendre.",
  "reactiver-trim": "TRIM réactivé pour NTFS.",
  "analyse-defender": "Analyse rapide en cours\u00a0: Microsoft Defender la poursuit en arrière-plan, Sécurité Windows donne le résultat.",
};

const NOMS_JOURNAL: Record<GesteVitesse, string> = {
  "plan-equilibre": "Plan d’alimentation",
  "reactiver-trim": "TRIM du SSD",
  "analyse-defender": "Analyse de Microsoft Defender",
};

const ORDRE = ["a-regler", "a-vous-de-voir", "non-lu", "en-ordre"];

/** Les jauges du cœur (spec 017) : mémoire 9,8 sur 16 Go ; C: 180,3 Go libres sur 924, minimum 50 Go. */
const JAUGES: Record<string, { part: number; seuil: number | null }> = {
  memoire: { part: 9.8 / 16, seuil: 0.85 },
  disque: { part: 1 - 180.3 / 924, seuil: 1 - 50 / 924 },
};

type Verdict = VitesseVue["constats"][number]["verdict"];
type Ligne = [string, Verdict, string, string, GesteVitesse?];

/** Les 19 points du cœur, dans son ordre (le tri par verdict vient après). */
function lignesVitesse(scenario: string): Ligne[] {
  if (scenario === "vitesse-illisible") {
    return Object.keys(NOMS).map((id) => [id, "non-lu", "Valeur non communiquée par Windows.", ""]);
  }
  const enOrdre = scenario === "vitesse-en-ordre";
  const gestes = scenario === "vitesse-gestes" || scenario === "uac-refusee";
  const planRegle = enOrdre || gestesFaits.has("plan-equilibre");
  const trimRegle = !gestes || gestesFaits.has("reactiver-trim");
  const analyseFaite = !gestes || gestesFaits.has("analyse-defender");
  return [
    enOrdre
      ? ["redemarrage", "en-ordre", "Dernier démarrage il y a 2\u00a0jours.", ""]
      : ["redemarrage", "a-regler", "Dernier démarrage il y a 12\u00a0jours.", "Des mises à jour de Windows s’appliqueront au prochain redémarrage. Avec le démarrage rapide, «\u00a0Arrêter\u00a0» ne remet pas Windows à zéro\u00a0; «\u00a0Redémarrer\u00a0», si."],
    ["memoire", "en-ordre", "Mémoire utilisée\u00a0: 9,8\u00a0Go sur 16,0\u00a0Go (61\u00a0%). Réservée par les programmes\u00a0: 14,2\u00a0Go sur 25,0\u00a0Go (57\u00a0%).", ""],
    ["processeur", "en-ordre", "Processeur occupé à 12\u00a0% pendant la mesure.", ""],
    ["activite", "en-ordre", "DPC\u00a0: 0,4\u00a0%, interruptions\u00a0: 0,2\u00a0% du processeur. Disques et processeur graphique calmes pendant la mesure.", ""],
    ["disque", "en-ordre", "180,3\u00a0Go libres sur C: (20\u00a0%), sur un SSD.", ""],
    trimRegle
      ? ["optimisation", "en-ordre", "L’optimisation planifiée de Windows est active. Dernière fois le 2\u00a0décembre\u00a02026.", ""]
      : ["optimisation", "a-regler", "L’optimisation planifiée de Windows est active. Dernière fois le 2\u00a0décembre\u00a02026. TRIM est coupé.", "Sans TRIM, Windows ne dit plus au SSD quels blocs sont libres\u00a0: il ralentit avec le temps.", "reactiver-trim"],
    planRegle
      ? ["alimentation", "en-ordre", "Mode\u00a0: Équilibré, sur secteur. Il ne bride pas le processeur sur secteur.", ""]
      : ["alimentation", "a-regler", "Plan du fabricant ou personnalisé, sur secteur.", "Le plan actif limite le processeur sur secteur (état maximal à 80\u00a0%, boost coupé)\u00a0: c’est souvent un reste d’un «\u00a0optimiseur\u00a0» de batterie. Le plan Équilibré, livré avec Windows, ne le bride pas.", "plan-equilibre"],
    ["bridage", "en-ordre", "Aucun bridage du processeur signalé par Windows en 7\u00a0jours.", ""],
    ["echange", "en-ordre", "Géré par Windows, qui l’agrandit au besoin.", ""],
    enOrdre
      ? ["antivirus", "en-ordre", "Antivirus actif\u00a0: Microsoft Defender.", ""]
      : analyseFaite
        ? ["antivirus", "a-vous-de-voir", "Windows signale 2\u00a0antivirus actifs\u00a0: Microsoft Defender, Antivirus Exemple.", "Antivirus Exemple n’a plus donné signe de vie depuis le 24\u00a0octobre\u00a02025\u00a0: c’est peut-être un reste de désinstallation. Vérifiez dans Programmes, ou avec l’outil de retrait de son éditeur."]
        : ["antivirus", "a-vous-de-voir", "Antivirus actif\u00a0: Microsoft Defender. Définitions du 3\u00a0décembre\u00a02026.", "Aucune analyse rapide de Microsoft Defender depuis 21\u00a0jours.", "analyse-defender"],
    enOrdre
      ? ["demarrage", "en-ordre", "Aucun programme désactivable ne se lance à l’ouverture de session.", ""]
      : ["demarrage", "a-vous-de-voir", "3\u00a0programmes désactivables se lancent à l’ouverture de session.", "Ils peuvent retarder l’affichage du bureau et occuper de la mémoire toute la journée."],
    enOrdre
      ? ["plantages", "en-ordre", "Aucun plantage ni arrêt inattendu noté en 30\u00a0jours.", ""]
      : ["plantages", "a-vous-de-voir", "editeur-photo a planté ou s’est figé 4\u00a0fois en 30\u00a0jours.", "Le Moniteur de fiabilité montre chaque plantage, jour par jour\u00a0; une mise à jour du programme corrige souvent le problème."],
    ["materiel", "en-ordre", "16\u00a0Go installés, tous visibles par Windows. 2\u00a0barrettes à 3\u00a0200\u00a0MT/s. BIOS du 12\u00a0mars\u00a02024.", ""],
    ["affichage", "en-ordre", "Carte Exemple, écran à 144\u00a0Hz sur 144\u00a0Hz possibles.", ""],
    ["peripheriques", "en-ordre", "Aucun périphérique en erreur.", ""],
    ["erreurs-disque", "en-ordre", "Aucune erreur de disque notée par Windows en 30\u00a0jours.", ""],
    ["demarrage-windows", "en-ordre", "Dernier démarrage à froid. 6,2\u00a0s passées dans le BIOS.", ""],
    ["jeux", "en-ordre", "Mode Jeu actif. La Game Bar n’enregistre pas en continu.", ""],
    ["reseau", "en-ordre", "Wi-Fi relié à 433,3\u00a0Mb/s. Aucun proxy réglé.", ""],
  ];
}

function vitesseSimulee(scenario: string, processus: boolean): VitesseVue {
  const programmes = [
    { nom: "navigateur", processus: 24, memoire: 2.4 * GO, processeur: 6.2 },
    { nom: "editeur-de-code", processus: 9, memoire: 1.3 * GO, processeur: 2.1 },
    { nom: "messagerie", processus: 5, memoire: 640 * MO, processeur: 0.8 },
    { nom: "Memory Compression", processus: 1, memoire: 410 * MO, processeur: 0 },
    { nom: "svchost", processus: 88, memoire: 380 * MO, processeur: 1.1 },
  ];
  const constats = lignesVitesse(scenario)
    .filter(([id]) => processus || (id !== "processeur" && id !== "activite"))
    .map(([id, verdict, valeur, phrase, geste]) => ({
      id,
      nom: NOMS[id],
      verdict,
      valeur,
      phrase,
      seuil: SEUILS[id],
      action:
        id === "redemarrage" && verdict === "a-regler"
          ? { libelle: "Ouvrir Windows Update", outil: "windows-update-accueil" }
          : ACTIONS[id],
      programmes:
        scenario === "vitesse-illisible" || !processus
          ? []
          : id === "memoire"
            ? programmes
            : id === "processeur"
              ? [...programmes].filter((p) => p.processeur >= 0.5).sort((a, b) => b.processeur - a.processeur)
              : [],
      jauge: scenario === "vitesse-illisible" ? null : (JAUGES[id] ?? null),
      geste: geste ? GESTES[geste] : null,
    }))
    .sort((a, b) => ORDRE.indexOf(a.verdict) - ORDRE.indexOf(b.verdict));
  return { constats, a_regler: constats.filter((c) => c.verdict === "a-regler").length, processus, date: maintenant() };
}

/** Dix démarrages de 38 à 61 s sur un mois, cinq arrêts, quatre ralentisseurs inventés. */
function dureeSimulee(): DureeDemarrage {
  const jour = 86_400;
  const t = maintenant();
  const durees = [44_200, 41_800, 61_300, 39_900, 47_500, 38_400, 52_100, 43_000, 45_600, 40_700];
  return {
    demarrages: durees.map((duree_ms, i) => ({ date: t - (i * 3 + 1) * jour, duree_ms, apres_session_ms: Math.round(duree_ms * 0.3) })),
    arrets: [9_100, 8_400, 14_200, 7_900, 8_800].map((duree_ms, i) => ({ date: t - (i * 6 + 2) * jour, duree_ms })),
    ralentisseurs: [
      { nom: "Service Exemple", genre: "service", retard_ms: 18_400, fois: 4, derniere: t - 4 * jour },
      { nom: "pilote-exemple.sys", genre: "pilote", retard_ms: 9_100, fois: 3, derniere: t - 7 * jour },
      { nom: "Lanceur Exemple", genre: "programme", retard_ms: 6_200, fois: 5, derniere: t - jour },
      { nom: "Carte Exemple", genre: "peripherique", retard_ms: 2_100, fois: 1, derniere: t - 13 * jour },
    ],
  };
}
