// Faux cœur de l'écran « Dépôts git » (spec 033) pour le mode « essai ». Dépôts inventés et
// anonymisés : rien n'est lu ni retiré. Sans scénario, un dépôt ; `?scenario=depots` : trois dépôts
// et toutes les sortes d'état ; `?scenario=git-absent` : git introuvable.
import type { BrancheDepot, BrancheRetiree, CopieDepot, DepotVue, DepotsVue, EntreeJournal, EtatCorbeille, ResultatDepots } from "./types";

const MO = 1024 ** 2;
const JOUR = 86_400;
const P = String.raw`C:\Users\Utilisateur\Projets`;
const attendre = (ms: number) => new Promise((r) => setTimeout(r, ms));
const maintenant = () => Math.floor(Date.now() / 1000);

interface Contexte {
  scenario: string;
  noter: (commande: string, args?: unknown) => void;
  journal: EntreeJournal[];
  corbeille: EtatCorbeille;
}

function copie(depot: string, nom: string, c: Partial<CopieDepot> & Pick<CopieDepot, "etat">): CopieDepot {
  const chemin = `${P}\\${depot}\\.claude\\worktrees\\${nom}`;
  const proposee = c.etat === "fusionnee" || c.etat === "dossier-disparu";
  return { cle: `copie|${chemin}`, chemin, branche: `claude/${nom}`, fichiers_modifies: 0, touchee_le: null, taille: 0, proposee, ...c };
}

function branche(nom: string, sha: string, age: number, sujet: string, etat: BrancheDepot["etat"]): BrancheDepot {
  return { cle: `branche|${nom}`, nom, sha, date: maintenant() - age * JOUR, sujet, etat, proposee: etat === "fusionnee" };
}

function depotsInventes(scenario: string): DepotVue[] {
  const t = maintenant();
  const site: DepotVue = {
    nom: "projet-a",
    chemin: `${P}\\projet-a`,
    defaut: "main",
    synchronise_le: t - 2 * JOUR,
    copies: [
      copie("projet-a", "tache-rapide", { etat: "fusionnee", taille: 412 * MO }),
      copie("projet-a", "essai-formulaire", { etat: "en-cours", taille: 380 * MO, touchee_le: t - 2 * JOUR }),
    ],
    branches: [branche("claude/menu-mobile", "3f9a1c2e", 40, "Menu en fenêtre étroite", "fusionnee"), branche("essai-couleurs", "9b0d77aa", 90, "Essai de couleurs", "non-fusionnee")],
    erreur: null,
  };
  if (scenario !== "depots") return [site];
  return [
    {
      ...site,
      copies: [...site.copies, copie("projet-a", "ancienne-tache", { etat: "dossier-disparu" })],
    },
    {
      nom: "projet-b",
      chemin: `${P}\\projet-b`,
      defaut: "main",
      synchronise_le: t - 30 * JOUR,
      copies: [
        copie("projet-b", "export-pdf", { etat: "fusionnee", taille: 1.2 * 1024 * MO }),
        copie("projet-b", "brouillon", { etat: "modifiee", fichiers_modifies: 3, taille: 640 * MO }),
        copie("projet-b", "refonte", { etat: "non-fusionnee", taille: 905 * MO }),
        copie("projet-b", "garde", { etat: "verrouillee", taille: 210 * MO }),
      ],
      branches: [
        branche("claude/export-pdf", "c41e0b93", 35, "Export en PDF", "fusionnee"),
        branche("codex/tri-liste", "71d2a0f4", 60, "Tri de la liste", "distante-disparue"),
      ],
      erreur: null,
    },
    { nom: "projet-c", chemin: `${P}\\projet-c`, defaut: null, synchronise_le: null, copies: [], branches: [branche("idee", "0a1b2c3d", 200, "Première idée", "non-fusionnee")], erreur: null },
  ];
}

export function depotsSimules(c: Contexte) {
  const { scenario, noter, journal, corbeille } = c;
  const retirees = new Set<string>();
  const remises: BrancheRetiree[] = [];
  let lu: DepotsVue | null = null;

  function vue(): DepotsVue {
    const depots = depotsInventes(scenario).map((d) => ({
      ...d,
      copies: d.copies.filter((x) => !retirees.has(`${d.chemin}|${x.cle}`)),
      branches: d.branches.filter((x) => !retirees.has(`${d.chemin}|${x.cle}`)),
    }));
    const copies = depots.flatMap((d) => d.copies.filter((x) => x.proposee));
    return {
      git_absent: false,
      racines: [P],
      depots,
      place_proposee: copies.reduce((s, x) => s + x.taille, 0),
      copies_proposees: copies.length,
      branches_proposees: depots.flatMap((d) => d.branches.filter((x) => x.proposee)).length,
      retirees: remises,
      corbeilles: scenario === "corbeille-illisible" ? [] : [{ ...corbeille }],
    };
  }

  /** Trouve la clé opaque dans la dernière lecture : `copie|…` ou `branche|nom`, préfixée du dépôt. */
  function trouver(cle: string) {
    for (const d of vue().depots) {
      const x = [...d.copies, ...d.branches].find((y) => y.cle === cle);
      if (x) return { d, x };
    }
    return null;
  }

  return {
    async depots(): Promise<DepotsVue> {
      noter("depots");
      await attendre(200);
      if (scenario === "git-absent") return { git_absent: true, racines: [P], depots: [], place_proposee: 0, copies_proposees: 0, branches_proposees: 0, retirees: [], corbeilles: [] };
      lu = vue();
      return lu;
    },
    async nettoyerDepots(cles: string[]): Promise<ResultatDepots> {
      noter("nettoyer_depots", { cles });
      await attendre(300);
      const lignes: ResultatDepots["lignes"] = [];
      let libere = 0;
      for (const cle of cles) {
        const t = trouver(cle);
        if (!t || !t.x.proposee) {
          lignes.push({ nom: cle.split("|").pop() ?? cle, fait: false, message: "L’élément a changé depuis l’aperçu\u00a0: laissé de côté." });
          continue;
        }
        const { d, x } = t;
        retirees.add(`${d.chemin}|${x.cle}`);
        if ("chemin" in x) {
          const nom = x.chemin.split("\\").pop() ?? x.chemin;
          const disparu = x.etat === "dossier-disparu";
          libere += disparu ? 0 : x.taille;
          corbeille.occupee += disparu ? 0 : x.taille;
          if (!disparu) journal.push({ horodatage: maintenant(), regle: "depots", nom: x.chemin, action: "corbeille", deplace: x.taille, saute: 0, libere: 0 });
          lignes.push({ nom, fait: true, message: disparu ? "Inscription retirée par git worktree prune." : "Dossier mis à la corbeille, inscription retirée." });
        } else {
          const horodatage = maintenant();
          remises.push({ cle: `${d.chemin}|${x.nom}`, depot: d.nom, nom: x.nom, sha: x.sha, horodatage });
          journal.push({ horodatage, regle: "depots", nom: `${d.nom} : ${x.nom}`, action: "branche-retiree", detail: `Branche retirée, dernier commit ${x.sha}`, deplace: 0, saute: 0, libere: 0 });
          lignes.push({ nom: x.nom, fait: true, message: `Branche retirée par git branch -d. Dernier commit ${x.sha} noté au journal.` });
        }
      }
      return { lignes, libere };
    },
    async remettreBranche(cle: string): Promise<string> {
      noter("remettre_branche", { cle });
      await attendre(100);
      const i = remises.findIndex((r) => r.cle === cle);
      if (i < 0) throw "Cette branche n’a pas été retirée par Clean, ou elle est déjà remise.";
      const r = remises[i];
      const chemin = cle.slice(0, cle.lastIndexOf("|"));
      remises.splice(i, 1);
      retirees.delete(`${chemin}|branche|${r.nom}`);
      journal.push({ horodatage: maintenant(), regle: "depots", nom: `${r.depot} : ${r.nom}`, action: "branche-remise", detail: `Branche recréée au commit ${r.sha}`, deplace: 0, saute: 0, libere: 0 });
      return `La branche ${r.nom} est remise au commit ${r.sha.slice(0, 8)}.`;
    },
    /** Pour le Bilan : seulement après une lecture faite dans la session. */
    resume(): { place: number; copies: number; lu_le: number } | null {
      if (!lu) return null;
      const v = vue();
      return { place: v.place_proposee, copies: v.copies_proposees, lu_le: maintenant() };
    },
  };
}
