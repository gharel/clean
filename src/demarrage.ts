// Écran « Démarrage » (spec 011). Clean règle seulement les entrées de votre compte (un
// interrupteur) ; celles de la machine et les tâches planifiées se règlent dans les outils de
// Windows, que l'écran ouvre.
import { api } from "./api";
import { $ } from "./etat";
import { echapper, pluriel } from "./format";
import { segments } from "./graphiques";
import { I } from "./icones";
import { chargerIcones, iconeConnue } from "./icones-programmes";
import { badge, vignette } from "./reperes";
import type { DemarrageVue, EntreeDemarrage, NiveauDemarrage, Outil } from "./types";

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
    !e.cible_existe && !e.script_inconnu ? badge("ui-badge--secondary", I.fichierAbsent, "Programme introuvable") : "",
  ].join("");
  const ailleurs = e.ailleurs ? AILLEURS[e.ailleurs] : null;
  const action = e.reglable
    ? `<label class="demarrage__interrupteur"><span class="sr-only">Lancer ${echapper(e.nom_affiche)} à l’ouverture de session</span><input type="checkbox" role="switch" class="ui-switch" data-entree="${echapper(e.id)}"${e.etat === "activee" ? " checked" : ""}></label>`
    : `<span class="ui-note">${etatTexte(e)}</span>${ailleurs ? `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-outil="${ailleurs.outil}">${ailleurs.texte}</button>` : ""}`;
  return `<li class="entree" data-id="${echapper(e.id)}">
    <div class="entree__corps avec-vignette">${vignette({ nom: e.nom_affiche, cle: `demarrage:${e.id}`, icone: iconeConnue(`demarrage:${e.id}`), editeur: e.editeur })}<span class="entree__nom">${echapper(e.nom_affiche)}</span>${badges}
      ${e.conseil ? `<span class="entree__conseil">${echapper(e.conseil)}</span>` : ""}
      <span class="entree__meta">${meta}</span>
      <details class="entree__commande"${(ouvertes.get(e.id) ?? e.niveau === "a-vous-de-voir") ? " open" : ""}><summary>Commande</summary><span class="mono">${echapper(e.commande)}</span></details></div>
    <div class="entree__action">${action}</div>
  </li>`;
}

function rendre() {
  if (!vue) return;
  const v = vue;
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
  $("#liste-demarrage").innerHTML = GROUPES.map((g) => {
    const entrees = v.entrees.filter((e) => e.niveau === g.niveau);
    if (!entrees.length) return "";
    return `<section class="ui-card" aria-labelledby="groupe-${g.niveau}"><div class="ui-card__header"><h2 class="ui-card__title" id="groupe-${g.niveau}"><span class="tuile-icone">${ICONES_GROUPES[g.niveau]}</span>${g.titre} (${entrees.length})</h2><p class="ui-card__description">${g.texte}</p></div><ul class="entrees">${entrees.map(ligne).join("")}</ul></section>`;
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
      vue = await api.demarrage();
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
    statut(
      `<p class="ui-note">${echapper(e?.nom_affiche ?? "L’entrée")} ${activer ? "se lancera de nouveau" : "ne se lancera plus"} à l’ouverture de session. Noté au journal.</p>`,
    );
    rendre();
    if (vue) auChargement(vue);
    document.querySelector<HTMLInputElement>(`[data-entree="${CSS.escape(id)}"]`)?.focus();
  } catch (err) {
    c.checked = !activer;
    statut(`<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Réglage non changé</p><p class="ui-alert__description">${echapper(String(err))}</p></div>`);
  } finally {
    c.disabled = false;
  }
}

export function brancherDemarrage(surChargement: (v: DemarrageVue) => void) {
  auChargement = surChargement;
  $("#liste-demarrage").addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (c.dataset.entree) void regler(c);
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
