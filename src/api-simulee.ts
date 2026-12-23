// Faux cœur pour le mode « essai » (tests Playwright, essais dans un navigateur) : mesures du
// 3 décembre 2026, anonymisées. Rien ne touche au disque. Scénario choisi par `?scenario=` :
// normal, premier (aucune mesure enregistrée), programme (un programme bloque), arriere-plan (un
// programme sans fenêtre bloque, quitté avant « Vérifier à nouveau », spec 028),
// trop-gros (la corbeille est trop petite), refus (le cœur refuse d'agir), lien (le lanceur refuse),
// selecteur-annule (le sélecteur de dossiers est fermé), dossier-refuse (le dossier choisi est
// interdit en dossier de projets), rapide-ouverture (le scan rapide se lance à l'ouverture),
// docker-ouvert (Docker Desktop tourne : compactage bloqué, retrait possible), creux-refuse (WSL
// refuse le mode creux : compactage classique), rappel-refuse (la tâche du rappel est refusée),
// corbeille-deborde (corbeille presque pleine : ce lot en ferait sortir d'autres, spec 042),
// corbeille-illisible (taille de la corbeille illisible dans Dépôts git),
// doublons-vide (aucun doublon), apercu-lent (préparation de l'aperçu ralentie, spec 023). Ceux
// de l'entretien du PC : voir api-simulee-entretien.ts.
import type {
  Api,
  ApercuVue,
  BloquantVue,
  CompactageVue,
  CorbeilleLot,
  CorbeilleReglee,
  EmplacementMesure,
  EntreeJournal,
  EtatCorbeille,
  LigneMesure,
  MesureSauvee,
  RapportVue,
  RegleVue,
  ReglagesVue,
  EcarteVue,
  ErreurNettoyage,
} from "./types";
import { taille as enClair } from "./format";
import { disqueSimule, doublonsSimules } from "./api-simulee-disque";
import { entretienSimule } from "./api-simulee-entretien";
import { depotsSimules } from "./api-simulee-depots";
import { securiteSimulee } from "./api-simulee-securite";

const GO = 1024 ** 3;
const MO = 1024 ** 2;
const scenario = new URLSearchParams(location.search).get("scenario") ?? "normal";
const attendre = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** Aperçus dont un programme bloquant peut être fermé, et l'éditeur fictif une fois fermé. */
const fermables = new Set<number>();
/** Choix de chaque aperçu simulé, pour laisser de côté sans remesurer (spec 025). */
const choixDe = new Map<number, string[]>();
let editeurFerme = false;
/** `?scenario=arriere-plan` (spec 028) : un programme resté en arrière-plan, quitté avant le 1er « Vérifier à nouveau ». */
let verifications = 0;
const maintenant = () => Math.floor(Date.now() / 1000);

const reglages: ReglagesVue = {
  profil: String.raw`C:\Users\Utilisateur`,
  projets: [],
  exclus: [],
  dormant_jours: 90,
  delais: [30, 90, 182, 365],
  conversations_jours: 30,
  conservations: [7, 30, 90, 180, 0],
  scan_rapide_ouverture: scenario === "rapide-ouverture",
  rappel: false,
  corbeille: null,
  version: __VERSION__,
  ne_plus_proposer: [],
  // Spec 024 : `?scenario=maj-clean-question` pose la question du premier lancement ; `maj-clean`
  // trouve la 9.9.0 (installable) et `maj-clean-portable` la trouve depuis la version portable.
  verifier_maj_clean: scenario === "maj-clean-question" ? null : scenario.startsWith("maj-clean"),
  installe: scenario !== "maj-clean-portable",
};

const NOUVELLE_VERSION = {
  version: "9.9.0",
  actuelle: __VERSION__,
  notes:
    "- **Nouveauté d’exemple** : une phrase qui décrit ce qui change pour vous.\n- **Correction** : un défaut corrigé, dit simplement.",
};
/** Ce que rend le faux sélecteur de dossiers, à tour de rôle. */
const FAUX_DOSSIERS = {
  projets: [String.raw`D:\Projets`, String.raw`C:\Users\Utilisateur\code`],
  exclus: [String.raw`C:\Users\Utilisateur\Vidéos`, String.raw`D:\Sauvegardes`],
};

/** Tout ce que la fenêtre a demandé, pour que les tests vérifient qu'aucun chemin n'est envoyé. */
const appels: { commande: string; args: unknown }[] = [];
(window as unknown as { __appels: typeof appels }).__appels = appels;
const noter = (commande: string, args: unknown = null) => appels.push({ commande, args });

const r = (
  id: string,
  nom: string,
  famille: RegleVue["famille"],
  niveau: RegleVue["niveau"],
  consequence: string,
  lien_texte: string | null = null,
  compacter = false,
): RegleVue => ({
  id,
  nom,
  famille,
  niveau,
  explication: EXPLICATIONS[id] ?? null,
  consequence,
  lien_texte,
  compacter,
  projets: id === "node-modules" || id === "rust-target",
  sert_aux_projets: id.startsWith("playwright"),
});

/** Ce que c'est, en une phrase (spec 028) : repris du catalogue. */
const EXPLICATIONS: Record<string, string> = {
  "caches-applis": "Les applis de bureau construites sur Chromium (Electron, Tauri, WebView2) gardent comme un navigateur des copies de leurs pages et du code déjà compilé.",
  "cargo": "Copies des bibliothèques Rust (crates) que Cargo a téléchargées, gardées pour les compilations suivantes.",
  "claude-code-temp": "Fichiers de travail que Claude Code crée pendant ses sessions et ne retire pas toujours ensuite.",
  "google-drive": "Fichiers Google Drive gardés sur ce PC pour aller plus vite ou être disponibles hors connexion.",
  "huggingface": "Modèles d’IA téléchargés depuis Hugging Face par des bibliothèques Python ou des applis.",
  "node-modules": "Bibliothèques installées dans chaque projet JavaScript ; elles se réinstallent depuis le fichier package.json.",
  "npm": "Copies des paquets que npm a téléchargés, gardées pour les installations suivantes.",
  "npx": "Outils que npx a téléchargés pour les lancer une fois ; ils se retéléchargent au prochain usage.",
  "ollama": "Modèles d’IA téléchargés dans Ollama.",
  "pip": "Copies des paquets Python que pip a téléchargés, gardées pour les installations suivantes.",
  "playwright": "Navigateurs (Chromium, Firefox, WebKit) téléchargés par Playwright pour ses tests automatiques.",
  "pnpm": "Le magasin où pnpm range une seule copie de chaque paquet, partagée par tous les projets.",
  "rust-target": "Fichiers produits par la compilation d’un projet Rust ; le code source n’y est pas.",
  "steam": "Jeux installés par Steam.",
  "temp": "Fichiers que Windows et les applis créent pour un usage passager et oublient souvent de retirer.",
  "uv": "Copies des paquets Python que uv a téléchargés, gardées pour les installations suivantes.",
  "wsl": "Les disques virtuels des distributions Linux de WSL ; ils grossissent sans rendre la place libérée.",
  "docker": "Le disque virtuel où Docker Desktop range ses images, conteneurs et volumes ; il grossit sans rendre la place libérée.",
  "claude-conversations": "Historique de vos conversations avec Claude Code : il prend de la place et peut contenir des secrets collés (clés, mots de passe).",
  "codex-conversations": "Historique de vos conversations avec Codex : il prend de la place et peut contenir des secrets collés (clés, mots de passe).",
  "installateurs-telechargements": "Programmes d’installation laissés dans Téléchargements après l’installation.",
  "playwright-anciennes": "Révisions plus anciennes des navigateurs de Playwright, gardées à côté de la plus récente.",
  "wsl-distributions": "Chaque distribution Linux de WSL, avec la place de son disque et la date de sa dernière utilisation.",
  "windows-old": "Copie de l’ancienne version de Windows, gardée après une mise à niveau pour pouvoir revenir en arrière ; Windows la retire seul au bout de quelques jours.",
};

const REGLES: RegleVue[] = [
  r("caches-applis", "Caches des applis (Electron et Chromium)", "nav", "se-recree", "Chaque appli recrée ses caches à sa prochaine ouverture, un peu plus lente. Ses conversations, réglages et sessions ne sont jamais touchés."),
  r("cargo", "Registre Cargo", "dev", "se-recree", "Cargo retélécharge les paquets à la prochaine compilation."),
  r("claude-code-temp", "Claude Code : fichiers temporaires", "ia", "a-verifier", "Sorties de tâches des sessions passées ; celles d’une session ouverte sont sautées."),
  r("google-drive", "Google Drive : cache", "sync", "information", "Clean n’y touche jamais : un fichier pas encore envoyé serait perdu. Réduisez le cache dans les préférences de Google Drive."),
  r("huggingface", "Modèles Hugging Face", "ia", "a-verifier", "Un modèle retiré se retélécharge à sa prochaine utilisation."),
  r("node-modules", "Dépendances des projets JavaScript (node_modules)", "dev", "se-recree", "Le projet ne se lance plus avant « npm install » (ou pnpm, yarn, bun)."),
  r("npm", "Cache npm", "dev", "se-recree", "npm retélécharge les paquets à la prochaine installation."),
  r("npx", "Outils lancés par npx", "dev", "a-verifier", "Les outils lancés par npx se retéléchargent à leur prochain lancement ; ceux qui tournent doivent être fermés d’abord."),
  r("ollama", "Modèles Ollama", "ia", "a-verifier", "Chaque modèle retiré se retélécharge avec « ollama pull ». Les couches partagées par plusieurs modèles restent en place."),
  r("pip", "Cache pip", "dev", "se-recree", "pip retélécharge les paquets à la prochaine installation."),
  r("playwright", "Navigateurs de Playwright", "dev", "a-verifier", "Les tests Playwright ne se lancent plus avant « npx playwright install »."),
  r("pnpm", "Magasin pnpm", "dev", "se-recree", "pnpm retélécharge les paquets à la prochaine installation."),
  r("rust-target", "Dossiers de build Rust (target)", "dev", "se-recree", "La prochaine compilation du projet repart de zéro et prend plus de temps."),
  r("steam", "Jeux Steam", "jeux", "information", "Un jeu se désinstalle avec Steam, qui libère aussi ses fichiers ailleurs. Ses sauvegardes dans le nuage restent.", "Désinstaller avec Steam"),
  r("temp", "Fichiers temporaires", "systeme", "se-recree", "Les fichiers en cours d’utilisation sont laissés en place ; le reste n’est plus utile."),
  r("uv", "Cache uv", "dev", "se-recree", "Le prochain uv sync retéléchargera les paquets."),
  r("wsl", "WSL : disques virtuels", "dev", "a-verifier", "Ils grossissent sans jamais rétrécir seuls : supprimer des fichiers dans Linux ne rend rien à Windows. Compacter rend l’espace libre sans retirer aucune donnée, mais arrête WSL le temps de l’opération.", null, true),
  r("claude-conversations", "Claude Code : conversations anciennes", "ia", "a-verifier", "Une conversation retirée ne peut plus être reprise (/resume). Le réglage cleanupPeriodDays de ~/.claude/settings.json fait ce ménage de lui-même."),
  r("codex-conversations", "Codex : conversations anciennes", "ia", "a-verifier", "Une conversation retirée ne peut plus être reprise (codex resume)."),
  r("installateurs-telechargements", "Installateurs téléchargés il y a plus de 90 jours", "systeme", "a-verifier", "Il faudra retélécharger l’installateur pour réinstaller ce programme."),
  r("playwright-anciennes", "Playwright : anciennes versions des navigateurs", "dev", "a-verifier", "Un projet resté sur une ancienne version de Playwright retéléchargera son navigateur au prochain « npx playwright install »."),
  r("wsl-distributions", "WSL : distributions installées", "dev", "information", "Retirer une distribution est définitif : tout ce qui est dedans est perdu, sauf l’export. Clean ne le fait jamais ; les commandes sont à lancer vous-même dans PowerShell."),
  r("windows-old", "Ancienne version de Windows (Windows.old)", "systeme", "information", "Sans elle, plus de retour à la version précédente. Windows la retire lui-même : Paramètres, Stockage, Fichiers temporaires.", "Ouvrir Stockage"),
  r("docker", "Docker Desktop : disque virtuel", "dev", "a-verifier", "Il grossit sans jamais rétrécir seul. Compacter rend l’espace libre sans rien retirer (Docker Desktop doit être quitté) ; retirer les données inutilisées (images sans nom, conteneurs arrêtés, cache de construction) est définitif, et les volumes n’en font jamais partie.", null, true),
];

const DOCKER_OUVERT = scenario === "docker-ouvert";
let vidagePartielFait = false;
const ID_WSL = "wsl:{0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9}";

/** Un emplacement du faux PC : `jours` depuis la dernière modification. */
interface Faux {
  chemin: string;
  taille: number;
  fichiers: number;
  jours: number;
  libelle?: string;
  information?: boolean;
  projet?: number;
  partie?: number;
  lien?: boolean;
  virtuel?: { id: string; utilise: number | null; en_cours: boolean };
  /** Dernière utilisation, en jours (distribution WSL, spec 035). */
  utilise?: number;
  commandes?: string[];
}

const U = String.raw`C:\Users\Utilisateur`;
const L = String.raw`${U}\AppData\Local`;
const il_y_a = (jours: number) => maintenant() - jours * 86400;
/** Une entrée « du jour » : jamais avant minuit local, chaque `rang` dans sa propre minute (les groupes ne se mélangent pas). */
const aujourdhui = (jours: number, rang: number) => Math.max(il_y_a(jours), Math.floor(new Date().setHours(0, 0, 0, 0) / 1000) + 60 + rang * 120);
const un = (chemin: string, taille: number, fichiers: number, jours: number): Faux[] => [{ chemin, taille, fichiers, jours }];

let donnees: Record<string, Faux[]> = {
  "rust-target": [
    { chemin: String.raw`${U}\www\projet-rust\target`, libelle: "projet-rust", taille: 61.4 * GO, fichiers: 70_311, jours: 0, projet: 2 },
    { chemin: String.raw`${U}\www\projet-b\target`, libelle: "projet-b", taille: 30 * GO, fichiers: 32_211, jours: 150, projet: 151 },
  ],
  huggingface: un(String.raw`${U}\.cache\huggingface\hub`, 39.1 * GO, 61, 1),
  "claude-code-temp": un(String.raw`${L}\Temp\claude`, 31.6 * GO, 223_231, 0),
  uv: un(String.raw`${L}\uv\cache`, 22.9 * GO, 169_815, 2),
  temp: un(String.raw`${L}\Temp`, 11.4 * GO, 36_547, 0),
  ollama: [
    { chemin: String.raw`${U}\.ollama\models\manifests\registry.ollama.ai\library\modele-a\latest`, libelle: "Modèle A", taille: 4.7 * GO, fichiers: 4, jours: 12 },
    { chemin: String.raw`${U}\.ollama\models\manifests\registry.ollama.ai\library\modele-b\latest`, libelle: "Modèle B", taille: 2 * GO, fichiers: 3, jours: 90 },
    { chemin: String.raw`${U}\.ollama\models\blobs`, libelle: "Couches partagées", taille: 1.1 * GO, fichiers: 2, jours: 90, information: true },
  ],
  playwright: [{ chemin: String.raw`${L}\ms-playwright\chromium-1255`, libelle: "chromium-1255", taille: 3.1 * GO, fichiers: 3_136, jours: 20 }],
  "playwright-anciennes": [{ chemin: String.raw`${L}\ms-playwright\chromium-1200`, libelle: "chromium-1200", taille: 2.9 * GO, fichiers: 3_101, jours: 120 }],
  "claude-conversations": [
    { chemin: String.raw`${U}\.claude\projects\C--www-site\conversation-a.jsonl`, libelle: "conversation-a.jsonl", taille: 41 * MO, fichiers: 1, jours: 64 },
    { chemin: String.raw`${U}\.claude\projects\C--www-projet-b\conversation-b.jsonl`, libelle: "conversation-b.jsonl", taille: 12 * MO, fichiers: 1, jours: 38 },
  ],
  "codex-conversations": [{ chemin: String.raw`${U}\.codex\sessions\2026\09\14\rollout-a.jsonl`, libelle: "rollout-a.jsonl", taille: 8 * MO, fichiers: 1, jours: 85 }],
  "installateurs-telechargements": [{ chemin: String.raw`${U}\Downloads\Outil-setup.exe`, libelle: "Outil-setup.exe", taille: 182 * MO, fichiers: 1, jours: 210 }],
  "wsl-distributions": [
    {
      chemin: String.raw`${L}\wsl\Debian\ext4.vhdx`,
      libelle: "Debian (WSL\u00a02)",
      taille: 2.4 * GO,
      fichiers: 1,
      jours: 160,
      utilise: 160,
      commandes: [String.raw`wsl --export Debian "$env:USERPROFILE\Desktop\Debian.tar"`, "wsl --unregister Debian"],
    },
  ],
  "windows-old": [],
  "node-modules": [
    { chemin: String.raw`${U}\www\site\node_modules`, libelle: "site", taille: 1.8 * GO, fichiers: 98_320, jours: 40, projet: 12 },
    { chemin: String.raw`${U}\www\projet-c\node_modules`, libelle: "projet-c", taille: 1.2 * GO, fichiers: 59_523, jours: 200, projet: 210 },
  ],
  npx: un(String.raw`${L}\npm-cache\_npx`, 2.7 * GO, 346_151, 1),
  "caches-applis": [
    { chemin: String.raw`${U}\AppData\Roaming\Claude\Cache`, libelle: "Claude", taille: 0.9 * GO, fichiers: 3_210, jours: 0 },
    { chemin: String.raw`${U}\AppData\Roaming\Claude\Code Cache`, libelle: "Claude", taille: 0.3 * GO, fichiers: 1_000, jours: 0 },
    { chemin: String.raw`${U}\AppData\Roaming\discord\Cache`, libelle: "Discord", taille: 820 * MO, fichiers: 2_904, jours: 3 },
    { chemin: String.raw`${U}\AppData\Roaming\Slack\Cache`, libelle: "Slack", taille: 410 * MO, fichiers: 1_377, jours: 9 },
  ],
  npm: un(String.raw`${L}\npm-cache`, 926 * MO, 2_980, 5),
  cargo: un(String.raw`${U}\.cargo\registry`, 895 * MO, 40_084, 10),
  pip: un(String.raw`${L}\pip\cache`, 195 * MO, 287, 400),
  pnpm: [],
  steam: [
    { chemin: String.raw`D:\SteamLibrary\steamapps\common\Jeu de course`, libelle: "Jeu de course", taille: 48.2 * GO, fichiers: 1_204, jours: 300, partie: 300, lien: true },
    { chemin: String.raw`D:\SteamLibrary\steamapps\common\Jeu de stratégie`, libelle: "Jeu de stratégie", taille: 12.5 * GO, fichiers: 3_880, jours: 20, partie: 20, lien: true },
  ],
  "google-drive": un(String.raw`${L}\Google\DriveFS`, 91.3 * GO, 12_400, 0),
  wsl: [
    {
      chemin: String.raw`${L}\Packages\CanonicalGroupLimited.Ubuntu_79rhkp1fndgsc\LocalState\ext4.vhdx`,
      libelle: "Ubuntu",
      taille: 11.2 * GO,
      fichiers: 1,
      jours: 1,
      virtuel: { id: ID_WSL, utilise: 4.1 * GO, en_cours: true },
    },
  ],
  docker: [
    {
      chemin: String.raw`${L}\Docker\wsl\disk\docker_data.vhdx`,
      libelle: "Docker Desktop",
      taille: 10.8 * GO,
      fichiers: 1,
      jours: 2,
      virtuel: { id: "docker", utilise: DOCKER_OUVERT ? 6.2 * GO : null, en_cours: DOCKER_OUVERT },
    },
  ],
};
/** Disques compactés depuis leur dernière écriture : « jamais deux fois de suite ». */
const compactes = new Set<string>();

/** Même rôle que la clé du cœur : opaque, stable, jamais un chemin. */
function cle(chemin: string): string {
  let h = 0x811c9dc5;
  for (const c of chemin.toLowerCase()) h = Math.imul(h ^ c.charCodeAt(0), 0x01000193) >>> 0;
  return h.toString(16).padStart(8, "0");
}

function emplacement(f: Faux): EmplacementMesure {
  return {
    cle: cle(f.chemin),
    chemin: f.chemin,
    libelle: f.libelle ?? null,
    taille: Math.floor(f.taille),
    fichiers: f.fichiers,
    modifie: il_y_a(f.jours),
    information: !!f.information,
    projet_modifie: f.projet !== undefined ? il_y_a(f.projet) : null,
    dormant: f.projet !== undefined && f.projet > reglages.dormant_jours,
    date: f.partie !== undefined ? il_y_a(f.partie) : null,
    lien: !!f.lien,
    virtuel: f.virtuel ? { ...f.virtuel, utilise: f.virtuel.utilise === null ? null : Math.floor(f.virtuel.utilise) } : null,
    utilise_le: f.utilise !== undefined ? il_y_a(f.utilise) : null,
    commandes: f.commandes ?? [],
  };
}

function ligne(id: string): LigneMesure {
  const liste = (donnees[id] ?? []).map(emplacement).sort((a, b) => b.taille - a.taille);
  return {
    id,
    taille: liste.reduce((s, e) => s + e.taille, 0),
    fichiers: liste.reduce((s, e) => s + e.fichiers, 0),
    modifie: liste.length ? Math.max(...liste.map((e) => e.modifie ?? 0)) : null,
    emplacements: liste,
  };
}

let derniere: MesureSauvee | null =
  scenario === "premier"
    ? null
    : {
        horodatage: il_y_a(3),
        duree_ms: 4600,
        lignes: REGLES.map((x) => {
          const l = ligne(x.id);
          return { ...l, taille: Math.floor(l.taille * 0.97) };
        }),
      };

const corbeille: EtatCorbeille = {
  volume: "C:\\",
  max: scenario === "trop-gros" ? 1 * GO : 48.2 * GO,
  occupee: scenario === "vidage-lent" || scenario === "vidage-partiel" ? 2.4 * GO : scenario === "corbeille-deborde" ? 47.9 * GO : 0,
  desactivee: false,
  max_par_defaut: true,
};
const TOTAL_DISQUE = 924 * GO;

/** Comme le cœur (corbeille.rs : verifier_taille_max). */
function refusTaille(go: number): string | null {
  if (![48, 100, 250].includes(go)) return `${go} Go n’est pas une taille proposée`;
  if (go * GO > (TOTAL_DISQUE / 100) * 30) return `${go} Go dépasserait 30 % du disque`;
  if (go * GO < corbeille.occupee) return `la corbeille contient déjà plus de ${go} Go`;
  return null;
}
/** Comme le cœur (corbeille.rs : prevoir) : un lot qui tient, mais fait sortir les plus anciens éléments. */
function lotCorbeille(lot: number): CorbeilleLot {
  const deborde = corbeille.occupee + lot - corbeille.max;
  const alerte =
    lot <= corbeille.max && deborde > 0
      ? `La corbeille de C: va déborder : pour garder ce lot, Windows supprimera définitivement ses éléments les plus anciens (environ ${enClair(deborde)}). Videz-la ou agrandissez-la d’abord, ou cochez moins à la fois.`
      : null;
  return { ...corbeille, lot, alerte };
}
const tailleSuffisante = (besoin: number) => [48, 100, 250].find((go) => go * GO >= besoin && !refusTaille(go)) ?? null;
function corbeilleReglee(): CorbeilleReglee {
  return {
    volume: corbeille.volume,
    max: corbeille.max,
    occupee: corbeille.occupee,
    par_defaut: corbeille.max_par_defaut,
    desactivee: false,
    total: TOTAL_DISQUE,
    choix: [48, 100, 250].map((go) => ({ go, refus: refusTaille(go) })),
  };
}
// `?scenario=journal-rempli` : un mois d'usage, pour les colonnes du journal (spec 017).
const journal: EntreeJournal[] =
  scenario === "journal-rempli"
    ? [
        { horodatage: il_y_a(24), regle: "npm", nom: "Cache npm", action: "corbeille", detail: null, deplace: 2.1e9, saute: 0, libere: 0 },
        { horodatage: il_y_a(17), regle: "pip", nom: "Cache de pip", action: "corbeille", detail: null, deplace: 1.4e9, saute: 0, libere: 0 },
        { horodatage: il_y_a(9), regle: "wsl", nom: "Disque de WSL : Ubuntu", action: "compacte", detail: null, deplace: 0, saute: 0, libere: 6.3e9 },
        { horodatage: il_y_a(3), regle: "temp", nom: "Fichiers temporaires", action: "corbeille", detail: null, deplace: 0.8e9, saute: 1.2e8, libere: 0 },
        { horodatage: il_y_a(1), regle: "huggingface", nom: "Modèles Hugging Face", action: "corbeille", detail: null, deplace: 12.4e9, saute: 0, libere: 0 },
        // Spec 027 : un long détail reste sous le nom, le résultat tient sur une ligne.
        { horodatage: aujourdhui(0.5, 0), regle: "majs", nom: "Appli d’exemple", action: "mis-a-jour", detail: "2.7.3.0 → 3.0.5 : échec, droits administrateur requis : mettez-la à jour depuis le Microsoft Store ou le site de l’éditeur, puis relancez la recherche.", deplace: 0, saute: 0, libere: 0 },
        { horodatage: aujourdhui(0.4, 1), regle: "programmes", nom: "Outil B", action: "desinstalle", detail: "Assistant de l’éditeur terminé.", deplace: 0, saute: 0, libere: 0 },
        // Spec 030 : un nettoyage de 15 règles dans la même minute, puis une file de 6 mises à jour dont 1 échec.
        ...nettoyageSimule(il_y_a(2)),
        ...fileSimulee(aujourdhui(0.2, 2)),
      ]
    : [];

/** Quinze règles mises à la corbeille dans la même minute (spec 030). */
function nettoyageSimule(t: number): EntreeJournal[] {
  const debut = Math.floor(t / 60) * 60;
  const noms = ["Cache npm", "Cache de pip", "Cache de Yarn", "Cache de pnpm", "Cache de Cargo", "Cache de Gradle", "Cache de NuGet", "Cache de Go", "Fichiers temporaires", "Miniatures", "Rapports d’erreurs", "Caches des navigateurs", "Caches des applis", "Caches des shaders", "Journaux de Windows"];
  return noms.map((nom, i) => ({ horodatage: debut + 2 + i * 3, regle: `r${i}`, nom, action: "corbeille" as const, detail: null, deplace: (i + 1) * 1.1e8, saute: i === 8 ? 4.2e7 : 0, libere: 0 }));
}

/** Six mises à jour dans la même minute, dont une en échec (spec 030). */
function fileSimulee(t: number): EntreeJournal[] {
  const debut = Math.floor(t / 60) * 60;
  const noms = ["Navigateur Exemple", "Lecteur Exemple", "Éditeur Exemple", "Outil Exemple", "Suite Exemple", "Utilitaire Exemple"];
  return noms.map((nom, i) => ({
    horodatage: debut + 5 + i * 8,
    regle: "majs",
    nom,
    action: "mis-a-jour" as const,
    detail: i === 3 ? "1.2 → 1.3 : échec, le programme était ouvert." : `${i + 1}.0 → ${i + 1}.1`,
    deplace: 0,
    saute: 0,
    libere: 0,
  }));
}
const apercus = new Map<number, [string, string[]][]>();
/** Les exécutions demandées, pour les scénarios de la spec 031. */
let executions = 0;
let prochain = 1;
const jetons = new Set<number>();
const apercusVirtuels = new Map<number, string>();

/** « regle » ou « regle/cle » → la règle et les clés choisies, comme le cœur (service.rs : choisir). */
function choisir(choix: string[]): [RegleVue, EmplacementMesure[]][] {
  const retenus: [RegleVue, EmplacementMesure[]][] = [];
  for (const texte of choix) {
    const [id, c] = texte.split("/");
    const regle = REGLES.find((x) => x.id === id);
    if (!regle) throw `Règle inconnue : ${id}.`;
    if (regle.niveau === "information") throw `${regle.nom} est en information seulement : Clean n’y touche pas.`;
    if (regle.compacter) throw `${regle.nom} ne passe jamais par la corbeille : il se compacte, par son bouton « Compacter… ».`;
    const tous = ligne(id).emplacements;
    // Une règle entière laisse les projets en cours (spec 042).
    let choisis = tous.filter((e) => !e.information && (e.projet_modifie === null || e.dormant));
    if (c !== undefined) {
      const e = tous.find((x) => x.cle === c);
      if (!e) throw `${regle.nom} : cet emplacement n’existe plus. Relancez l’analyse.`;
      if (e.information) throw `${regle.nom} : cet emplacement est montré seulement.`;
      choisis = [e];
    }
    const deja = retenus.find(([x]) => x.id === id);
    if (deja) deja[1].push(...choisis.filter((e) => !deja[1].some((x) => x.cle === e.cle)));
    else retenus.push([regle, choisis]);
  }
  return retenus;
}

const entretien = entretienSimule({
  scenario,
  noter,
  journal,
  reglages,
  corbeille,
  nouvelApercu: (choix) => {
    const id = prochain++;
    apercus.set(id, choix);
    return id;
  },
  derniereMesure: () => {
    if (!derniere) return null;
    // Comme vue_rappel::recuperable et se_recree côté Rust.
    const somme = (garder: (niveau: string) => boolean) =>
      derniere!.lignes
        .filter((l) => REGLES.some((x) => x.id === l.id && garder(x.niveau) && !x.compacter))
        .flatMap((l) => l.emplacements)
        .filter((e) => !e.information && !e.virtuel)
        .reduce((s, e) => s + e.taille, 0);
    return {
      horodatage: derniere.horodatage,
      recuperable: somme((n) => n !== "information"),
      se_recree: somme((n) => n === "se-recree"),
    };
  },
});
const { restes: restesSimules, ...entretienApi } = entretien;
const { resume: resumeDepots, ...depotsApi } = depotsSimules({ scenario, noter, journal, corbeille });
const { resume: resumeSecurite, ...securiteApi } = securiteSimulee({ scenario, noter });

/** L’aperçu simulé de ces choix, une fois « mesuré » ; `laisser` laisse de côté ce qui est retenu. */
function construireApercu(choix: string[], laisser: boolean): ApercuVue {
  const retenus = choisir(choix);
  // `?scenario=programme` : node.exe utilise un dossier de npx (sans fenêtre) et un éditeur
  // de code fictif tient la règle de son cache (avec fenêtre, fermable).
  const bloque = scenario === "programme";
  const editeurOuvert = bloque && !editeurFerme;
  const groupes = retenus.flatMap(([regle, liste]) =>
    liste.map((e) => {
      const nom = e.libelle ? `${regle.nom} : ${e.libelle}` : regle.nom;
      if (laisser && editeurOuvert && regle.id === "npm") {
        return { regle: regle.id, nom, emplacement: e.chemin, elements: [], laisses: [], taille: 0, refus: "laissé de côté : Editeur.exe est ouvert" };
      }
      const elements = [
        { chemin: `${e.chemin}\\_cacache`, taille: Math.floor(e.taille * 0.8), fichiers: Math.floor(e.fichiers * 0.8), dossier: true },
        { chemin: `${e.chemin}\\journal.log`, taille: e.taille - Math.floor(e.taille * 0.8), fichiers: 1, dossier: false },
      ];
      const laisses = regle.id === "temp" ? [{ chemin: `${e.chemin}\\claude`, raison: "exclu par la règle" }] : [];
      if (laisser && bloque && regle.id === "npx") {
        const [utilise] = elements.splice(0, 1);
        laisses.push({ chemin: utilise.chemin, raison: "utilisé par node.exe" });
      }
      return { regle: regle.id, nom, emplacement: e.chemin, elements, laisses, taille: elements.reduce((s, x) => s + x.taille, 0), refus: null };
    }),
  );
  const taille = groupes.reduce((s, g) => s + g.taille, 0);
  const bloquants: BloquantVue[] = [];
  if (bloque && !laisser) {
    const npx = groupes.find((g) => g.regle === "npx");
    if (npx) bloquants.push({ nom: "node.exe", exemplaires: 18, regles: [npx.nom], elements: 1, taille: npx.elements[0]?.taille ?? 0, fermable: false });
    const npm = groupes.filter((g) => g.regle === "npm");
    if (editeurOuvert && npm.length) {
      bloquants.push({ nom: "Editeur.exe", exemplaires: 1, regles: [npm[0].nom], elements: npm.reduce((s, g) => s + g.elements.length, 0), taille: npm.reduce((s, g) => s + g.taille, 0), fermable: true });
    }
    if (!bloquants.length) bloquants.push({ nom: "node.exe", exemplaires: 18, regles: [], elements: 1, taille: 0, fermable: false });
  }
  if (scenario === "arriere-plan" && !laisser && verifications === 0 && groupes.some((g) => g.regle === "npm")) {
    const npm = groupes.filter((g) => g.regle === "npm");
    bloquants.push({ nom: "Navigateur.exe", exemplaires: 6, regles: [npm[0].nom], elements: 0, taille: 0, fermable: false });
  }
  const programmes = bloquants.map((b) => (b.exemplaires > 1 ? `${b.nom} (${b.exemplaires} fois)` : b.nom));
  const blocages: string[] = [];
  if (programmes.length) blocages.push(`Fermez d’abord : ${programmes.join(", ")}.`);
  if (taille > corbeille.max) blocages.push("Tout ne tient pas dans la corbeille : 1,0 Go au plus. Agrandissez-la ou cochez moins à la fois.");
  const id = prochain++;
  apercus.set(id, retenus.map(([regle, liste]) => [regle.id, liste.map((e) => e.cle)]));
  const vue: ApercuVue = {
    id,
    ecartes: [],
    groupes,
    taille,
    fichiers: groupes.reduce((s, g) => s + g.elements.reduce((t, e) => t + e.fichiers, 0), 0),
    elements: groupes.reduce((s, g) => s + g.elements.length, 0),
    programmes,
    corbeilles: [lotCorbeille(taille)],
    agrandir: taille + corbeille.occupee > corbeille.max ? tailleSuffisante(taille + corbeille.occupee) : null,
    blocages,
    bloquants,
    laisser,
  };
  if (bloquants.some((b) => b.fermable)) fermables.add(id);
  if (!laisser) choixDe.set(id, choix);
  return vue;
}

export const api: Api = {
  ...entretienApi,
  ...depotsApi,
  ...securiteApi,
  async bilan() {
    return { ...(await entretienApi.bilan()), depots: resumeDepots(), securite: resumeSecurite() };
  },
  async catalogue() {
    noter("catalogue");
    return REGLES;
  },
  async derniereMesure() {
    noter("derniere_mesure");
    return derniere;
  },
  async mesurer(surLigne) {
    noter("mesurer");
    const ordre = [...REGLES].sort((a, b) => ligne(a.id).fichiers - ligne(b.id).fichiers);
    for (const x of ordre) {
      await attendre(50);
      surLigne(ligne(x.id));
    }
    derniere = { horodatage: maintenant(), duree_ms: 4400, lignes: REGLES.map((x) => ligne(x.id)) };
    return derniere;
  },
  async espace() {
    noter("espace");
    return { volume: "C:\\", libre: 180.3 * GO, total: 924 * GO };
  },
  async etatCorbeille() {
    noter("etat_corbeille");
    return { ...corbeille };
  },
  async preparer(choixDemandes, laisser = false, surAvancee = () => {}) {
    noter("preparer", { regles: choixDemandes, laisser });
    // `?scenario=emplacement-disparu` (spec 031) : le dernier choix a disparu depuis l'analyse.
    let choix = choixDemandes;
    const ecartes: EcarteVue[] = [];
    if (scenario === "emplacement-disparu" && choix.length > 1) {
      const dernier = choix[choix.length - 1];
      choix = choix.slice(0, -1);
      const regle = REGLES.find((x) => x.id === dernier.split("/")[0]);
      ecartes.push({ regle: regle?.id ?? dernier, nom: regle?.nom ?? dernier, cle: dernier.split("/")[1] ?? null, raison: "Cet emplacement n’existe plus depuis l’analyse : relancez-la." });
    }
    const retenus = choisir(choix);
    // Progression : pondérée par les fichiers de chaque emplacement (spec 023).
    const taches = retenus.flatMap(([regle, liste]) => liste.map((e) => ({ nom: regle.nom, poids: Math.max(1, e.fichiers) })));
    const total = taches.reduce((s, t) => s + t.poids, 0);
    const lent = scenario === "apercu-lent";
    let fait = 0;
    for (const t of taches) {
      for (const part of [0, 0.5]) {
        surAvancee({ fait: fait + Math.floor(t.poids * part), total, fichiers: fait + Math.floor(t.poids * part), nom: t.nom });
        await attendre(lent ? 700 : 25);
      }
      fait += t.poids;
    }
    surAvancee({ fait: total, total, fichiers: total, nom: "" });
    return { ...construireApercu(choix, laisser), ecartes };
  },
  async reverifier(id) {
    noter("reverifier_apercu", { id });
    const choix = choixDe.get(id);
    if (!choix) throw "Cet aperçu n’existe pas ou a déjà servi. Revoyez l’aperçu.";
    choixDe.delete(id);
    apercus.delete(id);
    fermables.delete(id);
    await attendre(80);
    verifications++;
    return construireApercu(choix, false);
  },
  async laisserDeCote(id) {
    noter("laisser_de_cote", { id });
    const choix = choixDe.get(id);
    if (!choix) throw "Cet aperçu n’existe pas ou a déjà servi. Revoyez l’aperçu.";
    choixDe.delete(id);
    apercus.delete(id);
    fermables.delete(id);
    // Sans remesurer (spec 025) : seulement un court délai.
    await attendre(80);
    return construireApercu(choix, true);
  },
  async fermerBloquants(id) {
    noter("fermer_bloquants", { id });
    const avait = fermables.has(id);
    apercus.delete(id);
    fermables.delete(id);
    if (!avait) throw "Aucun programme ne bloquait cet aperçu.";
    await attendre(scenario === "apercu-lent" ? 2500 : 400);
    editeurFerme = true;
    journal.push({ horodatage: maintenant(), regle: "apercu", nom: "Programmes qui bloquaient", action: "fermeture", detail: "Fermés à votre demande : Editeur.exe", deplace: 0, saute: 0, libere: 0 });
    return { demandes: ["Editeur.exe"], fermes: ["Editeur.exe"], restes: [], refuses: ["node.exe"] };
  },
  async executer(id, surAvancement) {
    noter("executer", { id });
    const choix = apercus.get(id);
    apercus.delete(id);
    if (!choix) throw "Cet aperçu n’existe pas ou a déjà servi. Revoyez l’aperçu.";
    if (scenario === "refus") throw "Rien n’a été déplacé : fermez d’abord node.exe.";
    // Spec 031 : la première exécution échoue, la fenêtre relance d'elle-même.
    executions++;
    if (scenario === "apercu-expire" && executions === 1) {
      throw { genre: "expire", message: "Cet aperçu a plus de dix minutes. Revoyez l’aperçu.", cle: null } satisfies ErreurNettoyage;
    }
    if (scenario === "erreur-element" && executions === 1 && choix.length > 1) {
      const [regleId] = choix[choix.length - 1];
      const nom = REGLES.find((x) => x.id === regleId)?.nom ?? regleId;
      throw { genre: "general", message: `Erreur inattendue sur ${nom}.`, cle: regleId } satisfies ErreurNettoyage;
    }
    const rapport: RapportVue = { deplace: 0, deplaces: 0, saute: 0, sautes: [], definitifs: [], erreurs: [], disparus: 0, mis_de_cote: [] };
    for (const [i, [regleId, cles]] of choix.entries()) {
      // `?scenario=programme-rouvert` : l'éditeur s'est rouvert, le premier élément reste.
      if (scenario === "programme-rouvert" && i === 0) {
        const regle = REGLES.find((x) => x.id === regleId);
        rapport.mis_de_cote.push({ nom: regle?.nom ?? regleId, chemin: "", raison: "Editeur.exe s’est rouvert depuis l’aperçu" });
        continue;
      }
      if (regleId.startsWith("restes:")) {
        surAvancement({ fait: i, total: choix.length, nom: "Fichiers laissés" });
        await attendre(120);
        const deplace = restesSimules(regleId.slice("restes:".length), cles);
        rapport.deplace += deplace;
        rapport.deplaces += cles.length;
        corbeille.occupee += deplace;
        continue;
      }
      if (regleId === "doublons") {
        surAvancement({ fait: i, total: choix.length, nom: "Doublons" });
        await attendre(120);
        let deplace = 0;
        for (const c of cles) {
          const { copie } = doublonsSimules.copie(c);
          doublonsSimules.retirer(copie);
          deplace += copie.taille;
        }
        rapport.deplace += deplace;
        rapport.deplaces += cles.length;
        corbeille.occupee += deplace;
        journal.push({ horodatage: maintenant(), regle: "doublons", nom: "Doublons", action: "corbeille", deplace, saute: 0, libere: 0 });
        continue;
      }
      const regle = REGLES.find((x) => x.id === regleId) as RegleVue;
      surAvancement({ fait: i, total: choix.length, nom: regle.nom });
      await attendre(120);
      let deplace = 0;
      let saute = 0;
      donnees = {
        ...donnees,
        [regleId]: (donnees[regleId] ?? []).map((f) => {
          if (!cles.includes(cle(f.chemin))) return f;
          const reste = regleId === "temp" ? 312 * MO : 0;
          deplace += f.taille - reste;
          saute += reste;
          return { ...f, taille: reste, fichiers: reste ? 3 : 0, jours: 0 };
        }),
      };
      rapport.deplace += deplace;
      rapport.deplaces += 2 * cles.length;
      if (saute) {
        rapport.saute += saute;
        // Spec 025 : deux fichiers ouverts (regroupés), un fichier déjà parti (compté à part).
        rapport.sautes.push(
          { chemin: String.raw`${L}\Temp\verrou.tmp`, taille: saute - 2 * MO, raison: "fichier en cours d’utilisation" },
          { chemin: String.raw`${L}\Temp\miniatures.db`, taille: 2 * MO, raison: "fichier en cours d’utilisation" },
        );
        rapport.disparus += 1;
      }
      journal.push({ horodatage: maintenant(), regle: regleId, nom: regle.nom, action: "corbeille", deplace, saute, libere: 0 });
      corbeille.occupee += deplace;
    }
    surAvancement({ fait: choix.length, total: choix.length, nom: "" });
    return rapport;
  },
  async journal() {
    noter("journal");
    return [...journal].reverse();
  },
  async demanderVidage() {
    noter("demander_vidage");
    const jeton = prochain++;
    jetons.add(jeton);
    return { jeton, volume: "C:\\", taille: corbeille.occupee };
  },
  async viderCorbeille(jeton, surAvancee = () => {}) {
    noter("vider_corbeille", { jeton });
    if (!jetons.delete(jeton)) throw "Confirmation absente ou déjà utilisée : rien n’a été vidé.";
    const avant = corbeille.occupee;
    // Progression simulée (spec 025) : plus lente avec `?scenario=vidage-lent`.
    const pas = scenario === "vidage-lent" ? 10 : 3;
    for (let i = 0; i <= pas; i++) {
      surAvancee({ fait: Math.floor((avant * i) / pas), total: avant });
      await attendre(scenario === "vidage-lent" ? 600 : 40);
    }
    // Spec 040 : un élément ouvert reste, le reste est vidé, une seule fois.
    if (scenario === "vidage-partiel" && !vidagePartielFait) {
      vidagePartielFait = true;
      corbeille.occupee = 52_428_800;
      throw "Corbeille vidée en partie : 1,2 Go libérés. 1 élément reste encore dans la corbeille, sans doute ouvert par un programme (accès refusé). Le reste est vidé.";
    }
    corbeille.occupee = 0;
    return avant;
  },
  async ouvrirCorbeille() {
    noter("ouvrir_corbeille");
  },
  async ouvrirEmplacement(regle, c) {
    noter("ouvrir_emplacement", { regle, cle: c });
  },
  async ouvrirLien(regle, c) {
    noter("ouvrir_lien", { regle, cle: c });
    if (scenario === "lien") throw "Steam ne s’est pas ouvert.";
  },
  async volumes() {
    noter("volumes");
    return disqueSimule.volumes();
  },
  async scannerDisque(volume, surAvancee) {
    noter("scanner_disque", { volume });
    return disqueSimule.scanner(volume, surAvancee);
  },
  async scanRapide(volume, surAvancee) {
    noter("scan_rapide", { volume });
    return disqueSimule.rapide(volume, surAvancee);
  },
  async annulerDisque() {
    noter("annuler_disque");
    return disqueSimule.annuler();
  },
  async niveauDisque(generation, noeud) {
    noter("niveau_disque", { generation, noeud });
    return disqueSimule.niveau(generation, noeud);
  },
  async ouvrirExplorateur(generation, noeud) {
    noter("ouvrir_explorateur", { generation, noeud });
  },
  async reglages() {
    noter("reglages");
    return { ...reglages, projets: [...reglages.projets], exclus: [...reglages.exclus], corbeille: corbeilleReglee() };
  },
  async ajouterDossier(liste) {
    noter("ajouter_dossier", { liste });
    await attendre(100);
    if (scenario === "selecteur-annule") return false;
    if (scenario === "dossier-refuse" && liste === "projets") {
      throw "C:\\ ne peut pas servir de dossier de projets (racine d’un disque). Vous pouvez en revanche l’exclure.";
    }
    const suivant = FAUX_DOSSIERS[liste].find((c) => !reglages[liste].includes(c));
    if (!suivant) return false;
    reglages[liste].push(suivant);
    return true;
  },
  async retirerDossier(liste, index) {
    noter("retirer_dossier", { liste, index });
    if (index >= reglages[liste].length) throw "Ce dossier n’est plus dans la liste.";
    reglages[liste].splice(index, 1);
  },
  async reglerDelai(jours) {
    noter("regler_delai", { jours });
    if (!reglages.delais.includes(jours)) throw `${jours} jours n’est pas un délai proposé.`;
    reglages.dormant_jours = jours;
  },
  async reglerConservation(jours) {
    noter("regler_conservation", { jours });
    if (!reglages.conservations.includes(jours)) throw `${jours} jours n’est pas une durée proposée.`;
    reglages.conversations_jours = jours;
  },
  async reglerScanOuverture(actif) {
    noter("regler_scan_ouverture", { actif });
    reglages.scan_rapide_ouverture = actif;
  },
  async verifierMiseAJourClean(ouverture) {
    // Comme le cœur : à l'ouverture, rien sans votre accord.
    if (ouverture && reglages.verifier_maj_clean !== true) return null;
    noter("verifier_mise_a_jour_clean", { ouverture });
    await attendre(300);
    if (!scenario.startsWith("maj-clean")) return null;
    return { ...NOUVELLE_VERSION, installable: reglages.installe };
  },
  async installerMiseAJourClean(surAvancee) {
    noter("installer_mise_a_jour_clean");
    if (!reglages.installe) throw "Cette copie de Clean est la version portable : téléchargez la nouvelle version depuis sa page.";
    const total = 4 * MO;
    for (let recu = 0; recu <= total; recu += MO / 2) {
      surAvancee({ recu, total });
      await attendre(250);
    }
    // Le vrai cœur relance Clean ici ; le faux cœur s'arrête là.
    await new Promise(() => {});
  },
  async ouvrirPageVersion() {
    noter("ouvrir_page_version");
  },
  async reglerVerifMajClean(actif) {
    noter("regler_verif_maj_clean", { actif });
    reglages.verifier_maj_clean = actif;
  },
  async agrandirCorbeille(go) {
    noter("agrandir_corbeille", { go });
    const refus = refusTaille(go);
    if (refus) throw `Refusé : ${refus}.`;
    corbeille.max = go * GO;
    corbeille.max_par_defaut = false;
    return corbeilleReglee();
  },
  async preparerCompactage(disque) {
    noter("preparer_compactage", { disque });
    await attendre(120);
    const regleId = disque === "docker" ? "docker" : "wsl";
    const f = (donnees[regleId] ?? []).find((x) => x.virtuel?.id === disque);
    if (!f || !f.virtuel) throw "Disque virtuel inconnu.";
    const blocages: string[] = [];
    if (DOCKER_OUVERT) {
      blocages.push("Docker Desktop tourne : quittez-le (clic droit sur son icône près de l’horloge, « Quit Docker Desktop »), puis revoyez l’aperçu. Clean ne le ferme jamais lui-même.");
    }
    if (compactes.has(disque)) {
      blocages.push(`${f.libelle} a déjà été compacté et rien n’y a été écrit depuis : un nouveau compactage ne rendrait rien.`);
    }
    const creux = disque !== "docker";
    const vue: CompactageVue = {
      id: prochain++,
      disque: f.libelle ?? disque,
      chemin: f.chemin,
      taille: Math.floor(f.taille),
      utilise: f.virtuel.utilise === null ? null : Math.floor(f.virtuel.utilise),
      methode: creux ? "creux" : "classique",
      arrets: [
        "Toutes les distributions WSL (wsl --shutdown), pas seulement celle-ci. En ce moment : Ubuntu.",
        ...(disque === "docker" && !DOCKER_OUVERT ? ["Docker Desktop est quitté : rien d’autre à arrêter."] : []),
      ],
      programmes: ["python3 (Ubuntu)", "node (Ubuntu)"],
      duree: creux
        ? "Une à quelques minutes : WSL rend l’espace libre sans recopier le disque."
        : "Environ 2 min pour 10,8 Go : ne mettez pas le PC en veille.",
      blocages,
      avertissements: [
        "Aucune donnée n’est retirée : seul l’espace libre du disque est rendu à Windows.",
        "Sur un PC portable, branchez-le sur secteur avant de commencer.",
        creux
          ? "Clean active le mode creux de la distribution (il reste actif ensuite), puis lance fstrim dedans (elle démarre un instant). Si WSL refuse le mode creux, Clean passe au compactage classique : Windows demandera alors l’autorisation."
          : "Windows demandera l’autorisation : seule une petite aide de Clean compacte le disque, puis s’arrête.",
      ],
    };
    apercusVirtuels.set(vue.id, disque);
    return vue;
  },
  async compacter(id, surEtape) {
    noter("compacter", { id });
    const disque = apercusVirtuels.get(id);
    apercusVirtuels.delete(id);
    if (!disque) throw "Cet aperçu n’existe pas ou a déjà servi. Revoyez-le.";
    if (DOCKER_OUVERT) throw "Rien n’a été arrêté : Docker Desktop tourne. Quittez-le, puis revoyez l’aperçu.";
    const regleId = disque === "docker" ? "docker" : "wsl";
    const f = (donnees[regleId] ?? []).find((x) => x.virtuel?.id === disque) as Faux;
    const notes: string[] = [];
    let methode = "classique";
    for (const etape of ["Arrêt de WSL", ...(disque === "docker" ? [] : ["Mode creux", "Espace libre rendu au disque (fstrim)"])]) {
      surEtape(etape);
      await attendre(150);
    }
    if (disque !== "docker" && scenario !== "creux-refuse") methode = "creux";
    else {
      if (disque !== "docker") notes.push("WSL a désactivé le mode creux par prudence : compactage classique, aussi sûr.");
      surEtape("Compactage (autorisation de Windows)");
      await attendre(200);
    }
    const avant = Math.floor(f.taille);
    const apres = Math.floor((f.virtuel?.utilise ?? f.taille * 0.6) + 0.4 * GO);
    donnees = {
      ...donnees,
      [regleId]: (donnees[regleId] ?? []).map((x) => (x === f ? { ...x, taille: apres, jours: 0 } : x)),
    };
    compactes.add(disque);
    journal.push({ horodatage: maintenant(), regle: regleId, nom: REGLES.find((x) => x.id === regleId)?.nom ?? regleId, action: "compacte", deplace: 0, saute: 0, libere: avant - apres });
    return { disque: f.libelle ?? disque, avant, apres, methode, notes };
  },
  async chercherDoublons(generation, surAvancee) {
    noter("chercher_doublons", { generation });
    return doublonsSimules.chercher(generation, surAvancee);
  },
  async annulerDoublons() {
    noter("annuler_doublons");
    return doublonsSimules.annuler();
  },
  async preparerDoublons(copies) {
    noter("preparer_doublons", { copies });
    await attendre(120);
    if (!copies.length) throw "Aucune copie cochée.";
    const choisies = copies.map((c) => doublonsSimules.copie(c));
    for (const { groupe, copie } of choisies) {
      if (copie.protegee) throw `${copie.nom} : ${copie.protegee}`;
      if (groupe.copies.every((x) => copies.includes(x.cle))) throw `Gardez au moins une copie de ${copie.nom} : la dernière copie ne part jamais.`;
    }
    const groupes = choisies.map(({ copie }) => ({
      regle: "doublons",
      nom: `Doublons : ${copie.nom}`,
      emplacement: copie.dossier,
      elements: [{ chemin: `${copie.dossier}\\${copie.nom}`, taille: copie.taille, fichiers: 1, dossier: false }],
      laisses: [],
      taille: copie.taille,
      refus: null,
    }));
    const taille = groupes.reduce((s, g) => s + g.taille, 0);
    const blocages: string[] = [];
    if (taille > corbeille.max) blocages.push(`Tout ne tient pas dans la corbeille : ${Math.round(corbeille.max / GO)} Go au plus. Agrandissez-la ou cochez moins à la fois.`);
    const id = prochain++;
    apercus.set(id, [["doublons", copies]]);
    return {
      id,
      ecartes: [],
      groupes,
      taille,
      fichiers: groupes.length,
      elements: groupes.length,
      programmes: [],
      corbeilles: [lotCorbeille(taille)],
      agrandir: taille + corbeille.occupee > corbeille.max ? tailleSuffisante(taille + corbeille.occupee) : null,
      blocages,
      bloquants: [],
      laisser: false,
    };
  },
  async grosFichiers(generation, nombre) {
    noter("gros_fichiers", { generation, nombre });
    return doublonsSimules.gros(generation, nombre);
  },
  async reglerRappel(actif) {
    noter("regler_rappel", { actif });
    await attendre(100);
    if (scenario === "rappel-refuse") throw "Le rappel n’a pas pu être programmé : le Planificateur de tâches est désactivé.";
    reglages.rappel = actif;
  },
  async preparerDocker() {
    noter("preparer_docker");
    await attendre(120);
    const lignes = DOCKER_OUVERT
      ? [
          { genre: "Images", taille: 5.2e9, recuperable: 2.1e9 },
          { genre: "Containers", taille: 1.2e7, recuperable: 1.2e7 },
          { genre: "Build Cache", taille: 9e8, recuperable: 9e8 },
        ]
      : [];
    const id = prochain++;
    apercusVirtuels.set(id, "docker-prune");
    return {
      id,
      lignes,
      recuperable: lignes.reduce((s, l) => s + l.recuperable, 0),
      commandes: ["docker system prune --force", "docker builder prune --force"],
      blocages: DOCKER_OUVERT ? [] : ["Docker ne répond pas : lancez Docker Desktop pour voir et retirer ses données inutilisées."],
    };
  },
  async nettoyerDocker(id) {
    noter("nettoyer_docker", { id });
    if (apercusVirtuels.get(id) !== "docker-prune") throw "Cet aperçu n’existe pas ou a déjà servi. Revoyez-le.";
    apercusVirtuels.delete(id);
    if (!DOCKER_OUVERT) throw "Docker ne répond plus : rien n’a été retiré.";
    await attendre(200);
    journal.push({ horodatage: maintenant(), regle: "docker", nom: "Docker Desktop : disque virtuel", action: "definitif", deplace: 0, saute: 0, libere: 2.5e9 });
    return {
      recupere: 2.5e9,
      note: "Cette place reste dans le disque virtuel de Docker : elle ne revient à Windows qu’après un compactage. Quittez Docker Desktop, puis « Compacter… ».",
    };
  },
};
