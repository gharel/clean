// Repères des specs 018 et 019 : vignettes (icône lue dans Windows, sinon celle de la catégorie),
// écart entre deux versions, icône d'une classe de pilote, rangée de chiffres. Fonctions pures, en chaîne HTML : testées par Vitest, sans DOM.
import { echapper } from "./format";
import { I } from "./icones";
import type { Categorie } from "./types";

/** Le nom et l'icône de chaque catégorie de programme (spec 019). */
export const CATEGORIES: Record<Categorie, { nom: string; icone: string }> = {
  pilote: { nom: "Pilote et matériel", icone: I.puce },
  "composant-windows": { nom: "Composant de Windows", icone: I.couches },
  jeux: { nom: "Jeux", icone: I.jeux },
  ia: { nom: "IA", icone: I.ia },
  developpement: { nom: "Développement", icone: I.dev },
  navigateur: { nom: "Navigateur", icone: I.globe },
  communication: { nom: "Communication", icone: I.bulle },
  securite: { nom: "Sécurité", icone: I.bouclier },
  "stockage-en-ligne": { nom: "Stockage en ligne", icone: I.nuage },
  video: { nom: "Vidéo", icone: I.video },
  audio: { nom: "Musique et son", icone: I.musique },
  "trois-d": { nom: "3D et plans", icone: I.troisD },
  photo: { nom: "Photo et dessin", icone: I.photo },
  bureautique: { nom: "Bureautique", icone: I.document },
  utilitaire: { nom: "Utilitaire", icone: I.outil },
  autre: { nom: "Autre", icone: I.grille },
};

export interface Vignette {
  categorie: Categorie;
  /** La clé opaque à demander au cœur (`programme:…`) ; rien pour une vignette sans icône lue. */
  cle?: string | null;
  /** L'icône déjà reçue (`data:` URL) ; `null` : le cœur n'en a pas ; rien : pas encore demandée. */
  icone?: string | null;
}

/**
 * La vignette d'un programme : son icône lue dans Windows quand le cœur l'a (spec 018), sinon
 * l'icône de sa catégorie (spec 019). Décorative : le nom est écrit à côté.
 */
export function vignette(v: Vignette): string {
  // `data-lue` : l'icône est déjà connue (ou absente), inutile de la redemander au nouveau rendu.
  const attr = `data-categorie="${echapper(v.categorie)}"${v.cle ? ` data-icone="${echapper(v.cle)}"${v.icone !== undefined ? " data-lue" : ""}` : ""}`;
  if (v.icone) {
    return `<span class="vignette vignette--image" ${attr} aria-hidden="true"><img src="${echapper(v.icone)}" alt=""></span>`;
  }
  const cat = CATEGORIES[v.categorie] ?? CATEGORIES.autre;
  return `<span class="vignette vignette--icone" ${attr} aria-hidden="true">${cat.icone}</span>`;
}

/** La vignette d'une catégorie seule, sans icône à demander. */
export const vignetteCategorie = (c: Categorie): string => vignette({ categorie: c });

/** Une vignette dessinée d'une icône de l'interface (classe de pilote). */
export function vignetteIcone(icone: string): string {
  return `<span class="vignette vignette--icone" aria-hidden="true">${icone}</span>`;
}

/** Une rangée de vignettes qui se chevauchent, `max` au plus, puis « +N ». */
export function pile(vignettes: string[], nom: string, max = 6): string {
  if (!vignettes.length) return "";
  const reste = vignettes.length - max;
  return `<div class="pile" role="img" aria-label="${echapper(nom)}">${vignettes.slice(0, max).join("")}${
    reste > 0 ? `<span class="vignette vignette--reste" aria-hidden="true">+${reste}</span>` : ""
  }</div>`;
}

export interface Ecart {
  /** Le début de la nouvelle version, identique à l'ancienne. */
  commun: string;
  /** La suite, à mettre en évidence ; vide si les versions sont identiques ou ne se comparent pas. */
  change: string;
}

const SEPARATEUR = /([.\-+_ ])/;
const NOMBRE = /^\d+$/;

/** Deux morceaux de version égaux : en nombres (« 08 » = « 8 »), un morceau absent valant « 0 ». */
function egaux(a: string | undefined, b: string | undefined): boolean {
  const x = a ?? (b !== undefined && NOMBRE.test(b) ? "0" : undefined);
  const y = b ?? (a !== undefined && NOMBRE.test(a) ? "0" : undefined);
  if (x === undefined || y === undefined) return false;
  return NOMBRE.test(x) && NOMBRE.test(y) ? Number(x) === Number(y) : x === y;
}

/**
 * Ce qui change entre deux versions : la nouvelle, coupée au premier morceau qui diffère. Rien à
 * mettre en évidence quand l'une ne commence pas par un nombre (« Unknown », « < 1.2 », « v2 »).
 */
export function ecart(avant: string, apres: string): Ecart {
  const a = avant.trim().split(SEPARATEUR);
  const b = apres.trim().split(SEPARATEUR);
  const segA = a.filter((_, i) => i % 2 === 0);
  const segB = b.filter((_, i) => i % 2 === 0);
  if (!NOMBRE.test(segA[0] ?? "") || !NOMBRE.test(segB[0] ?? "")) return { commun: apres, change: "" };
  let i = 0;
  while (i < segB.length && egaux(segA[i], segB[i])) i++;
  if (i >= segB.length) return { commun: apres, change: "" };
  return { commun: b.slice(0, 2 * i).join(""), change: b.slice(2 * i).join("") };
}

/** L'icône d'une classe de pilote (le nom français que donne le cœur). */
export function iconeClasse(classe: string): string {
  const c = classe.toLocaleLowerCase("fr");
  const table: [string, string][] = [
    ["affichage", I.ecran],
    ["écran", I.ecran],
    ["son", I.son],
    ["réseau", I.wifi],
    ["bluetooth", I.bluetooth],
    ["micrologiciel", I.processeur],
    ["caméra", I.camera],
    ["imprimante", I.imprimante],
    ["stockage", I.disque],
    ["clavier", I.clavier],
    ["souris", I.souris],
    ["batterie", I.batterie],
    ["usb", I.usb],
    ["extension", I.piece],
  ];
  return table.find(([debut]) => c.startsWith(debut))?.[1] ?? I.puce;
}

export interface Chiffre {
  icone: string;
  n: number;
  texte: string;
}

/** Une rangée de chiffres avec icône (« 2 plus récents »), sans ceux à zéro. */
export function chiffres(liste: Chiffre[], nom: string): string {
  const montres = liste.filter((c) => c.n > 0);
  if (!montres.length) return "";
  return `<ul class="chiffres" aria-label="${echapper(nom)}">${montres
    .map((c) => `<li class="chiffres__un">${c.icone}<span class="chiffres__n">${c.n}</span> <span>${echapper(c.texte)}</span></li>`)
    .join("")}</ul>`;
}

/** Un badge avec son icône devant ses mots. */
export function badge(classe: string, icone: string, texte: string): string {
  return `<span class="ui-badge ${classe}">${icone}${texte}</span>`;
}
