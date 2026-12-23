// Panneau « Activités » (spec 025) : les gestes longs (mise à la corbeille, vidage, file des
// mises à jour) se suivent ici, sur tous les écrans, sans bloquer la navigation. Chaque activité
// dit l'action en cours, son pourcentage, le temps écoulé et restant, et ses étapes à déplier.
import { type EcranCompte, finProgresNav, progresNav } from "./nav-comptes";
import { pourcentage, restant, restantTexte, temps } from "./activite-calcul";
import { $, etat } from "./etat";
import { echapper } from "./format";
import { I } from "./icones";

export type EtatEtape = "fait" | "en-cours" | "a-venir" | "echec" | "saute";

export interface Etape {
  nom: string;
  etat: EtatEtape;
  /** Précision courte : « 1,2 Go », « échec : … ». */
  detail?: string;
}

export interface Avancee {
  fait?: number;
  /** `null` : total inconnu (seul le temps écoulé est montré). */
  total?: number | null;
  action?: string;
  etapes?: Etape[];
}

export interface Fin {
  titre: string;
  ton?: "succes" | "info" | "erreur";
  /** Une phrase, toujours visible : « 8 éléments mis à la corbeille, 312 Mo non retirés ». */
  resume?: string;
  /** HTML déjà échappé : l'étape suivante, toujours visible sous le résumé ([data-suite]). */
  suite?: string;
  /** HTML déjà échappé : le bilan détaillé, replié derrière « Voir le détail ». */
  corps?: string;
  /** HTML : des boutons en plus de « Fermer ». */
  actions?: string;
  /** Appelé quand vous fermez l'activité. */
  surFermer?: () => void;
}

const LIBELLES: Record<EtatEtape, string> = {
  fait: "fait",
  "en-cours": "en cours",
  "a-venir": "à venir",
  echec: "échec",
  saute: "non lancé",
};

/** Une activité du panneau. */
export class Activite {
  readonly id: string;
  readonly titre: string;
  private debut = Date.now();
  private fait = 0;
  private total: number | null = null;
  private action = "";
  private etapes: Etape[] = [];
  private finie = false;
  private noeud: HTMLElement;

  /** L'écran dont le compteur suit ce geste (spec 040) : celui où il a été lancé. */
  private ecranNav: EcranCompte | null;

  constructor(id: string, titre: string, actions = "") {
    this.id = id;
    this.titre = titre;
    const ecran = id === "vidage" ? "journal" : etat.ecran;
    this.ecranNav = ecran === "bilan" || ecran === "reglages" ? null : ecran;
    const ancien = document.querySelector(`[data-activite="${id}"]`);
    ancien?.remove();
    this.noeud = document.createElement("article");
    this.noeud.className = "activite";
    this.noeud.dataset.activite = id;
    this.noeud.dataset.etat = "en-cours";
    this.noeud.setAttribute("aria-label", titre);
    this.noeud.innerHTML = `<div class="activite__tete">
        <p class="activite__titre"><strong>${echapper(titre)}</strong><span class="activite__action" data-action-en-cours></span></p>
        <span class="activite__pourcent chiffre" data-pourcent></span>
      </div>
      <div class="progression" role="progressbar" aria-label="${echapper(titre)}" aria-valuemin="0" aria-valuemax="100" data-barre><i></i></div>
      <p class="activite__temps ui-note"><span data-ecoule></span><span data-restant></span></p>
      <div class="activite__pied">
        <div class="activite__actions" data-actions>${actions}</div>
        <button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-deplier aria-expanded="false" hidden>Voir les étapes</button>
      </div>
      <ol class="activite__etapes" data-etapes data-repli hidden></ol>
      <p class="sr-only" role="status" data-annonce></p>`;
    const deplier = $<HTMLButtonElement>("[data-deplier]", this.noeud);
    deplier.addEventListener("click", () => this.deplier(deplier.getAttribute("aria-expanded") !== "true"));
    panneau().prepend(this.noeud);
    panneau().hidden = false;
    actives.add(this);
    demarrerHorloge();
    if (this.ecranNav) progresNav(this.ecranNav, `activite:${id}`, titre, 0, null);
    this.rendre();
    $("[data-annonce]", this.noeud).textContent = `${titre} commencée.`;
  }

  /** Déplie ou replie les étapes (et le bilan, une fois finie). */
  private deplier(ouvert: boolean) {
    const bouton = $<HTMLButtonElement>("[data-deplier]", this.noeud);
    bouton.setAttribute("aria-expanded", String(ouvert));
    const quoi = this.finie ? "le détail" : "les étapes";
    bouton.textContent = ouvert ? `Masquer ${quoi}` : `Voir ${quoi}`;
    for (const n of this.noeud.querySelectorAll<HTMLElement>("[data-repli]")) n.hidden = !ouvert;
  }

  /** Met à jour l'avancée ; ce qui n'est pas donné reste tel quel. */
  avancer(a: Avancee) {
    if (this.finie) return;
    if (a.fait !== undefined) this.fait = Math.max(this.fait, a.fait);
    if (a.total !== undefined) this.total = a.total;
    if (a.action !== undefined) this.action = a.action;
    if (a.etapes) this.etapes = a.etapes;
    if (this.ecranNav) progresNav(this.ecranNav, `activite:${this.id}`, this.titre, this.fait, this.total);
    this.rendre();
  }

  /** Le texte des temps : écoulé, et restant quand le total est connu. */
  rendreTemps() {
    const ecoule = Date.now() - this.debut;
    $("[data-ecoule]", this.noeud).textContent = `Écoulé\u00a0: ${temps(ecoule)}`;
    const r = $("[data-restant]", this.noeud);
    if (this.finie || this.total === null) r.textContent = "";
    else r.textContent = `Reste\u00a0: ${restantTexte(restant(ecoule, this.fait, this.total))}`;
  }

  private rendre() {
    const p = pourcentage(this.fait, this.total);
    const barre = $<HTMLElement>("[data-barre]", this.noeud);
    barre.classList.toggle("progression--continue", p === null && !this.finie);
    if (p === null) {
      barre.removeAttribute("aria-valuenow");
      barre.setAttribute("aria-valuetext", this.action || "en cours");
    } else {
      barre.setAttribute("aria-valuenow", String(p));
      barre.setAttribute("aria-valuetext", `${p}\u00a0%`);
    }
    $<HTMLElement>("i", barre).style.width = p === null ? "" : `${p}%`;
    $("[data-pourcent]", this.noeud).textContent = p === null ? "" : `${p}\u00a0%`;
    $("[data-action-en-cours]", this.noeud).textContent = this.action;
    this.rendreTemps();
    const liste = $("[data-etapes]", this.noeud);
    $("[data-deplier]", this.noeud).hidden = this.etapes.length === 0 && !this.noeud.querySelector("[data-bilan]");
    liste.setAttribute("aria-label", `Étapes : ${this.titre}`);
    liste.innerHTML = this.etapes
      .map(
        (e) =>
          `<li data-etat="${e.etat}"><span class="activite__puce" aria-hidden="true"></span><span class="activite__etape">${echapper(e.nom)}</span><span class="ui-note">${echapper(e.detail ? `${LIBELLES[e.etat]} · ${e.detail}` : LIBELLES[e.etat])}</span></li>`,
      )
      .join("");
    const courante = liste.querySelector<HTMLElement>('[data-etat="en-cours"]');
    if (courante && !liste.hidden) courante.scrollIntoView({ block: "nearest" });
  }

  /** L'activité est finie : son bilan reste affiché jusqu'à « Fermer ». */
  terminer(f: Fin) {
    if (this.finie) return;
    this.finie = true;
    actives.delete(this);
    if (this.ecranNav) finProgresNav(this.ecranNav, `activite:${this.id}`);
    if (this.total !== null && f.ton !== "erreur") this.fait = this.total;
    this.action = "";
    this.rendre();
    this.noeud.dataset.etat = "fini";
    this.noeud.dataset.ton = f.ton ?? "succes";
    const icone = f.ton === "erreur" ? I.alerte : I.coche;
    $(".activite__titre", this.noeud).innerHTML =
      `<strong>${icone}${echapper(f.titre)}</strong><span class="activite__action">${echapper(this.titre)}</span>`;
    $("[data-pourcent]", this.noeud).textContent = "";
    if (f.resume) $("[data-barre]", this.noeud).insertAdjacentHTML("afterend", `<p class="activite__resume" data-resume>${echapper(f.resume)}</p>`);
    if (f.suite) $("[data-resume]", this.noeud).insertAdjacentHTML("afterend", `<div class="activite__suite" data-suite>${f.suite}</div>`);
    if (f.corps) $("[data-etapes]", this.noeud).insertAdjacentHTML("beforebegin", `<div class="activite__bilan" data-bilan data-repli hidden>${f.corps}</div>`);
    $("[data-deplier]", this.noeud).hidden = !f.corps && this.etapes.length === 0;
    this.deplier(false);
    $("[data-actions]", this.noeud).innerHTML =
      `${f.actions ?? ""}<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-fermer-activite>Fermer</button>`;
    $("[data-fermer-activite]", this.noeud).addEventListener("click", () => {
      this.fermer();
      f.surFermer?.();
    });
    $("[data-annonce]", this.noeud).textContent = `${this.titre}\u00a0: ${f.titre}.`;
  }

  /** Retire l'activité du panneau. */
  fermer() {
    actives.delete(this);
    if (this.ecranNav) finProgresNav(this.ecranNav, `activite:${this.id}`);
    this.noeud.remove();
    const p = panneau();
    if (!p.querySelector(".activite")) p.hidden = true;
  }

  get enCours() {
    return !this.finie;
  }

  /** Le nœud de l'activité, pour y brancher des boutons propres au geste. */
  get element() {
    return this.noeud;
  }
}

const actives = new Set<Activite>();
let horloge: number | null = null;

function panneau(): HTMLElement {
  return $("#activites");
}

/** Une seule horloge pour toutes les activités : les temps avancent chaque seconde. */
function demarrerHorloge() {
  if (horloge !== null) return;
  horloge = window.setInterval(() => {
    for (const a of actives) a.rendreTemps();
    if (!actives.size && horloge !== null) {
      window.clearInterval(horloge);
      horloge = null;
    }
  }, 1000);
}

/** Commence une activité (une seule par identifiant : la précédente est remplacée). */
export function demarrer(id: string, titre: string, actions = ""): Activite {
  return new Activite(id, titre, actions);
}

/** Les étapes d'une liste de noms, la `courante` en cours, celles d'avant faites. */
export function etapesDe(noms: string[], courante: number, fini = false): Etape[] {
  return noms.map((nom, i) => ({ nom, etat: fini || i < courante ? "fait" : i === courante ? "en-cours" : "a-venir" }));
}

/**
 * Le temps d'une recherche, à sa place dans l'écran (spec 025) : « Écoulé : 12 s · Reste :
 * environ 40 s ». S'arrête seul quand son élément disparaît de la page ou se cache.
 */
export class Chrono {
  private debut = Date.now();
  private fait = 0;
  private total: number | null = null;
  private minuteur: number;

  constructor(private cible: () => HTMLElement | null) {
    this.minuteur = window.setInterval(() => this.rendre(), 1000);
    this.rendre();
  }

  /** L'avancée : `total` à `null` quand il n'est pas connu (seul le temps écoulé est dit). */
  maj(fait: number, total: number | null) {
    this.fait = Math.max(this.fait, fait);
    this.total = total;
    this.rendre();
  }

  arreter() {
    window.clearInterval(this.minuteur);
  }

  private rendre() {
    const n = this.cible();
    if (!n?.isConnected || n.closest("[hidden]")) {
      this.arreter();
      return;
    }
    const ecoule = Date.now() - this.debut;
    const reste = this.total ? ` · Reste\u00a0: ${restantTexte(restant(ecoule, this.fait, this.total))}` : "";
    n.textContent = `Écoulé\u00a0: ${temps(ecoule)}${reste}`;
  }
}
