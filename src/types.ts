// Ce que le cœur envoie à la fenêtre (src-tauri/src/service.rs) : mêmes noms, mêmes formes.

export type Famille = "ia" | "dev" | "jeux" | "systeme" | "nav" | "sync";
export type Niveau = "se-recree" | "a-verifier" | "information";

export interface RegleVue {
  id: string;
  nom: string;
  famille: Famille;
  niveau: Niveau;
  consequence: string;
  /** Texte du bouton qui ouvre l’outil concerné (lanceur de jeux), s’il y en a un. */
  lien_texte: string | null;
  /** Disques virtuels (WSL, Docker) : pas de case, un bouton « Compacter… » par disque. */
  compacter: boolean;
}

/** Un disque virtuel au moment de la mesure. */
export interface VirtuelMesure {
  /** `wsl:{GUID}` ou `docker` : ce que la fenêtre renvoie, jamais un chemin. */
  id: string;
  /** Lu seulement si la distribution (ou Docker) tourne déjà. */
  utilise: number | null;
  en_cours: boolean;
}

export interface EmplacementMesure {
  /** Identifiant opaque : la fenêtre choisit « regle/cle », jamais un chemin. */
  cle: string;
  chemin: string;
  /** Nom à afficher (appli, projet, modèle, jeu), sinon le chemin. */
  libelle: string | null;
  taille: number;
  fichiers: number;
  modifie: number | null;
  /** Montré, jamais proposé. */
  information: boolean;
  /** Dernière modification du projet voisin, et s’il dort depuis plus que le délai réglé. */
  projet_modifie: number | null;
  dormant: boolean;
  /** Date propre (dernière partie d’un jeu). */
  date: number | null;
  /** Un bouton ouvre l’outil concerné (désinstaller ce jeu avec Steam). */
  lien: boolean;
  /** Disque virtuel (spec 008). */
  virtuel?: VirtuelMesure | null;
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
  /** Quand tout ne tient pas : la plus petite taille proposée (en Go) qui suffirait. */
  agrandir: number | null;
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
  /** « corbeille », « compacte » (aucune donnée retirée) ou « definitif » (Docker). */
  action: "corbeille" | "compacte" | "definitif";
  deplace: number;
  saute: number;
  /** Compactage : place rendue à Windows ; Docker : ce qu’il dit avoir retiré. */
  libere: number;
}

/** Aperçu d’un compactage : rien n’est encore arrêté. */
export interface CompactageVue {
  id: number;
  disque: string;
  chemin: string;
  taille: number;
  utilise: number | null;
  methode: "creux" | "classique";
  arrets: string[];
  programmes: string[];
  duree: string;
  blocages: string[];
  avertissements: string[];
}

export interface RapportCompactage {
  disque: string;
  avant: number;
  apres: number;
  methode: string;
  notes: string[];
}

export interface LigneDocker {
  /** `Images`, `Containers`, `Build Cache` (jamais les volumes). */
  genre: string;
  taille: number;
  recuperable: number;
}

export interface DockerVue {
  id: number;
  lignes: LigneDocker[];
  recuperable: number;
  commandes: string[];
  blocages: string[];
}

export interface RapportDocker {
  recupere: number;
  note: string;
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

// ---------- Tout le disque (spec 005) ----------

export type GenreDisque = "dossier" | "fichier" | "lien";

export interface AvanceeDisque {
  fichiers: number;
  taille: number;
  dossiers: number;
  en_cours: string;
  /** Scan rapide : octets de la table des fichiers lus, sur combien (zéro sinon). */
  lus: number;
  a_lire: number;
}

/** Un volume qu’on peut parcourir ; le scan rapide n’est possible qu’en NTFS. */
export interface VolumeDisque {
  racine: string;
  ntfs: boolean;
}

export interface ResumeDisque {
  generation: number;
  racine: string;
  taille: number;
  fichiers: number;
  dossiers: number;
  illisibles: number;
  liens: number;
  complet: boolean;
  duree_ms: number;
  /** Scan rapide (table des fichiers), daté (secondes depuis 1970). */
  rapide: boolean;
  date: number;
  rejetes: number;
}

export interface SousElement {
  nom: string;
  taille: number;
  genre: GenreDisque;
}

export interface ElementDisque {
  noeud: number;
  nom: string;
  genre: GenreDisque;
  taille: number;
  modifie: number;
  illisible: boolean;
  /** Dossier exclu par les réglages : montré, jamais lu. */
  exclu: boolean;
  nombre: number;
  regle: string | null;
  famille: Famille | null;
  sous: SousElement[];
}

export interface NiveauDisque {
  generation: number;
  noeud: number;
  chemin: string;
  fil: { noeud: number; nom: string }[];
  taille: number;
  elements: ElementDisque[];
  autres: number;
  autres_taille: number;
}

// ---------- Réglages (spec 007) ----------

export type ListeDossiers = "projets" | "exclus";

export interface ChoixTaille {
  go: number;
  /** Pourquoi cette taille n’est pas permise, sinon `null`. */
  refus: string | null;
}

export interface CorbeilleReglee {
  volume: string;
  max: number;
  occupee: number;
  par_defaut: boolean;
  desactivee: boolean;
  total: number;
  choix: ChoixTaille[];
}

export interface ReglagesVue {
  profil: string;
  projets: string[];
  exclus: string[];
  dormant_jours: number;
  delais: number[];
  scan_rapide_ouverture: boolean;
  /** Rappel quand le disque dépasse 90 % (spec 009) : une tâche planifiée de l’utilisateur. */
  rappel: boolean;
  corbeille: CorbeilleReglee | null;
  version: string;
}

// ---------- Doublons et plus gros fichiers (spec 009) ----------

export interface CopieVue {
  /** Clé opaque, valable pour la dernière recherche seulement. */
  cle: string;
  nom: string;
  dossier: string;
  taille: number;
  /** Nœud de l’arbre, pour « Montrer dans l’Explorateur ». */
  noeud: number | null;
  regle: string | null;
  famille: Famille | null;
  /** Copie d’un cache du catalogue : elle se retélécharge seule. */
  se_retelecharge: boolean;
  /** Pourquoi elle n’est jamais proposée (synchronisation, jeu, dossier protégé). */
  protegee: string | null;
}

export interface GroupeDoublons {
  longueur: number;
  recuperable: number;
  copies: CopieVue[];
}

export interface DoublonsVue {
  generation: number;
  groupes: GroupeDoublons[];
  recuperable: number;
  candidats: number;
  lus: number;
  ignores: number;
  duree_ms: number;
  complet: boolean;
}

export interface GrosFichier {
  noeud: number;
  nom: string;
  dossier: string;
  taille: number;
  modifie: number;
  regle: string | null;
  famille: Famille | null;
}

/** Ce que la fenêtre peut demander au cœur. Jamais un chemin : des règles et des identifiants. */
export interface Api {
  catalogue(): Promise<RegleVue[]>;
  derniereMesure(): Promise<MesureSauvee | null>;
  mesurer(surLigne: (l: LigneMesure) => void): Promise<MesureSauvee>;
  espace(): Promise<Espace>;
  etatCorbeille(): Promise<EtatCorbeille>;
  /** « regle » (tout ce qu’on peut vider) ou « regle/cle » (un emplacement). */
  preparer(choix: string[]): Promise<ApercuVue>;
  executer(id: number, surAvancement: (a: Avancement) => void): Promise<RapportVue>;
  journal(): Promise<EntreeJournal[]>;
  demanderVidage(): Promise<DemandeVidage>;
  viderCorbeille(jeton: number): Promise<number>;
  ouvrirCorbeille(): Promise<void>;
  /** Ouvre l’outil d’une règle ou d’un emplacement (lanceur de jeux) : le lien vient du catalogue. */
  ouvrirLien(regle: string, cle: string | null): Promise<void>;
  /** Volumes qu’on peut parcourir (disques fixes NTFS ou ReFS). */
  volumes(): Promise<VolumeDisque[]>;
  scannerDisque(volume: string, surAvancee: (a: AvanceeDisque) => void): Promise<ResumeDisque>;
  /** Scan rapide par l’invite UAC ; `null` si l’invite est refusée (rien ne change). */
  scanRapide(volume: string, surAvancee: (a: AvanceeDisque) => void): Promise<ResumeDisque | null>;
  annulerDisque(): Promise<void>;
  niveauDisque(generation: number, noeud: number): Promise<NiveauDisque>;
  ouvrirExplorateur(generation: number, noeud: number): Promise<void>;
  reglages(): Promise<ReglagesVue>;
  /** Ouvre le sélecteur de dossiers de Windows ; vrai si un dossier a été ajouté. */
  ajouterDossier(liste: ListeDossiers): Promise<boolean>;
  retirerDossier(liste: ListeDossiers, index: number): Promise<void>;
  reglerDelai(jours: number): Promise<void>;
  reglerScanOuverture(actif: boolean): Promise<void>;
  /** Une taille proposée (48, 100 ou 250 Go), bornée par le cœur. */
  agrandirCorbeille(go: number): Promise<CorbeilleReglee>;
  /** Aperçu du compactage d’un disque virtuel (`wsl:{GUID}` ou `docker`) ; n’arrête rien. */
  preparerCompactage(disque: string): Promise<CompactageVue>;
  compacter(id: number, surEtape: (etape: string) => void): Promise<RapportCompactage>;
  preparerDocker(): Promise<DockerVue>;
  /** Définitif : `docker system prune` et `docker builder prune`, jamais les volumes. */
  nettoyerDocker(id: number): Promise<RapportDocker>;
  /** Doublons de plus de 100 Mo dans l’arbre `generation` ; lecture seule, annulable. */
  chercherDoublons(generation: number, surAvancee: (a: AvanceeDisque) => void): Promise<DoublonsVue>;
  annulerDoublons(): Promise<void>;
  /** Aperçu de la mise à la corbeille des copies cochées (clés opaques). */
  preparerDoublons(copies: string[]): Promise<ApercuVue>;
  grosFichiers(generation: number, nombre: number): Promise<GrosFichier[]>;
  /** Crée ou retire la tâche planifiée du rappel. */
  reglerRappel(actif: boolean): Promise<void>;
}
