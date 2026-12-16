// Écran « Programmes » (spec 010, ADR 0007). La fenêtre ne donne que des identifiants : Clean
// lance l'assistant de l'éditeur (visible), attend, puis propose les restes, qui passent par
// l'aperçu et la corbeille comme tout le reste.
import { suivre } from "./analyses";
import { brancherBarre, rendreBarre } from "./selection";
import { api } from "./api";
import { $ } from "./etat";
import { echapper, nombre, pluriel, taille } from "./format";
import { barre, colonnes, frise } from "./graphiques";
import { I } from "./icones";
import { chargerIcones, iconeConnue } from "./icones-programmes";
import { correspond, parCategorie, parMois, parUtilisation, resumer, utilisation } from "./programmes-stats";
import { badge, CATEGORIES, vignette } from "./reperes";
import type { AncienneVue, ConseilVue, InscriptionVue, ProgrammeVue, ResteVue } from "./types";
import { ouvrirApercu } from "./vider";

let liste: ProgrammeVue[] = [];
let erreurStore: string | null = null;
const tailles = new Map<string, number>();
let charge = false;
let enCours: Promise<void> | null = null;
let auChargement: (n: number, anciennes: number, inutilises: number) => void = () => {};

/** Le programme dont l'assistant est ouvert, et l'attente de sa fin. */
let courant: ProgrammeVue | null = null;
let attente: number | null = null;

const PORTEE: Record<ProgrammeVue["portee"], string> = {
  "pour-vous": "pour vous",
  tous: "tous les utilisateurs",
  store: "appli du Store",
};

const PROTECTION: Record<string, { texte: string; icone: string }> = {
  "necessaire-a-clean": { texte: "Nécessaire à Clean", icone: I.cadenas },
  "bloquee-par-l-editeur": { texte: "Bloqué par l’éditeur", icone: I.interdit },
  "partie-de-windows": { texte: "Fait partie de Windows", icone: I.couches },
  partage: { texte: "Partagé par d’autres programmes", icone: I.lien },
};

const NIVEAU_ANCIENNE: Record<AncienneVue["niveau"], { texte: string; classe: string }> = {
  remplacee: { texte: "Remplacée", classe: "ui-badge--secondary" },
  "a-verifier": { texte: "À vérifier", classe: "ui-badge--warning" },
};

/** Le badge d’un conseil (spec 029) : jamais une note, seulement une suggestion. */
const CONSEIL: Record<ConseilVue["genre"], { classe: string; icone: string }> = {
  garder: { classe: "ui-badge--secondary", icone: I.cadenas },
  preinstalle: { classe: "ui-badge--warning", icone: I.alerte },
  doublon: { classe: "ui-badge--warning", icone: I.couches },
  inutilise: { classe: "ui-badge--outline", icone: I.historique },
};

/** L’ancienne version que montre la ligne, tant que la récente est dans la liste (spec 021). */
function ancienneDe(p: ProgrammeVue): AncienneVue | null {
  const a = p.ancienne;
  return a && liste.some((x) => x.id === a.recente_id) ? a : null;
}

function statut(html: string) {
  $("#statut-programmes").innerHTML = html;
}

function alerte(titre: string, texte: string, type: "attention" | "info" = "attention") {
  return `<div class="ui-alert ui-alert--${type}">${type === "attention" ? I.alerte : I.info}<p class="ui-alert__title">${titre}</p>${texte ? `<p class="ui-alert__description">${texte}</p>` : ""}</div>`;
}

function tailleDe(p: ProgrammeVue): { texte: string; valeur: number } {
  const mesuree = tailles.get(p.id);
  if (mesuree !== undefined) return { texte: taille(mesuree), valeur: mesuree };
  if (p.taille_declaree) return { texte: `${taille(p.taille_declaree)} déclarés`, valeur: p.taille_declaree };
  return { texte: "", valeur: 0 };
}

/** La plus grosse taille de la liste affichée : chaque programme s'y compare. */
let plusGros = 0;

/** Une ligne de la liste ; dans la carte « Anciennes versions », la version récente et le conseil. */
function ligne(p: ProgrammeVue, carte = false): string {
  const ancienne = ancienneDe(p);
  const meta = [carte ? null : CATEGORIES[p.categorie]?.nom, p.editeur, p.version, p.date ? `${p.date_approximative ? "vers le " : "installé le "}${p.date.split("-").reverse().join("/")}` : null, PORTEE[p.portee]]
    .filter(Boolean)
    .map((m) => echapper(String(m)))
    .join(" · ");
  const t = tailleDe(p);
  const protection = p.protection
    ? badge("ui-badge--secondary", PROTECTION[p.protection].icone, PROTECTION[p.protection].texte)
    : "";
  const vieille = !ancienne
    ? ""
    : carte
      ? badge(NIVEAU_ANCIENNE[ancienne.niveau].classe, ancienne.niveau === "remplacee" ? I.coche : I.alerte, NIVEAU_ANCIENNE[ancienne.niveau].texte)
      : badge("ui-badge--outline", I.historique, "Ancienne version");
  // Spec 029 : le conseil (badge, et sa raison sauf pour un composant à garder) et la dernière utilisation.
  const c = !carte && !ancienne ? p.conseil : null;
  const badgeConseil = c ? badge(CONSEIL[c.genre].classe, CONSEIL[c.genre].icone, c.titre) : "";
  const usage = carte ? null : utilisation(p);
  const conseil =
    carte && ancienne
      ? `<span class="programme__conseil">Plus récente, déjà installée&nbsp;: <strong>${echapper(ancienne.recente)}</strong>. ${echapper(ancienne.conseil)}</span>`
      : c && c.genre !== "garder"
        ? `<span class="programme__conseil">${echapper(c.raison)}</span>`
        : "";
  const ligneUsage = usage ? `<span class="programme__usage">${echapper(usage)}${p.lancements ? ` · ${nombre(p.lancements)} ${pluriel(p.lancements, "lancement", "lancements")}` : ""}</span>` : "";
  const parametres =
    p.protection === null || p.protection === "necessaire-a-clean"
      ? `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-outil="applis">Ouvrir les Paramètres</button>`
      : "";
  // Spec 023 : le dossier du programme, dans l'Explorateur ; le cœur le revérifie au clic.
  const dossier = p.dossier
    ? `<button type="button" class="ui-btn ui-btn--ghost ui-btn--icon" data-dossier="${echapper(p.id)}" aria-label="Ouvrir le dossier de ${echapper(p.nom)}" title="Ouvrir le dossier\u00a0: ${echapper(p.dossier)}">${I.dossier}</button>`
    : "";
  // Le chemin en clair, sélectionnable ; absent quand Windows ne le déclare pas et pour le Store.
  const emplacement = p.dossier
    ? `<span class="programme__emplacement"><span class="sr-only">Emplacement\u00a0: </span><span class="mono">${echapper(p.dossier)}</span></span>`
    : "";
  const action = p.refus
    ? `<span class="ui-note programme__refus">${echapper(p.refus.charAt(0).toUpperCase() + p.refus.slice(1))}</span>${parametres}${dossier}`
    : `${dossier}<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-desinstaller="${echapper(p.id)}" aria-label="Désinstaller ${echapper(p.nom)}">Désinstaller…</button>`;
  return `<li class="programme" data-id="${echapper(p.id)}">
    <div class="programme__corps avec-vignette">${vignette({ categorie: p.categorie, cle: `programme:${p.id}`, icone: iconeConnue(`programme:${p.id}`) })}<span class="programme__nom">${echapper(p.nom)}</span>${protection}${vieille}${badgeConseil}<span class="programme__meta">${meta}</span>${emplacement}${ligneUsage}${conseil}</div>
    <div class="programme__taille"><span class="chiffre">${t.texte}</span>${t.valeur && plusGros ? barre(t.valeur / plusGros) : ""}</div>
    <div class="programme__action">${action}</div>
  </li>`;
}

function rendre() {
  const filtre = ($<HTMLInputElement>("#cherche-programme").value || "").trim().toLowerCase();
  const tri = $<HTMLSelectElement>("#tri-programmes").value;
  const usage = $<HTMLSelectElement>("#filtre-usage").value;
  const visibles = liste.filter(
    (p) =>
      (!filtre || p.nom.toLowerCase().includes(filtre) || (p.editeur ?? "").toLowerCase().includes(filtre)) &&
      correspond(p, usage),
  );
  if (tri === "taille") visibles.sort((a, b) => tailleDe(b).valeur - tailleDe(a).valeur);
  else if (tri === "date") visibles.sort((a, b) => (b.date ?? "").localeCompare(a.date ?? ""));
  else if (tri === "utilisation") visibles.sort(parUtilisation);
  else visibles.sort((a, b) => a.nom.localeCompare(b.nom, "fr"));
  plusGros = Math.max(0, ...visibles.map((p) => tailleDe(p).valeur));
  $("#compte-programmes").textContent = charge
    ? filtre || usage !== "tous"
      ? `${nombre(visibles.length)} sur ${nombre(liste.length)} ${pluriel(liste.length, "programme", "programmes")}.`
      : `${nombre(liste.length)} ${pluriel(liste.length, "programme installé", "programmes installés")}.`
    : "";
  $("#liste-programmes").innerHTML = visibles.length
    ? visibles.map((p) => ligne(p)).join("")
    : charge
      ? `<li class="vide">${I.rechercheVide}<span>Aucun programme ne correspond.</span></li>`
      : "";
  chargerIcones($("#liste-programmes"));
  rendreStats();
  rendreAnciennes();
  if (erreurStore) statut(alerte("Applis du Store non lues", echapper(erreurStore), "info"));
}

const anciennes = () => liste.filter((p) => ancienneDe(p) !== null);

/** La vue d’ensemble (spec 029) : chiffres, place par catégorie, installations par mois, les 10
 * plus gros. Toujours la liste entière, sans filtre ; la place mesurée quand elle est connue. */
function rendreStats() {
  $("#stats-programmes").hidden = !charge || liste.length === 0;
  if (!charge) return;
  const r = resumer(liste);
  const valeur = (p: ProgrammeVue) => tailleDe(p).valeur;
  const total = liste.reduce((s, p) => s + valeur(p), 0);
  const mesurees = liste.every((p) => tailles.has(p.id) || !p.mesurable);
  const chiffres: [string, string][] = [
    ["Programmes", `${nombre(r.nombre)}${r.store ? `, dont ${nombre(r.store)} du Store` : ""}`],
    [mesurees ? "Place mesurée" : "Place (en partie déclarée)", taille(total)],
    ["Pas utilisés depuis 6 mois", nombre(r.inutilises)],
    ["Avec un conseil", nombre(r.conseils)],
  ];
  $("#stats-chiffres").innerHTML = chiffres.map(([t, v]) => `<div><dt>${t}</dt><dd>${v}</dd></div>`).join("");
  const parts = parCategorie(liste, valeur).filter((x) => x.taille > 0).slice(0, 8);
  const plus = Math.max(0, ...parts.map((x) => x.taille));
  $("#stats-categories").innerHTML = parts
    .map(
      (x) =>
        `<li><span>${echapper(CATEGORIES[x.categorie]?.nom ?? x.categorie)} <small class="ui-note">(${nombre(x.nombre)})</small></span><span class="chiffre">${taille(x.taille)}</span>${barre(plus ? x.taille / plus : 0)}</li>`,
    )
    .join("");
  const mois = parMois(liste);
  $("#stats-mois").innerHTML = colonnes({ points: mois.points, nom: "Programmes installés par mois" });
  $("#stats-mois-note").textContent = mois.approximatives
    ? `${nombre(mois.approximatives)} ${pluriel(mois.approximatives, "date approximative", "dates approximatives")} (date de la dernière écriture dans le registre).`
    : "";
  const gros = liste.filter((p) => valeur(p) > 0).sort((a, b) => valeur(b) - valeur(a)).slice(0, 10);
  $("#stats-gros").innerHTML = gros
    .map((p) => `<li><span>${echapper(p.nom)}</span><span class="chiffre">${tailleDe(p).texte}</span>${barre(gros[0] ? valeur(p) / valeur(gros[0]) : 0)}</li>`)
    .join("");
}

/** Les inscriptions orphelines de Sécurité Windows (spec 029) : expliquées, jamais retirées par Clean. */
function rendreSecurite(liste: InscriptionVue[]) {
  const orphelines = liste.filter((i) => i.orpheline);
  $("#carte-securite").hidden = orphelines.length === 0;
  $("#liste-securite").innerHTML = orphelines
    .map(
      (i, n) => `<div class="securite-orpheline">
        <p><strong>${echapper(i.nom)}</strong> (${echapper(i.genre)}) est encore inscrit dans Sécurité Windows, mais ses fichiers ont disparu${i.chemin ? `\u00a0: <span class="mono">${echapper(i.chemin)}</span>` : ""}.</p>
        <p class="ui-note">Relancez d’abord l’outil de suppression de son éditeur, puis redémarrez. Si l’inscription reste, lancez vous-même cette commande dans PowerShell ouvert en administrateur, puis redémarrez. Clean ne la lance jamais.</p>
        <details><summary>Voir la commande</summary><pre id="commande-securite-${n}">${echapper(i.commande ?? "")}</pre>
        <button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-copier="commande-securite-${n}">Copier la commande</button></details>
      </div>`,
    )
    .join("");
}

/** La carte « Anciennes versions » (spec 021) : toujours la liste entière, sans le filtre de recherche. */
function rendreAnciennes() {
  const vieilles = anciennes().sort((a, b) => tailleDe(b).valeur - tailleDe(a).valeur);
  $("#carte-anciennes").hidden = vieilles.length === 0;
  const n = vieilles.length;
  // Une somme seulement quand chaque taille est mesurée : jamais une taille déclarée comptée comme mesurée.
  const mesurees = vieilles.every((p) => tailles.has(p.id));
  const total = vieilles.reduce((s, p) => s + (tailles.get(p.id) ?? 0), 0);
  $("#resume-anciennes").textContent = n
    ? `${nombre(n)} ${pluriel(n, "programme installé", "programmes installés")} à côté d’une version plus récente du même programme${mesurees && total ? `, ${taille(total)} en tout` : ""}. Chacune se désinstalle par l’assistant de son éditeur.`
    : "";
  $("#liste-anciennes").innerHTML = vieilles.map((p) => ligne(p, true)).join("");
  chargerIcones($("#liste-anciennes"));
}

/** Lit la liste (lecture seule), puis mesure les dossiers au fil de l'eau. */
export function chargerProgrammes(): Promise<void> {
  if (enCours) return enCours;
  enCours = (async () => {
    if (!charge) statut(`<p class="ui-note">Lecture des programmes installés…</p>`);
    try {
      const v = await suivre("programmes", api.programmes());
      liste = v.programmes;
      erreurStore = v.erreur_store;
      charge = true;
      statut("");
      rendre();
      auChargement(liste.length, anciennes().length, resumer(liste).inutilises);
      void api
        .inscriptionsSecurite()
        .then(rendreSecurite)
        .catch(() => {});
      void api
        .mesurerProgrammes((t) => {
          tailles.set(t.id, t.taille);
          for (const cellule of document.querySelectorAll(`.programme[data-id="${CSS.escape(t.id)}"] .programme__taille .chiffre`)) {
            cellule.textContent = taille(t.taille);
          }
        })
        .catch(() => {})
        .then(() => {
          // Tailles connues (toutes, ou celles d'avant un arrêt) : les barres se comparent au plus gros, le tri suit.
          const actif = (document.activeElement as HTMLElement | null)?.dataset.desinstaller;
          rendre();
          if (actif) document.querySelector<HTMLElement>(`[data-desinstaller="${CSS.escape(actif)}"]`)?.focus();
        });
    } catch (e) {
      statut(alerte("Liste illisible", echapper(String(e))));
    } finally {
      enCours = null;
    }
  })();
  return enCours;
}

export const nombreDeProgrammes = () => (charge ? liste.length : null);

// ---------- Désinstallation ----------

/** Le parcours d'une désinstallation, montré en frise en tête du dialogue. */
const etapes = (p: ProgrammeVue) => [
  p.portee === "store" ? "Retrait par Windows" : (p.lanceur ?? "Assistant"),
  "Vérification",
  "Fichiers laissés",
  "Corbeille",
];

function corps(html: string, pied: string, etape: number | null = null) {
  const f = etape !== null && courant ? frise(etapes(courant), etape, "Étapes de la désinstallation") : "";
  $("#desinstaller-corps").innerHTML = f + html;
  $("#desinstaller-pied").innerHTML = pied;
}

function arreterAttente() {
  if (attente !== null) window.clearInterval(attente);
  attente = null;
}

// Une désinstallation à la fois : chaque ouverture du dialogue a son jeton, et un résultat qui
// arrive après coup (vérification lente, autre programme) est ignoré. Les restes ne sont cherchés
// qu'une fois : une seconde recherche remplacerait les clés que le dialogue affiche.
let jeton = 0;
let verificationEnCours = false;
let restesCherches = false;
const encoreActuel = (p: ProgrammeVue, j: number) => courant === p && jeton === j;

function ouvrirConfirmation(p: ProgrammeVue) {
  arreterAttente();
  courant = p;
  jeton += 1;
  restesCherches = false;
  const d = $<HTMLDialogElement>("#dlg-desinstaller");
  $("#desinstaller-titre").textContent = `Désinstaller ${p.nom}\u00a0?`;
  const store = p.portee === "store";
  const lanceur = p.lanceur;
  const explication = store
    ? "Windows retire l’appli pour votre compte. Ses données dans votre profil partent avec elle."
    : lanceur
      ? `${echapper(lanceur)} s’ouvre pour la désinstallation&nbsp;: suivez ses étapes.`
      : "Clean ouvre le programme de désinstallation de l’éditeur. Suivez ses étapes&nbsp;; Windows peut demander l’autorisation administrateur.";
  const partage =
    p.protection === "partage"
      ? `<label class="case-confirmation"><input type="checkbox" id="desinstaller-partage">Je sais que d’autres programmes peuvent en avoir besoin.</label>`
      : "";
  // Le programme visé, reconnaissable (spec 022) : éditeur, version, taille.
  const t = tailleDe(p);
  const fiche = [p.editeur, p.version, t.valeur ? t.texte : null]
    .filter(Boolean)
    .map((m) => echapper(String(m)))
    .join(" · ");
  const ensuite = lanceur
    ? ""
    : `<p>Ensuite, Clean cherchera les fichiers laissés par ${echapper(p.nom)} et vous les montrera avant de les mettre à la corbeille.</p>`;
  corps(
    `${fiche ? `<p class="ui-note desinstaller__fiche">${fiche}</p>` : ""}<p>${explication}</p>${ensuite}${p.geste ? `<details class="geste__commande"><summary>Commande de désinstallation</summary><p class="mono geste">${echapper(p.geste)}</p></details>` : ""}${partage}`,
    `<button type="button" class="ui-btn ui-btn--outline" data-fermer>Annuler</button><button type="button" class="ui-btn" id="desinstaller-lancer"${partage ? " disabled" : ""}>${store ? "Retirer l’appli" : lanceur ? `Ouvrir ${echapper(lanceur)}` : "Ouvrir l’assistant"}</button>`,
    0,
  );
  d.showModal();
  $<HTMLButtonElement>("#dlg-desinstaller [data-fermer]").focus();
}

async function lancer() {
  const p = courant;
  if (!p) return;
  const j = jeton;
  corps(
    `<p>En attente de l’assistant de désinstallation…</p><div class="progression progression--indeterminee" aria-hidden="true"><i></i></div><p class="ui-note">Suivez ses étapes. Quand il a fini, Clean le voit tout seul&nbsp;; sinon, cliquez sur «&nbsp;J’ai terminé&nbsp;».</p>`,
    `<button type="button" class="ui-btn" id="desinstaller-fini">J’ai terminé</button>`,
    0,
  );
  try {
    const r = await api.desinstallerProgramme(p.id);
    if (!encoreActuel(p, j)) return;
    if (r.lancement.genre === "adresse") {
      corps(
        `<p>${echapper(p.lanceur ?? "Le lanceur")} s’est ouvert. La désinstallation se fait là-bas&nbsp;; revenez ensuite relire la liste.</p>`,
        `<button type="button" class="ui-btn" data-fermer>Fermer</button>`,
      );
      return;
    }
    if (!r.encore_installe) return void montrerRestes(p, j);
    if (r.code === 1602) {
      corps(
        `<p>Vous avez fermé l’assistant sans désinstaller\u00a0: ${echapper(p.nom)} est toujours installé.</p>`,
        `<button type="button" class="ui-btn" data-fermer>Fermer</button>`,
        0,
      );
      return;
    }
    if (r.message && r.code !== 0) {
      corps(
        `<p>L’assistant s’est terminé&nbsp;: ${echapper(r.message)}.</p><p>${echapper(p.nom)} est encore installé.</p>`,
        `<button type="button" class="ui-btn" data-fermer>Fermer</button>`,
      );
      return;
    }
    // L'assistant a pu se relancer ailleurs : on regarde toutes les deux secondes.
    arreterAttente();
    attente = window.setInterval(() => void verifier(false), 2000);
  } catch (e) {
    if (!encoreActuel(p, j)) return;
    corps(alerte("Désinstallation non lancée", echapper(String(e))), `<button type="button" class="ui-btn" data-fermer>Fermer</button>`);
  }
}

async function verifier(clic: boolean) {
  const p = courant;
  if (!p || verificationEnCours || restesCherches) return;
  const j = jeton;
  verificationEnCours = true;
  const installe = await api.verifierProgramme(p.id).catch(() => true);
  verificationEnCours = false;
  if (!encoreActuel(p, j)) return;
  if (!installe) {
    arreterAttente();
    void montrerRestes(p, j);
  } else if (clic) {
    arreterAttente();
    corps(
      `<p>${echapper(p.nom)} est toujours installé&nbsp;: vous avez peut-être fermé l’assistant sans désinstaller.</p>`,
      `<button type="button" class="ui-btn ui-btn--outline" id="desinstaller-reverifier">Vérifier de nouveau</button><button type="button" class="ui-btn" data-fermer>Fermer</button>`,
      1,
    );
  }
}

let restes: ResteVue[] = [];

function rendreRestes(p: ProgrammeVue) {
  const deplacables = restes.filter((r) => r.deplacable);
  const montres = restes.filter((r) => !r.deplacable);
  const caseReste = (r: ResteVue) =>
    `<li><label class="reste"><input type="checkbox" data-reste="${echapper(r.cle)}"${r.coche ? " checked" : ""}><span class="reste__texte"><span class="mono">${echapper(r.chemin)}</span>${r.donnees ? `<span class="ui-badge ui-badge--warning">Contient vos données</span>` : ""}</span><span class="chiffre">${taille(r.taille)}</span></label></li>`;
  const html = [
    `<p>${echapper(p.nom)} est désinstallé.</p>`,
    deplacables.length
      ? `<p>Fichiers laissés dans votre profil. Seul l’ancien dossier d’installation est coché d’office&nbsp;; les autres sont à vérifier.</p><div class="selection" id="restes-selection"></div><ul class="restes">${deplacables.map(caseReste).join("")}</ul>`
      : `<p class="ui-note">Aucun fichier laissé dans votre profil.</p>`,
    montres.length
      ? `<p class="ui-note">Montré seulement (dossiers partagés de Windows, que Clean ne déplace pas)&nbsp;:</p><ul class="restes">${montres.map((r) => `<li class="mono">${echapper(r.chemin)}</li>`).join("")}</ul>`
      : "",
  ].join("");
  corps(
    html,
    deplacables.length
      ? `<button type="button" class="ui-btn ui-btn--outline" data-fermer>Laisser ces fichiers</button><button type="button" class="ui-btn" id="restes-apercu">${I.corbeille}Retirer les fichiers laissés</button>`
      : `<button type="button" class="ui-btn" data-fermer>Fermer</button>`,
    2,
  );
  majBoutonRestes();
  const zone = document.querySelector<HTMLElement>("#restes-selection");
  if (zone) {
    const dessiner = () => {
      const n = document.querySelectorAll("#desinstaller-corps input[data-reste]:checked").length;
      rendreBarre(zone, {
        compte: `${n} ${pluriel(n, "fichier laissé coché", "fichiers laissés cochés")} sur ${deplacables.length}`,
        reinitialisable: deplacables.some((r) => r.coche !== !!document.querySelector<HTMLInputElement>(`input[data-reste="${CSS.escape(r.cle)}"]`)?.checked),
      });
    };
    const cocher = (v: boolean | null) => {
      for (const c of document.querySelectorAll<HTMLInputElement>("#desinstaller-corps input[data-reste]")) {
        c.checked = v === null ? !!deplacables.find((r) => r.cle === c.dataset.reste)?.coche : v;
      }
      majBoutonRestes();
      dessiner();
    };
    brancherBarre(zone, { toutCocher: () => cocher(true), toutDecocher: () => cocher(false), reinitialiser: () => cocher(null) });
    document.querySelector("#desinstaller-corps")?.addEventListener("change", () => dessiner());
    dessiner();
  }
}

function majBoutonRestes() {
  const b = document.querySelector<HTMLButtonElement>("#restes-apercu");
  if (b) b.disabled = !document.querySelector('#desinstaller-corps input[data-reste]:checked');
}

async function montrerRestes(p: ProgrammeVue, j: number) {
  if (!encoreActuel(p, j) || restesCherches) return;
  restesCherches = true;
  arreterAttente();
  $("#desinstaller-titre").textContent = `${p.nom} désinstallé`;
  corps(`<p class="ui-note">Recherche des fichiers laissés…</p>`, "", 2);
  try {
    const trouves = await api.restesProgramme(p.id);
    if (!encoreActuel(p, j)) return;
    restes = trouves;
    rendreRestes(p);
  } catch (e) {
    if (!encoreActuel(p, j)) return;
    corps(alerte("Fichiers laissés non cherchés", echapper(String(e))), `<button type="button" class="ui-btn" data-fermer>Fermer</button>`);
  }
  // La liste a changé.
  liste = liste.filter((x) => x.id !== p.id);
  rendre();
}

function apercuRestes() {
  const p = courant;
  if (!p) return;
  const cles = [...document.querySelectorAll<HTMLInputElement>("#desinstaller-corps input[data-reste]:checked")].map(
    (c) => c.dataset.reste ?? "",
  );
  $<HTMLDialogElement>("#dlg-desinstaller").close();
  void ouvrirApercu({ preparer: () => api.preparerRestes(p.id, cles), apres: () => {} });
}

export function brancherProgrammes(surChargement: (n: number, anciennes: number, inutilises: number) => void) {
  auChargement = surChargement;
  $("#cherche-programme").addEventListener("input", rendre);
  $("#tri-programmes").addEventListener("change", rendre);
  $("#filtre-usage").addEventListener("change", rendre);
  const desinstaller = (e: Event) => {
    const d = (e.target as HTMLElement).closest<HTMLElement>("[data-dossier]");
    if (d?.dataset.dossier) {
      api.ouvrirDossierProgramme(d.dataset.dossier).catch((err) => statut(alerte("Dossier non ouvert", echapper(String(err)))));
      return;
    }
    const b = (e.target as HTMLElement).closest<HTMLElement>("[data-desinstaller]");
    const p = b && liste.find((x) => x.id === b.dataset.desinstaller);
    if (p) ouvrirConfirmation(p);
  };
  $("#liste-programmes").addEventListener("click", desinstaller);
  $("#liste-anciennes").addEventListener("click", desinstaller);
  const dialogue = $<HTMLDialogElement>("#dlg-desinstaller");
  dialogue.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button");
    if (!b) return;
    if (b.id === "desinstaller-lancer") void lancer();
    else if (b.id === "desinstaller-fini" || b.id === "desinstaller-reverifier") void verifier(true);
    else if (b.id === "restes-apercu") apercuRestes();
  });
  dialogue.addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (c.id === "desinstaller-partage") $<HTMLButtonElement>("#desinstaller-lancer").disabled = !c.checked;
    if (c.dataset.reste !== undefined) majBoutonRestes();
  });
  dialogue.addEventListener("close", arreterAttente);
}
