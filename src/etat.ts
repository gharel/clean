// État partagé de la fenêtre, et petits outils DOM.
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
  ecran: "bilan" | "vider" | "disque" | "programmes" | "vitesse" | "demarrage" | "maj" | "journal" | "reglages";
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
  ouverts: Set<string>;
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
  ouverts: new Set(),
};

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

/** Combien de cases cochées dans une règle, sur combien possibles. */
export function cochesDe(id: string): { n: number; sur: number } {
  const liste = choisissables(id);
  return { n: liste.filter((e) => etat.coches.has(cleDe(id, e))).length, sur: liste.length };
}

export function cocherRegle(id: string, oui: boolean) {
  for (const e of choisissables(id)) cocher(cleDe(id, e), oui);
}

/** Coche ou décoche un emplacement à la main. */
export function cocher(cle: string, oui: boolean) {
  if (oui) {
    etat.coches.add(cle);
    etat.decoches.delete(cle);
  } else {
    etat.coches.delete(cle);
    etat.decoches.add(cle);
  }
}

/** Les dossiers de build des projets dormants sont cochés d’office (seule exception, spec 007),
 * sauf ceux qu’on a décochés à la main. */
export function cocherDormants() {
  for (const r of etat.regles) {
    for (const e of choisissables(r.id)) {
      const cle = cleDe(r.id, e);
      if (e.dormant && !etat.decoches.has(cle)) etat.coches.add(cle);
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

/** Ce qu'on envoie au cœur : « regle » si tout est coché, sinon « regle/cle » emplacement par emplacement. */
export function choixPourLeCoeur(): string[] {
  return etat.regles.flatMap((r) => {
    const liste = choisissables(r.id);
    const cochees = liste.filter((e) => etat.coches.has(cleDe(r.id, e)));
    if (!cochees.length) return [];
    return cochees.length === liste.length ? [r.id] : cochees.map((e) => cleDe(r.id, e));
  });
}
