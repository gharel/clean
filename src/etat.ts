// État partagé de la fenêtre, et petits outils DOM.
import { ecrire, lire } from "./memoire";
import type { EmplacementMesure, Espace, EtatCorbeille, Famille, LigneMesure, Niveau, RegleVue } from "./types";

export const $ = <T extends Element = HTMLElement>(s: string, r: ParentNode = document) => r.querySelector(s) as T;
export const $$ = <T extends Element = HTMLElement>(s: string, r: ParentNode = document) => [
  ...r.querySelectorAll<T & Element>(s),
] as T[];

export const FAMILLES: { id: Famille; nom: string; court: string }[] = [
  { id: "ia", nom: "Intelligence artificielle", court: "IA" },
  { id: "dev", nom: "Développement", court: "Développement" },
  { id: "jeux", nom: "Jeux", court: "Jeux" },
  { id: "systeme", nom: "Système", court: "Système" },
  { id: "nav", nom: "Navigateurs et applis", court: "Applis" },
  { id: "sync", nom: "Synchronisation", court: "Synchronisation" },
];

export const NIVEAUX: Record<Niveau, { nom: string; badge: string; c: string; texte: string }> = {
  "se-recree": {
    nom: "Se recrée seul",
    badge: "success",
    c: "var(--success)",
    texte: "Caches et builds : Clean peut tout retirer sans rien casser.",
  },
  "a-verifier": {
    nom: "À vérifier",
    badge: "warning",
    c: "var(--warning)",
    texte: "Modèles, navigateurs de test, fichiers d’applis : à vous de juger.",
  },
  information: {
    nom: "Information",
    badge: "secondary",
    c: "var(--muted-foreground)",
    texte: "Géré par Windows ou par une autre appli : Clean explique sans y toucher.",
  },
};

export interface Etat {
  ecran: "bilan" | "vider" | "disque" | "doublons" | "depots" | "programmes" | "vitesse" | "demarrage" | "maj" | "securite" | "journal" | "reglages";
  regles: RegleVue[];
  lignes: Map<string, LigneMesure>;
  /** Mesure affichée : sa date (secondes) et sa durée. */
  horodatage: number | null;
  dureeMs: number | null;
  /** Règles pas encore remesurées pendant la mesure en cours. */
  enAttente: Set<string>;
  mesureEnCours: boolean;
  erreurMesure: string | null;
  espace: Espace | null;
  corbeille: EtatCorbeille | null;
  famille: "tout" | Famille;
  niveau: Niveau | null;
  /** Emplacements cochés, en « regle/cle ». */
  coches: Set<string>;
  /** Emplacements décochés à la main : un projet dormant n’y est plus coché d’office. */
  decoches: Set<string>;
  /** Projets en cours cochés un par un dans cette session : les seuls qui peuvent l’être (spec 042). */
  unParUn: Set<string>;
  ouverts: Set<string>;
  /** Lignes et emplacements à 0 octet cachés (spec 026, retenu). */
  masquerVides: boolean;
  /** « Se recrée seul » coché d'office (spec 028, retenu). */
  cocherRecree: boolean;
}

export const etat: Etat = {
  ecran: "bilan",
  regles: [],
  lignes: new Map(),
  horodatage: null,
  dureeMs: null,
  enAttente: new Set(),
  mesureEnCours: false,
  erreurMesure: null,
  espace: null,
  corbeille: null,
  famille: "tout",
  niveau: null,
  coches: new Set(),
  decoches: new Set(),
  unParUn: new Set(),
  ouverts: new Set(),
  masquerVides: lire("clean:masquer-vides", true),
  cocherRecree: lire("clean:cocher-recree", true),
};

export function reglerMasquerVides(oui: boolean) {
  etat.masquerVides = oui;
  ecrire("clean:masquer-vides", oui);
}

/** L'interrupteur « Cocher ce qui se recrée seul » : coche ou décoche d'un coup les caches et
 * builds qui se recréent (jamais un build de projet actif ; un projet dormant reste coché). */
export function reglerCocherRecree(oui: boolean) {
  etat.cocherRecree = oui;
  ecrire("clean:cocher-recree", oui);
  for (const r of etat.regles) {
    if (r.niveau !== "se-recree") continue;
    for (const e of choisissables(r.id)) {
      if (projetEnCours(r.id, e)) continue;
      const cle = cleDe(r.id, e);
      if (oui) cocher(cle, true);
      else if (!e.dormant) etat.coches.delete(cle);
    }
  }
}

export const regle = (id: string) => etat.regles.find((r) => r.id === id);
export const tailleDe = (id: string) => etat.lignes.get(id)?.taille ?? 0;

/** Ce qu'on peut cocher dans une règle : ses emplacements mesurés, non vides, hors information. */
export function choisissables(id: string): EmplacementMesure[] {
  const r = regle(id);
  // Un disque virtuel se compacte par son bouton : jamais coché, jamais à la corbeille.
  if (!r || r.niveau === "information" || r.compacter) return [];
  return (etat.lignes.get(id)?.emplacements ?? []).filter((e) => !e.information && e.taille > 0);
}

export const cleDe = (id: string, e: EmplacementMesure) => `${id}/${e.cle}`;

// ---------- Projets en cours (spec 042) ----------

const enCours = (e: EmplacementMesure) => e.projet_modifie !== null && !e.dormant;

/** Vrai si un projet de ce PC est en cours. Dans le doute (projets pas encore mesurés), vrai. */
const unProjetEnCours = () =>
  etat.regles.some((r) => r.projets && (etat.lignes.get(r.id)?.emplacements.some(enCours) ?? true));

/** Le dossier d'un projet en cours, ou un outil que ces projets partagent (navigateurs de test) :
 * jamais coché d'office ni en groupe, seulement un par un. */
export function projetEnCours(id: string, e: EmplacementMesure): boolean {
  return enCours(e) || (!!regle(id)?.sert_aux_projets && unProjetEnCours());
}

/** Comme [`projetEnCours`], pour une clé « regle/cle ». */
function cleEnCours(cle: string): boolean {
  const id = cle.slice(0, cle.indexOf("/"));
  const e = etat.lignes.get(id)?.emplacements.find((x) => cleDe(id, x) === cle);
  return !!e && projetEnCours(id, e);
}

/** Les cases cochées d'une règle (`n` sur `sur`), et celles qu'on peut cocher en groupe. */
export function cochesDe(id: string): { n: number; sur: number; groupe: number; nGroupe: number } {
  const coche = (e: EmplacementMesure) => etat.coches.has(cleDe(id, e));
  const liste = choisissables(id);
  const groupe = liste.filter((e) => !projetEnCours(id, e));
  return { n: liste.filter(coche).length, sur: liste.length, groupe: groupe.length, nGroupe: groupe.filter(coche).length };
}

/** Coche ou décoche toute une règle : cocher en groupe laisse les projets en cours. */
export function cocherRegle(id: string, oui: boolean) {
  for (const e of choisissables(id)) if (!oui || !projetEnCours(id, e)) cocher(cleDe(id, e), oui);
}

/** Coche ou décoche un emplacement à la main. */
export function cocher(cle: string, oui: boolean) {
  if (oui) {
    etat.coches.add(cle);
    etat.decoches.delete(cle);
    if (cleEnCours(cle)) etat.unParUn.add(cle);
  } else {
    etat.coches.delete(cle);
    etat.decoches.add(cle);
    etat.unParUn.delete(cle);
  }
}

// ---------- Sélection retenue d'un lancement à l'autre (spec 026) ----------

interface Selection {
  coches: string[];
  decoches: string[];
}
const CLE_SELECTION = "clean:selection";
/** Les cases cochées retenues, y compris celles qui ne correspondent à rien de mesuré aujourd'hui. */
let retenues = new Set<string>();
/** La sélection retrouvée à l'ouverture : « Réinitialiser » la reprend. */
let ouverture: Selection = { coches: [], decoches: [] };
/** Après une mise à la corbeille, la sélection retenue n'est plus recochée dans cette session. */
let avecRetenues = true;

export function chargerSelection() {
  const s = lire<Selection | null>(CLE_SELECTION, null);
  ouverture = { coches: [...(s?.coches ?? [])].sort(), decoches: [...(s?.decoches ?? [])].sort() };
  retenues = new Set(ouverture.coches);
  etat.decoches = new Set(ouverture.decoches);
}

/**
 * Retient la sélection : ce qui est coché s'ajoute, ce qui est décoché à la main s'en va. Une case
 * qui ne correspond à rien de mesuré aujourd'hui reste en mémoire.
 */
export function sauverSelection() {
  retenues = new Set([...retenues, ...etat.coches].filter((k) => !etat.decoches.has(k)));
  ecrire(CLE_SELECTION, { coches: [...retenues].sort(), decoches: [...etat.decoches].sort() });
}

/** Vrai si la sélection a changé depuis l'ouverture. */
export function selectionChangee(): boolean {
  const memes = (a: string[], b: Set<string>) => a.length === b.size && a.every((k) => b.has(k));
  return !memes(ouverture.coches, retenues) || !memes(ouverture.decoches, etat.decoches);
}

/** « Réinitialiser » : la sélection retrouvée à l'ouverture. */
export function reprendreOuverture() {
  retenues = new Set(ouverture.coches);
  etat.decoches = new Set(ouverture.decoches);
  etat.coches.clear();
  etat.unParUn.clear();
  avecRetenues = true;
  appliquerSelection();
  sauverSelection();
}

/** Après une mise à la corbeille : plus rien de coché à l'écran ; la sélection retenue reste pour la prochaine fois. */
/** Après une mise à la corbeille, les cases se vident, sauf `garder` (« regle » ou « regle/cle ») :
 * les éléments écartés ou laissés hors d'une relance restent cochés pour la prochaine fois (spec 031). */
export function apresNettoyage(garder: string[] = []) {
  for (const c of [...etat.coches]) {
    if (garder.some((g) => c === g || c.startsWith(`${g}/`))) continue;
    etat.coches.delete(c);
    etat.unParUn.delete(c);
  }
  avecRetenues = false;
}

/**
 * Coche ce qui était retenu et, d'office, ce qui se recrée seul (spec 028) et les dossiers de build
 * des projets dormants (spec 007), sauf ce qu'on a décoché à la main. Rien n'est recoché après une
 * mise à la corbeille dans la même session. Un projet en cours n'est jamais recoché, même retenu ;
 * un projet dormant qui a repris est décoché (spec 042).
 */
export function appliquerSelection() {
  for (const r of etat.regles) {
    for (const e of choisissables(r.id)) {
      const cle = cleDe(r.id, e);
      if (projetEnCours(r.id, e)) {
        if (!etat.unParUn.has(cle)) etat.coches.delete(cle);
        continue;
      }
      const recree = etat.cocherRecree && r.niveau === "se-recree" && e.projet_modifie === null;
      const office = e.dormant || (avecRetenues && (recree || retenues.has(cle)));
      if (office && !etat.decoches.has(cle)) etat.coches.add(cle);
    }
  }
}

/** Retire les cases qui ne correspondent plus à rien après une nouvelle mesure. */
export function nettoyerCoches() {
  const valides = new Set(etat.regles.flatMap((r) => choisissables(r.id).map((e) => cleDe(r.id, e))));
  for (const c of [...etat.coches]) if (!valides.has(c)) etat.coches.delete(c);
}

export function tailleCochee(): number {
  return etat.regles.reduce(
    (s, r) => s + choisissables(r.id).reduce((t, e) => t + (etat.coches.has(cleDe(r.id, e)) ? e.taille : 0), 0),
    0,
  );
}

/** Ce qu'on envoie au cœur : « regle » si tout est coché, sinon « regle/cle » emplacement par
 * emplacement. Avec un projet en cours, toujours un par un : le cœur l'écarte d'une règle entière. */
export function choixPourLeCoeur(): string[] {
  return etat.regles.flatMap((r) => {
    const liste = choisissables(r.id);
    const cochees = liste.filter((e) => etat.coches.has(cleDe(r.id, e)));
    if (!cochees.length) return [];
    const entiere = cochees.length === liste.length && !liste.some((e) => projetEnCours(r.id, e));
    return entiere ? [r.id] : cochees.map((e) => cleDe(r.id, e));
  });
}
