// Faux cœur de l'écran « Sécurité » (spec 034) pour le mode « essai ». Trouvailles inventées et
// anonymisées, **sans aucune valeur** (le vrai cœur n'en rend jamais) : rien n'est lu ni réglé.
// Sans scénario : peu de choses ; `?scenario=securite` : toutes les sortes de trouvailles,
// d'exclusions et d'écoutes ; `securite-vide` : rien à signaler ; `exclusions-refusees` : l'invite
// de Windows est refusée ; `securite-echec` : secrets et ports illisibles ; `ports-echec` : ports
// illisibles, rien d'autre à signaler ; `secrets-lents` : recherche assez longue pour l'arrêter.
import type { DefenderVue, EcouteVue, ExclusionVue, ExclusionsVue, PortsVue, SecretsVue, TrouvailleVue } from "./types";

const P = String.raw`C:\Users\Utilisateur`;
const attendre = (ms: number) => new Promise((r) => setTimeout(r, ms));
const maintenant = () => Math.floor(Date.now() / 1000);

interface Contexte {
  scenario: string;
  noter: (commande: string, args?: unknown) => void;
}

function trouvaille(t: Partial<TrouvailleVue> & Pick<TrouvailleVue, "cle" | "nom" | "fichier" | "gravite" | "sorte" | "raisons">): TrouvailleVue {
  return { id: "github", ligne: 1, occurrences: 1, depot: null, regle: null, commandes: [], conseil: null, ...t };
}

const TOUTES: TrouvailleVue[] = [
  trouvaille({
    cle: "s0",
    id: "github",
    nom: "Jeton GitHub",
    fichier: String.raw`${P}\Projets\projet-a\.env`,
    ligne: 3,
    gravite: "a-proteger",
    sorte: "projet",
    depot: String.raw`${P}\Projets\projet-a`,
    raisons: ["Fichier suivi par git\u00a0: le secret part avec chaque envoi du dépôt."],
    commandes: [String.raw`git -C '${P}\Projets\projet-a' rm --cached -- '.env'`, String.raw`Add-Content -LiteralPath '${P}\Projets\projet-a\.gitignore' -Value '/.env'`],
    conseil: "Changez-le chez son fournisseur (GitHub)\u00a0: le retirer du dépôt ne suffit pas, il reste dans l’historique.",
  }),
  trouvaille({
    cle: "s1",
    id: "cle-privee",
    nom: "Clé privée sans phrase de passe",
    fichier: String.raw`${P}\.ssh\id_ed25519`,
    gravite: "a-proteger",
    sorte: "cles",
    raisons: ["Clé privée sans phrase de passe\u00a0: qui copie le fichier peut s’en servir."],
    commandes: [String.raw`ssh-keygen -p -f '${P}\.ssh\id_ed25519'`],
  }),
  trouvaille({
    cle: "s2",
    id: "valeur",
    nom: "Mot de passe ou clé en clair",
    fichier: String.raw`D:\Partage\projet-b\.env`,
    ligne: 7,
    gravite: "a-proteger",
    sorte: "projet",
    raisons: ["Lisible par les autres comptes de ce PC."],
    commandes: [String.raw`icacls 'D:\Partage\projet-b\.env' /inheritance:r /grant:r "${"$"}{env:USERNAME}:F"`],
  }),
  trouvaille({
    cle: "s3",
    id: "anthropic",
    nom: "Clé d’API Anthropic",
    fichier: String.raw`${P}\AppData\Roaming\Microsoft\Windows\PowerShell\PSReadLine\ConsoleHost_history.txt`,
    ligne: 412,
    gravite: "a-surveiller",
    sorte: "historique",
    raisons: ["Historique des commandes de PowerShell\u00a0: le secret y reste en clair."],
  }),
  trouvaille({
    cle: "s4",
    id: "openai",
    nom: "Clé d’API OpenAI",
    fichier: String.raw`${P}\.claude\projects\projet-a\conversation.jsonl`,
    ligne: 88,
    occurrences: 3,
    gravite: "a-surveiller",
    sorte: "conversation",
    regle: "claude-conversations",
    raisons: ["Conversation d’un outil d’IA\u00a0: le secret y reste en clair. Le Nettoyage peut la retirer."],
  }),
  trouvaille({
    cle: "s5",
    id: "valeur",
    nom: "Mot de passe ou clé en clair",
    fichier: String.raw`${P}\.aws\credentials`,
    ligne: 3,
    gravite: "attendu",
    sorte: "identifiants",
    raisons: ["Fichier d’identifiants de l’outil, réservé à votre compte."],
  }),
];

const EXCLUSIONS: ExclusionVue[] = [
  {
    genre: "chemin",
    valeur: String.raw`${P}\Downloads`,
    classe: "large",
    explication: "Tout ce qui s’y trouve échappe à l’analyse\u00a0: un logiciel malveillant téléchargé ou lancé depuis là n’est pas vu.",
    commandes: [String.raw`Remove-MpPreference -ExclusionPath '${P}\Downloads'`],
  },
  {
    genre: "extension",
    valeur: ".exe",
    classe: "large",
    explication: "Tout fichier .exe, où qu’il soit, échappe à l’analyse.",
    commandes: ["Remove-MpPreference -ExclusionExtension '.exe'"],
  },
  {
    genre: "chemin",
    valeur: String.raw`D:\Ancien\machine-virtuelle`,
    classe: "chemin-absent",
    explication: "Ce dossier n’existe plus\u00a0: l’exclusion ne sert à rien.",
    commandes: [String.raw`Remove-MpPreference -ExclusionPath 'D:\Ancien\machine-virtuelle'`],
  },
  { genre: "chemin", valeur: String.raw`${P}\Projets\projet-a\target`, classe: "ciblee", explication: "Un dossier précis, exclu pour un programme ou un projet.", commandes: [] },
];

const ARRETER = "Pour l’arrêter tout de suite\u00a0: Gestionnaire des tâches, onglet Détails, clic droit sur le programme, Fin de tâche. Clean ne ferme jamais un programme de force.";

function ecoute(e: Partial<EcouteVue> & Pick<EcouteVue, "cle" | "port">): EcouteVue {
  return {
    protocole: "TCP",
    adresses: ["0.0.0.0", "::"],
    reseau: true,
    programme: null,
    chemin: null,
    systeme: true,
    services: [],
    avis: { verdict: "normal", titre: "Composant de Windows", explication: "Un composant de Windows écoute ce port.", conseils: [] },
    editeur: null,
    programme_installe: null,
    demarrage: null,
    ...e,
  };
}

const ECOUTES: EcouteVue[] = [
  ecoute({
    cle: "p0",
    port: 8080,
    programme: "serveur-local",
    chemin: String.raw`${P}\Outils\serveur-local.exe`,
    systeme: false,
    editeur: "Exemple Logiciels",
    programme_installe: "Serveur local",
    demarrage: "hkcu-run:Messagerie",
    avis: {
      verdict: "a-verifier",
      titre: "Programme ouvert au réseau",
      explication: "Clean ne connaît pas ce programme\u00a0: les autres appareils du réseau peuvent s’y connecter.",
      conseils: ["Vérifiez que vous reconnaissez ce programme et son éditeur\u00a0; si vous ne vous en servez pas, désinstallez-le depuis Programmes.", ARRETER],
    },
  }),
  ecoute({
    cle: "p7",
    port: 8443,
    programme: "serveur-local",
    chemin: String.raw`${P}\Outils\serveur-local.exe`,
    systeme: false,
    avis: { verdict: "attendu", titre: "Programme limité à ce PC", explication: "Seul ce PC peut s’y connecter.", conseils: [] },
  }),
  ecoute({
    cle: "p6",
    port: 3389,
    programme: "svchost",
    services: ["Services Bureau à distance"],
    avis: {
      verdict: "a-verifier",
      titre: "Bureau à distance",
      explication: "Permet de prendre la main sur ce PC depuis un autre. Il est ouvert au réseau.",
      conseils: ["Si vous ne vous connectez pas à ce PC à distance, coupez-le dans Paramètres, Système, Bureau à distance."],
    },
  }),
  ecoute({
    cle: "p1",
    port: 27036,
    programme: "Lanceur de jeux",
    chemin: String.raw`C:\Program Files (x86)\Lanceur\lanceur.exe`,
    systeme: false,
    avis: { verdict: "attendu", titre: "Lanceur de jeux", explication: "Le lanceur écoute pour le jeu à distance entre vos PC.", conseils: [] },
  }),
  ecoute({
    cle: "p2",
    port: 5173,
    adresses: ["127.0.0.1"],
    reseau: false,
    programme: "node",
    chemin: String.raw`C:\Program Files\nodejs\node.exe`,
    systeme: false,
    avis: { verdict: "attendu", titre: "Serveur de développement", explication: "Un serveur lancé par un environnement de développement. Seul ce PC peut s’y connecter.", conseils: [] },
  }),
  ecoute({ cle: "p3", port: 135, programme: "svchost", avis: { verdict: "normal", titre: "Appel de procédure distante (RPC)", explication: "Windows s’en sert pour faire parler ses services entre eux.", conseils: [] } }),
  ecoute({ cle: "p4", port: 445, avis: { verdict: "normal", titre: "Partage de fichiers (SMB)", explication: "Le partage de fichiers et d’imprimantes de Windows.", conseils: [] } }),
  ecoute({
    cle: "p5",
    protocole: "UDP",
    port: 5353,
    adresses: ["0.0.0.0"],
    programme: "svchost",
    services: ["Client DNS"],
    avis: { verdict: "normal", titre: "Découverte des appareils (mDNS)", explication: "Trouve les imprimantes, écrans et enceintes du réseau local.", conseils: [] },
  }),
];

export function securiteSimulee(c: Contexte) {
  const { scenario, noter } = c;
  const tout = scenario === "securite";
  const vide = ["securite-vide", "ports-echec", "secrets-lents"].includes(scenario);
  let secrets: SecretsVue | null = null;
  let exclusions: ExclusionsVue | null = null;
  let ports: PortsVue | null = null;
  let annule = false;

  return {
    async chercherSecrets(): Promise<SecretsVue> {
      noter("chercher_secrets");
      annule = false;
      await attendre(scenario === "secrets-lents" ? 3000 : 300);
      if (scenario === "securite-echec") throw "Une recherche des secrets est déjà en cours.";
      const trouvailles = vide ? [] : tout ? TOUTES : TOUTES.filter((t) => t.gravite !== "a-proteger");
      secrets = {
        trouvailles,
        a_proteger: trouvailles.filter((t) => t.gravite === "a-proteger").length,
        fichiers_lus: 196,
        trop_gros: tout ? 3 : 0,
        binaires: 0,
        en_ligne: tout ? 1 : 0,
        illisibles: tout ? 2 : 0,
        interrompue: annule,
        projets: vide ? [] : [String.raw`${P}\Projets`],
        date: maintenant(),
      };
      return secrets;
    },
    async annulerSecrets() {
      noter("annuler_secrets");
      annule = true;
    },
    async etatDefender(): Promise<DefenderVue> {
      noter("etat_defender");
      await attendre(100);
      return { etat: { temps_reel: true, mode: "actif", age_definitions: tout ? 9 : 0, derniere_analyse: maintenant() - 3 * 86_400 }, erreur: null };
    },
    async lireExclusions(): Promise<ExclusionsVue | null> {
      noter("lire_exclusions");
      await attendre(200);
      if (scenario === "exclusions-refusees") return null;
      const liste = vide ? [] : tout ? EXCLUSIONS : EXCLUSIONS.filter((e) => e.classe === "ciblee");
      exclusions = { exclusions: liste, larges: liste.filter((e) => e.classe === "large").length, date: maintenant() };
      return exclusions;
    },
    async ports(): Promise<PortsVue> {
      noter("ports");
      await attendre(150);
      if (scenario === "securite-echec" || scenario === "ports-echec") throw "Windows n’a pas rendu la liste des ports.";
      const ecoutes = vide ? ECOUTES.filter((e) => e.avis.verdict === "normal") : tout ? ECOUTES : ECOUTES.filter((e) => !["p0", "p6", "p7"].includes(e.cle));
      const reseau = new Set(ecoutes.filter((e) => e.reseau && !e.systeme).map((e) => e.chemin)).size;
      ports = { ecoutes, programmes_reseau: reseau, date: maintenant() };
      return ports;
    },
    async ouvrirDossierSecurite(cle: string) {
      noter("ouvrir_dossier_securite", { cle });
    },
    resume() {
      if (!secrets && !exclusions && !ports) return null;
      return {
        secrets: secrets && !secrets.interrompue ? secrets.a_proteger : null,
        exclusions_larges: exclusions?.larges ?? null,
        programmes_reseau: ports?.programmes_reseau ?? null,
      };
    },
  };
}
