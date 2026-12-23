// Ce que le cœur envoie à la fenêtre (src-tauri/src/service.rs) : mêmes noms, mêmes formes.

export type Famille = "ia" | "dev" | "jeux" | "systeme" | "nav" | "sync";
export type Niveau = "se-recree" | "a-verifier" | "information";

export interface RegleVue {
  id: string;
  nom: string;
  famille: Famille;
  niveau: Niveau;
  /** Ce que c’est, en une phrase (spec 028). */
  explication?: string | null;
  consequence: string;
  /** Texte du bouton qui ouvre l’outil concerné (lanceur de jeux), s’il y en a un. */
  lien_texte: string | null;
  /** Disques virtuels (WSL, Docker) : pas de case, un bouton « Compacter… » par disque. */
  compacter: boolean;
  /** Ses emplacements sont des dossiers de projets (node_modules, target…) : chacun est en cours ou dormant. */
  projets: boolean;
  /** Outil partagé par vos projets (navigateurs de test) : traité comme eux tant que l’un d’eux est en cours. */
  sert_aux_projets: boolean;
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
  /** Dernière utilisation (distribution WSL, spec 035). */
  utilise_le?: number | null;
  /** Commandes à copier et à lancer vous-même : Clean ne les lance jamais (spec 035). */
  commandes?: string[];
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

/** La corbeille d’un disque concerné par l’aperçu (spec 042). */
export interface CorbeilleLot extends EtatCorbeille {
  /** La place que ce lot y prendrait, comme Windows la compte. */
  lot: number;
  /** Ce lot la ferait déborder : ce que Windows supprimerait définitivement, en clair. */
  alerte: string | null;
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

/** Un élément coché écarté à la préparation (spec 031) : les autres continuent. */
export interface EcarteVue {
  regle: string;
  nom: string;
  cle: string | null;
  raison: string;
}

/** Un élément laissé de côté au moment d'agir (spec 031) : programme rouvert, doublon changé. */
export interface MisDeCoteVue {
  nom: string;
  chemin: string;
  raison: string;
}

/** L'erreur typée de `executer` (spec 031) : la fenêtre refait l'aperçu ou relance sans `cle`. */
export interface ErreurNettoyage {
  genre: "expire" | "introuvable" | "general";
  message: string;
  /** L'élément en cause, au format des choix envoyés au cœur (« regle » ou « regle/cle »). */
  cle: string | null;
}

export interface ApercuVue {
  id: number;
  ecartes: EcarteVue[];
  groupes: GroupeApercu[];
  taille: number;
  fichiers: number;
  elements: number;
  programmes: string[];
  /** Une corbeille par disque concerné. */
  corbeilles: CorbeilleLot[];
  /** Quand tout ne tient pas ou déborderait : la plus petite taille proposée (en Go) qui suffirait. */
  agrandir: number | null;
  blocages: string[];
  /** Les programmes ouverts qui bloquent, décrits (spec 023). */
  bloquants: BloquantVue[];
  /** Préparé en laissant de côté ce que retiennent les programmes ouverts. */
  laisser: boolean;
}

/** Un programme ouvert qui bloque l'aperçu (spec 023). */
export interface BloquantVue {
  nom: string;
  exemplaires: number;
  regles: string[];
  elements: number;
  taille: number;
  /** Clean peut lui demander de se fermer, comme un clic sur sa croix (ADR 0011). */
  fermable: boolean;
}

/** Préparation d'un aperçu (spec 023) : `fait` sur `total`, pondérés par les fichiers. */
export interface AvanceeApercu {
  fait: number;
  total: number;
  fichiers: number;
  nom: string;
}

/** Ce qu'a donné une demande de fermeture polie (ADR 0011). */
export interface Fermeture {
  demandes: string[];
  fermes: string[];
  restes: string[];
  refuses: string[];
}

/** Avancée du vidage de la corbeille (spec 025) : place libérée sur place occupée avant. */
export interface AvanceeVidage {
  fait: number;
  total: number;
}

export interface RapportVue {
  deplace: number;
  deplaces: number;
  saute: number;
  sautes: { chemin: string; taille: number; raison: string }[];
  definitifs: string[];
  erreurs: string[];
  /** Déjà supprimés par leur programme avant le clic (spec 025). */
  disparus: number;
  mis_de_cote: MisDeCoteVue[];
}

export interface EntreeJournal {
  horodatage: number;
  regle: string;
  nom: string;
  /** « corbeille », « compacte » (aucune donnée retirée), « definitif » (Docker), et l’entretien du PC. */
  action:
    | "corbeille"
    | "compacte"
    | "definitif"
    | "desinstalle"
    | "demarrage-desactive"
    | "demarrage-reactive"
    | "demarrage-retire"
    | "demarrage-remis"
    | "demarrage-non-retire"
    | "branche-retiree"
    | "branche-remise"
    | "branche-non-retiree"
    | "mis-a-jour"
    | "geste"
    | "fermeture";
  /** Ce qui s’est passé, en clair, pour l’entretien du PC. */
  detail?: string | null;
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

// ---------- Espace disque (spec 005) ----------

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

/** La place d'une famille dans un élément du disque (spec 027). */
export interface PartFamille {
  famille: Famille;
  taille: number;
}

export interface SousElement {
  nom: string;
  taille: number;
  genre: GenreDisque;
  /** Répartition par famille, de la plus grosse à la plus petite (spec 027). */
  parts: PartFamille[];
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
  /** Répartition par famille, de la plus grosse à la plus petite (spec 027). */
  parts: PartFamille[];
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
  /** Garder les conversations des IA tant de jours ; 0 : toujours (spec 035). */
  conversations_jours: number;
  conservations: number[];
  scan_rapide_ouverture: boolean;
  /** Rappel quand le disque dépasse 90 % (spec 009) : une tâche planifiée de l’utilisateur. */
  rappel: boolean;
  /** Identifiants winget que Clean ne propose plus (spec 012). */
  ne_plus_proposer: string[];
  corbeille: CorbeilleReglee | null;
  version: string;
  /** Mises à jour de Clean (spec 024) : `null` tant que la question du premier lancement n’a pas eu de réponse. */
  verifier_maj_clean: boolean | null;
  /** `false` pour la version portable. */
  installe: boolean;
}

/** Une version de Clean plus récente, trouvée sur GitHub (spec 024). */
export interface NouvelleVersion {
  version: string;
  actuelle: string;
  /** Les nouveautés du CHANGELOG, en Markdown simple. */
  notes: string;
  installable: boolean;
}

export interface AvanceeMiseAJourClean {
  recu: number;
  total: number | null;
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
// ---------- Entretien du PC (specs 010 à 014) ----------

export interface VolumeBilan {
  volume: string;
  libre: number;
  total: number;
}

export interface BilanVue {
  volumes: VolumeBilan[];
  recuperable: number | null;
  /** La part de `recuperable` qui se recrée seule (le chiffre de la barre latérale). */
  se_recree: number | null;
  mesure_le: number | null;
  corbeille: number | null;
  total_retire: number;
  logiciels_cherches_le: number | null;
  /** Les copies de travail fusionnées, d’après la dernière lecture de la session (spec 033). */
  depots?: { place: number; copies: number; lu_le: number } | null;
  /** Les comptes de l’écran Sécurité, d’après les lectures de la session (spec 034). */
  securite?: { secrets: number | null; exclusions_larges: number | null; programmes_reseau: number | null } | null;
}

export type EtatSante = "sain" | "avertissement" | "defaillant" | "inconnu";

export interface SanteVue {
  volume: string;
  support: string | null;
  etat: EtatSante;
  phrase: string;
  alerte: boolean;
}

export type Protection = "necessaire-a-clean" | "bloquee-par-l-editeur" | "partage" | "partie-de-windows";

/** La catégorie d'un programme (spec 019), donnée par le cœur. */
export type Categorie =
  | "pilote"
  | "composant-windows"
  | "jeux"
  | "ia"
  | "developpement"
  | "navigateur"
  | "communication"
  | "securite"
  | "stockage-en-ligne"
  | "video"
  | "audio"
  | "trois-d"
  | "photo"
  | "bureautique"
  | "utilitaire"
  | "autre";

export interface ProgrammeVue {
  id: string;
  nom: string;
  editeur: string | null;
  version: string | null;
  date: string | null;
  date_approximative: boolean;
  portee: "pour-vous" | "tous" | "store";
  taille_declaree: number | null;
  mesurable: boolean;
  /** Ce qui sera lancé, en clair. */
  geste: string | null;
  /** Pourquoi il n’y a pas de bouton « Désinstaller ». */
  refus: string | null;
  protection: Protection | null;
  lanceur: string | null;
  categorie: Categorie;
  /** Ancienne version installée à côté d’une plus récente (spec 021). */
  ancienne: AncienneVue | null;
  /** Son dossier, que « Ouvrir le dossier » montre dans l'Explorateur (spec 023). */
  dossier: string | null;
  /** Son emplacement, montré sur sa ligne ; pour une appli du Store, le dossier de son paquet. */
  emplacement: string | null;
  /** Dernier lancement connu, en secondes depuis 1970 (spec 029), et leur nombre. */
  derniere_utilisation: number | null;
  lancements: number | null;
  /** « menu » : d’après l’historique du menu Démarrer ; « approximative » : dossier de l’appli. */
  source_utilisation: "menu" | "approximative" | null;
  /** Composant dont d’autres programmes dépendent : jamais « pas utilisé ». */
  composant: boolean;
  /** Le rôle du catalogue des conseils (« lecteur PDF »). */
  role: string | null;
  conseil: ConseilVue | null;
}

/** Un conseil sur l’utilité d’un programme (spec 029). */
export interface ConseilVue {
  genre: "garder" | "preinstalle" | "doublon" | "inutilise";
  titre: string;
  raison: string;
}

/** Une inscription du Centre de sécurité de Windows (spec 029). */
export interface InscriptionVue {
  genre: "antivirus" | "pare-feu" | "anti-espions";
  nom: string;
  etat: string;
  chemin: string | null;
  orpheline: boolean;
  commande: string | null;
}

/** Une ancienne version : celle qui la remplace, son niveau et son conseil (spec 021). */
export interface AncienneVue {
  recente_id: string;
  /** La version récente, en clair (« Atelier 2027 28.0 »). */
  recente: string;
  niveau: "remplacee" | "a-verifier";
  conseil: string;
}

export interface ProgrammesVue {
  programmes: ProgrammeVue[];
  erreur_store: string | null;
}

export interface TailleProgramme {
  id: string;
  taille: number;
}

export type Lancement = { genre: "assistant" } | { genre: "adresse"; adresse: string } | { genre: "retiree" };

export interface DesinstallationVue {
  lancement: Lancement;
  code: number | null;
  message: string | null;
  encore_installe: boolean;
}

export interface ResteVue {
  /** Clé opaque, jamais un chemin. */
  cle: string;
  chemin: string;
  coche: boolean;
  deplacable: boolean;
  donnees: boolean;
  taille: number;
}

export type SourceDemarrage = "hkcu-run" | "hklm-run" | "hklm-run32" | "hkcu-dossier" | "hklm-dossier" | "strategie" | "tache";
export type EtatDemarrage = "activee" | "desactivee" | "inconnu";
export type NiveauDemarrage = "desactivable" | "a-garder" | "a-vous-de-voir";

export interface EntreeDemarrage {
  id: string;
  source: SourceDemarrage;
  nom: string;
  nom_affiche: string;
  commande: string;
  cible: string | null;
  cible_existe: boolean;
  script_inconnu: boolean;
  editeur: string | null;
  etat: EtatDemarrage;
  niveau: NiveauDemarrage;
  conseil: string;
  systeme: boolean;
  declencheurs: string[];
  pour_tous: boolean;
  reglable: boolean;
  reactive_seul: boolean;
  /** « gestionnaire », « planificateur »… quand Clean ne règle pas l’entrée. */
  ailleurs: string | null;
  categorie: Categorie;
  /** Programme introuvable, et son absence est sûre (spec 032, ADR 0013). */
  introuvable: boolean;
  /** Qui peut la retirer : Clean, vous par la commande, ou personne (stratégie). */
  retrait: "clean" | "a-la-main" | "aucun";
  /** Commandes pour la retirer vous-même, sauvegarde d’abord. */
  commandes_retrait: string[];
  /** Comment Clean la règle (spec 036) : sans droits, tâche de votre compte, par l’invite de Windows, ou jamais. */
  reglage: "clean" | "tache" | "administrateur" | "aucun";
  /** Verrouillée par le catalogue (protection, matériel) : Clean n’y touche pas. */
  verrouille: boolean;
}

/** Le résultat d’un réglage par l’invite de Windows ou d’un lot (spec 036). */
export interface LotDemarrage {
  faits: string[];
  refus: { id: string; nom: string; raison: string }[];
  invite_refusee: boolean;
}

/** Une entrée retirée par Clean, pas encore remise (spec 032). */
export interface RetireeDemarrage {
  id: string;
  nom: string;
  horodatage: number;
  /** Valeur du registre : « Remettre l’entrée » ; sinon un raccourci, dans la corbeille. */
  remettable: boolean;
}

// ---------- Sécurité (spec 034) ----------

export interface TrouvailleVue {
  cle: string;
  id: string;
  nom: string;
  fichier: string;
  ligne: number;
  occurrences: number;
  gravite: "a-proteger" | "a-surveiller" | "attendu";
  sorte: "identifiants" | "cles" | "historique" | "conversation" | "projet";
  raisons: string[];
  depot: string | null;
  regle: string | null;
  commandes: string[];
  conseil: string | null;
}

export interface SecretsVue {
  trouvailles: TrouvailleVue[];
  a_proteger: number;
  fichiers_lus: number;
  trop_gros: number;
  binaires: number;
  en_ligne: number;
  /** Refusés par Windows (ouverts ailleurs, droits) : pas lus. */
  illisibles: number;
  interrompue: boolean;
  projets: string[];
  date: number;
}

export interface DefenderVue {
  etat: {
    temps_reel: boolean;
    mode: "actif" | "passif" | "desactive" | "inconnu";
    age_definitions: number | null;
    derniere_analyse: number | null;
  } | null;
  erreur: string | null;
}

export interface ExclusionVue {
  genre: "chemin" | "extension" | "processus" | "adresse";
  valeur: string;
  classe: "large" | "chemin-absent" | "ciblee";
  explication: string;
  commandes: string[];
}

export interface ExclusionsVue {
  exclusions: ExclusionVue[];
  larges: number;
  date: number;
}

export interface EcouteVue {
  cle: string;
  protocole: string;
  port: number;
  adresses: string[];
  reseau: boolean;
  programme: string | null;
  chemin: string | null;
  systeme: boolean;
  /** Les services de Windows hébergés par ce processus (spec 037). */
  services: string[];
  /** L’avis : ce que c’est, et ce qu’il faut faire (spec 037). */
  avis: AvisEcoute;
  editeur: string | null;
  /** Le programme installé qui contient l’exécutable. */
  programme_installe: string | null;
  /** L’entrée de démarrage qui lance l’exécutable. */
  demarrage: string | null;
}

export interface AvisEcoute {
  verdict: "a-verifier" | "attendu" | "normal";
  titre: string;
  explication: string;
  conseils: string[];
}

export interface PortsVue {
  ecoutes: EcouteVue[];
  programmes_reseau: number;
  date: number;
}

// ---------- Dépôts git (spec 033) ----------

export type EtatCopieDepot = "dossier-disparu" | "fusionnee" | "modifiee" | "non-fusionnee" | "en-cours" | "verrouillee";
export type EtatBrancheDepot = "fusionnee" | "distante-disparue" | "non-fusionnee";

export interface CopieDepot {
  cle: string;
  chemin: string;
  branche: string | null;
  etat: EtatCopieDepot;
  fichiers_modifies: number;
  touchee_le: number | null;
  taille: number;
  proposee: boolean;
}

export interface BrancheDepot {
  cle: string;
  nom: string;
  sha: string;
  date: number;
  sujet: string;
  etat: EtatBrancheDepot;
  proposee: boolean;
}

export interface DepotVue {
  nom: string;
  chemin: string;
  defaut: string | null;
  synchronise_le: number | null;
  copies: CopieDepot[];
  branches: BrancheDepot[];
  erreur: string | null;
}

export interface BrancheRetiree {
  cle: string;
  depot: string;
  nom: string;
  sha: string;
  horodatage: number;
}

export interface DepotsVue {
  git_absent: boolean;
  racines: string[];
  depots: DepotVue[];
  place_proposee: number;
  copies_proposees: number;
  branches_proposees: number;
  retirees: BrancheRetiree[];
  /** La corbeille de chaque disque qui porte une copie proposée (absente : illisible, spec 042). */
  corbeilles: EtatCorbeille[];
}

export interface ResultatDepots {
  lignes: { nom: string; fait: boolean; message: string }[];
  libere: number;
}

export interface DemarrageVue {
  entrees: EntreeDemarrage[];
  erreur_taches: string | null;
  actives: number;
  desactivables: number;
  retirees: RetireeDemarrage[];
  /** Ce que Clean a désactivé et qui l’est encore (« Tout réactiver », spec 036). */
  a_reactiver: string[];
}

export interface LogicielVue {
  nom: string;
  nom_tronque: boolean;
  id: string;
  version: string;
  disponible: string;
  source: string;
  coche: boolean;
  ouvert: boolean;
  a_cocher_soi_meme: boolean;
  /** Épinglé dans winget, ou mis à jour seulement sur demande : jamais coché d'office. */
  explicite: boolean;
  categorie: Categorie;
}

export interface LogicielsVue {
  logiciels: LogicielVue[];
  ecartes: LogicielVue[];
  illisibles: number;
  /** Le tableau de winget n'a pas pu être lu : rien n'est proposé, l'écran le dit. */
  illisible: boolean;
  versions_inconnues: number | null;
  date: number;
  conditions: boolean;
  winget_absent: string | null;
}

export interface EtapeMiseAJour {
  id: string;
  etat: "en-cours" | "faite" | "redemarrage" | "echec" | "non-lancee";
  message: string | null;
  fait: number;
  total: number;
}

export interface ResumeMisesAJour {
  faites: number;
  redemarrage: number;
  ouverts: string[];
  echecs: number;
  non_lancees: number;
  redemarre: boolean;
}

export interface PiloteInstalle {
  peripherique: string;
  version: string | null;
  date: string | null;
}

export interface Pilote {
  titre: string;
  classe: string;
  fabricant: string | null;
  modele: string | null;
  date: string | null;
  version_titre: string | null;
  taille: number | null;
  installe: PiloteInstalle | null;
  installe_le: string | null;
  comparaison: "plus-recent" | "meme-date" | "plus-ancien" | "inconnue";
  micrologiciel: boolean;
  avertissement: string | null;
}

export interface RecherchePilotes {
  pilotes: Pilote[];
  gere: boolean;
  note: string | null;
}

/** Outils de Windows qu’on peut ouvrir (liste fermée, côté cœur : `outils.rs`). */
export type Outil =
  | "gestionnaire"
  | "gestionnaire-processus"
  | "planificateur"
  | "applis"
  | "applis-demarrage"
  | "windows-update"
  | "windows-update-accueil"
  | "stockage"
  | "app-installer"
  | "optimiser-lecteurs"
  | "options-performances"
  | "moniteur-ressources"
  | "alimentation"
  | "securite"
  // Spec 020, lot B.
  | "fiabilite"
  | "gestionnaire-peripheriques"
  | "observateur-evenements"
  | "options-alimentation"
  | "indexation"
  | "msconfig"
  | "disques-volumes"
  | "affichage-avance"
  | "graphiques"
  | "mode-jeu"
  | "captures"
  | "proxy"
  | "optimisation-distribution"
  | "recuperation"
  | "mises-a-jour-facultatives"
  | "economiseur"
  | "effets-visuels"
  | "analyse-antivirus"
  // Spec 034.
  | "pare-feu"
  | "services";

// ---------- Vitesse du PC (spec 015) ----------
/** Jamais une note : « Non lu » n’est jamais présenté comme « En ordre ». */
export type VerdictVitesse = "a-regler" | "a-vous-de-voir" | "non-lu" | "en-ordre";

export interface ProgrammeVitesse {
  nom: string;
  processus: number;
  /** Jeu de travail privé, en octets. */
  memoire: number;
  /** Part du processeur de toute la machine pendant la mesure, en %. */
  processeur: number;
}

export interface ConstatVitesse {
  id: string;
  nom: string;
  verdict: VerdictVitesse;
  valeur: string;
  phrase: string;
  seuil: string;
  /** Un outil de Windows (liste fermée) ou un écran de Clean (`ecran:<nom>`). */
  action: { libelle: string; outil: string } | null;
  programmes: ProgrammeVitesse[];
  /** La mesure et le seuil de Clean en fractions de 0 à 1 (spec 017), quand un nombre existe. */
  jauge: { part: number; seuil: number | null } | null;
  /** Le geste que Clean peut faire lui-même (spec 020, lot E), quand la mesure le justifie. */
  geste: GesteVue | null;
}

/** Les trois gestes de l’écran Vitesse (spec 020, ADR 0010) : une liste fermée. */
export type GesteVitesse = "plan-equilibre" | "reactiver-trim" | "analyse-defender";

export interface GesteVue {
  id: GesteVitesse;
  libelle: string;
  /** Ce que dit la confirmation, avant le geste. */
  confirmation: string;
  /** Windows demande les droits administrateur (invite UAC). */
  droits: boolean;
  /** La commande lancée, montrée repliée dans la confirmation (spec 022). */
  commande: string | null;
}

/** La durée des démarrages, lue par l’aide élevée (spec 020, lot D, ADR 0009). */
export interface DureeDemarrage {
  /** Du plus récent au plus ancien ; dates en secondes depuis 1970. */
  demarrages: { date: number; duree_ms: number; apres_session_ms: number }[];
  arrets: { date: number; duree_ms: number }[];
  /** Du plus long retard total au plus court ; dix au plus. */
  ralentisseurs: {
    nom: string;
    genre: "programme" | "pilote" | "service" | "peripherique" | "arret-service";
    retard_ms: number;
    fois: number;
    derniere: number;
  }[];
}

export interface VitesseVue {
  constats: ConstatVitesse[];
  a_regler: number;
  /** Avec la mesure du processeur (l’écran) ou sans (le bilan). */
  processus: boolean;
  date: number;
}

export interface Api {
  /** Icônes des programmes en `data:` URL, par clés opaques (spec 018) ; `null` si aucune. */
  icones(cles: string[]): Promise<(string | null)[]>;
  catalogue(): Promise<RegleVue[]>;
  derniereMesure(): Promise<MesureSauvee | null>;
  mesurer(surLigne: (l: LigneMesure) => void): Promise<MesureSauvee>;
  espace(): Promise<Espace>;
  etatCorbeille(): Promise<EtatCorbeille>;
  /** « regle » (tout ce qu’on peut vider) ou « regle/cle » (un emplacement). */
  preparer(choix: string[], laisser?: boolean, surAvancee?: (a: AvanceeApercu) => void): Promise<ApercuVue>;
  /** Demande aux programmes qui bloquaient l'aperçu `id` de se fermer (ADR 0011). */
  fermerBloquants(id: number): Promise<Fermeture>;
  /** Laisse de côté ce que retiennent les programmes ouverts, sans remesurer (spec 025). */
  laisserDeCote(id: number): Promise<ApercuVue>;
  /** Relit les programmes ouverts, sans remesurer (spec 028). */
  reverifier(id: number): Promise<ApercuVue>;
  executer(id: number, surAvancement: (a: Avancement) => void): Promise<RapportVue>;
  journal(): Promise<EntreeJournal[]>;
  demanderVidage(): Promise<DemandeVidage>;
  viderCorbeille(jeton: number, surAvancee?: (a: AvanceeVidage) => void): Promise<number>;
  ouvrirCorbeille(): Promise<void>;
  /** Ouvre l’outil d’une règle ou d’un emplacement (lanceur de jeux) : le lien vient du catalogue. */
  ouvrirLien(regle: string, cle: string | null): Promise<void>;
  /** Ouvre un emplacement du Nettoyage dans l'Explorateur (spec 028). */
  ouvrirEmplacement(regle: string, cle: string): Promise<void>;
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
  reglerConservation(jours: number): Promise<void>;
  reglerScanOuverture(actif: boolean): Promise<void>;
  /** Spec 024 : à l’ouverture, le cœur ne contacte GitHub qu’avec votre accord. */
  verifierMiseAJourClean(ouverture: boolean): Promise<NouvelleVersion | null>;
  installerMiseAJourClean(surAvancee: (a: AvanceeMiseAJourClean) => void): Promise<void>;
  ouvrirPageVersion(): Promise<void>;
  reglerVerifMajClean(actif: boolean): Promise<void>;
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
  // Entretien du PC (specs 010 à 014). Rien n’est cherché sur le réseau sans clic.
  bilan(): Promise<BilanVue>;
  santeDisques(): Promise<SanteVue[]>;
  programmes(): Promise<ProgrammesVue>;
  mesurerProgrammes(surTaille: (t: TailleProgramme) => void): Promise<void>;
  desinstallerProgramme(id: string): Promise<DesinstallationVue>;
  /** Ouvre le dossier d'un programme dans l'Explorateur (spec 023), revérifié par le cœur. */
  ouvrirDossierProgramme(id: string): Promise<void>;
  /** Les inscriptions du Centre de sécurité de Windows et les orphelines (spec 029). */
  inscriptionsSecurite(): Promise<InscriptionVue[]>;
  verifierProgramme(id: string): Promise<boolean>;
  restesProgramme(id: string): Promise<ResteVue[]>;
  preparerRestes(id: string, cles: string[]): Promise<ApercuVue>;
  demarrage(): Promise<DemarrageVue>;
  reglerDemarrage(id: string, activer: boolean): Promise<EtatDemarrage>;
  /** Règle des entrées par l’invite de Windows, une seule invite (spec 036, ADR 0016). */
  reglerDemarrageEleve(ids: string[], activer: boolean): Promise<LotDemarrage>;
  /** Désactive les entrées conseillées (`activer` faux) ou réactive ce que Clean a désactivé. */
  lotDemarrage(activer: boolean): Promise<LotDemarrage>;
  /** Retire une entrée dont le programme est introuvable ; rend la phrase à afficher. */
  retirerDemarrage(id: string): Promise<string>;
  remettreDemarrage(id: string): Promise<string>;
  depots(): Promise<DepotsVue>;
  nettoyerDepots(cles: string[]): Promise<ResultatDepots>;
  remettreBranche(cle: string): Promise<string>;
  chercherSecrets(): Promise<SecretsVue>;
  annulerSecrets(): Promise<void>;
  etatDefender(): Promise<DefenderVue>;
  /** `null` : invite refusée, rien n’a été lu. */
  lireExclusions(): Promise<ExclusionsVue | null>;
  ports(): Promise<PortsVue>;
  ouvrirDossierSecurite(cle: string): Promise<void>;
  chercherLogiciels(accepterSources: boolean): Promise<LogicielsVue>;
  annulerLogiciels(): Promise<void>;
  nePlusProposer(id: string, oui: boolean): Promise<void>;
  mettreAJourLogiciels(ids: string[], accepterLicences: boolean, surEtape: (e: EtapeMiseAJour) => void): Promise<ResumeMisesAJour>;
  arreterMisesAJour(): Promise<void>;
  chercherPilotes(): Promise<RecherchePilotes>;
  annulerPilotes(): Promise<void>;
  /** Lecture seule : aucun réglage n’est changé (spec 015). */
  mesurerVitesse(processus: boolean): Promise<VitesseVue>;
  annulerVitesse(): Promise<void>;
  ouvrirOutil(outil: Outil): Promise<void>;
  /** Un geste proposé par la dernière mesure (spec 020) ; rend ce qui a été fait, en une phrase. */
  faireGesteVitesse(geste: GesteVitesse): Promise<string>;
  /** La durée des démarrages, par l’invite UAC ; `null` si l’invite est refusée. */
  lireDureeDemarrage(): Promise<DureeDemarrage | null>;
}
