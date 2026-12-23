// Écran « Mises à jour » (specs 012 et 013). Rien n'est cherché sans clic. Les logiciels passent
// par winget, une à une, après un aperçu et la case des licences ; les pilotes sont seulement
// montrés et comparés : l'installation se fait dans Windows Update.
import { compterNav, rendreNav } from "./nav-comptes";
import { type Activite, Chrono, demarrer, type Etape, type EtatEtape } from "./activite";
import { commencer, finir } from "./analyses";
import { api } from "./api";
import { $ } from "./etat";
import { date, echapper, pluriel, taille } from "./format";
import { flux, version } from "./graphiques";
import { I } from "./icones";
import { chargerIcones, iconeConnue } from "./icones-programmes";
import { badge, chiffres, iconeClasse, vignette, vignetteIcone } from "./reperes";
import { apercuDans, sansSaut, signalerApercu } from "./apercu-ecran";
import { brancherBarre, rendreBarre } from "./selection";
import type { EtapeMiseAJour, LogicielVue, LogicielsVue, Pilote, RecherchePilotes, ResumeMisesAJour } from "./types";

let logiciels: LogicielsVue | null = null;
let pilotes: RecherchePilotes | null = null;
const coches = new Set<string>();
let accepterSources = false;
let rechercheLogiciels: Promise<void> | null = null;
let recherchePilotes: Promise<void> | null = null;
let auChangement: () => void = () => {};
/** Les identifiants à réessayer (ceux qui étaient ouverts). */
let aReessayer: string[] = [];

const alerte = (titre: string, texte: string, type: "attention" | "info" = "attention") =>
  `<div class="ui-alert ui-alert--${type}">${type === "attention" ? I.alerte : I.info}<p class="ui-alert__title">${titre}</p>${texte ? `<p class="ui-alert__description">${texte}</p>` : ""}</div>`;


export const resumeMisesAJour = () => ({
  logiciels: logiciels && !logiciels.conditions && !logiciels.winget_absent ? logiciels.logiciels.length : null,
  pilotes: pilotes ? pilotes.pilotes.filter((p) => p.comparaison !== "plus-ancien").length : null,
  date: logiciels?.date ?? null,
  enCours: rechercheLogiciels !== null || recherchePilotes !== null,
});

// ---------- Logiciels ----------

function vignetteLogiciel(l: LogicielVue): string {
  const cle = `logiciel:${l.id}`;
  return vignette({ categorie: l.categorie, cle, icone: iconeConnue(cle) });
}

/** Les vignettes des logiciels à mettre à jour (carte du Bilan). */
export const vignettesLogiciels = (): string[] =>
  logiciels && !logiciels.conditions && !logiciels.winget_absent ? logiciels.logiciels.map(vignetteLogiciel) : [];

function ligneLogiciel(l: LogicielVue, ecarte: boolean): string {
  const nom = `${echapper(l.nom)}${l.nom_tronque ? "…" : ""}`;
  const notes = [
    l.ouvert ? badge("ui-badge--warning", I.fenetre, "Ouvert : fermez-le avant, Clean ne le ferme pas") : "",
    l.a_cocher_soi_meme ? badge("ui-badge--secondary", I.clic, "Pilote, VPN ou runtime : à cocher vous-même") : "",
    l.explicite ? badge("ui-badge--secondary", I.clic, "Épinglé ou sur demande dans winget : à cocher vous-même") : "",
  ].join("");
  // Pendant la file (spec 023), les cases et les boutons sont grisés jusqu'à la fin.
  const grise = fileEnCours() ? " disabled" : "";
  const caseHtml = ecarte
    ? ""
    : `<input type="checkbox" class="case" data-logiciel="${echapper(l.id)}" aria-label="Mettre à jour ${echapper(l.nom)}"${coches.has(l.id) ? " checked" : ""}${grise}>`;
  const bouton = ecarte
    ? `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-reproposer="${echapper(l.id)}"${grise}>Proposer de nouveau</button>`
    : `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-ecarter="${echapper(l.id)}" aria-label="Ne plus proposer ${echapper(l.nom)}"${grise}>Ne plus proposer</button>`;
  const enCours = file?.etats.get(l.id)?.etat === "en-cours";
  return `<li class="logiciel${enCours ? " logiciel--en-cours" : ""}" data-id="${echapper(l.id)}">${caseHtml}
    <div class="logiciel__corps avec-vignette">${vignetteLogiciel(l)}<span class="logiciel__nom">${nom}</span>${notes}
      <span class="logiciel__version">${version(l.version, l.disponible)}</span>
      <span class="logiciel__meta">${echapper(l.source || "winget")} · <span class="mono">${echapper(l.id)}</span></span>${ecarte ? "" : etatLigne(l.id)}</div>
    <div class="logiciel__action">${bouton}</div>
  </li>`;
}

function rendreLogiciels() {
  accorderApercu();
  // Une fois la liste là, « Mettre à jour » est le bouton principal ; chercher passe en secondaire (spec 022).
  $("#ecran-maj [data-action='chercher-logiciels']").classList.toggle("ui-btn--outline", !!logiciels?.logiciels.length);
  libelleRecherche("chercher-logiciels", !!logiciels && !logiciels.conditions && !logiciels.winget_absent);
  const zone = $("#liste-logiciels");
  const action = $("#action-logiciels");
  action.hidden = true;
  if (!logiciels) {
    zone.innerHTML = "";
    return;
  }
  const v = logiciels;
  const proposees = v.winget_absent || v.conditions ? 0 : v.logiciels.length;
  compterNav("maj", proposees, `${proposees} ${pluriel(proposees, "mise à jour proposée", "mises à jour proposées")}`);
  if (v.winget_absent) {
    zone.innerHTML = alerte(
      echapper(v.winget_absent),
      `Installez App Installer depuis le Microsoft Store. <button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-outil="app-installer">Ouvrir le Microsoft Store</button>`,
    );
    return;
  }
  if (v.conditions) {
    zone.innerHTML = `${alerte("winget demande d’accepter les conditions de ses sources", "Les sources de winget (Microsoft Store et dépôt de winget) ont leurs conditions d’utilisation. Clean ne les accepte jamais à votre place.", "info")}
      <label class="case-confirmation"><input type="checkbox" id="accepter-sources"${accepterSources ? " checked" : ""}>J’accepte les conditions de Microsoft pour chercher des mises à jour avec winget</label>
      <div><button type="button" class="ui-btn ui-btn--sm" data-action="chercher-logiciels" id="relancer-sources"${accepterSources ? "" : " disabled"}>Chercher avec ces conditions acceptées</button></div>`;
    return;
  }
  const notes = [
    "winget ne suit qu’une partie de vos programmes&nbsp;; les autres se mettent à jour par eux-mêmes ou depuis le site de leur éditeur.",
    v.illisibles ? `${v.illisibles} ${pluriel(v.illisibles, "ligne illisible écartée", "lignes illisibles écartées")} (jamais devinées).` : "",
    v.versions_inconnues ? `${v.versions_inconnues} ${pluriel(v.versions_inconnues, "programme dont winget ne connaît pas la version", "programmes dont winget ne connaît pas la version")} (non proposés).` : "",
  ].filter(Boolean);
  zone.innerHTML = `${
    v.logiciels.length
      ? `<ul class="logiciels" aria-label="Mises à jour proposées">${v.logiciels.map((l) => ligneLogiciel(l, false)).join("")}</ul>`
      : v.illisible
        ? alerte("Résultat illisible", "winget a répondu, mais Clean n’a pas su lire son tableau&nbsp;: rien n’est proposé. Relancez la recherche, ou mettez à jour App Installer depuis le Microsoft Store.")
        : `<div class="vide vide--bien">${I.toutBon}<span>Tout est à jour pour winget.</span></div>`
  }<p class="ui-note">${notes.join(" ")}</p>${
    v.ecartes.length
      ? `<details class="ecartes"><summary>Jamais proposées (${v.ecartes.length})</summary><ul class="logiciels">${v.ecartes.map((l) => ligneLogiciel(l, true)).join("")}</ul></details>`
      : ""
  }`;
  rendreAction();
  chargerIcones(zone);
}

/** Les cases d'office : celles que la recherche propose de cocher. */
const cochesDOffice = () => new Set((logiciels?.logiciels ?? []).filter((l) => l.coche).map((l) => l.id));

/** La barre de sélection commune (spec 040), comme Dépôts git et Sécurité. */
function rendreAction() {
  accorderApercu();
  const liste = logiciels?.logiciels ?? [];
  const n = liste.filter((l) => coches.has(l.id)).length;
  const action = $("#action-logiciels");
  action.hidden = liste.length === 0 || fileEnCours();
  if (action.hidden) return;
  const doffice = cochesDOffice();
  const change = liste.some((l) => coches.has(l.id) !== doffice.has(l.id));
  rendreBarre(action, {
    compte: `${n} ${pluriel(n, "mise à jour cochée", "mises à jour cochées")}`,
    principal: apercuDans("maj") ? undefined : `Mettre à jour ${n} ${pluriel(n, "programme", "programmes")}`,
    icone: I.telecharger,
    principalInactif: n === 0,
    reinitialisable: change,
    portee: "Toutes les mises à jour proposées",
  });
}

function cocherLogiciels(ids: Iterable<string>, vider = true) {
  if (vider) coches.clear();
  for (const id of ids) coches.add(id);
  rendreLogiciels();
}

export function chercherLogiciels(): Promise<void> {
  if (rechercheLogiciels) return rechercheLogiciels;
  // Pas de nouvelle recherche pendant la file : la liste et ses états restent en place.
  if (fileEnCours()) return Promise.resolve();
  const bouton = $<HTMLButtonElement>("[data-action='chercher-logiciels']");
  const annuler = $("[data-action='annuler-logiciels']");
  rechercheLogiciels = (async () => {
    bouton.disabled = true;
    annuler.hidden = false;
    $("#statut-logiciels").innerHTML = `<div class="progression progression--indeterminee" aria-hidden="true"><i></i></div><p class="ui-note">winget cherche les mises à jour… (souvent moins d’une minute)</p><p class="ui-note chrono" data-chrono></p>`;
    new Chrono(() => document.querySelector<HTMLElement>("#statut-logiciels [data-chrono]"));
    commencer("logiciels");
    auChangement();
    let fin: number | null = null;
    try {
      logiciels = await api.chercherLogiciels(accepterSources);
      if (!logiciels.conditions && !logiciels.winget_absent && !logiciels.illisible) fin = logiciels.date;
      coches.clear();
      for (const l of logiciels.logiciels) if (l.coche) coches.add(l.id);
      $("#statut-logiciels").innerHTML = "";
    } catch (e) {
      $("#statut-logiciels").innerHTML = alerte("Recherche interrompue", echapper(String(e)));
    } finally {
      finir("logiciels", fin !== null, fin ?? undefined);
      bouton.disabled = false;
      annuler.hidden = true;
      rechercheLogiciels = null;
      rendreLogiciels();
      auChangement();
    }
  })();
  return rechercheLogiciels;
}

async function ecarter(id: string, oui: boolean) {
  try {
    await api.nePlusProposer(id, oui);
    if (!logiciels) return;
    const de = oui ? logiciels.logiciels : logiciels.ecartes;
    const vers = oui ? logiciels.ecartes : logiciels.logiciels;
    const i = de.findIndex((l) => l.id === id);
    if (i >= 0) vers.push(...de.splice(i, 1));
    coches.delete(id);
    rendreLogiciels();
    auChangement();
  } catch (e) {
    $("#statut-logiciels").innerHTML = alerte("Réglage non enregistré", echapper(String(e)));
  }
}

// ---------- Aperçu et file ----------

/** L'état d'une ligne pendant la file (spec 023). */
type EtatLigne = EtapeMiseAJour["etat"] | "en-attente";

const ETATS: Record<EtatLigne, string> = {
  "en-attente": "En attente",
  "en-cours": "En cours…",
  faite: "Fait",
  redemarrage: "Redémarrage nécessaire",
  echec: "Échec",
  "non-lancee": "Non lancée",
};

const CLASSE_ETAT: Record<EtatLigne, string> = {
  "en-attente": "ui-badge--outline",
  "en-cours": "ui-badge--secondary",
  faite: "ui-badge--success",
  redemarrage: "ui-badge--warning",
  echec: "ui-badge--destructive",
  "non-lancee": "ui-badge--outline",
};

/**
 * La file en cours (spec 023) : elle tourne dans l'écran, sans dialogue qui bloque le reste de
 * Clean. Le dialogue ne sert qu'à confirmer.
 */
interface FileMaj {
  choisis: LogicielVue[];
  etats: Map<string, { etat: EtatLigne; message: string | null }>;
  fait: number;
  total: number;
  courant: string | null;
  debutCourant: number;
  resume: ResumeMisesAJour | null;
  erreur: string | null;
  arretDemande: boolean;
  /** La liste suit la ligne en cours, tant que vous ne faites pas défiler vous-même. */
  suivre: boolean;
}
let file: FileMaj | null = null;

const fileEnCours = () => file !== null && file.resume === null && file.erreur === null;

/** « 2 sur 5 » pour la navigation, pendant la file. */
export const avanceeFile = () => (file && fileEnCours() ? { fait: file.fait, total: file.total } : null);

function dialogue(corps: string, pied: string) {
  $("#maj-corps").innerHTML = corps;
  $("#maj-pied").innerHTML = pied;
}

/** La sélection quand l'aperçu a été ouvert : les cases cochées, avec la version proposée. */
let selectionApercu = "";
const selection = () =>
  (logiciels?.logiciels ?? [])
    .filter((l) => coches.has(l.id))
    .map((l) => `${l.id} ${l.disponible}`)
    .sort()
    .join("\n");

function fermerApercu() {
  $("#dlg-maj").hidden = true;
  signalerApercu();
}

/** Une case a changé depuis l'aperçu : il se referme, pour ne jamais lancer autre chose que la
 * sélection affichée (spec 043, comme le Nettoyage et les Doublons). */
function accorderApercu() {
  if (!$("#dlg-maj").hidden && selection() !== selectionApercu) fermerApercu();
}

function ouvrirApercu(ids: string[]) {
  if (!logiciels || fileEnCours()) return;
  const choisis = logiciels.logiciels.filter((l) => ids.includes(l.id));
  if (!choisis.length) return;
  const d = $("#dlg-maj");
  $("#maj-titre").textContent = `Mettre à jour ${choisis.length} ${pluriel(choisis.length, "programme", "programmes")}\u00a0?`;
  // Une liste simple : seul le corps du dialogue défile (spec 023, plus de double ascenseur).
  dialogue(
    `<p>${choisis.length} ${pluriel(choisis.length, "installation", "installations, une à une")}&nbsp;: comptez plusieurs minutes. Le panneau se referme au lancement&nbsp;: la file avance dans l’écran, et vous pouvez utiliser Clean pendant ce temps.</p>
    <ul class="maj-confirmation" aria-label="Programmes à mettre à jour">${choisis.map((l) => `<li><span>${echapper(l.nom)}</span><small>${version(l.version, l.disponible)}</small></li>`).join("")}</ul>
    ${alerte("Enregistrez votre travail", "Les installateurs peuvent demander les droits administrateur, fermer le programme ou redémarrer le PC.", "info")}
    <label class="case-confirmation"><input type="checkbox" id="accepter-licences">J’accepte les conditions de licence de ces programmes</label>`,
    `<button type="button" class="ui-btn ui-btn--outline" data-fermer-maj>Modifier la sélection</button><button type="button" class="ui-btn" id="maj-lancer" disabled>Mettre à jour ${choisis.length} ${pluriel(choisis.length, "programme", "programmes")}</button>`,
  );
  d.dataset.ids = choisis.map((l) => l.id).join("\n");
  selectionApercu = selection();
  d.hidden = false;
  d.scrollIntoView({ block: "nearest" });
  $("#maj-titre").focus();
  signalerApercu();
}

function lancerFile() {
  const d = $("#dlg-maj");
  const ids = (d.dataset.ids ?? "").split("\n").filter(Boolean);
  const licence = $<HTMLInputElement>("#accepter-licences").checked;
  fermerApercu();
  void executerFile(ids, licence);
}

/** Le badge d'état d'une ligne, pendant et juste après la file. */
function etatLigne(id: string): string {
  const e = file?.etats.get(id);
  if (!e) return "";
  const titre = e.message ? ` title="${echapper(e.message)}"` : "";
  const texte = e.message && e.etat !== "en-cours" ? `${ETATS[e.etat]}\u00a0: ${echapper(e.message)}` : ETATS[e.etat];
  return `<span class="ui-badge ${CLASSE_ETAT[e.etat]} logiciel__etat" data-etat="${e.etat}"${titre}>${texte}</span>`;
}

function majLigne(id: string) {
  const li = document.querySelector<HTMLElement>(`#liste-logiciels li[data-id="${CSS.escape(id)}"]`);
  if (!li) return;
  li.classList.toggle("logiciel--en-cours", file?.etats.get(id)?.etat === "en-cours");
  const ancien = $<HTMLElement>(".logiciel__etat", li);
  const html = etatLigne(id);
  if (ancien) ancien.outerHTML = html;
  else $(".logiciel__corps", li).insertAdjacentHTML("beforeend", html);
}

const reduit = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Amène la ligne en cours à l'écran (au lancement, puis à chaque étape tant que vous ne défilez pas). */
function allerALigne(id: string, toujours = false) {
  if (!file || (!file.suivre && !toujours) || $<HTMLElement>("#ecran-maj").hidden) return;
  const li = document.querySelector<HTMLElement>(`#liste-logiciels li[data-id="${CSS.escape(id)}"]`);
  li?.scrollIntoView({ block: "center", behavior: reduit() ? "auto" : "smooth" });
}

function lacher(e: Event) {
  if (!file) return;
  if (e instanceof KeyboardEvent && !["PageUp", "PageDown", "Home", "End", "ArrowUp", "ArrowDown", " "].includes(e.key)) return;
  file.suivre = false;
}

/** La pastille « 2/5 » de la navigation. */
function majNav() {
  const a = avanceeFile();
  for (const n of document.querySelectorAll<HTMLElement>("[data-file-maj]")) {
    n.hidden = !a;
    n.textContent = a ? `${a.fait}/${a.total}` : "";
    n.title = a ? `Mises à jour en cours\u00a0: ${a.fait} sur ${a.total}` : "";
  }
  rendreNav("maj");
}

/** Les étapes de la file : une par programme, dans l'ordre (spec 025). */
const ETAPE_DE: Record<EtatLigne, EtatEtape> = {
  "en-attente": "a-venir",
  "en-cours": "en-cours",
  faite: "fait",
  redemarrage: "fait",
  echec: "echec",
  "non-lancee": "saute",
};

function etapesFile(f: FileMaj): Etape[] {
  return f.choisis.map((l) => {
    const e = f.etats.get(l.id) ?? { etat: "en-attente" as EtatLigne, message: null };
    const detail = e.etat === "redemarrage" ? "redémarrage nécessaire" : (e.message ?? undefined);
    return { nom: l.nom, etat: ETAPE_DE[e.etat], detail };
  });
}

/** La file se suit dans le panneau des activités, sur tous les écrans (specs 023 et 025). */
let activiteFile: Activite | null = null;

function construireFile() {
  activiteFile = demarrer(
    "maj",
    "Mises à jour des logiciels",
    `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" id="maj-arreter">Arrêter après celle-ci</button>`,
  );
}

function majFile() {
  if (!file || !fileEnCours() || !activiteFile) return;
  const l = file.courant ? file.choisis.find((x) => x.id === file?.courant) : null;
  activiteFile.avancer({
    fait: file.fait,
    total: file.total,
    action: l ? `${l.nom} (${l.version} → ${l.disponible}), ${file.fait + 1} sur ${file.total}` : `${file.fait} sur ${file.total}`,
    etapes: etapesFile(file),
  });
}

function finirFile() {
  if (!file || !activiteFile) return;
  const f = file;
  const r = f.resume;
  const morceaux = r
    ? [
        `${r.faites} ${pluriel(r.faites, "faite", "faites")}`,
        r.redemarrage ? `${r.redemarrage} à finir au redémarrage` : "",
        r.ouverts.length ? `${r.ouverts.length} ${pluriel(r.ouverts.length, "programme ouvert", "programmes ouverts")}` : "",
        r.echecs ? `${r.echecs} ${pluriel(r.echecs, "échec", "échecs")}` : "",
        r.non_lancees ? `${r.non_lancees} non ${pluriel(r.non_lancees, "lancée", "lancées")}` : "",
      ].filter(Boolean)
    : [];
  // Le bilan de chaque ligne remplace les étapes : rien en double.
  activiteFile.avancer({ etapes: [] });
  activiteFile.terminer({
    titre: f.erreur ? "Mises à jour non lancées" : "Mises à jour terminées",
    ton: f.erreur || r?.echecs ? "erreur" : "succes",
    resume: f.erreur
      ? `Rien n’a été lancé\u00a0: ${f.erreur}`
      : `${morceaux.join(", ")}.${r?.redemarre ? " Un installateur redémarre le PC\u00a0: la file s’est arrêtée." : ""}`,
    corps: f.erreur
      ? ""
      : `<ul class="file-maj__bilan" aria-label="Résultat de chaque mise à jour">${f.choisis.map((l) => `<li><span>${echapper(l.nom)}</span>${etatLigne(l.id)}</li>`).join("")}</ul>`,
    actions: aReessayer.length
      ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" id="maj-reessayer">Réessayer ceux qui étaient ouverts</button>`
      : "",
    surFermer: () => {
      if (file === f) file = null;
      activiteFile = null;
      rendreLogiciels();
    },
  });
}

async function executerFile(ids: string[], licence: boolean) {
  if (!logiciels || fileEnCours()) return;
  const choisis = logiciels.logiciels.filter((l) => ids.includes(l.id));
  file = {
    choisis,
    etats: new Map(choisis.map((l) => [l.id, { etat: "en-attente" as EtatLigne, message: null }])),
    fait: 0,
    total: choisis.length,
    courant: null,
    debutCourant: Date.now(),
    resume: null,
    erreur: null,
    arretDemande: false,
    suivre: true,
  };
  aReessayer = [];
  rendreLogiciels();
  construireFile();
  majFile();
  majNav();
  auChangement();
  if (choisis[0]) allerALigne(choisis[0].id, true);
  const f = file;
  window.addEventListener("wheel", lacher, { passive: true });
  window.addEventListener("touchmove", lacher, { passive: true });
  window.addEventListener("keydown", lacher);
  try {
    f.resume = await api.mettreAJourLogiciels(ids, licence, (e) => {
      f.etats.set(e.id, { etat: e.etat, message: e.message });
      f.fait = e.fait;
      f.total = e.total;
      if (e.etat === "en-cours") {
        f.courant = e.id;
        f.debutCourant = Date.now();
      } else if (f.courant === e.id) f.courant = null;
      majLigne(e.id);
      majFile();
      majNav();
      if (e.etat === "en-cours") allerALigne(e.id);
    });
    aReessayer = f.resume.ouverts;
  } catch (err) {
    f.erreur = String(err);
  }
  window.removeEventListener("wheel", lacher);
  window.removeEventListener("touchmove", lacher);
  window.removeEventListener("keydown", lacher);
  f.courant = null;
  finirFile();
  majNav();
  rendreLogiciels();
  auChangement();
  void chercherLogiciels();
}

// ---------- Pilotes ----------

const COMPARAISON: Record<Pilote["comparaison"], string> = {
  "plus-recent": "Plus récent que le vôtre",
  "meme-date": "Même date que le vôtre",
  "plus-ancien": "Plus ancien que le vôtre : inutile",
  inconnue: "Pilote installé inconnu : pas de comparaison",
};

/** « 12 mars 2025 » depuis « 2025-03-12 » (midi : jamais la veille selon le fuseau). */
const ICONES_COMPARAISON: Record<string, string> = {
  "plus-recent": I.haut,
  "meme-date": I.egal,
  "plus-ancien": I.bas,
  inconnue: I.question,
};

function jour(iso: string | null) {
  const t = iso ? Date.parse(`${iso}T12:00:00`) : Number.NaN;
  return Number.isNaN(t) ? "date inconnue" : date(t / 1000);
}

/** La flèche seulement vers un pilote plus récent ; sinon les deux dates côte à côte. */
function dates(p: Pilote): string {
  const installe = jour(p.installe?.date ?? null);
  const propose = jour(p.date);
  return p.comparaison === "plus-recent"
    ? version(installe, propose, { avant: "Installé", apres: "Proposé" }, false)
    : `Installé le ${installe} · proposé le ${propose}`;
}

function lignePilote(p: Pilote): string {
  // Un pilote plus ancien : le badge le dit déjà, sans alerte orange en double (spec 022).
  const avertissement = p.comparaison === "plus-ancien" ? null : p.avertissement;
  const appareil = p.installe
    ? `Sur ${echapper(p.installe.peripherique)}${p.installe.version ? `, version installée ${echapper(p.installe.version)}` : ""}`
    : "Pilote installé inconnu";
  const details = [
    p.version_titre ? `version ${echapper(p.version_titre)} d’après le titre` : "",
    p.taille ? `${taille(p.taille)} à télécharger` : "",
  ].filter(Boolean);
  return `<li class="pilote">
    <div class="pilote__corps avec-vignette">${vignetteIcone(iconeClasse(p.classe))}<span class="pilote__nom">${echapper(p.classe)}${p.fabricant ? ` · ${echapper(p.fabricant)}` : ""}</span>
      <span class="pilote__meta">${echapper(p.titre)}</span>
      <span class="pilote__dates">${dates(p)}</span>
      <span class="pilote__meta">${[appareil, ...details].join(" · ")}</span>
      ${avertissement ? `<span class="pilote__avertissement">${I.alerte}${echapper(avertissement)}</span>` : ""}</div>
    ${badge(`ui-badge--${p.comparaison === "plus-recent" ? "success" : "secondary"}`, ICONES_COMPARAISON[p.comparaison], COMPARAISON[p.comparaison])}
  </li>`;
}

/** Le bouton de recherche d'une carte : « Chercher les mises à jour », puis « Relancer la recherche » (spec 026). */
function libelleRecherche(action: "chercher-logiciels" | "chercher-pilotes", fait: boolean) {
  const quoi = action === "chercher-logiciels" ? "logiciels" : "pilotes";
  const b = $<HTMLButtonElement>(`#ecran-maj .maj__tete [data-action='${action}']`);
  b.textContent = fait ? `Relancer la recherche des ${quoi}` : `Chercher les mises à jour des ${quoi}`;
  b.removeAttribute("aria-label");
}

function rendrePilotes() {
  libelleRecherche("chercher-pilotes", !!pilotes);
  const zone = $("#liste-pilotes");
  if (!pilotes) {
    zone.innerHTML = "";
    return;
  }
  const compte = (c: string) => pilotes?.pilotes.filter((p) => p.comparaison === c).length ?? 0;
  const tete = chiffres(
    [
      { icone: I.haut, n: compte("plus-recent"), texte: pluriel(compte("plus-recent"), "plus récent que le vôtre", "plus récents que les vôtres") },
      { icone: I.egal, n: compte("meme-date"), texte: pluriel(compte("meme-date"), "de même date", "de même date") },
      { icone: I.bas, n: compte("plus-ancien"), texte: pluriel(compte("plus-ancien"), "plus ancien", "plus anciens") },
      { icone: I.question, n: compte("inconnue"), texte: "sans comparaison" },
    ],
    "Pilotes proposés, comparés aux vôtres",
  );
  zone.innerHTML = `${tete}${
    pilotes.pilotes.length
      ? `<ul class="pilotes" aria-label="Pilotes proposés par Windows Update">${pilotes.pilotes.map(lignePilote).join("")}</ul>`
      : ""
  }${pilotes.note ? `<p class="ui-note">${echapper(pilotes.note)}</p>` : ""}`;
}

export function chercherPilotes(): Promise<void> {
  if (recherchePilotes) return recherchePilotes;
  const bouton = $<HTMLButtonElement>("[data-action='chercher-pilotes']");
  const annuler = $("[data-action='annuler-pilotes']");
  recherchePilotes = (async () => {
    bouton.disabled = true;
    annuler.hidden = false;
    $("#statut-pilotes").innerHTML = `<div class="progression progression--indeterminee" aria-hidden="true"><i></i></div><p class="ui-note">Windows Update cherche les pilotes… (souvent 30&nbsp;s)</p><p class="ui-note chrono" data-chrono></p>`;
    new Chrono(() => document.querySelector<HTMLElement>("#statut-pilotes [data-chrono]"));
    commencer("pilotes");
    auChangement();
    let abouti = false;
    try {
      pilotes = await api.chercherPilotes();
      abouti = true;
      $("#statut-pilotes").innerHTML = "";
    } catch (e) {
      $("#statut-pilotes").innerHTML = alerte("Recherche interrompue", echapper(String(e)));
    } finally {
      finir("pilotes", abouti);
      bouton.disabled = false;
      annuler.hidden = true;
      recherchePilotes = null;
      rendrePilotes();
      auChangement();
    }
  })();
  return recherchePilotes;
}

/** « Chercher les mises à jour » du bilan : logiciels et pilotes ensemble. */
export async function chercherTout() {
  await Promise.all([chercherLogiciels(), chercherPilotes()]);
}

export function brancherMisesAJour(surChangement: () => void) {
  document.addEventListener("apercu-etat", () => rendreAction());
  $("#flux-maj").innerHTML = flux(
    [
      { titre: "Clean", detail: "Demande au clic, n’envoie rien", icone: I.clic },
      { titre: "winget et Windows Update", detail: "Outils de Windows", icone: I.telecharger },
      { titre: "Microsoft et éditeurs", detail: "Serveurs en ligne", icone: I.globe },
    ],
    "Qui se connecte à Internet",
  );
  auChangement = surChangement;
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button");
    if (!b) return;
    if (b.dataset.action === "chercher-logiciels") void chercherLogiciels();
    else if (b.dataset.action === "annuler-logiciels") void api.annulerLogiciels();
    else if (b.dataset.action === "chercher-pilotes") void chercherPilotes();
    else if (b.dataset.action === "annuler-pilotes") void api.annulerPilotes();
    else if (b.dataset.ecarter) void ecarter(b.dataset.ecarter, true);
    else if (b.dataset.reproposer) void ecarter(b.dataset.reproposer, false);
    else if (b.id === "maj-lancer") lancerFile();
    else if (b.dataset.fermerMaj !== undefined) fermerApercu();
    else if (b.id === "maj-arreter") {
      void api.arreterMisesAJour();
      if (file) file.arretDemande = true;
      (b as HTMLButtonElement).disabled = true;
      b.textContent = "Arrêt après celle-ci…";
    } else if (b.id === "maj-reessayer") {
      const ids = aReessayer;
      for (const id of ids) coches.add(id);
      ouvrirApercu(ids);
    }
  });
  brancherBarre($("#action-logiciels"), {
    toutCocher: () => cocherLogiciels((logiciels?.logiciels ?? []).map((l) => l.id)),
    toutDecocher: () => cocherLogiciels([]),
    reinitialiser: () => cocherLogiciels(cochesDOffice()),
    principal: () => ouvrirApercu([...coches]),
  });
  document.addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (c.dataset.logiciel) {
      if (c.checked) coches.add(c.dataset.logiciel);
      else coches.delete(c.dataset.logiciel);
      sansSaut(c, rendreAction);
    } else if (c.id === "accepter-sources") {
      accepterSources = c.checked;
      $<HTMLButtonElement>("#relancer-sources").disabled = !c.checked;
    } else if (c.id === "accepter-licences") {
      $<HTMLButtonElement>("#maj-lancer").disabled = !c.checked;
    }
  });
}

