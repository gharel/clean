// Écran « Sécurité » (spec 034, ADR 0015), en lecture seule : secrets laissés en clair (jamais leur
// valeur), Microsoft Defender et ses exclusions, ports en écoute. Clean montre, explique et donne la
// commande à lancer vous-même ; il ne change rien.
import { Chrono } from "./activite";
import { commencer, finir } from "./analyses";
import { api } from "./api";
import { $ } from "./etat";
import { date, echapper, nombre, pluriel } from "./format";
import { I } from "./icones";
import type { DefenderVue, EcouteVue, ExclusionVue, ExclusionsVue, InscriptionVue, PortsVue, SecretsVue, TrouvailleVue } from "./types";

let secrets: SecretsVue | null = null;
let defender: DefenderVue | null = null;
let inscriptions: InscriptionVue[] = [];
let exclusions: ExclusionsVue | null = null;
let exclusionsRefusees = false;
let ports: PortsVue | null = null;
let rechercheSecrets: Promise<void> | null = null;
let auChangement: () => void = () => {};

const alerte = (titre: string, texte: string) =>
  `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">${echapper(titre)}</p><p class="ui-alert__description">${echapper(texte)}</p></div>`;

/** Les comptes repris au Bilan, d’après les lectures de la session. */
export function resumeSecurite() {
  return {
    secrets: secrets && !secrets.interrompue ? secrets.a_proteger : null,
    exclusions: exclusions ? exclusions.larges : null,
    reseau: ports ? ports.programmes_reseau : null,
  };
}

/** Un bloc de commandes à copier : `id` unique dans la page. */
function blocCommandes(id: string, commandes: string[], note: string): string {
  if (!commandes.length) return "";
  return `<details class="securite__commande"><summary>Voir la commande</summary><p class="ui-note">${echapper(note)}</p><pre class="mono" id="${id}">${echapper(commandes.join("\n"))}</pre><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-copier="${id}">Copier la commande</button></details>`;
}

// ---------- Secrets ----------

const GRAVITES: { id: TrouvailleVue["gravite"]; titre: string; badge: string }[] = [
  { id: "a-proteger", titre: "À protéger", badge: "ui-badge--destructive" },
  { id: "a-surveiller", titre: "À surveiller", badge: "ui-badge--secondary" },
  { id: "attendu", titre: "Attendu", badge: "ui-badge--outline" },
];

function ligneTrouvaille(t: TrouvailleVue): string {
  const g = GRAVITES.find((x) => x.id === t.gravite);
  const fois = t.occurrences > 1 ? `, ${nombre(t.occurrences)} fois` : "";
  const nettoyage = t.regle ? `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-aller="vider">Voir dans le Nettoyage</button>` : "";
  return `<li class="securite__ligne" data-trouvaille="${echapper(t.cle)}">
    <div class="securite__corps">
      <span class="securite__nom">${echapper(t.nom)} <span class="ui-badge ${g?.badge ?? ""}">${echapper(g?.titre ?? "")}</span></span>
      <span class="securite__meta mono">${echapper(t.fichier)}</span>
      <span class="securite__meta">Ligne ${nombre(t.ligne)}${fois}${t.depot ? ` · dépôt ${echapper(t.depot)}` : ""}</span>
      <ul class="securite__raisons">${t.raisons.map((r) => `<li>${echapper(r)}</li>`).join("")}</ul>
      ${t.conseil ? `<p class="securite__conseil">${I.alerte}<span>${echapper(t.conseil)}</span></p>` : ""}
      ${blocCommandes(`commande-secret-${t.cle}`, t.commandes, "À lancer dans PowerShell. Clean ne la lance jamais et ne modifie aucun fichier.")}
    </div>
    <div class="securite__action"><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-ouvrir-securite="${echapper(t.cle)}">Ouvrir le dossier</button>${nettoyage}</div>
  </li>`;
}

function rendreSecrets() {
  const zone = $("#liste-secrets");
  if (!secrets) {
    zone.innerHTML = "";
    $("#resume-secrets").textContent = "";
    return;
  }
  const s = secrets;
  const sautes = [
    s.trop_gros ? `${nombre(s.trop_gros)} de plus de 20\u00a0Mo` : "",
    s.binaires ? `${nombre(s.binaires)} ${pluriel(s.binaires, "binaire", "binaires")}` : "",
    s.en_ligne ? `${nombre(s.en_ligne)} en ligne seulement` : "",
  ].filter(Boolean);
  $("#resume-secrets").textContent = `${nombre(s.fichiers_lus)} ${pluriel(s.fichiers_lus, "fichier lu", "fichiers lus")}${sautes.length ? `, pas lus\u00a0: ${sautes.join(", ")}` : ""}.${s.interrompue ? " Recherche arrêtée avant la fin." : ""}${s.projets.length ? "" : " Ajoutez vos dossiers de projets dans Réglages pour y chercher aussi."}`;
  if (!s.trouvailles.length) {
    zone.innerHTML = `<div class="vide vide--bien">${I.bouclierCoche}<span>Aucun secret en clair dans les emplacements lus.</span></div>`;
    return;
  }
  zone.innerHTML = GRAVITES.map((g) => {
    const liste = s.trouvailles.filter((t) => t.gravite === g.id);
    if (!liste.length) return "";
    const contenu = `<ul class="securite__liste">${liste.map(ligneTrouvaille).join("")}</ul>`;
    const titre = `${g.titre} (${nombre(liste.length)})`;
    // « Attendu » : replié par défaut.
    return g.id === "attendu"
      ? `<details class="securite__groupe"><summary><h3>${titre}</h3></summary>${contenu}</details>`
      : `<section class="securite__groupe"><h3>${titre}</h3>${contenu}</section>`;
  }).join("");
}

export function chercherSecrets(): Promise<void> {
  if (rechercheSecrets) return rechercheSecrets;
  const bouton = $<HTMLButtonElement>("[data-action='chercher-secrets']");
  const arreter = $("[data-action='arreter-secrets']");
  rechercheSecrets = (async () => {
    bouton.disabled = true;
    arreter.hidden = false;
    $("#statut-secrets").innerHTML = `<div class="progression progression--indeterminee" aria-hidden="true"><i></i></div><p class="ui-note">Recherche des clés, jetons et mots de passe en clair…</p><p class="ui-note chrono" data-chrono></p>`;
    new Chrono(() => document.querySelector<HTMLElement>("#statut-secrets [data-chrono]"));
    commencer("secrets");
    let fin: number | null = null;
    try {
      secrets = await api.chercherSecrets();
      if (!secrets.interrompue) fin = secrets.date;
      $("#statut-secrets").innerHTML = "";
    } catch (e) {
      $("#statut-secrets").innerHTML = alerte("Recherche interrompue", String(e));
    } finally {
      finir("secrets", fin !== null, fin ?? undefined);
      bouton.disabled = false;
      arreter.hidden = true;
      rechercheSecrets = null;
      rendreSecrets();
      auChangement();
    }
  })();
  return rechercheSecrets;
}

// ---------- Defender ----------

const MODES: Record<NonNullable<DefenderVue["etat"]>["mode"], string> = {
  actif: "Actif",
  passif: "Passif\u00a0: un autre antivirus protège ce PC",
  desactive: "Désactivé",
  inconnu: "Inconnu",
};

function rendreDefender() {
  const zone = $("#etat-defender");
  if (!defender) {
    zone.innerHTML = `<p class="ui-note">Lecture de l’état…</p>`;
  } else if (!defender.etat) {
    zone.innerHTML = alerte("État illisible", defender.erreur ?? "Windows n’a pas répondu.");
  } else {
    const e = defender.etat;
    const age = e.age_definitions === null ? "inconnu" : e.age_definitions === 0 ? "aujourd’hui" : `il y a ${nombre(e.age_definitions)} ${pluriel(e.age_definitions, "jour", "jours")}`;
    zone.innerHTML = `<dl class="securite__etat">
      <dt>Protection en temps réel</dt><dd>${e.temps_reel ? "Active" : "Désactivée"}</dd>
      <dt>Mode</dt><dd>${echapper(MODES[e.mode])}</dd>
      <dt>Définitions</dt><dd>${age}</dd>
      <dt>Dernière analyse</dt><dd>${e.derniere_analyse ? date(e.derniere_analyse) : "Jamais"}</dd>
    </dl>`;
  }
  const orphelines = inscriptions.filter((i) => i.orpheline);
  $("#orphelines-defender").innerHTML = orphelines
    .map(
      (i, n) => `<div class="securite-orpheline"><p><strong>${echapper(i.nom)}</strong> (${echapper(i.genre)}) est encore inscrit dans Sécurité Windows, mais ses fichiers ont disparu.</p>
      ${blocCommandes(`commande-orpheline-${n}`, i.commande ? [i.commande] : [], "Dans PowerShell ouvert en administrateur, puis redémarrez. Clean ne la lance jamais.")}</div>`,
    )
    .join("");
}

const CLASSES: Record<ExclusionVue["classe"], { titre: string; badge: string }> = {
  large: { titre: "Large", badge: "ui-badge--destructive" },
  "chemin-absent": { titre: "Chemin absent", badge: "ui-badge--secondary" },
  ciblee: { titre: "Ciblée", badge: "ui-badge--outline" },
};
const GENRES: Record<ExclusionVue["genre"], string> = { chemin: "Dossier", extension: "Extension", processus: "Programme", adresse: "Adresse" };

function rendreExclusions() {
  const zone = $("#liste-exclusions");
  if (exclusionsRefusees) {
    zone.innerHTML = `<p class="ui-note">Invite refusée\u00a0: rien n’a été lu.</p>`;
    return;
  }
  if (!exclusions) {
    zone.innerHTML = "";
    return;
  }
  if (!exclusions.exclusions.length) {
    zone.innerHTML = `<div class="vide vide--bien">${I.bouclierCoche}<span>Aucune exclusion\u00a0: Defender analyse tout.</span></div>`;
    return;
  }
  zone.innerHTML = `<ul class="securite__liste">${exclusions.exclusions
    .map(
      (x, n) => `<li class="securite__ligne"><div class="securite__corps">
        <span class="securite__nom">${GENRES[x.genre]} <span class="mono">${echapper(x.valeur)}</span> <span class="ui-badge ${CLASSES[x.classe].badge}">${CLASSES[x.classe].titre}</span></span>
        <span class="securite__meta">${echapper(x.explication)}</span>
        ${blocCommandes(`commande-exclusion-${n}`, x.commandes, "Dans un terminal administrateur. Clean ne change aucun réglage de Defender.")}
      </div></li>`,
    )
    .join("")}</ul>`;
}

async function lireExclusions() {
  const bouton = $<HTMLButtonElement>("[data-action='lire-exclusions']");
  bouton.disabled = true;
  $("#statut-exclusions").innerHTML = `<p class="ui-note">Confirmez l’invite de Windows\u00a0: l’aide ne fait que lire.</p>`;
  commencer("exclusions");
  let fin: number | null = null;
  try {
    const r = await api.lireExclusions();
    exclusionsRefusees = r === null;
    if (r) {
      exclusions = r;
      fin = r.date;
    }
    $("#statut-exclusions").innerHTML = "";
  } catch (e) {
    $("#statut-exclusions").innerHTML = alerte("Lecture impossible", String(e));
  } finally {
    finir("exclusions", fin !== null, fin ?? undefined);
    bouton.disabled = false;
    rendreExclusions();
    auChangement();
  }
}

// ---------- Ports ----------

const VERDICTS: Record<EcouteVue["avis"]["verdict"], { classe: string; texte: string }> = {
  "a-verifier": { classe: "ui-badge--warning", texte: "À vérifier" },
  attendu: { classe: "ui-badge--secondary", texte: "Attendu" },
  normal: { classe: "ui-badge--outline", texte: "Normal" },
};

function ligneEcoute(e: EcouteVue): string {
  const ouvert = e.reseau
    ? `<span class="ui-badge ui-badge--secondary">${I.globe}Ouvert au réseau</span>`
    : `<span class="ui-badge ui-badge--outline">Local seulement</span>`;
  const v = VERDICTS[e.avis.verdict];
  const verdict = `<span class="ui-badge ${v.classe}">${v.texte}</span>`;
  const nom = e.systeme ? (e.programme ? `${e.programme} (système)` : "Programme du système") : (e.programme ?? "Programme inconnu");
  const boutons = [
    e.programme_installe
      ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-voir-programme="${echapper(e.programme_installe)}">Voir dans Programmes</button>`
      : "",
    e.demarrage ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-voir-demarrage="${echapper(e.demarrage)}">Voir dans Démarrage</button>` : "",
    !e.systeme && e.chemin ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-ouvrir-securite="${echapper(e.cle)}">Ouvrir le dossier</button>` : "",
    e.services.length ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-outil="services">Ouvrir les Services</button>` : "",
  ].join("");
  const conseils = e.avis.conseils.length ? `<ul class="securite__conseils">${e.avis.conseils.map((c) => `<li>${echapper(c)}</li>`).join("")}</ul>` : "";
  const meta = [
    `${e.protocole} ${e.port} · ${e.adresses.map(echapper).join(", ")}`,
    e.editeur ? `éditeur\u00a0: ${echapper(e.editeur)}` : "",
    e.services.length ? `${pluriel(e.services.length, "service", "services")}\u00a0: ${e.services.map(echapper).join(", ")}` : "",
  ]
    .filter(Boolean)
    .join(" · ");
  return `<li class="securite__ligne" data-ecoute="${echapper(e.cle)}" data-verdict="${e.avis.verdict}"><div class="securite__corps">
    <span class="securite__nom">${echapper(nom)} ${verdict} ${ouvert}</span>
    <span class="securite__avis"><strong>${echapper(e.avis.titre)}.</strong> ${echapper(e.avis.explication)}</span>
    ${conseils}
    <span class="securite__meta">${meta}</span>
    ${e.chemin && !e.systeme ? `<span class="securite__meta mono">${echapper(e.chemin)}</span>` : ""}
  </div><div class="securite__action">${boutons}</div></li>`;
}

/** « Voir dans Programmes » : l’écran Programmes, filtré sur ce programme. */
function voirProgramme(nom: string) {
  const champ = $<HTMLInputElement>("#cherche-programme");
  champ.value = nom;
  champ.dispatchEvent(new Event("input"));
  location.hash = "#programmes";
}

/** « Voir dans Démarrage » : l’écran Démarrage, sur la ligne de l’entrée. */
function voirDemarrage(id: string) {
  location.hash = "#demarrage";
  let essais = 0;
  const chercher = () => {
    const ligne = document.querySelector<HTMLElement>(`#liste-demarrage .entree[data-id="${CSS.escape(id)}"]`);
    if (ligne) {
      ligne.scrollIntoView({ block: "center" });
      ligne.querySelector<HTMLElement>("input, button")?.focus();
    } else if (essais++ < 40) setTimeout(chercher, 100);
  };
  chercher();
}

function rendrePorts() {
  const zone = $("#liste-ports");
  if (!ports) {
    zone.innerHTML = "";
    $("#resume-ports").textContent = "";
    return;
  }
  // Spec 037 : « À vérifier » puis « Attendu » en tête ; ce qui est normal replié.
  const tete = ports.ecoutes.filter((e) => e.avis.verdict !== "normal");
  const autres = ports.ecoutes.filter((e) => e.avis.verdict === "normal");
  const n = tete.filter((e) => e.avis.verdict === "a-verifier").length;
  const attendus = tete.length - n;
  $("#resume-ports").textContent = [
    n ? `${nombre(n)} ${pluriel(n, "écoute à vérifier", "écoutes à vérifier")}` : "Aucune écoute à vérifier",
    attendus ? `${nombre(attendus)} ${pluriel(attendus, "attendue", "attendues")}` : "",
    autres.length ? `${nombre(autres.length)} de Windows, normales` : "",
  ]
    .filter(Boolean)
    .join(" · ");
  zone.innerHTML = `${tete.length ? `<ul class="securite__liste">${tete.map(ligneEcoute).join("")}</ul>` : ""}
    ${autres.length ? `<details class="securite__groupe"><summary><h3>Autres écoutes (${nombre(autres.length)})</h3></summary><ul class="securite__liste">${autres.map(ligneEcoute).join("")}</ul></details>` : ""}`;
}

async function listerPorts() {
  const bouton = $<HTMLButtonElement>("[data-action='lister-ports']");
  bouton.disabled = true;
  commencer("ports");
  let fin: number | null = null;
  try {
    ports = await api.ports();
    fin = ports.date;
    $("#statut-ports").innerHTML = "";
  } catch (e) {
    $("#statut-ports").innerHTML = alerte("Lecture impossible", String(e));
  } finally {
    finir("ports", fin !== null, fin ?? undefined);
    bouton.disabled = false;
    rendrePorts();
    auChangement();
  }
}

// ---------- Écran ----------

let lu = false;

/** À l’ouverture de l’écran : l’état de Defender et les inscriptions (sans droits, quelques secondes). */
export async function chargerSecurite() {
  if (lu) return;
  lu = true;
  rendreDefender();
  const [d, i] = await Promise.all([api.etatDefender().catch((e) => ({ etat: null, erreur: String(e) })), api.inscriptionsSecurite().catch(() => [])]);
  defender = d;
  inscriptions = i;
  rendreDefender();
}

async function ouvrirDossier(b: HTMLButtonElement) {
  try {
    await api.ouvrirDossierSecurite(b.dataset.ouvrirSecurite ?? "");
  } catch (e) {
    $("#statut-securite").innerHTML = alerte("Dossier non ouvert", String(e));
  }
}

export function brancherSecurite(surChangement: () => void) {
  auChangement = surChangement;
  $("#ecran-securite").addEventListener("click", (e) => {
    const t = e.target as HTMLElement;
    if (t.closest("[data-action='chercher-secrets']")) void chercherSecrets();
    else if (t.closest("[data-action='arreter-secrets']")) void api.annulerSecrets().catch(() => {});
    else if (t.closest("[data-action='lire-exclusions']")) void lireExclusions();
    else if (t.closest("[data-action='lister-ports']")) void listerPorts();
    const o = t.closest<HTMLButtonElement>("[data-ouvrir-securite]");
    if (o) void ouvrirDossier(o);
    const p = t.closest<HTMLButtonElement>("[data-voir-programme]");
    if (p?.dataset.voirProgramme) voirProgramme(p.dataset.voirProgramme);
    const d = t.closest<HTMLButtonElement>("[data-voir-demarrage]");
    if (d?.dataset.voirDemarrage) voirDemarrage(d.dataset.voirDemarrage);
  });
}
