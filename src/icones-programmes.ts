// Icônes des programmes (spec 018) : demandées au cœur par clés opaques, quand la vignette
// approche de l'écran, par lots de 64 au plus ; gardées en mémoire pour la session. Une vignette
// garde l'icône de sa catégorie tant que l'icône n'est pas là, ou si elle n'existe pas (spec 019).
import { api } from "./api";
import { echapper } from "./format";

const LOT = 64;
const connues = new Map<string, string | null>();
const enAttente = new Set<string>();
/** Les clés déjà envoyées au cœur, en attente de sa réponse : jamais redemandées. */
const enCours = new Set<string>();
let minuteur = 0;
let observateur: IntersectionObserver | null = null;

/** L'icône déjà reçue pour cette clé (`undefined` : pas encore demandée ; `null` : aucune). */
export const iconeConnue = (cle: string): string | null | undefined => connues.get(cle);

function poser(cle: string) {
  const url = connues.get(cle);
  for (const v of document.querySelectorAll<HTMLElement>(`.vignette[data-icone="${CSS.escape(cle)}"]`)) {
    v.dataset.lue = "";
    if (url && !v.querySelector("img")) {
      v.classList.replace("vignette--icone", "vignette--image");
      v.innerHTML = `<img src="${echapper(url)}" alt="">`;
    }
  }
}

async function envoyer() {
  minuteur = 0;
  const cles = [...enAttente].slice(0, LOT);
  for (const c of cles) {
    enAttente.delete(c);
    enCours.add(c);
  }
  if (!cles.length) return;
  let urls: (string | null)[] = [];
  try {
    urls = await api.icones(cles);
  } catch {
    // Le cœur n'a pas répondu : les icônes de catégorie restent.
  }
  cles.forEach((c, i) => {
    enCours.delete(c);
    connues.set(c, urls[i] ?? null);
    poser(c);
  });
  if (enAttente.size) planifier();
}

function planifier() {
  if (!minuteur) minuteur = window.setTimeout(() => void envoyer(), 30);
}

function demander(v: HTMLElement) {
  const cle = v.dataset.icone;
  if (!cle || v.dataset.lue !== undefined) return;
  if (connues.has(cle)) poser(cle);
  else if (!enCours.has(cle)) {
    enAttente.add(cle);
    planifier();
  }
}

/** Demande les icônes des vignettes de `racine` quand elles approchent de l'écran. */
export function chargerIcones(racine: ParentNode = document) {
  if (!observateur && typeof IntersectionObserver === "function") {
    observateur = new IntersectionObserver(
      (entrees) => {
        for (const e of entrees) {
          if (!e.isIntersecting) continue;
          observateur?.unobserve(e.target);
          if (e.target.isConnected) demander(e.target as HTMLElement);
        }
      },
      { rootMargin: "400px 0px" },
    );
  }
  for (const v of racine.querySelectorAll<HTMLElement>(".vignette[data-icone]:not([data-lue])")) {
    if (observateur) observateur.observe(v);
    else demander(v);
  }
}
