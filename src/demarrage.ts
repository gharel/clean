// Écran « Démarrage » (spec 011). Clean règle seulement les entrées de votre compte (un
// interrupteur) ; celles de la machine et les tâches planifiées se règlent dans les outils de
// Windows, que l'écran ouvre. Une entrée dont le programme est introuvable se retire (les vôtres,
// par Clean, de quoi la remettre gardé) ou par la commande affichée (spec 032, ADR 0013).
import { suivre } from "./analyses";
import { api } from "./api";
import { $ } from "./etat";
import { date, echapper, pluriel } from "./format";
import { segments } from "./graphiques";
import { I } from "./icones";
import { chargerIcones, iconeConnue } from "./icones-programmes";
import { badge, vignette } from "./reperes";
import type { DemarrageVue, EntreeDemarrage, NiveauDemarrage, Outil, RetireeDemarrage } from "./types";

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
  const action = e.reglable
    ? `<label class="demarrage__interrupteur"><span class="demarrage__etat" aria-hidden="true">${etatTexte(e)}</span><span class="sr-only">Lancer ${echapper(e.nom_affiche)} à l’ouverture de session</span><input type="checkbox" role="switch" class="ui-switch" data-entree="${echapper(e.id)}"${e.etat === "activee" ? " checked" : ""}></label>`
    : `<span class="ui-note">${etatTexte(e)}</span>${ailleurs ? `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-outil="${ailleurs.outil}">${ailleurs.texte}</button>` : ""}`;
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
    const alerte = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Réglage non changé</p><p class="ui-alert__description">${echapper(String(err))}</p></div>`;
    if (zone) zone.innerHTML = alerte;
    else statut(alerte);
  } finally {
    c.disabled = false;
  }
}

// ---------- Retirer une entrée orpheline (spec 032, ADR 0013) ----------

let aRetirer: EntreeDemarrage | null = null;

function ouvrirRetrait(id: string) {
  const e = vue?.entrees.find((x) => x.id === id);
  if (!e || !e.introuvable || e.retrait !== "clean") return;
  aRetirer = e;
  const raccourci = e.source === "hkcu-dossier";
  $("#retrait-titre").textContent = `Retirer l’entrée ${e.nom_affiche}\u00a0?`;
  $("#retrait-corps").innerHTML = `<dl class="retrait__details">
      <dt>Source</dt><dd>${echapper(SOURCES[e.source])}</dd>
      <dt>Nom</dt><dd class="mono">${echapper(e.nom)}</dd>
      <dt>Commande</dt><dd class="mono">${echapper(e.commande)}</dd>
      ${e.cible ? `<dt>Introuvable</dt><dd class="mono">${echapper(e.cible)}</dd>` : ""}
    </dl>
    <p>${raccourci ? "Le raccourci va à la corbeille\u00a0: il se restaure depuis la corbeille de Windows." : "Clean garde de quoi la remettre\u00a0: «\u00a0Remettre l’entrée\u00a0» la réécrit à l’identique."}</p>
    <p class="ui-note">Juste avant, Clean relit l’entrée et son programme\u00a0: si le programme est revenu ou si l’entrée a changé, rien n’est retiré. Noté dans le journal.</p>`;
  $("#retrait-pied").innerHTML = `<button type="button" class="ui-btn ui-btn--outline" data-fermer>Annuler</button><button type="button" class="ui-btn" id="retrait-valider">Retirer l’entrée</button>`;
  $<HTMLDialogElement>("#dlg-retrait").showModal();
  $<HTMLButtonElement>("#dlg-retrait [data-fermer]").focus();
}

async function validerRetrait() {
  const e = aRetirer;
  if (!e) return;
  const valider = $<HTMLButtonElement>("#retrait-valider");
  valider.disabled = true;
  valider.textContent = "En cours…";
  try {
    const message = await api.retirerDemarrage(e.id);
    $<HTMLDialogElement>("#dlg-retrait").close();
    await recharger();
    statut(`<p class="entree__fait">${I.coche}<span>${echapper(message)}</span></p>`);
    $<HTMLElement>("#titre-demarrage").focus();
  } catch (err) {
    $("#retrait-corps").innerHTML = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Rien n’est retiré</p><p class="ui-alert__description">${echapper(String(err))}</p></div>`;
    $("#retrait-pied").innerHTML = `<button type="button" class="ui-btn" data-fermer>Fermer</button>`;
    $<HTMLButtonElement>("#dlg-retrait [data-fermer]").focus();
  } finally {
    aRetirer = null;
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
  $("#dlg-retrait").addEventListener("click", (e) => {
    const t = e.target as HTMLElement;
    if (t.closest("#retrait-valider")) void validerRetrait();
    else if (t.closest("[data-fermer]")) $<HTMLDialogElement>("#dlg-retrait").close();
  });
  $("#liste-demarrage").addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (c.dataset.entree) void regler(c);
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
