// Faux cœur pour le mode « essai » (tests Playwright, essais dans un navigateur) : mesures du
// 3 décembre 2026, anonymisées. Rien ne touche au disque. Scénario choisi par `?scenario=` :
// normal, premier (aucune mesure enregistrée), programme (un programme bloque),
// trop-gros (la corbeille est trop petite), refus (le cœur refuse d'agir).
import type {
  Api,
  ApercuVue,
  EntreeJournal,
  EtatCorbeille,
  LigneMesure,
  MesureSauvee,
  RapportVue,
  RegleVue,
} from "./types";

const GO = 1024 ** 3;
const MO = 1024 ** 2;
const scenario = new URLSearchParams(location.search).get("scenario") ?? "normal";
const attendre = (ms: number) => new Promise((r) => setTimeout(r, ms));
const maintenant = () => Math.floor(Date.now() / 1000);

/** Tout ce que la fenêtre a demandé, pour que les tests vérifient qu'aucun chemin n'est envoyé. */
const appels: { commande: string; args: unknown }[] = [];
(window as unknown as { __appels: typeof appels }).__appels = appels;
const noter = (commande: string, args: unknown = null) => appels.push({ commande, args });

const REGLES: RegleVue[] = [
  { id: "cargo", nom: "Registre Cargo", famille: "dev", niveau: "se-recree", consequence: "Cargo retélécharge les paquets à la prochaine compilation." },
  { id: "claude-code-temp", nom: "Claude Code : fichiers temporaires", famille: "ia", niveau: "a-verifier", consequence: "Sorties de tâches des sessions passées ; celles d’une session ouverte sont sautées." },
  { id: "huggingface", nom: "Modèles Hugging Face", famille: "ia", niveau: "a-verifier", consequence: "Un modèle retiré se retélécharge à sa prochaine utilisation." },
  { id: "node-modules", nom: "Dépendances des projets JavaScript (node_modules)", famille: "dev", niveau: "se-recree", consequence: "npm install les réinstalle." },
  { id: "npm", nom: "Cache npm", famille: "dev", niveau: "se-recree", consequence: "npm retélécharge les paquets à la prochaine installation." },
  { id: "npx", nom: "Outils lancés par npx", famille: "dev", niveau: "a-verifier", consequence: "Les outils lancés par npx se retéléchargent à leur prochain lancement ; ceux qui tournent doivent être fermés d’abord." },
  { id: "pip", nom: "Cache pip", famille: "dev", niveau: "se-recree", consequence: "pip retélécharge les paquets à la prochaine installation." },
  { id: "playwright", nom: "Navigateurs de Playwright", famille: "dev", niveau: "a-verifier", consequence: "Les tests Playwright ne se lancent plus avant « npx playwright install »." },
  { id: "pnpm", nom: "Magasin pnpm", famille: "dev", niveau: "se-recree", consequence: "pnpm retélécharge les paquets à la prochaine installation." },
  { id: "rust-target", nom: "Dossiers de build Rust (target)", famille: "dev", niveau: "se-recree", consequence: "cargo build les recrée ; la prochaine compilation sera plus longue." },
  { id: "temp", nom: "Fichiers temporaires", famille: "systeme", niveau: "se-recree", consequence: "Les fichiers en cours d’utilisation sont laissés en place ; le reste n’est plus utile." },
  { id: "uv", nom: "Cache uv", famille: "dev", niveau: "se-recree", consequence: "Le prochain uv sync retéléchargera les paquets." },
];

const L = String.raw`C:\Users\Utilisateur\AppData\Local`;
const il_y_a = (jours: number) => maintenant() - jours * 86400;
let tailles: Record<string, [number, number, string[], number]> = {
  "rust-target": [91.4 * GO, 102_522, [String.raw`C:\Users\Utilisateur\www\projet-rust\target`, String.raw`C:\Users\Utilisateur\www\projet-b\target`], 0],
  huggingface: [39.1 * GO, 61, [String.raw`C:\Users\Utilisateur\.cache\huggingface\hub`], 1],
  "claude-code-temp": [31.6 * GO, 223_231, [String.raw`${L}\Temp\claude`], 0],
  uv: [22.9 * GO, 169_815, [String.raw`${L}\uv\cache`], 2],
  temp: [11.4 * GO, 36_547, [String.raw`${L}\Temp`], 0],
  playwright: [3.1 * GO, 3_136, [String.raw`${L}\ms-playwright`], 120],
  "node-modules": [3.0 * GO, 157_843, [String.raw`C:\Users\Utilisateur\www\site\node_modules`], 40],
  npx: [2.7 * GO, 346_151, [String.raw`${L}\npm-cache\_npx`], 1],
  npm: [926 * MO, 2_980, [String.raw`${L}\npm-cache`], 5],
  cargo: [895 * MO, 40_084, [String.raw`C:\Users\Utilisateur\.cargo\registry`], 10],
  pip: [195 * MO, 287, [String.raw`${L}\pip\cache`], 400],
  pnpm: [0, 0, [], 0],
};

function ligne(id: string): LigneMesure {
  const [t, fichiers, chemins, jours] = tailles[id] ?? [0, 0, [], 0];
  const part = chemins.length ? Math.floor(t / chemins.length) : 0;
  return {
    id,
    taille: Math.floor(t),
    fichiers,
    modifie: chemins.length ? il_y_a(jours) : null,
    emplacements: chemins.map((chemin) => ({ chemin, taille: part, fichiers: Math.floor(fichiers / chemins.length), modifie: il_y_a(jours) })),
  };
}

let derniere: MesureSauvee | null =
  scenario === "premier"
    ? null
    : { horodatage: il_y_a(3), duree_ms: 4600, lignes: REGLES.map((r) => ({ ...ligne(r.id), taille: Math.floor(ligne(r.id).taille * 0.97) })) };

const corbeille: EtatCorbeille = {
  volume: "C:\\",
  max: scenario === "trop-gros" ? 1 * GO : 48.2 * GO,
  occupee: 0,
  desactivee: false,
  max_par_defaut: false,
};
const journal: EntreeJournal[] = [];
const apercus = new Map<number, string[]>();
let prochain = 1;
const jetons = new Set<number>();

export const api: Api = {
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
    const ordre = [...REGLES].sort((a, b) => (tailles[a.id]?.[1] ?? 0) - (tailles[b.id]?.[1] ?? 0));
    for (const r of ordre) {
      await attendre(60);
      surLigne(ligne(r.id));
    }
    derniere = { horodatage: maintenant(), duree_ms: 4400, lignes: REGLES.map((r) => ligne(r.id)) };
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
  async preparer(regles) {
    noter("preparer", { regles });
    await attendre(150);
    for (const id of regles) {
      const r = REGLES.find((x) => x.id === id);
      if (!r) throw `Règle inconnue : ${id}.`;
      if (r.niveau === "information") throw `${r.nom} est en information seulement : Clean n’y touche pas.`;
    }
    const groupes = regles.flatMap((id) => {
      const l = ligne(id);
      const r = REGLES.find((x) => x.id === id) as RegleVue;
      return l.emplacements.map((e) => ({
        regle: id,
        nom: r.nom,
        emplacement: e.chemin,
        elements: [
          { chemin: `${e.chemin}\\_cacache`, taille: Math.floor(e.taille * 0.8), fichiers: Math.floor(e.fichiers * 0.8), dossier: true },
          { chemin: `${e.chemin}\\journal.log`, taille: e.taille - Math.floor(e.taille * 0.8), fichiers: 1, dossier: false },
        ],
        laisses: id === "temp" ? [{ chemin: `${e.chemin}\\claude`, raison: "exclu par la règle" }] : [],
        taille: e.taille,
        refus: null,
      }));
    });
    const taille = groupes.reduce((s, g) => s + g.taille, 0);
    const programmes = scenario === "programme" ? ["node.exe (18 fois)"] : [];
    const blocages: string[] = [];
    if (programmes.length) blocages.push(`Fermez d’abord : ${programmes.join(", ")}.`);
    if (taille > corbeille.max) blocages.push("Tout ne tient pas dans la corbeille : 1,0 Go au plus. Agrandissez-la ou cochez moins à la fois.");
    const id = prochain++;
    apercus.set(id, regles);
    const vue: ApercuVue = {
      id,
      groupes,
      taille,
      fichiers: groupes.reduce((s, g) => s + g.elements.reduce((t, e) => t + e.fichiers, 0), 0),
      elements: groupes.reduce((s, g) => s + g.elements.length, 0),
      programmes,
      corbeille: { ...corbeille },
      blocages,
      avertissements: taille + corbeille.occupee > corbeille.max && !blocages.length ? ["Pour faire de la place, Windows retirera de la corbeille ses éléments les plus anciens."] : [],
    };
    return vue;
  },
  async executer(id, surAvancement) {
    noter("executer", { id });
    const regles = apercus.get(id);
    apercus.delete(id);
    if (!regles) throw "Cet aperçu n’existe pas ou a déjà servi. Revoyez ce qui part.";
    if (scenario === "refus") throw "Rien n’a été déplacé : fermez d’abord node.exe.";
    const rapport: RapportVue = { deplace: 0, deplaces: 0, saute: 0, sautes: [], definitifs: [], erreurs: [] };
    for (const [i, id2] of regles.entries()) {
      const r = REGLES.find((x) => x.id === id2) as RegleVue;
      surAvancement({ fait: i, total: regles.length, nom: r.nom });
      await attendre(120);
      const t = ligne(id2).taille;
      const saute = id2 === "temp" ? 312 * MO : 0;
      rapport.deplace += t - saute;
      rapport.deplaces += 2;
      if (saute) {
        rapport.saute += saute;
        rapport.sautes.push({ chemin: String.raw`${L}\Temp\verrou.tmp`, taille: saute, raison: "fichier en cours d’utilisation" });
      }
      journal.push({ horodatage: maintenant(), regle: id2, nom: r.nom, deplace: t - saute, saute });
      corbeille.occupee += t - saute;
      tailles = { ...tailles, [id2]: [saute, saute ? 3 : 0, tailles[id2]?.[2] ?? [], 0] };
    }
    surAvancement({ fait: regles.length, total: regles.length, nom: "" });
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
  async viderCorbeille(jeton) {
    noter("vider_corbeille", { jeton });
    if (!jetons.delete(jeton)) throw "Confirmation absente ou déjà utilisée : rien n’a été vidé.";
    const avant = corbeille.occupee;
    corbeille.occupee = 0;
    return avant;
  },
  async ouvrirCorbeille() {
    noter("ouvrir_corbeille");
  },
};
