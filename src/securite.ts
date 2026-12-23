// Écran « Sécurité » (spec 034, ADR 0015 ; refonte spec 039), en lecture seule : secrets laissés en
// clair (jamais leur valeur), Microsoft Defender et ses exclusions, ports en écoute. Clean montre,
// explique et donne la commande à lancer vous-même ; il ne change rien. Résumé en tête, « Tout
// vérifier », filtres, lignes courtes avec « Que faire », commandes cochées copiées en un script,
// « Ne plus signaler » (mémoire de la fenêtre).
import { compterNav } from "./nav-comptes";
import { Activite, Chrono, type Etape } from "./activite";
import { commencer, finir } from "./analyses";
import { api } from "./api";
import { $ } from "./etat";
import { date, echapper, nombre, pluriel } from "./format";
import { I } from "./icones";
import { ecrire, lire } from "./memoire";
import { brancherBarre, pastilles, rendreBarre } from "./selection";
import type { DefenderVue, EcouteVue, ExclusionVue, ExclusionsVue, InscriptionVue, PortsVue, SecretsVue, TrouvailleVue } from "./types";

let secrets: SecretsVue | null = null;
let defender: DefenderVue | null = null;
let inscriptions: InscriptionVue[] = [];
let exclusions: ExclusionsVue | null = null;
let exclusionsRefusees = false;
let ports: PortsVue | null = null;
let rechercheSecrets: Promise<void> | null = null;
let lecturePorts: Promise<void> | null = null;
let auChangement: () => void = () => {};

/** L'issue de la dernière lecture : « Rien à signaler » n'est dit que si tout a été lu (spec 044). */
type Issue = "complete" | "arretee" | "echec";
let issueSecrets: Issue = "complete";
let issuePorts: Issue = "complete";

// ---------- Mémoire de la fenêtre ----------

interface Masque {
  id: string;
  genre: "secret" | "port";
  nom: string;
  detail: string;
}
const CLE_MASQUES = "clean:securite-masques";
const CLE_NORMAL = "clean:securite-masquer-normal";
let masques: Masque[] = lire<Masque[]>(CLE_MASQUES, []);
let masquerNormal = lire<boolean>(CLE_NORMAL, true);
const masque = (id: string) => masques.some((m) => m.id === id);

/** Vos choix de cases, par identité ; sinon, l'office. */
const choixSecrets = new Map<string, boolean>();
const choixExclusions = new Map<string, boolean>();
let filtreSecrets = "tout";
let filtrePorts = "tout";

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
  return `<div class="securite__commande"><p class="ui-note">${echapper(note)}</p><pre class="mono" id="${id}">${echapper(commandes.join("\n"))}</pre><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-copier="${id}">Copier la commande</button></div>`;
}

/** « Que faire » : le détail replié d'une ligne. */
function queFaire(contenu: string): string {
  return contenu.trim() ? `<details class="securite__quefaire"><summary>Que faire</summary><div class="securite__quefaire-corps">${contenu}</div></details>` : "";
}

/** « Tout déplier » et « Tout replier » d'une carte. */
function outilsDeplier(carte: string): string {
  return `<div class="securite__deplier"><button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-deplier="${carte}" data-oui>Tout déplier</button><button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-deplier="${carte}">Tout replier</button></div>`;
}

// ---------- Résumé en tête ----------

function tuile(vers: string, titre: string, valeur: string, ton: "alerte" | "bien" | "neutre"): string {
  return `<button type="button" class="securite-tuile securite-tuile--${ton}" data-vers="${vers}"><span class="securite-tuile__titre">${echapper(titre)}</span><span class="securite-tuile__valeur chiffre">${echapper(valeur)}</span></button>`;
}

/** Les secrets « À surveiller » encore signalés : à montrer, sans les compter comme à protéger. */
const nbASurveiller = () => (secrets ? secrets.trouvailles.filter((t) => t.gravite === "a-surveiller" && !masque(idSecret(t))).length : 0);

function rendreTuiles() {
  const w = nbASurveiller();
  const s = secrets ? secrets.trouvailles.filter((t) => t.gravite === "a-proteger").length : null;
  const x = exclusions ? exclusions.larges : null;
  const p = ports ? groupes(ports).filter((g) => g.verdict === "a-verifier" && !masque(g.id)).length : null;
  const valeur = (n: number | null, un: string, des: string, rien: string) => (n === null ? "Pas encore lu" : n ? `${nombre(n)} ${pluriel(n, un, des)}` : rien);
  const ton = (n: number | null) => (n === null ? "neutre" : n ? "alerte" : "bien");
  // Une lecture arrêtée ou en échec ne donne jamais une tuile verte.
  const secretsSurs = issueSecrets === "complete";
  const valeurSecrets = issueSecrets === "echec" ? "Recherche impossible" : !secretsSurs && s === 0 ? "Recherche arrêtée" : null;
  const aVoir = (s ?? 0) + (x ?? 0) + (p ?? 0);
  compterNav("securite", aVoir, `${aVoir} ${aVoir > 1 ? "points à voir" : "point à voir"}`);
  $("#tuiles-securite").innerHTML = [
    tuile(
      "titre-secrets",
      "Secrets en clair",
      valeurSecrets ?? valeur(s, "à protéger", "à protéger", w ? `${nombre(w)} à surveiller` : "Rien à protéger"),
      valeurSecrets || (s === 0 && w) ? "neutre" : ton(s),
    ),
    tuile("titre-defender", "Microsoft Defender", exclusionsRefusees ? "Invite refusée" : valeur(x, "exclusion large", "exclusions larges", "Aucune exclusion large"), ton(x)),
    tuile("titre-ports", "Ports en écoute", issuePorts === "echec" ? "Lecture impossible" : valeur(p, "à vérifier", "à vérifier", "Rien à vérifier"), issuePorts === "echec" ? "neutre" : ton(p)),
  ].join("");
}

// ---------- Copier les commandes cochées ----------

function copierScript(bouton: HTMLButtonElement, blocs: { titre: string; commandes: string[] }[], entete: string) {
  const texte = [`# ${entete}`, "# Clean ne lance jamais ces commandes : relisez-les avant de les lancer vous-même.", ""]
    .concat(blocs.flatMap((b) => [`# ${b.titre}`, ...b.commandes, ""]))
    .join("\n");
  const avant = bouton.dataset.texteAvant ?? bouton.innerHTML;
  bouton.dataset.texteAvant = avant;
  void navigator.clipboard
    .writeText(texte)
    .then(() => (bouton.textContent = `Copié (${nombre(blocs.length)})`))
    .catch(() => (bouton.textContent = "Copie impossible"))
    .finally(() => setTimeout(() => (bouton.innerHTML = avant), 2500));
}

// ---------- Secrets ----------

const GRAVITES: { id: TrouvailleVue["gravite"]; titre: string; badge: string }[] = [
  { id: "a-proteger", titre: "À protéger", badge: "ui-badge--destructive" },
  { id: "a-surveiller", titre: "À surveiller", badge: "ui-badge--secondary" },
  { id: "attendu", titre: "Attendu", badge: "ui-badge--outline" },
];

const idSecret = (t: TrouvailleVue) => `s:${t.nom}|${t.fichier}`;
const secretCoche = (t: TrouvailleVue) => choixSecrets.get(idSecret(t)) ?? t.gravite === "a-proteger";

function secretsVisibles(): TrouvailleVue[] {
  if (!secrets) return [];
  return secrets.trouvailles.filter(
    (t) =>
      !masque(idSecret(t)) &&
      (filtreSecrets === "tout" ? !(masquerNormal && t.gravite === "attendu") : t.gravite === filtreSecrets),
  );
}

function ligneTrouvaille(t: TrouvailleVue): string {
  const g = GRAVITES.find((x) => x.id === t.gravite);
  const fois = t.occurrences > 1 ? `, ${nombre(t.occurrences)} fois` : "";
  const nettoyage = t.regle ? `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-aller="vider">Voir dans le Nettoyage</button>` : "";
  const taire =
    t.gravite !== "a-proteger" ? `<button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-masquer="${echapper(idSecret(t))}">Ne plus signaler</button>` : "";
  const caseHtml = t.commandes.length
    ? `<input type="checkbox" class="ui-checkbox" data-secret="${echapper(idSecret(t))}" aria-label="Cocher ${echapper(t.nom)}, ${echapper(t.fichier)}"${secretCoche(t) ? " checked" : ""}>`
    : `<span class="depot__sans-case" aria-hidden="true"></span>`;
  const detail = [
    `<ul class="securite__raisons">${t.raisons.map((r) => `<li>${echapper(r)}</li>`).join("")}</ul>`,
    t.conseil ? `<p class="securite__conseil">${I.alerte}<span>${echapper(t.conseil)}</span></p>` : "",
    blocCommandes(`commande-secret-${t.cle}`, t.commandes, "À lancer dans PowerShell. Clean ne la lance jamais et ne modifie aucun fichier."),
  ].join("");
  return `<li class="securite__ligne securite__ligne--case" data-trouvaille="${echapper(t.cle)}">
    ${caseHtml}
    <div class="securite__corps">
      <span class="securite__nom">${echapper(t.nom)} <span class="ui-badge ${g?.badge ?? ""}">${echapper(g?.titre ?? "")}</span></span>
      <span class="securite__meta mono">${echapper(t.fichier)}</span>
      <span class="securite__meta">Ligne ${nombre(t.ligne)}${fois}${t.depot ? ` · dépôt ${echapper(t.depot)}` : ""}</span>
      ${queFaire(detail)}
    </div>
    <div class="securite__action"><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-ouvrir-securite="${echapper(t.cle)}">Ouvrir le dossier</button>${nettoyage}${taire}</div>
  </li>`;
}

function rendreSecrets() {
  const zone = $("#liste-secrets");
  const barre = $("#barre-secrets");
  if (!secrets) {
    zone.innerHTML = "";
    $("#outils-secrets").innerHTML = "";
    $("#resume-secrets").textContent = "";
    barre.hidden = true;
    rendreTuiles();
    return;
  }
  const s = secrets;
  const sautes = [
    s.trop_gros ? `${nombre(s.trop_gros)} de plus de 20\u00a0Mo` : "",
    s.binaires ? `${nombre(s.binaires)} ${pluriel(s.binaires, "binaire", "binaires")}` : "",
    s.en_ligne ? `${nombre(s.en_ligne)} en ligne seulement` : "",
    s.illisibles ? `${nombre(s.illisibles)} ${pluriel(s.illisibles, "refusé", "refusés")} par Windows` : "",
  ].filter(Boolean);
  $("#resume-secrets").textContent = `${nombre(s.fichiers_lus)} ${pluriel(s.fichiers_lus, "fichier lu", "fichiers lus")}${sautes.length ? `, pas lus\u00a0: ${sautes.join(", ")}` : ""}.${s.interrompue ? " Recherche arrêtée avant la fin." : ""}${s.projets.length ? "" : " Ajoutez vos dossiers de projets dans Réglages pour y chercher aussi."}`;
  const actives = s.trouvailles.filter((t) => !masque(idSecret(t)));
  if (!actives.length) {
    zone.innerHTML =
      issueSecrets === "complete"
        ? `<div class="vide vide--bien">${I.bouclierCoche}<span>Aucun secret en clair dans les emplacements lus.</span></div>`
        : issueSecrets === "arretee"
          ? `<p class="ui-note">Aucun secret trouvé avant l’arrêt\u00a0: le reste n’a pas été lu.</p>`
          : "";
    $("#outils-secrets").innerHTML = "";
    barre.hidden = true;
    rendreTuiles();
    return;
  }
  const compte = (g: string) => actives.filter((t) => t.gravite === g).length;
  $("#outils-secrets").innerHTML =
    pastilles(
      "Montrer les secrets",
      [{ id: "tout", texte: "Tout" }, ...GRAVITES.map((g) => ({ id: g.id, texte: g.titre, compte: compte(g.id) }))],
      filtreSecrets,
      "data-filtre-secrets",
    ) + outilsDeplier("secrets");
  const visibles = secretsVisibles();
  zone.innerHTML = visibles.length
    ? GRAVITES.map((g) => {
        const liste = visibles.filter((t) => t.gravite === g.id);
        if (!liste.length) return "";
        return `<section class="securite__groupe"><h3>${g.titre} (${nombre(liste.length)})</h3><ul class="securite__liste">${liste.map(ligneTrouvaille).join("")}</ul></section>`;
      }).join("")
    : `<p class="ui-note">Rien à montrer avec ce filtre${masquerNormal ? "\u00a0: les secrets attendus sont masqués" : ""}.</p>`;
  rendreBarreSecrets();
  rendreTuiles();
}

function rendreBarreSecrets() {
  const barre = $("#barre-secrets");
  const avecCommandes = secretsVisibles().filter((t) => t.commandes.length);
  barre.hidden = avecCommandes.length === 0;
  const n = secrets ? secrets.trouvailles.filter((t) => t.commandes.length && !masque(idSecret(t)) && secretCoche(t)).length : 0;
  rendreBarre(barre, {
    compte: `${nombre(n)} ${pluriel(n, "secret coché", "secrets cochés")}`,
    principal: "Copier les commandes cochées",
    icone: I.commande,
    principalInactif: n === 0,
    reinitialisable: choixSecrets.size > 0,
    portee: "Agit sur les secrets affichés",
  });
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
      issueSecrets = secrets.interrompue ? "arretee" : "complete";
      if (!secrets.interrompue) fin = secrets.date;
      $("#statut-secrets").innerHTML = "";
    } catch (e) {
      issueSecrets = "echec";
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
      ${queFaire(blocCommandes(`commande-orpheline-${n}`, i.commande ? [i.commande] : [], "Dans PowerShell ouvert en administrateur, puis redémarrez. Clean ne la lance jamais."))}</div>`,
    )
    .join("");
}

const CLASSES: Record<ExclusionVue["classe"], { titre: string; badge: string }> = {
  large: { titre: "Large", badge: "ui-badge--destructive" },
  "chemin-absent": { titre: "Chemin absent", badge: "ui-badge--secondary" },
  ciblee: { titre: "Ciblée", badge: "ui-badge--outline" },
};
const GENRES: Record<ExclusionVue["genre"], string> = { chemin: "Dossier", extension: "Extension", processus: "Programme", adresse: "Adresse" };

const idExclusion = (x: ExclusionVue) => `${x.genre}|${x.valeur}`;
const exclusionCochee = (x: ExclusionVue) => choixExclusions.get(idExclusion(x)) ?? x.classe !== "ciblee";

function rendreExclusions() {
  const zone = $("#liste-exclusions");
  const barre = $("#barre-exclusions");
  barre.hidden = true;
  rendreTuiles();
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
      (x, n) => `<li class="securite__ligne securite__ligne--case">
        ${
          x.commandes.length
            ? `<input type="checkbox" class="ui-checkbox" data-exclusion="${echapper(idExclusion(x))}" aria-label="Cocher l’exclusion ${echapper(x.valeur)}"${exclusionCochee(x) ? " checked" : ""}>`
            : `<span class="depot__sans-case" aria-hidden="true"></span>`
        }
        <div class="securite__corps">
        <span class="securite__nom">${GENRES[x.genre]} <span class="mono">${echapper(x.valeur)}</span> <span class="ui-badge ${CLASSES[x.classe].badge}">${CLASSES[x.classe].titre}</span></span>
        <span class="securite__meta">${echapper(x.explication)}</span>
        ${queFaire(blocCommandes(`commande-exclusion-${n}`, x.commandes, "Dans un terminal administrateur. Clean ne change aucun réglage de Defender."))}
      </div></li>`,
    )
    .join("")}</ul>`;
  rendreBarreExclusions();
}

function rendreBarreExclusions() {
  const barre = $("#barre-exclusions");
  const liste = exclusions?.exclusions.filter((x) => x.commandes.length) ?? [];
  barre.hidden = liste.length === 0;
  const n = liste.filter(exclusionCochee).length;
  rendreBarre(barre, {
    compte: `${nombre(n)} ${pluriel(n, "exclusion cochée", "exclusions cochées")}`,
    principal: "Copier les commandes cochées",
    icone: I.commande,
    principalInactif: n === 0,
    reinitialisable: choixExclusions.size > 0,
  });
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

type Verdict = EcouteVue["avis"]["verdict"];
const VERDICTS: Record<Verdict, { classe: string; texte: string; rang: number }> = {
  "a-verifier": { classe: "ui-badge--warning", texte: "À vérifier", rang: 0 },
  attendu: { classe: "ui-badge--secondary", texte: "Attendu", rang: 1 },
  normal: { classe: "ui-badge--outline", texte: "Normal", rang: 2 },
};

/** Les écoutes d'un même programme, réunies sur une ligne (spec 039). */
interface Groupe {
  id: string;
  ecoutes: EcouteVue[];
  /** L'écoute au verdict le plus fort : son avis vaut pour la ligne. */
  tete: EcouteVue;
  verdict: Verdict;
  services: string[];
  conseils: string[];
  reseau: boolean;
}

function groupes(p: PortsVue): Groupe[] {
  const parCle = new Map<string, EcouteVue[]>();
  for (const e of p.ecoutes) {
    // Le système : un groupe par programme et par sorte de port ; ailleurs, un par exécutable.
    const cle = e.systeme ? `sys:${e.programme ?? ""}|${e.avis.titre}` : `p:${e.chemin ?? e.programme ?? e.cle}`;
    parCle.set(cle, [...(parCle.get(cle) ?? []), e]);
  }
  return [...parCle.entries()]
    .map(([id, ecoutes]) => {
      const tete = [...ecoutes].sort((a, b) => VERDICTS[a.avis.verdict].rang - VERDICTS[b.avis.verdict].rang)[0];
      return {
        id,
        ecoutes,
        tete,
        verdict: tete.avis.verdict,
        services: [...new Set(ecoutes.flatMap((e) => e.services))],
        conseils: [...new Set(ecoutes.flatMap((e) => e.avis.conseils))],
        reseau: ecoutes.some((e) => e.reseau),
      };
    })
    .sort((a, b) => VERDICTS[a.verdict].rang - VERDICTS[b.verdict].rang);
}

function ligneGroupe(g: Groupe): string {
  const e = g.tete;
  const ouvert = g.reseau
    ? `<span class="ui-badge ui-badge--secondary">${I.globe}Ouvert au réseau</span>`
    : `<span class="ui-badge ui-badge--outline">Local seulement</span>`;
  const v = VERDICTS[g.verdict];
  const nom = e.systeme ? (e.programme ? `${e.programme} (système)` : "Programme du système") : (e.programme ?? "Programme inconnu");
  const lesPorts = g.ecoutes.map((x) => `${x.protocole} ${x.port}`).join(", ");
  const adresses = [...new Set(g.ecoutes.flatMap((x) => x.adresses))];
  const boutons = [
    e.programme_installe
      ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-voir-programme="${echapper(e.programme_installe)}">Voir dans Programmes</button>`
      : "",
    e.demarrage ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-voir-demarrage="${echapper(e.demarrage)}">Voir dans Démarrage</button>` : "",
    !e.systeme && e.chemin ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-ouvrir-securite="${echapper(e.cle)}">Ouvrir le dossier</button>` : "",
    g.services.length ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-outil="services">Ouvrir les Services</button>` : "",
    !e.systeme ? `<button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-masquer="${echapper(g.id)}">Ne plus signaler</button>` : "",
  ].join("");
  const meta = [
    `${pluriel(g.ecoutes.length, "port", "ports")} ${lesPorts} · ${adresses.map(echapper).join(", ")}`,
    e.editeur ? `éditeur\u00a0: ${echapper(e.editeur)}` : "",
    g.services.length ? `${pluriel(g.services.length, "service", "services")}\u00a0: ${g.services.map(echapper).join(", ")}` : "",
  ]
    .filter(Boolean)
    .join(" · ");
  const detail = [
    g.conseils.length ? `<ul class="securite__conseils">${g.conseils.map((c) => `<li>${echapper(c)}</li>`).join("")}</ul>` : "",
    e.chemin && !e.systeme ? `<span class="securite__meta mono">${echapper(e.chemin)}</span>` : "",
  ].join("");
  return `<li class="securite__ligne" data-ecoute="${echapper(e.cle)}" data-verdict="${g.verdict}"><div class="securite__corps">
    <span class="securite__nom">${echapper(nom)} <span class="ui-badge ${v.classe}">${v.texte}</span> ${ouvert}</span>
    <span class="securite__avis"><strong>${echapper(e.avis.titre)}.</strong> ${echapper(e.avis.explication)}</span>
    <span class="securite__meta">${meta}</span>
    ${queFaire(detail)}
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
  rendreTuiles();
  if (!ports) {
    zone.innerHTML = "";
    $("#outils-ports").innerHTML = "";
    $("#resume-ports").textContent = "";
    return;
  }
  const tous = groupes(ports).filter((g) => !masque(g.id));
  const compte = (v: Verdict) => tous.filter((g) => g.verdict === v).length;
  const n = compte("a-verifier");
  const attendus = compte("attendu");
  const normaux = compte("normal");
  $("#resume-ports").textContent = [
    n ? `${nombre(n)} ${pluriel(n, "programme à vérifier", "programmes à vérifier")}` : "Aucun programme à vérifier",
    attendus ? `${nombre(attendus)} ${pluriel(attendus, "attendu", "attendus")}` : "",
    normaux ? `${nombre(normaux)} de Windows, ${pluriel(normaux, "normal", "normaux")}` : "",
  ]
    .filter(Boolean)
    .join(" · ");
  $("#outils-ports").innerHTML =
    pastilles(
      "Montrer les ports",
      [
        { id: "tout", texte: "Tout" },
        ...(["a-verifier", "attendu", "normal"] as Verdict[]).map((v) => ({ id: v, texte: VERDICTS[v].texte, compte: compte(v) })),
      ],
      filtrePorts,
      "data-filtre-ports",
    ) + outilsDeplier("ports");
  const visibles = tous.filter((g) => (filtrePorts === "tout" ? !(masquerNormal && g.verdict === "normal") : g.verdict === filtrePorts));
  const caches = filtrePorts === "tout" && masquerNormal ? normaux : 0;
  zone.innerHTML =
    (visibles.length ? `<ul class="securite__liste">${visibles.map(ligneGroupe).join("")}</ul>` : `<p class="ui-note">Rien à montrer avec ce filtre.</p>`) +
    (caches ? `<p class="ui-note">${nombre(caches)} ${pluriel(caches, "écoute normale de Windows masquée", "écoutes normales de Windows masquées")}.</p>` : "");
}

export function listerPorts(): Promise<void> {
  if (lecturePorts) return lecturePorts;
  const bouton = $<HTMLButtonElement>("[data-action='lister-ports']");
  lecturePorts = (async () => {
    bouton.disabled = true;
    commencer("ports");
    let fin: number | null = null;
    try {
      ports = await api.ports();
      issuePorts = "complete";
      fin = ports.date;
      $("#statut-ports").innerHTML = "";
    } catch (e) {
      issuePorts = "echec";
      $("#statut-ports").innerHTML = alerte("Lecture impossible", String(e));
    } finally {
      finir("ports", fin !== null, fin ?? undefined);
      bouton.disabled = false;
      lecturePorts = null;
      rendrePorts();
      auChangement();
    }
  })();
  return lecturePorts;
}

/** Pour « Tout analyser » : une lecture arrêtée ou en échec y compte comme telle. */
export async function analyserSecrets() {
  await chercherSecrets();
  if (issueSecrets !== "complete") throw new Error("secrets non lus en entier");
}
export async function analyserPorts() {
  await listerPorts();
  if (issuePorts !== "complete") throw new Error("ports non lus");
}

// ---------- « Tout vérifier » ----------

async function toutVerifier() {
  const bouton = $<HTMLButtonElement>("[data-action='tout-verifier']");
  bouton.disabled = true;
  const activite = new Activite("securite", "Sécurité\u00a0: tout vérifier");
  const etapes: Etape[] = [
    { nom: "Secrets en clair", etat: "en-cours" },
    { nom: "Ports en écoute", etat: "en-cours" },
  ];
  activite.avancer({ action: "Secrets et ports…", total: 2, fait: 0, etapes });
  let faits = 0;
  const suivre = (i: number, p: Promise<void>, issue: () => Issue) =>
    p.then(() => {
      const fin = issue();
      etapes[i] = { ...etapes[i], ...(fin === "complete" ? { etat: "fait" } : { etat: "echec", detail: fin === "arretee" ? "arrêtée avant la fin" : "lecture impossible" }) };
      activite.avancer({ fait: ++faits, etapes: [...etapes] });
    });
  await Promise.all([suivre(0, chercherSecrets(), () => issueSecrets), suivre(1, listerPorts(), () => issuePorts)]);
  // Un échec ne compte pas : les chiffres d'une lecture plus ancienne ne diraient rien de celle-ci.
  const lus = issueSecrets === "echec" ? null : secrets;
  const s = lus ? lus.trouvailles.filter((t) => t.gravite === "a-proteger").length : 0;
  const w = lus ? nbASurveiller() : 0;
  const portsLus = issuePorts === "echec" ? null : ports;
  const p = portsLus ? groupes(portsLus).filter((g) => g.verdict === "a-verifier" && !masque(g.id)).length : 0;
  const x = exclusions?.larges ?? 0;
  const complet = issueSecrets === "complete" && issuePorts === "complete";
  const comptes = [
    lus ? `${nombre(s)} ${pluriel(s, "secret à protéger", "secrets à protéger")}, ${nombre(w)} ${pluriel(w, "secret à surveiller", "secrets à surveiller")}` : "",
    portsLus ? `${nombre(p)} ${pluriel(p, "programme à vérifier", "programmes à vérifier")} parmi les ports` : "",
    x ? `${nombre(x)} ${pluriel(x, "exclusion large", "exclusions larges")} de Defender` : "",
  ].filter(Boolean);
  const nonLus = lus ? lus.trop_gros + lus.en_ligne + lus.illisibles : 0;
  // Ce qui n'a pas été vérifié se dit toujours, même quand le reste va bien.
  const manques = [
    issueSecrets === "echec" ? "La recherche des secrets a échoué." : "",
    issueSecrets === "arretee" ? "La recherche des secrets a été arrêtée avant la fin." : "",
    issuePorts === "echec" ? "Les ports n’ont pas pu être lus." : "",
    nonLus ? `${nombre(nonLus)} ${pluriel(nonLus, "fichier n’a pas été lu", "fichiers n’ont pas été lus")}.` : "",
    exclusions ? "" : "Les exclusions de Defender ne sont pas lues\u00a0: «\u00a0Lire les exclusions…\u00a0» demande l’accord de Windows.",
  ].filter(Boolean);
  const titre =
    s || p || x
      ? "À regarder"
      : !complet
        ? "Vérification incomplète"
        : w
          ? `${nombre(w)} ${pluriel(w, "secret à surveiller", "secrets à surveiller")}`
          : exclusions
            ? "Rien à signaler"
            : "Rien à signaler pour les secrets et les ports";
  activite.terminer({
    titre,
    ton: !complet ? "erreur" : s || p || w || x ? "info" : "succes",
    resume: [comptes.length ? `${comptes.join(", ")}.` : "", ...manques].filter(Boolean).join(" "),
  });
  bouton.disabled = false;
}

// ---------- Signalements masqués ----------

function rendreMasques() {
  $("#carte-masques").hidden = masques.length === 0;
  $("#titre-masques").textContent = `Signalements masqués (${nombre(masques.length)})`;
  $("#liste-masques").innerHTML = masques
    .map(
      (m) => `<li class="securite__ligne"><div class="securite__corps"><span class="securite__nom">${echapper(m.nom)} <span class="ui-badge ui-badge--outline">${m.genre === "secret" ? "Secret" : "Port"}</span></span><span class="securite__meta mono">${echapper(m.detail)}</span></div>
        <div class="securite__action"><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-demasquer="${echapper(m.id)}">Signaler de nouveau</button></div></li>`,
    )
    .join("");
}

function masquer(id: string) {
  if (masque(id)) return;
  const t = secrets?.trouvailles.find((x) => idSecret(x) === id);
  const g = ports ? groupes(ports).find((x) => x.id === id) : undefined;
  if (t) masques.push({ id, genre: "secret", nom: t.nom, detail: t.fichier });
  else if (g) masques.push({ id, genre: "port", nom: g.tete.programme ?? "Programme inconnu", detail: g.tete.chemin ?? g.ecoutes.map((e) => `${e.protocole} ${e.port}`).join(", ") });
  else return;
  ecrire(CLE_MASQUES, masques);
  toutRendre();
}

function demasquer(id: string) {
  masques = masques.filter((m) => m.id !== id);
  ecrire(CLE_MASQUES, masques);
  toutRendre();
}

function toutRendre() {
  rendreSecrets();
  rendrePorts();
  rendreMasques();
  auChangement();
}

// ---------- Écran ----------

let lu = false;

/** À l’ouverture de l’écran : l’état de Defender et les inscriptions (sans droits, quelques secondes). */
export async function chargerSecurite() {
  rendreTuiles();
  rendreMasques();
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

function regler(carte: "secrets" | "exclusions", oui: boolean | null) {
  if (carte === "secrets") {
    if (oui === null) choixSecrets.clear();
    else for (const t of secretsVisibles().filter((x) => x.commandes.length)) choixSecrets.set(idSecret(t), oui);
    rendreSecrets();
  } else {
    if (oui === null) choixExclusions.clear();
    else for (const x of exclusions?.exclusions.filter((y) => y.commandes.length) ?? []) choixExclusions.set(idExclusion(x), oui);
    rendreExclusions();
  }
}

export function brancherSecurite(surChangement: () => void) {
  auChangement = surChangement;
  const masquerNormalCase = $<HTMLInputElement>("#masquer-normal");
  masquerNormalCase.checked = masquerNormal;
  masquerNormalCase.addEventListener("change", () => {
    masquerNormal = masquerNormalCase.checked;
    ecrire(CLE_NORMAL, masquerNormal);
    rendreSecrets();
    rendrePorts();
  });
  const ecran = $("#ecran-securite");
  ecran.addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (c.dataset.secret) {
      choixSecrets.set(c.dataset.secret, c.checked);
      rendreBarreSecrets();
    } else if (c.dataset.exclusion) {
      choixExclusions.set(c.dataset.exclusion, c.checked);
      rendreBarreExclusions();
    }
  });
  ecran.addEventListener("click", (e) => {
    const t = e.target as HTMLElement;
    if (t.closest("[data-action='chercher-secrets']")) void chercherSecrets();
    else if (t.closest("[data-action='arreter-secrets']")) void api.annulerSecrets().catch(() => {});
    else if (t.closest("[data-action='lire-exclusions']")) void lireExclusions();
    else if (t.closest("[data-action='lister-ports']")) void listerPorts();
    else if (t.closest("[data-action='tout-verifier']")) void toutVerifier();
    const vers = t.closest<HTMLButtonElement>("[data-vers]");
    if (vers?.dataset.vers) {
      const titre = document.getElementById(vers.dataset.vers);
      titre?.closest("section")?.scrollIntoView({ block: "start" });
      titre?.focus();
    }
    const fs = t.closest<HTMLButtonElement>("[data-filtre-secrets]");
    if (fs?.dataset.filtreSecrets) {
      filtreSecrets = fs.dataset.filtreSecrets;
      rendreSecrets();
      $<HTMLButtonElement>(`[data-filtre-secrets="${filtreSecrets}"]`).focus();
    }
    const fp = t.closest<HTMLButtonElement>("[data-filtre-ports]");
    if (fp?.dataset.filtrePorts) {
      filtrePorts = fp.dataset.filtrePorts;
      rendrePorts();
      $<HTMLButtonElement>(`[data-filtre-ports="${filtrePorts}"]`).focus();
    }
    const dep = t.closest<HTMLButtonElement>("[data-deplier]");
    if (dep) {
      const liste = dep.dataset.deplier === "secrets" ? "#liste-secrets" : "#liste-ports";
      for (const d of document.querySelectorAll<HTMLDetailsElement>(`${liste} .securite__quefaire`)) d.open = dep.hasAttribute("data-oui");
    }
    const m = t.closest<HTMLButtonElement>("[data-masquer]");
    if (m?.dataset.masquer) masquer(m.dataset.masquer);
    const dm = t.closest<HTMLButtonElement>("[data-demasquer]");
    if (dm?.dataset.demasquer) demasquer(dm.dataset.demasquer);
    const o = t.closest<HTMLButtonElement>("[data-ouvrir-securite]");
    if (o) void ouvrirDossier(o);
    const p = t.closest<HTMLButtonElement>("[data-voir-programme]");
    if (p?.dataset.voirProgramme) voirProgramme(p.dataset.voirProgramme);
    const d = t.closest<HTMLButtonElement>("[data-voir-demarrage]");
    if (d?.dataset.voirDemarrage) voirDemarrage(d.dataset.voirDemarrage);
  });
  brancherBarre($("#barre-secrets"), {
    toutCocher: () => regler("secrets", true),
    toutDecocher: () => regler("secrets", false),
    reinitialiser: () => regler("secrets", null),
    principal: () => {
      const choisis = secrets?.trouvailles.filter((t) => t.commandes.length && !masque(idSecret(t)) && secretCoche(t)) ?? [];
      copierScript(
        $<HTMLButtonElement>("#barre-secrets [data-selection='principal']"),
        choisis.map((t) => ({ titre: `${t.nom} : ${t.fichier}`, commandes: t.commandes })),
        "Secrets en clair : à lancer dans PowerShell",
      );
    },
  });
  brancherBarre($("#barre-exclusions"), {
    toutCocher: () => regler("exclusions", true),
    toutDecocher: () => regler("exclusions", false),
    reinitialiser: () => regler("exclusions", null),
    principal: () => {
      const choisies = exclusions?.exclusions.filter((x) => x.commandes.length && exclusionCochee(x)) ?? [];
      copierScript(
        $<HTMLButtonElement>("#barre-exclusions [data-selection='principal']"),
        choisies.map((x) => ({ titre: `${GENRES[x.genre]} ${x.valeur} (${CLASSES[x.classe].titre})`, commandes: x.commandes })),
        "Exclusions de Microsoft Defender : dans un terminal administrateur",
      );
    },
  });
}
