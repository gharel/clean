// Ce que le cœur envoie à la fenêtre (src-tauri/src/service.rs) : mêmes noms, mêmes formes.

export type Famille = "ia" | "dev" | "jeux" | "systeme" | "nav" | "sync";
export type Niveau = "se-recree" | "a-verifier" | "information";

export interface RegleVue {
  id: string;
  nom: string;
  famille: Famille;
  niveau: Niveau;
  consequence: string;
}

export interface EmplacementMesure {
  chemin: string;
  taille: number;
  fichiers: number;
  modifie: number | null;
}

export interface LigneMesure {
  id: string;
  taille: number;
  fichiers: number;
  modifie: number | null;
  emplacements: EmplacementMesure[];
}

export interface MesureSauvee {
  horodatage: number;
  duree_ms: number;
  lignes: LigneMesure[];
}

export interface Espace {
  volume: string;
  libre: number;
  total: number;
}

export interface EtatCorbeille {
  volume: string;
  max: number;
  occupee: number;
  desactivee: boolean;
  max_par_defaut: boolean;
}

export interface ElementVue {
  chemin: string;
  taille: number;
  fichiers: number;
  dossier: boolean;
}

export interface GroupeApercu {
  regle: string;
  nom: string;
  emplacement: string;
  elements: ElementVue[];
  laisses: { chemin: string; raison: string }[];
  taille: number;
  refus: string | null;
}

export interface ApercuVue {
  id: number;
  groupes: GroupeApercu[];
  taille: number;
  fichiers: number;
  elements: number;
  programmes: string[];
  corbeille: EtatCorbeille | null;
  blocages: string[];
  avertissements: string[];
}

export interface RapportVue {
  deplace: number;
  deplaces: number;
  saute: number;
  sautes: { chemin: string; taille: number; raison: string }[];
  definitifs: string[];
  erreurs: string[];
}

export interface EntreeJournal {
  horodatage: number;
  regle: string;
  nom: string;
  deplace: number;
  saute: number;
}

export interface DemandeVidage {
  jeton: number;
  volume: string;
  taille: number;
}

export interface Avancement {
  fait: number;
  total: number;
  nom: string;
}

/** Ce que la fenêtre peut demander au cœur. Jamais un chemin : des règles et des identifiants. */
export interface Api {
  catalogue(): Promise<RegleVue[]>;
  derniereMesure(): Promise<MesureSauvee | null>;
  mesurer(surLigne: (l: LigneMesure) => void): Promise<MesureSauvee>;
  espace(): Promise<Espace>;
  etatCorbeille(): Promise<EtatCorbeille>;
  preparer(regles: string[]): Promise<ApercuVue>;
  executer(id: number, surAvancement: (a: Avancement) => void): Promise<RapportVue>;
  journal(): Promise<EntreeJournal[]>;
  demanderVidage(): Promise<DemandeVidage>;
  viderCorbeille(jeton: number): Promise<number>;
  ouvrirCorbeille(): Promise<void>;
}
