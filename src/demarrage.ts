// Écran « Démarrage » (spec 011). Chaque entrée réglable a un interrupteur (spec 036, ADR 0016) :
// celles de votre compte sans droits, vos tâches planifiées par Windows, le reste après
// confirmation par l'invite de Windows. En lot : « Désactiver les entrées conseillées » et « Tout
// réactiver ». Une entrée dont le programme est introuvable se retire (les vôtres, par Clean, de
// quoi la remettre gardé) ou par la commande affichée (spec 032, ADR 0013).
import { Activite } from "./activite";
import { suivre } from "./analyses";
import { cacherApercu, montrerApercu, sansSaut } from "./apercu-ecran";
import { api } from "./api";
import { $ } from "./etat";
import { date, echapper, pluriel } from "./format";
import { segments } from "./graphiques";
import { I } from "./icones";
import { chargerIcones, iconeConnue } from "./icones-programmes";
import { badge, vignette } from "./reperes";
import type { DemarrageVue, EntreeDemarrage, LotDemarrage, NiveauDemarrage, Outil, RetireeDemarrage } from "./types";

let vue: DemarrageVue | null = null;
let enCours: Promise<void> | null = null;
let auChargement: (v: DemarrageVue) => void = () => {};

const GROUPES: { niveau: NiveauDemarrage; titre: string; texte: string }[] = [
  { niveau: "desactivable", titre: "Désactivables", texte: "Rien ne casse si elles ne se lancent plus au démarrage." },
  { niveau: "a-vous-de-voir", titre: "À vous de voir", texte: "Clean ne les connaît pas : regardez la commande qu’elles lancent." },
  { niveau: "a-garder", titre: "À laisser actifs", texte: "Sécurité, matériel, synchronisation ou mises à jour." },
];

/** Les couleurs des trois groupes dans la barre d'ouverture (la marque, adoucie, puis un gris clair). */
const COULEURS: Record<NiveauDemarrage, string> = {
  desactivable: "var(--primary)",
  "a-vous-de-voir": "color-mix(in oklab, var(--primary) 40%, var(--muted))",
  "a-garder": "var(--f-autres)",
};

const SOURCES: Record<EntreeDemarrage["source"], string> = {
  "hkcu-run": "registre, votre compte",
  "hklm-run": "registre, tous les comptes",
  "hklm-run32": "registre, tous les comptes",
  "hkcu-dossier": "dossier Démarrage, votre compte",
  "hklm-dossier": "dossier Démarrage, tous les comptes",
  strategie: "stratégie de l’organisation",
  tache: "tâche planifiée",
};

const AILLEURS: Record<string, { outil: Outil; texte: string }> = {
  gestionnaire: { outil: "gestionnaire", texte: "Régler dans le Gestionnaire des tâches" },
  planificateur: { outil: "planificateur", texte: "Régler dans le Planificateur de tâches" },
};

/** L'icône de chaque groupe, dans la tuile de son titre. */
const ICONES_GROUPES: Record<string, string> = {
  desactivable: I.eteindre,
  "a-vous-de-voir": I.question,
  "a-garder": I.bouclierCoche,
};

/** Commande dépliée ou repliée par l'utilisateur, par entrée (sinon : dépliée pour « À vous de voir »). */
const ouvertes = new Map<string, boolean>();
/** Le retour du dernier réglage, montré dans la ligne touchée (spec 022). */
let retour: { id: string; html: string } | null = null;

function statut(html: string) {
  $("#statut-demarrage").innerHTML = html;
}

function etatTexte(e: EntreeDemarrage) {
  return e.etat === "activee" ? "Activée" : e.etat === "desactivee" ? "Désactivée" : "État inconnu";
}

function ligne(e: EntreeDemarrage): string {
  const meta = [SOURCES[e.source], e.editeur, e.declencheurs.length ? `déclencheurs : ${e.declencheurs.join(", ")}` : null]
    .filter(Boolean)
    .map((m) => echapper(String(m)))
    .join(" · ");
  const badges = [
    e.reactive_seul ? badge("ui-badge--warning", I.redemarrage, "S’est réactivé tout seul") : "",
    e.introuvable ? badge("ui-badge--secondary", I.fichierAbsent, "Programme introuvable") : "",
  ].join("");
  const retirer =
    e.introuvable && e.retrait === "clean"
      ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-retirer="${echapper(e.id)}">Retirer l’entrée…</button>`
      : "";
  const ailleurs = e.ailleurs ? AILLEURS[e.ailleurs] : null;
  // L'état est écrit à côté de l'interrupteur (le lecteur d'écran l'entend par l'interrupteur lui-même).
  const lien = ailleurs ? `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-outil="${ailleurs.outil}">${ailleurs.texte}</button>` : "";
  const action = e.reglable
    ? `<label class="demarrage__interrupteur"><span class="demarrage__etat" aria-hidden="true">${etatTexte(e)}</span><span class="sr-only">Lancer ${echapper(e.nom_affiche)} à l’ouverture de session${e.reglage === "administrateur" ? " (autorisation de Windows)" : ""}</span><input type="checkbox" role="switch" class="ui-switch" data-entree="${echapper(e.id)}"${e.etat === "activee" ? " checked" : ""}></label>${e.reglage === "administrateur" ? `<span class="ui-note demarrage__droits">Windows demandera l’autorisation</span>` : ""}`
    : e.verrouille
      ? `<span class="ui-note demarrage__verrou">${I.cadenas}<span>${etatTexte(e)} · Clean n’y touche pas</span></span>${lien}`
      : `<span class="ui-note">${etatTexte(e)}</span>${lien}`;
  const commandes = e.introuvable && e.commandes_retrait.length ? blocCommandes(e) : "";
  const retourIci = retour?.id === e.id ? retour.html : "";
  return `<li class="entree${e.reglable ? " entree--reglable" : ""}" data-id="${echapper(e.id)}">
    <div class="entree__corps avec-vignette">${vignette({ categorie: e.categorie, cle: `demarrage:${e.id}`, icone: iconeConnue(`demarrage:${e.id}`) })}<span class="entree__nom">${echapper(e.nom_affiche)}</span>${badges}
      ${e.conseil ? `<span class="entree__conseil">${echapper(e.conseil)}</span>` : ""}
      <span class="entree__meta">${meta}</span>
      <details class="entree__commande"${(ouvertes.get(e.id) ?? e.niveau === "a-vous-de-voir") ? " open" : ""}><summary>Commande</summary><span class="mono">${echapper(e.commande)}</span></details>${commandes}</div>
    <div class="entree__action">${action}${retirer}</div>
    <div class="entree__retour" role="status">${retourIci}</div>
  </li>`;
}

/** Les identifiants des blocs de commande, numérotés à chaque rendu (un identifiant HTML sûr). */
let numeroBloc = 0;

/** Les commandes pour retirer l’entrée vous-même, avec « Copier » (spec 032). */
function blocCommandes(e: EntreeDemarrage): string {
  const id = `commande-retrait-${numeroBloc++}`;
  const admin = e.pour_tous && e.source !== "tache";
  const resume = e.retrait === "clean" ? "Commande pour le faire à la main" : "Voir la commande";
  const note = `À lancer dans PowerShell${admin ? " ouvert en administrateur" : ""}. ${
    e.source === "hkcu-dossier" || e.source === "hklm-dossier"
      ? "Le raccourci est déplacé sur le Bureau, pas supprimé."
      : "La première ligne garde une sauvegarde sur le Bureau."
  } Clean ne la lance jamais.`;
  return `<details class="entree__commande entree__retrait"><summary>${resume}</summary><p class="ui-note">${note}</p><pre class="mono" id="${id}">${echapper(e.commandes_retrait.join("\n"))}</pre><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-copier="${id}">Copier la commande</button></details>`;
}

function rendreRetirees(liste: RetireeDemarrage[]) {
  $("#carte-retirees").hidden = liste.length === 0;
  $("#liste-retirees").innerHTML = liste
    .map(
      (r) => `<li class="entree" data-retiree="${echapper(r.id)}"><div class="entree__corps"><span class="entree__nom">${echapper(r.nom)}</span><span class="entree__meta">Retirée le ${date(r.horodatage)}${r.remettable ? "" : " · raccourci dans la corbeille de Windows, à restaurer depuis la corbeille"}</span></div>
      <div class="entree__action">${r.remettable ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-remettre="${echapper(r.id)}">Remettre l’entrée</button>` : ""}</div>
      <div class="entree__retour" role="status"></div></li>`,
    )
    .join("");
}

function rendre() {
  if (!vue) return;
  const v = vue;
  numeroBloc = 0;
  rendreRetirees(v.retirees ?? []);
  const conseillees = aDesactiver(v).length;
  const reactiver = v.a_reactiver?.length ?? 0;
  $("#lot-demarrage").innerHTML = [
    conseillees ? `<button type="button" class="ui-btn ui-btn--sm" data-lot="desactiver">${I.eteindre}Désactiver les entrées conseillées (${conseillees})</button>` : "",
    reactiver ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-lot="reactiver">${I.redemarrage}Tout réactiver (${reactiver})</button>` : "",
  ].join("");
  const coupees = v.entrees.filter((e) => e.etat === "desactivee").length;
  $("#resume-demarrage").textContent = `${v.actives} ${pluriel(v.actives, "programme se lance", "programmes se lancent")} à l’ouverture de session, dont ${v.desactivables} ${pluriel(v.desactivables, "désactivable", "désactivables")} sans rien casser.${coupees ? ` ${coupees} ${pluriel(coupees, "entrée est déjà désactivée", "entrées sont déjà désactivées")}.` : ""}`;
  // La barre compte ce qui se lance, comme la phrase au-dessus ; les entrées coupées à part.
  const inconnues = v.entrees.filter((e) => e.etat === "inconnu").length;
  $("#groupes-demarrage").innerHTML = segments({
    nom: "Entrées au démarrage",
    haute: true,
    parts: [
      ...GROUPES.map((g) => {
        const n = v.entrees.filter((e) => e.niveau === g.niveau && e.etat === "activee").length;
        return { nom: g.titre, valeur: n, couleur: COULEURS[g.niveau], texte: String(n) };
      }),
      ...(coupees ? [{ nom: "Déjà désactivées", valeur: coupees, couleur: "var(--g-hachures)", texte: String(coupees) }] : []),
      ...(inconnues ? [{ nom: "État inconnu", valeur: inconnues, couleur: "var(--border)", texte: String(inconnues) }] : []),
    ],
  });
  // Le compte du titre est celui du résumé : les entrées qui se lancent ; les autres sont dites à part (spec 022).
  $("#liste-demarrage").innerHTML = GROUPES.map((g) => {
    const entrees = v.entrees.filter((e) => e.niveau === g.niveau);
    if (!entrees.length) return "";
    const actives = entrees.filter((e) => e.etat === "activee").length;
    const coupeesIci = entrees.filter((e) => e.etat === "desactivee").length;
    const inconnuesIci = entrees.length - actives - coupeesIci;
    const autres = [
      coupeesIci ? `${coupeesIci} ${pluriel(coupeesIci, "déjà désactivée", "déjà désactivées")}` : "",
      inconnuesIci ? `${inconnuesIci} d’état inconnu` : "",
    ].filter(Boolean);
    const texte = `${g.texte}${autres.length ? ` En plus\u00a0: ${autres.join(", ")}.` : ""}`;
    return `<section class="ui-card" aria-labelledby="groupe-${g.niveau}"><div class="ui-card__header"><h2 class="ui-card__title" id="groupe-${g.niveau}"><span class="tuile-icone">${ICONES_GROUPES[g.niveau]}</span>${g.titre} (${actives})</h2><p class="ui-card__description">${texte}</p></div><ul class="entrees">${entrees.map(ligne).join("")}</ul></section>`;
  }).join("");
  chargerIcones($("#liste-demarrage"));
  if (v.erreur_taches) {
    statut(
      `<div class="ui-alert ui-alert--info">${I.info}<p class="ui-alert__title">Tâches planifiées non lues</p><p class="ui-alert__description">${echapper(v.erreur_taches)}</p></div>`,
    );
  }
}

export function chargerDemarrage(): Promise<void> {
  if (enCours) return enCours;
  enCours = (async () => {
    if (!vue) statut(`<p class="ui-note">Lecture des programmes lancés au démarrage…</p>`);
    try {
      vue = await suivre("demarrage", api.demarrage());
      statut("");
      rendre();
      auChargement(vue);
    } catch (e) {
      statut(`<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Lecture impossible</p><p class="ui-alert__description">${echapper(String(e))}</p></div>`);
    } finally {
      enCours = null;
    }
  })();
  return enCours;
}

async function regler(c: HTMLInputElement) {
  const id = c.dataset.entree ?? "";
  const activer = c.checked;
  // Un lot préparé ne correspond plus aux interrupteurs : son aperçu se referme (spec 043).
  if (aRegler && (aRegler.lot || aRegler.entrees.some((e) => e.id === id))) sansSaut(c, fermerReglage);
  c.disabled = true;
  statut("");
  try {
    const etat = await api.reglerDemarrage(id, activer);
    const e = vue?.entrees.find((x) => x.id === id);
    if (e) {
      e.etat = etat;
      e.reactive_seul = false;
    }
    if (vue) {
      vue.actives = vue.entrees.filter((x) => x.etat === "activee").length;
      vue.desactivables = vue.entrees.filter((x) => x.etat === "activee" && x.niveau === "desactivable").length;
    }
    retour = {
      id,
      html: `<p class="entree__fait">${I.coche}<span>${echapper(e?.nom_affiche ?? "L’entrée")} ${activer ? "se lancera de nouveau" : "ne se lancera plus"} à l’ouverture de session. Noté au journal.</span><button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-annuler-entree="${echapper(id)}" data-activer="${activer ? "non" : "oui"}">Annuler</button></p>`,
    };
    rendre();
    if (vue) auChargement(vue);
    document.querySelector<HTMLInputElement>(`[data-entree="${CSS.escape(id)}"]`)?.focus();
  } catch (err) {
    c.checked = !activer;
    retour = null;
    const zone = c.closest(".entree")?.querySelector(".entree__retour");
    // Une tâche que Windows refuse sans droits : proposer l'invite (spec 036).
    const tache = vue?.entrees.find((x) => x.id === id)?.reglage === "tache";
    const invite = tache
      ? ` <button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-invite="${echapper(id)}" data-activer="${activer ? "oui" : "non"}">Réessayer avec l’invite de Windows</button>`
      : "";
    const alerte = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Réglage non changé</p><p class="ui-alert__description">${echapper(String(err))}${invite}</p></div>`;
    if (zone) zone.innerHTML = alerte;
    else statut(alerte);
  } finally {
    c.disabled = false;
  }
}

// ---------- Réglage par l'invite de Windows et lots (spec 036, ADR 0016) ----------

/** Les entrées « Désactivables » actives que Clean peut régler. */
function aDesactiver(v: DemarrageVue): EntreeDemarrage[] {
  return v.entrees.filter((e) => e.reglable && e.etat === "activee" && e.niveau === "desactivable");
}

let aRegler: { entrees: EntreeDemarrage[]; activer: boolean; lot: boolean } | null = null;
const zoneApercu = () => $("#apercu-demarrage");

function ouvrirReglage(entrees: EntreeDemarrage[], activer: boolean, lot: boolean) {
  if (!entrees.length) return;
  aRegler = { entrees, activer, lot };
  const invite = entrees.some((e) => e.reglage === "administrateur" || (!lot && e.reglage === "tache"));
  const verbe = activer ? "Réactiver" : "Désactiver";
  const n = entrees.length;
  const titre = lot
    ? activer
      ? `Réactiver ${n} ${pluriel(n, "entrée", "entrées")}`
      : `Désactiver ${n} ${pluriel(n, "entrée conseillée", "entrées conseillées")}`
    : `${verbe} ${entrees[0].nom_affiche}`;
  const liste = entrees
    .map(
      (e) =>
        `<li><span>${echapper(e.nom_affiche)}</span><span class="ui-note">${echapper(SOURCES[e.source])}${e.reglage === "administrateur" ? " · autorisation de Windows" : ""}</span></li>`,
    )
    .join("");
  montrerApercu(
    zoneApercu(),
    {
      titre,
      etape: 1,
      corps: `<ul class="reglage__liste">${liste}</ul>
        ${invite ? `<p>Windows va demander l’autorisation${lot ? ", une seule fois pour toutes" : ""}.</p>` : ""}
        <p class="ui-note">Clean ne change que leur état, comme le Gestionnaire des tâches et le Planificateur\u00a0: rien n’est retiré, et tout se réactive. Noté dans le journal.</p>`,
      pied: `<button type="button" class="ui-btn" data-reglage="valider">${verbe} ${lot || n > 1 ? "les entrées" : "l’entrée"}</button><button type="button" class="ui-btn ui-btn--outline" data-reglage="annuler">Annuler</button>`,
    },
    "Étapes du réglage",
  );
}

function fermerReglage() {
  aRegler = null;
  cacherApercu(zoneApercu());
}

/** Ce qu'un lot a fait, en clair. */
function bilanLot(l: LotDemarrage, activer: boolean): string {
  const faits = l.faits.length;
  const parts: string[] = [];
  if (faits) {
    parts.push(
      `<p class="entree__fait">${I.coche}<span>${faits} ${pluriel(faits, "entrée", "entrées")} ${activer ? pluriel(faits, "réactivée", "réactivées") : pluriel(faits, "désactivée", "désactivées")}. Noté au journal.</span></p>`,
    );
  }
  if (l.invite_refusee) {
    parts.push(
      `<div class="ui-alert ui-alert--info">${I.info}<p class="ui-alert__title">Invite de Windows refusée</p><p class="ui-alert__description">Les entrées qui la demandaient n’ont pas changé.</p></div>`,
    );
  }
  const autres = l.refus.filter((r) => !l.invite_refusee || !r.raison.startsWith("Invite"));
  if (autres.length) {
    parts.push(
      `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">${autres.length} ${pluriel(autres.length, "entrée n’a pas changé", "entrées n’ont pas changé")}</p><ul class="ui-alert__description">${autres.map((r) => `<li>${echapper(r.nom)}\u00a0: ${echapper(r.raison)}</li>`).join("")}</ul></div>`,
    );
  }
  return parts.join("") || `<p class="ui-note">Rien à régler.</p>`;
}

async function validerReglage() {
  const r = aRegler;
  if (!r) return;
  aRegler = null;
  const n = r.entrees.length;
  const nom = r.lot || n > 1 ? `${n} ${pluriel(n, "entrée", "entrées")}` : r.entrees[0].nom_affiche;
  montrerApercu(
    zoneApercu(),
    { titre: "Réglage en cours…", etape: 2, corps: `<p>Suivez-le dans «\u00a0Activités\u00a0»\u00a0; vous pouvez changer d’écran.</p>`, pied: "" },
    "Étapes du réglage",
  );
  const activite = new Activite("demarrage", `Démarrage\u00a0: ${r.activer ? "réactiver" : "désactiver"} ${nom}`);
  activite.avancer({ action: r.entrees.some((e) => e.reglage === "administrateur") ? "Invite de Windows…" : "Réglage…", total: null });
  try {
    const lot = r.lot
      ? await api.lotDemarrage(r.activer)
      : await api.reglerDemarrageEleve(
          r.entrees.map((e) => e.id),
          r.activer,
        );
    const faits = lot.faits.length;
    activite.terminer({
      titre: lot.invite_refusee && !faits ? "Invite refusée" : faits ? "Fait" : "Rien n’a changé",
      ton: faits ? "succes" : "info",
      resume: `${faits} ${pluriel(faits, "entrée", "entrées")} ${r.activer ? pluriel(faits, "réactivée", "réactivées") : pluriel(faits, "désactivée", "désactivées")}.`,
    });
    cacherApercu(zoneApercu());
    await recharger();
    statut(bilanLot(lot, r.activer));
    $<HTMLElement>("#titre-demarrage").focus();
  } catch (err) {
    activite.terminer({ titre: "Réglage non changé", ton: "erreur", resume: String(err) });
    montrerApercu(
      zoneApercu(),
      {
        titre: "Réglage non changé",
        etape: 3,
        corps: `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Réglage non changé</p><p class="ui-alert__description">${echapper(String(err))}</p></div>`,
        pied: `<button type="button" class="ui-btn ui-btn--outline" data-reglage="annuler">Fermer</button>`,
      },
      "Étapes du réglage",
    );
  }
}

// ---------- Retirer une entrée orpheline (spec 032, ADR 0013) ----------

/** « Retirer l’entrée… » : la confirmation s'ouvre dans la ligne, sans fenêtre. */
function ouvrirRetrait(id: string) {
  const e = vue?.entrees.find((x) => x.id === id);
  if (!e || !e.introuvable || e.retrait !== "clean") return;
  const zone = document.querySelector<HTMLElement>(`#liste-demarrage .entree[data-id="${CSS.escape(id)}"] .entree__retour`);
  if (!zone) return;
  const raccourci = e.source === "hkcu-dossier";
  zone.innerHTML = `<div class="entree__confirmer" data-confirmer="${echapper(id)}">
    <p><strong>Retirer l’entrée ${echapper(e.nom_affiche)}\u00a0?</strong> ${raccourci ? "Le raccourci va à la corbeille\u00a0: il se restaure depuis la corbeille de Windows." : "Clean garde de quoi la remettre\u00a0: «\u00a0Remettre l’entrée\u00a0» la réécrit à l’identique."}</p>
    ${e.cible ? `<p class="ui-note">Introuvable${"\u00a0"}: <span class="mono">${echapper(e.cible)}</span></p>` : ""}
    <p class="ui-note">Juste avant, Clean relit l’entrée et son programme\u00a0: si le programme est revenu ou si l’entrée a changé, rien n’est retiré. Noté dans le journal.</p>
    <div class="entree__confirmer-actions"><button type="button" class="ui-btn ui-btn--sm" data-retrait="valider">Retirer l’entrée</button><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-retrait="annuler">Annuler</button></div>
  </div>`;
  $<HTMLButtonElement>("[data-retrait='valider']", zone).focus();
}

async function validerRetrait(b: HTMLButtonElement) {
  const boite = b.closest<HTMLElement>("[data-confirmer]");
  const id = boite?.dataset.confirmer ?? "";
  if (!boite || !id) return;
  b.disabled = true;
  b.textContent = "En cours…";
  try {
    const message = await api.retirerDemarrage(id);
    await recharger();
    statut(`<p class="entree__fait">${I.coche}<span>${echapper(message)}</span></p>`);
    $<HTMLElement>("#titre-demarrage").focus();
  } catch (err) {
    boite.innerHTML = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Rien n’est retiré</p><p class="ui-alert__description">${echapper(String(err))}</p></div>`;
  }
}

async function remettre(b: HTMLButtonElement) {
  const id = b.dataset.remettre ?? "";
  b.disabled = true;
  try {
    const message = await api.remettreDemarrage(id);
    await recharger();
    statut(`<p class="entree__fait">${I.coche}<span>${echapper(message)}</span></p>`);
  } catch (err) {
    b.disabled = false;
    const zone = b.closest(".entree")?.querySelector(".entree__retour");
    const alerte = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Entrée non remise</p><p class="ui-alert__description">${echapper(String(err))}</p></div>`;
    if (zone) zone.innerHTML = alerte;
    else statut(alerte);
  }
}

/** Relit la liste après un retrait ou une remise. */
async function recharger() {
  vue = await api.demarrage();
  retour = null;
  rendre();
  auChargement(vue);
}

export function brancherDemarrage(surChargement: (v: DemarrageVue) => void) {
  auChargement = surChargement;
  $("#liste-demarrage").addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-retirer]");
    if (b?.dataset.retirer) ouvrirRetrait(b.dataset.retirer);
  });
  $("#liste-retirees").addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-remettre]");
    if (b && !b.disabled) void remettre(b);
  });
  $("#liste-demarrage").addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-retrait]");
    if (!b || b.disabled) return;
    if (b.dataset.retrait === "valider") void validerRetrait(b);
    else {
      const id = b.closest<HTMLElement>("[data-confirmer]")?.dataset.confirmer ?? "";
      b.closest("[data-confirmer]")?.remove();
      document.querySelector<HTMLButtonElement>(`[data-retirer="${CSS.escape(id)}"]`)?.focus();
    }
  });
  $("#liste-demarrage").addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (!c.dataset.entree) return;
    const entree = vue?.entrees.find((x) => x.id === c.dataset.entree);
    // Une entrée de tous les comptes : confirmation, puis l'invite de Windows (spec 036).
    if (entree?.reglage === "administrateur") {
      const activer = c.checked;
      c.checked = !activer;
      ouvrirReglage([entree], activer, false);
      return;
    }
    void regler(c);
  });
  $("#liste-demarrage").addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-invite]");
    const entree = b ? vue?.entrees.find((x) => x.id === b.dataset.invite) : undefined;
    if (b && entree) ouvrirReglage([entree], b.dataset.activer === "oui", false);
  });
  $("#lot-demarrage").addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-lot]");
    if (!b || !vue) return;
    const v = vue;
    if (b.dataset.lot === "desactiver") ouvrirReglage(aDesactiver(v), false, true);
    else ouvrirReglage(v.entrees.filter((x) => v.a_reactiver.includes(x.id)), true, true);
  });
  $("#apercu-demarrage").addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-reglage]");
    if (!b || b.disabled) return;
    if (b.dataset.reglage === "valider") {
      b.disabled = true;
      void validerReglage();
    } else {
      fermerReglage();
      $<HTMLElement>("#titre-demarrage").focus();
    }
  });
  // « Annuler » refait le réglage inverse, par le même chemin (noté au journal lui aussi).
  $("#liste-demarrage").addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-annuler-entree]");
    if (!b) return;
    const c = document.querySelector<HTMLInputElement>(`[data-entree="${CSS.escape(b.dataset.annulerEntree ?? "")}"]`);
    if (!c || c.disabled) return;
    c.checked = b.dataset.activer === "oui";
    void regler(c);
  });
  // « toggle » ne remonte pas : on l'écoute à la capture, pour garder la commande ouverte après un réglage.
  $("#liste-demarrage").addEventListener(
    "toggle",
    (e) => {
      const d = e.target as HTMLDetailsElement;
      const id = d.closest<HTMLElement>(".entree")?.dataset.id;
      if (d.classList.contains("entree__commande") && id) ouvertes.set(id, d.open);
    },
    true,
  );
}
