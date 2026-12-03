// État partagé de la fenêtre, et petits outils DOM.
import type { Espace, EtatCorbeille, Famille, LigneMesure, Niveau, RegleVue } from "./types";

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
  ecran: "vider" | "journal";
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
  coches: Set<string>;
  ouverts: Set<string>;
}

export const etat: Etat = {
  ecran: "vider",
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
  ouverts: new Set(),
};

export const regle = (id: string) => etat.regles.find((r) => r.id === id);
export const tailleDe = (id: string) => etat.lignes.get(id)?.taille ?? 0;
