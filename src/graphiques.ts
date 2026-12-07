// Visuels partagés (spec 017) : jauges, barres, barres segmentées, légendes, colonnes, frises
// d'étapes, schéma de flux et passage de version. HTML et CSS seulement, sans dépendance. Chaque
// visuel porteur d'information a un nom accessible qui dit les chiffres ; une couleur a toujours un
// nom ou une légende à côté. Aucun visuel ne calcule une note : il ne montre que ce qu'on lui donne.
import { echapper } from "./format";
import { I } from "./icones";
import { ecart } from "./reperes";

/** Une part bornée entre 0 et 1 (0 pour une valeur absurde). */
export const borne = (x: number) => (Number.isFinite(x) ? Math.min(1, Math.max(0, x)) : 0);
const pc = (x: number) => `${+(borne(x) * 100).toFixed(2)}%`;

/** Le ton d'un remplissage : la marque, l'attention (un seuil franchi), ou la marque adoucie. */
export type Ton = "marque" | "attention" | "doux";
export const TONS: Record<Ton, string> = {
  marque: "var(--primary)",
  attention: "var(--warning)",
  doux: "color-mix(in oklab, var(--primary) 40%, var(--muted))",
};

export interface PartJauge {
  part: number;
  ton?: Ton;
}

/**
 * Une jauge : une ou plusieurs parts mises bout à bout sur une piste, et un repère de seuil.
 * `nom` est lu par les lecteurs d'écran : il doit contenir les chiffres.
 */
export function jauge(o: { parts: PartJauge[]; seuil?: number | null; nom: string; epaisse?: boolean }): string {
  let reste = 1;
  const parts = o.parts
    .map((p) => {
      const largeur = Math.min(borne(p.part), reste);
      reste -= largeur;
      return largeur > 0
        ? `<i class="g-jauge__part" style="width:${pc(largeur)};background:${TONS[p.ton ?? "marque"]}"></i>`
        : "";
    })
    .join("");
  const seuil =
    o.seuil !== null && o.seuil !== undefined ? `<span class="g-jauge__seuil" style="left:${pc(o.seuil)}"></span>` : "";
  return `<div class="g-jauge${o.epaisse ? " g-jauge--epaisse" : ""}" role="img" aria-label="${echapper(o.nom)}"><div class="g-jauge__piste">${parts}</div>${seuil}</div>`;
}

/** Une barre fine de comparaison, décorative : le chiffre est écrit à côté. */
export function barre(part: number, couleur?: string): string {
  const fond = couleur ? `;background:${couleur}` : "";
  const largeur = part > 0 ? Math.max(borne(part), 0.02) : 0;
  return `<span class="g-barre" aria-hidden="true"><i style="width:${pc(largeur)}${fond}"></i></span>`;
}

export interface EntreeLegende {
  nom: string;
  /** Une couleur CSS (un jeton, `var(--f-ia)`). */
  couleur: string;
  /** Le chiffre, en jeton de texte (« 39,1 Go »). */
  texte?: string;
}

/** Une légende : la pastille de couleur, le nom, puis le chiffre. */
export function legende(entrees: EntreeLegende[]): string {
  return `<ul class="g-legende">${entrees
    .map(
      (e) =>
        `<li><span class="g-pastille" style="background:${e.couleur}"></span>${echapper(e.nom)}${e.texte ? ` <span class="g-legende__chiffre">${echapper(e.texte)}</span>` : ""}</li>`,
    )
    .join("")}</ul>`;
}

export interface Segment extends EntreeLegende {
  valeur: number;
  texte: string;
}

/**
 * Une barre segmentée : un tout partagé en parts, avec sa légende. Haute (28 px) quand elle porte
 * l'écran ou la carte, fine (8 px) au-dessus d'une liste qui donne déjà les chiffres.
 */
export function segments(o: { parts: Segment[]; nom: string; haute?: boolean; legende?: boolean }): string {
  const total = o.parts.reduce((s, p) => s + Math.max(0, p.valeur), 0);
  const blocs = total
    ? o.parts
        .filter((p) => p.valeur > 0)
        .map(
          (p) =>
            `<i style="flex-grow:${p.valeur / total};background:${p.couleur}" title="${echapper(`${p.nom}\u00a0: ${p.texte}`)}"></i>`,
        )
        .join("")
    : "";
  const nom = `${o.nom}\u00a0: ${o.parts.map((p) => `${p.nom} ${p.texte}`).join(", ")}`;
  return `<div class="g-segments${o.haute ? " g-segments--haute" : ""}" role="img" aria-label="${echapper(nom)}">${blocs}</div>${o.legende === false ? "" : legende(o.parts)}`;
}

export interface Colonne {
  /** L'étiquette courte de l'axe (« 3 déc. »). */
  etiquette: string;
  valeur: number;
  /** Le chiffre en clair (« 1,2 Go »), pour l'info-bulle et le nom accessible. */
  texte: string;
  /** Le chiffre seul, au sommet de la plus haute colonne (par défaut `texte`). */
  court?: string;
}

/**
 * Des colonnes sur une ligne de base, une seule série (la marque). Seule la plus haute porte son
 * chiffre ; les autres le donnent au survol et dans le nom accessible.
 */
export function colonnes(o: { points: Colonne[]; nom: string }): string {
  const max = Math.max(0, ...o.points.map((p) => p.valeur));
  const indiceMax = max > 0 ? o.points.findIndex((p) => p.valeur === max) : -1;
  const cols = o.points
    .map((p, i) => {
      const hauteur = max && p.valeur > 0 ? Math.max(0.04, p.valeur / max) : 0;
      const chiffre = i === indiceMax ? `<span class="g-colonnes__chiffre">${echapper(p.court ?? p.texte)}</span>` : "";
      return `<li title="${echapper(`${p.etiquette}\u00a0: ${p.texte}`)}"><span class="g-colonnes__barre" style="height:${pc(hauteur)}">${chiffre}</span></li>`;
    })
    .join("");
  const actifs = o.points.filter((p) => p.valeur > 0);
  const nom = `${o.nom}\u00a0: ${actifs.length ? actifs.map((p) => `${p.etiquette} ${p.texte}`).join(", ") : "rien"}`;
  const premier = o.points[0]?.etiquette ?? "";
  const dernier = o.points.at(-1)?.etiquette ?? "";
  return `<div class="g-colonnes" role="img" aria-label="${echapper(nom)}"><ol aria-hidden="true">${cols}</ol><div class="g-colonnes__axe" aria-hidden="true"><span>${echapper(premier)}</span><span>${echapper(dernier)}</span></div></div>`;
}

/**
 * Une frise d'étapes : les `faites` premières portent une coche ; la suivante est l'étape
 * courante, sauf si `enCours` est faux (le parcours s'arrête là, la suite est facultative).
 */
export function frise(etapes: string[], faites: number, nom = "Étapes", enCours = true): string {
  return `<ol class="g-frise" aria-label="${echapper(nom)}">${etapes
    .map((e, i) => {
      const etat = i < faites ? "fait" : i === faites && enCours ? "courante" : "a-venir";
      const marque = i < faites ? I.coche : `<span>${i + 1}</span>`;
      const courant = etat === "courante" ? ' aria-current="step"' : "";
      const fait = etat === "fait" ? '<span class="sr-only"> (fait)</span>' : "";
      return `<li class="g-frise__etape g-frise__etape--${etat}"${courant}><span class="g-frise__rond">${marque}</span><span class="g-frise__nom">${echapper(e)}${fait}</span></li>`;
    })
    .join("")}</ol>`;
}

export interface Noeud {
  titre: string;
  detail?: string;
  icone?: string;
}

/** Un schéma de flux de gauche à droite (de haut en bas sur une fenêtre étroite). */
export function flux(noeuds: Noeud[], nom: string): string {
  return `<ol class="g-flux" aria-label="${echapper(nom)}">${noeuds
    .map(
      (n, i) =>
        `<li class="g-flux__noeud">${n.icone ?? ""}<span class="g-flux__titre">${echapper(n.titre)}</span>${n.detail ? `<span class="g-flux__detail">${echapper(n.detail)}</span>` : ""}</li>${i < noeuds.length - 1 ? `<li class="g-flux__fleche" aria-hidden="true">${I.fleche}</li>` : ""}`,
    )
    .join("")}</ol>`;
}

/** « 1.2 → 1.3 » : la flèche est décorative, le lecteur d'écran entend « vers ». */
export function version(avant: string, apres: string, etiquettes?: { avant: string; apres: string }, mono = true): string {
  const e = (t?: string) => (t ? `<span class="g-version__etiquette">${echapper(t)}</span>` : "");
  const m = mono ? "mono " : "";
  const { commun, change } = mono ? ecart(avant, apres) : { commun: apres, change: "" };
  const nouvelle = `${echapper(commun)}${change ? `<mark class="g-version__change">${echapper(change)}</mark>` : ""}`;
  return `<span class="g-version">${e(etiquettes?.avant)}<span${mono ? ' class="mono"' : ""}>${echapper(avant)}</span>${I.fleche}<span class="sr-only"> vers </span>${e(etiquettes?.apres)}<span class="${m}g-version__nouvelle">${nouvelle}</span></span>`;
}
