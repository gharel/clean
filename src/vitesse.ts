// Écran « Vitesse » (specs 015 et 020). Clean mesure et explique. Les boutons ouvrent un outil de
// Windows (liste fermée du cœur) ou un autre écran de Clean ; seuls trois gestes, proposés par la
// mesure, changent un réglage, après une confirmation (ADR 0010). La durée des démarrages se lit
// au clic, avec les droits administrateur, en lecture seule (ADR 0009).
// Les mesures passent l'une après l'autre : le bilan (sans le processeur) et l'écran (avec)
// ne se marchent pas dessus.
import { commencer, finir } from "./analyses";
import { api } from "./api";
import { $ } from "./etat";
import { duree as rendreDuree, BOUTON_DUREE } from "./duree";
import { echapper, pluriel, taille } from "./format";
import { barre, jauge } from "./graphiques";
import { I } from "./icones";
import type { ConstatVitesse, GesteVitesse, GesteVue, VerdictVitesse, VitesseVue } from "./types";

let vue: VitesseVue | null = null;
let enCours: Promise<VitesseVue | null> | null = null;
let file: Promise<unknown> = Promise.resolve();
let auChargement: (v: VitesseVue) => void = () => {};

const VERDICTS: Record<VerdictVitesse, { texte: string; badge: string; icone: string }> = {
  "a-regler": { texte: "À régler", badge: "ui-badge--warning", icone: I.alerte },
  "a-vous-de-voir": { texte: "À vous de voir", badge: "ui-badge--secondary", icone: I.info },
  "non-lu": { texte: "Non lu", badge: "ui-badge--outline", icone: I.question },
  "en-ordre": { texte: "En ordre", badge: "ui-badge--success", icone: I.coche },
};

/** L'icône de chaque point mesuré (décorative : le nom est écrit à côté). */
const ICONES: Record<string, string> = {
  redemarrage: I.redemarrage,
  memoire: I.memoire,
  processeur: I.processeur,
  disque: I.disque,
  optimisation: I.couches,
  alimentation: I.prise,
  echange: I.echange,
  antivirus: I.bouclier,
  demarrage: I.demarrage,
  // Spec 020.
  activite: I.activite,
  bridage: I.thermometre,
  plantages: I.eclair,
  materiel: I.puce,
  affichage: I.ecran,
  peripheriques: I.usb,
  "erreurs-disque": I.disque,
  "demarrage-windows": I.eteindre,
  jeux: I.jeux,
  reseau: I.globe,
};

/** Le résultat d'un geste, montré dans son point jusqu'à la mesure suivante. */
const resultats = new Map<string, { fait: boolean; message: string }>();
/** Le geste en attente de confirmation, et son point. */
let gesteOuvert: { geste: GesteVue; constat: string } | null = null;

/**
 * Une pastille par point mesuré : l'icône du verdict et le nom ; le verdict en clair au survol et
 * pour les lecteurs d'écran. `regrouper` réunit les points en ordre en une seule pastille (le bilan).
 */
export function pastilles(constats: ConstatVitesse[], regrouper = false, liens = false): string {
  const enOrdre = regrouper ? constats.filter((c) => c.verdict === "en-ordre") : [];
  const montres = regrouper ? constats.filter((c) => c.verdict !== "en-ordre") : constats;
  const texteGroupe = `${I.coche}<span>${enOrdre.length} ${pluriel(enOrdre.length, "point en ordre", "points en ordre")}</span>`;
  const titreGroupe = echapper(enOrdre.map((c) => c.nom).join(", "));
  const groupe = !enOrdre.length
    ? ""
    : liens
      ? `<li><button type="button" class="point point--en-ordre" data-point="en-ordre" title="${titreGroupe}">${texteGroupe}</button></li>`
      : `<li class="point point--en-ordre" title="${titreGroupe}">${texteGroupe}</li>`;
  return `<ul class="points" aria-label="Points mesurés">${montres
    .map((c) => {
      const v = VERDICTS[c.verdict];
      const titre = echapper(`${c.nom}\u00a0: ${v.texte}`);
      const contenu = `${v.icone}<span>${echapper(c.nom)}</span><span class="sr-only">\u00a0: ${v.texte.toLowerCase()}</span>`;
      return liens
        ? `<li><button type="button" class="point point--${c.verdict}" data-point="${echapper(c.id)}" title="${titre}">${contenu}</button></li>`
        : `<li class="point point--${c.verdict}" title="${titre}">${contenu}</li>`;
    })
    .join("")}${groupe}</ul>`;
}

/** Une mesure à la fois, dans l'ordre des demandes. */
function enFile(processus: boolean): Promise<VitesseVue> {
  const suivante = file.catch(() => {}).then(() => api.mesurerVitesse(processus));
  file = suivante;
  return suivante;
}

function statut(html: string) {
  $("#statut-vitesse").innerHTML = html;
}

function bouton(c: ConstatVitesse): string {
  if (!c.action) return "";
  const { libelle, outil } = c.action;
  const cible = outil.startsWith("ecran:") ? `data-aller="${echapper(outil.slice(6))}"` : `data-outil="${echapper(outil)}"`;
  return `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" ${cible}>${echapper(libelle)}</button>`;
}

/** Le geste proposé par la mesure (spec 020) : le bouton principal du point, puis son résultat. */
function geste(c: ConstatVitesse): string {
  const r = resultats.get(c.id);
  if (r) {
    return `<p class="constat__resultat constat__resultat--${r.fait ? "fait" : "echec"}">${r.fait ? I.coche : I.alerte}<span>${echapper(r.message)}${r.fait ? " Mesurez de nouveau pour voir le point à jour." : ""}</span></p>`;
  }
  if (!c.geste) return "";
  const g = c.geste;
  const droits = g.droits ? `<span class="sr-only"> (droits administrateur)</span>` : "";
  return `<button type="button" class="ui-btn ui-btn--sm" data-geste="${echapper(g.id)}" data-constat-geste="${echapper(c.id)}"${g.droits ? ` title="Windows demande les droits administrateur"` : ""}>${g.droits ? I.bouclier : ""}${echapper(g.libelle)}${droits}</button>`;
}

function programmes(c: ConstatVitesse): string {
  if (!c.programmes.length) return "";
  type P = ConstatVitesse["programmes"][number];
  const cpu = c.id === "processeur";
  const mesure = (p: P) => (cpu ? p.processeur : p.memoire);
  const max = Math.max(0, ...c.programmes.map(mesure));
  const valeur = (p: P) => (cpu ? `${Math.round(p.processeur)}\u00a0%` : taille(p.memoire));
  const titre = cpu ? "Les plus actifs pendant la mesure" : "Les plus gros en mémoire";
  return `<p class="ui-note">${titre}&nbsp;:</p><ul class="constat__programmes">${c.programmes
    .map(
      (p) =>
        `<li><span class="constat__prog-nom"><span class="mono">${echapper(p.nom)}</span><span class="ui-note">${p.processus}\u00a0processus</span></span>${barre(max ? mesure(p) / max : 0)}<span class="chiffre">${valeur(p)}</span></li>`,
    )
    .join("")}</ul>`;
}

/** La mesure et le seuil de Clean en jauge, quand le cœur a un nombre (mémoire, disque, fichier d'échange fixe). */
function jaugeDe(c: ConstatVitesse): string {
  if (!c.jauge) return "";
  const { part, seuil } = c.jauge;
  const pc = (x: number) => `${Math.round(x * 100)}\u00a0%`;
  // Le ton suit le verdict du cœur (la mémoire n'est « à régler » qu'avec peu de place libre en plus).
  return jauge({
    parts: [{ part, ton: c.verdict === "a-regler" ? "attention" : "marque" }],
    seuil,
    nom: `${c.nom}\u00a0: ${pc(part)}${seuil !== null ? `, seuil de Clean à ${pc(seuil)}` : ""}`,
  });
}

function constat(c: ConstatVitesse): string {
  const v = VERDICTS[c.verdict];
  const fait = resultats.get(c.id);
  const actions = `${fait ? "" : geste(c)}${bouton(c)}`;
  return `<li class="constat constat--${c.verdict}" data-constat="${echapper(c.id)}" tabindex="-1">
    <div class="constat__tete"><h2 class="constat__nom">${ICONES[c.id] ?? ""}${echapper(c.nom)}</h2><span class="ui-badge ${v.badge}">${v.icone}${v.texte}</span></div>
    <p class="constat__valeur">${echapper(c.valeur)}</p>
    ${jaugeDe(c)}
    ${c.phrase ? `<p>${echapper(c.phrase)}</p>` : ""}
    ${programmes(c)}
    <p class="ui-note constat__seuil">Seuil de Clean&nbsp;: ${echapper(c.seuil)}</p>
    ${actions ? `<div class="constat__actions">${actions}</div>` : ""}
    ${fait ? geste(c) : ""}
  </li>`;
}

function rendre() {
  if (!vue) return;
  const v = vue;
  // Rien de lu : jamais « Aucun point à régler » ; une alerte, les cartes repliées dessous (spec 022).
  if (v.constats.length && v.constats.every((c) => c.verdict === "non-lu")) {
    const n = v.constats.length;
    $("#resume-vitesse").textContent = `Mesure impossible\u00a0: Windows n’a communiqué aucun point.`;
    $("#points-vitesse").innerHTML = "";
    $("#liste-vitesse").innerHTML = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Windows n’a rien communiqué</p><div class="ui-alert__description"><p>Les ${n}\u00a0points sont restés illisibles\u00a0: rien n’est jugé en ordre. Une nouvelle mesure suffit souvent, quelques secondes après le démarrage de Windows.</p><button type="button" class="ui-btn ui-btn--sm" data-action="mesurer-vitesse">Relancer l’analyse</button></div></div>
      <details class="ui-card constats__en-ordre constats__non-lus"><summary>${n} ${pluriel(n, "point non lu", "points non lus")}</summary><ul class="constats">${v.constats.map(constat).join("")}</ul></details>`;
    return;
  }
  const visibles = v.constats.filter((c) => c.verdict !== "en-ordre");
  const enOrdre = v.constats.filter((c) => c.verdict === "en-ordre");
  const voir = v.constats.filter((c) => c.verdict === "a-vous-de-voir").length;
  const resume = v.a_regler
    ? `${v.a_regler} ${pluriel(v.a_regler, "point à régler", "points à régler")}`
    : "Aucun point à régler";
  $("#resume-vitesse").textContent = `${resume}${voir ? `, ${voir} à voir` : ""}.`;
  // Comme au bilan : les points en ordre tiennent dans une pastille, leurs cartes restent repliées.
  $("#points-vitesse").innerHTML = pastilles(v.constats, true, true);
  $("#liste-vitesse").innerHTML = `${visibles.length ? `<ul class="constats">${visibles.map(constat).join("")}</ul>` : ""}
    ${
      enOrdre.length
        ? `<details class="ui-card constats__en-ordre"><summary>${enOrdre.length} ${pluriel(enOrdre.length, "point en ordre", "points en ordre")}</summary><ul class="constats">${enOrdre.map(constat).join("")}</ul></details>`
        : ""
    }`;
}

/** Tous les boutons « Relancer l’analyse » (l'en-tête, et l'alerte quand rien n'est lu). */
function boutonsMesure(desactives: boolean) {
  for (const b of document.querySelectorAll<HTMLButtonElement>('[data-action="mesurer-vitesse"]')) b.disabled = desactives;
}

/** Mesure pour l'écran (avec le processeur). */
export function chargerVitesse(): Promise<VitesseVue | null> {
  if (enCours) return enCours;
  enCours = (async () => {
    statut(
      `<div class="vitesse__attente"><p class="ui-note">Analyse de la mémoire, du processeur et des disques (une dizaine de secondes)…</p><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-action="annuler-vitesse">Arrêter l’analyse</button></div>`,
    );
    boutonsMesure(true);
    commencer("vitesse");
    let fin: number | null = null;
    try {
      vue = await enFile(true);
      fin = vue.date;
      resultats.clear();
      statut("");
      rendre();
      auChargement(vue);
      return vue;
    } catch (e) {
      const texte = String(e);
      statut(
        texte.includes("annulée")
          ? `<p class="ui-note">Analyse arrêtée. ${vue ? "Les points affichés viennent de l’analyse précédente." : ""}</p>`
          : `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Mesure impossible</p><p class="ui-alert__description">${echapper(texte)}</p></div>`,
      );
      return null;
    } finally {
      finir("vitesse", fin !== null, fin ?? undefined);
      boutonsMesure(false);
      enCours = null;
    }
  })();
  return enCours;
}

/** L'heure de la dernière mesure de l'écran (secondes depuis 1970), s'il y en a une. */
export const dateVitesse = () => (vue?.processus ? vue.date : null);

/** Pour le bilan : la dernière mesure de l'écran, sinon une mesure sans le processeur. */
export async function vitessePourBilan(): Promise<VitesseVue> {
  if (vue) return vue;
  if (enCours) {
    const v = await enCours;
    if (v) return v;
  }
  commencer("vitesse");
  try {
    const v = await enFile(false);
    finir("vitesse", true, v.date);
    return v;
  } catch (e) {
    finir("vitesse", false);
    throw e;
  }
}

// ---------- Gestes (spec 020, lot E) ----------

function ouvrirGeste(id: GesteVitesse, constatId: string) {
  const g = vue?.constats.find((c) => c.id === constatId)?.geste;
  if (!g || g.id !== id) return;
  gesteOuvert = { geste: g, constat: constatId };
  const titre = g.libelle.replace(/…$/, "");
  $("#geste-titre").textContent = `${titre}\u00a0?`;
  const commande = g.commande
    ? `<details class="geste__commande"><summary>Commande exécutée</summary><p><code class="mono">${echapper(g.commande)}</code></p></details>`
    : "";
  $("#geste-corps").innerHTML = `<p>${echapper(g.confirmation)}</p>${g.droits ? `<p class="ui-note">${I.bouclier} Windows demande l’autorisation administrateur.</p>` : ""}${commande}<p class="ui-note">Noté dans le journal.</p>`;
  $("#geste-pied").innerHTML = `<button type="button" class="ui-btn ui-btn--outline" data-fermer>Annuler</button><button type="button" class="ui-btn" id="geste-valider">${echapper(titre)}</button>`;
  const d = $<HTMLDialogElement>("#dlg-geste");
  d.showModal();
  $<HTMLButtonElement>("#dlg-geste [data-fermer]").focus();
}

async function validerGeste() {
  const ouvert = gesteOuvert;
  if (!ouvert) return;
  const valider = $<HTMLButtonElement>("#geste-valider");
  valider.disabled = true;
  valider.textContent = ouvert.geste.droits ? "En attente de Windows…" : "En cours…";
  try {
    const message = await api.faireGesteVitesse(ouvert.geste.id);
    resultats.set(ouvert.constat, { fait: true, message });
    $<HTMLDialogElement>("#dlg-geste").close();
    rendre();
    document.querySelector<HTMLElement>(`[data-constat="${CSS.escape(ouvert.constat)}"]`)?.focus();
  } catch (e) {
    $("#geste-corps").innerHTML = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Rien n’a changé</p><p class="ui-alert__description">${echapper(String(e))}</p></div>`;
    $("#geste-pied").innerHTML = `<button type="button" class="ui-btn" data-fermer>Fermer</button>`;
    $<HTMLButtonElement>("#dlg-geste [data-fermer]").focus();
  } finally {
    gesteOuvert = null;
  }
}

// ---------- Durée du démarrage (spec 020, lot D) ----------

async function lireDuree(b: HTMLButtonElement) {
  b.disabled = true;
  const zone = $("#duree-demarrage");
  zone.setAttribute("aria-busy", "true");
  try {
    const d = await api.lireDureeDemarrage();
    zone.innerHTML = d
      ? rendreDuree(d)
      : `<p class="ui-note">Invite refusée\u00a0: rien n’a été lu.</p>${BOUTON_DUREE("Lire la durée du démarrage…")}`;
  } catch (e) {
    zone.innerHTML = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Lecture impossible</p><p class="ui-alert__description">${echapper(String(e))}</p></div>${BOUTON_DUREE("Lire de nouveau…")}`;
  } finally {
    zone.removeAttribute("aria-busy");
  }
}

/** Une pastille mène à son point : le groupe « en ordre » s'ouvre au besoin. */
function allerAuPoint(id: string) {
  const carte =
    id === "en-ordre"
      ? document.querySelector<HTMLElement>(".constats__en-ordre > summary")
      : document.querySelector<HTMLElement>(`[data-constat="${CSS.escape(id)}"]`);
  if (!carte) return;
  const plis = carte.closest("details");
  if (plis) plis.open = true;
  const doux = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  carte.scrollIntoView({ block: "start", behavior: doux ? "smooth" : "auto" });
  carte.focus({ preventScroll: true });
}

export function brancherVitesse(apresMesure: (v: VitesseVue) => void) {
  auChargement = apresMesure;
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("button");
    if (b?.dataset.action === "mesurer-vitesse") void chargerVitesse();
    if (b?.dataset.action === "annuler-vitesse") {
      b.disabled = true;
      void api.annulerVitesse();
    }
    if (b?.dataset.point) allerAuPoint(b.dataset.point);
    if (b?.dataset.geste && b.dataset.constatGeste) ouvrirGeste(b.dataset.geste as GesteVitesse, b.dataset.constatGeste);
    if (b?.id === "geste-valider") void validerGeste();
    if (b?.dataset.action === "lire-duree") void lireDuree(b);
  });
  $<HTMLDialogElement>("#dlg-geste").addEventListener("close", () => {
    gesteOuvert = null;
  });
}
