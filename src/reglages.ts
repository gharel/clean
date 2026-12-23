// Écran « Réglages » (spec 007). La fenêtre ne donne jamais de chemin : « ajouter » ouvre le
// sélecteur de dossiers de Windows côté cœur, « retirer » nomme un numéro, et le délai ou la taille
// de la corbeille sont pris dans une liste fermée, vérifiée par le cœur.
import { api } from "./api";
import { $, $$ } from "./etat";
import { accord, echapper, taille } from "./format";
import { I } from "./icones";
import { choisirTheme, surTheme, type Theme, themeCourant } from "./theme";
import { ouvrirNotes } from "./notes";
import { NOTES } from "./notes-version";
import type { CorbeilleReglee, ListeDossiers, ReglagesVue } from "./types";

let r: ReglagesVue | null = null;
let occupe = false;
/** Appelée quand un réglage change la mesure du nettoyage. */
let changement: () => void = () => {};

const DOSSIER =
  '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></svg>';
const CROIX = '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>';

const NOMS_DELAIS: Record<number, string> = { 30: "30 jours", 90: "90 jours", 182: "6 mois", 365: "1 an" };

function statut(html: string) {
  $("#statut-reglages").innerHTML = html;
}

function alerte(titre: string, texte: string) {
  return `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">${titre}</p><p class="ui-alert__description">${texte}</p></div>`;
}

function ligneDossier(liste: ListeDossiers, chemin: string, index: number) {
  return `<li>${DOSSIER}<span class="mono">${echapper(chemin)}</span><button type="button" class="ui-btn ui-btn--ghost ui-btn--icon ui-btn--sm" data-retirer="${liste}" data-index="${index}" aria-label="Retirer ${echapper(chemin)}">${CROIX}</button></li>`;
}

function rendreDossiers(v: ReglagesVue) {
  $("#liste-projets").innerHTML = [
    `<li>${DOSSIER}<span class="mono">${echapper(v.profil)}</span><span class="ui-badge ui-badge--secondary">Toujours cherché</span></li>`,
    ...v.projets.map((c, i) => ligneDossier("projets", c, i)),
  ].join("");
  $("#liste-exclus").innerHTML = v.exclus.length
    ? v.exclus.map((c, i) => ligneDossier("exclus", c, i)).join("")
    : `<li class="dossiers__vide">Aucun dossier exclu pour l’instant.</li>`;
}

function rendreCorbeille(c: CorbeilleReglee | null) {
  const zone = $("#choix-taille");
  const note = $("#note-taille");
  if (!c) {
    zone.innerHTML = "";
    note.textContent = "L’état de la corbeille n’a pas pu être lu.";
    return;
  }
  $("#etiquette-taille").textContent = `Taille maximale de la corbeille de ${c.volume.replace(/\\$/, "")}`;
  const refus = c.choix.filter((x) => x.refus);
  const occupes = `dont ${taille(c.occupee)} ${accord(c.occupee, "occupé", "occupés")}`;
  note.textContent = [
    c.par_defaut
      ? `Réglée par Windows (valeur par défaut)\u00a0: ${taille(c.max)}, ${occupes}.`
      : `Réglée à ${taille(c.max)}, ${occupes}.`,
    ...refus.map((x) => `${x.go}\u00a0Go indisponible\u00a0: ${x.refus}.`),
  ].join(" ");
  zone.innerHTML = c.choix
    .map((x) => {
      const actuel = !c.par_defaut && c.max === x.go * 1024 ** 3;
      return `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-taille="${x.go}" aria-pressed="${actuel}" ${x.refus ? "disabled" : ""}>${x.go}\u00a0Go</button>`;
    })
    .join("");
}

function rendreTheme(t: Theme) {
  const valeur = t ?? "systeme";
  for (const radio of $$<HTMLInputElement>('input[name="theme"]')) radio.checked = radio.value === valeur;
}

function rendre() {
  if (!r) return;
  rendreDossiers(r);
  const delai = $<HTMLSelectElement>("#delai-dormant");
  delai.innerHTML = r.delais
    .map((j) => `<option value="${j}" ${j === r?.dormant_jours ? "selected" : ""}>${NOMS_DELAIS[j] ?? `${j} jours`}</option>`)
    .join("");
  const conservation = $<HTMLSelectElement>("#conservation-conversations");
  conservation.innerHTML = r.conservations
    .map((j) => `<option value="${j}" ${j === r?.conversations_jours ? "selected" : ""}>${j === 0 ? "Toujours" : `${j}\u00a0jours`}</option>`)
    .join("");
  $<HTMLInputElement>("#scan-ouverture").checked = r.scan_rapide_ouverture;
  $<HTMLInputElement>("#rappel").checked = r.rappel;
  rendreCorbeille(r.corbeille);
  rendreTheme(themeCourant());
  $("#liste-ecartes").innerHTML = r.ne_plus_proposer.length
    ? r.ne_plus_proposer
        .map(
          (id) =>
            `<li><span class="mono">${echapper(id)}</span><button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-reproposer-reglage="${echapper(id)}" aria-label="Proposer de nouveau ${echapper(id)}">Proposer de nouveau</button></li>`,
        )
        .join("")
    : `<li class="dossiers__vide">Aucune pour l’instant.</li>`;
}

export async function chargerReglages() {
  try {
    r = await api.reglages();
    rendre();
  } catch (e) {
    statut(alerte("Les réglages n’ont pas pu être lus", echapper(String(e))));
  }
}

/** Lance une modification, puis relit les réglages ; une erreur est dite, rien ne change. */
async function modifier(action: () => Promise<unknown>, titreErreur: string, mesureChangee = true) {
  if (occupe) return;
  occupe = true;
  statut("");
  try {
    await action();
    if (mesureChangee) changement();
  } catch (e) {
    statut(alerte(titreErreur, echapper(String(e))));
  } finally {
    occupe = false;
    await chargerReglages();
  }
}

export function brancherReglages(surChangement: () => void) {
  changement = surChangement;
  surTheme(rendreTheme);
  $("#notes-de-version").addEventListener("click", () => ouvrirNotes("Clean", NOTES));
  $("#ecran-reglages").addEventListener("click", (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLButtonElement>("button");
    if (!b || b.disabled) return;
    if (b.dataset.ajouter) {
      const liste = b.dataset.ajouter as ListeDossiers;
      void modifier(() => api.ajouterDossier(liste), "Ce dossier n’a pas été ajouté").then(() => b.focus());
    } else if (b.dataset.retirer) {
      const liste = b.dataset.retirer as ListeDossiers;
      const index = Number(b.dataset.index);
      void modifier(() => api.retirerDossier(liste, index), "Ce dossier n’a pas été retiré").then(() =>
        $<HTMLButtonElement>(`[data-ajouter="${liste}"]`).focus(),
      );
    } else if (b.dataset.reproposerReglage) {
      const id = b.dataset.reproposerReglage;
      void modifier(() => api.nePlusProposer(id, false), "Le réglage n’a pas changé", false).then(() =>
        $<HTMLElement>("#titre-ecartes").focus(),
      );
    } else if (b.dataset.taille) {
      const go = Number(b.dataset.taille);
      void modifier(() => api.agrandirCorbeille(go), "La taille de la corbeille n’a pas changé", false).then(() =>
        $<HTMLButtonElement>(`[data-taille="${go}"]`)?.focus(),
      );
    }
  });
  $<HTMLSelectElement>("#delai-dormant").addEventListener("change", (ev) => {
    const jours = Number((ev.target as HTMLSelectElement).value);
    void modifier(() => api.reglerDelai(jours), "Le délai n’a pas changé");
  });
  $<HTMLSelectElement>("#conservation-conversations").addEventListener("change", (ev) => {
    const jours = Number((ev.target as HTMLSelectElement).value);
    void modifier(() => api.reglerConservation(jours), "La durée n’a pas changé");
  });
  $<HTMLInputElement>("#scan-ouverture").addEventListener("change", (ev) => {
    const actif = (ev.target as HTMLInputElement).checked;
    void modifier(() => api.reglerScanOuverture(actif), "Le réglage n’a pas changé", false);
  });
  $<HTMLInputElement>("#rappel").addEventListener("change", (ev) => {
    // La tâche planifiée prend un instant : l'interrupteur attend, aucun second clic n'est perdu.
    const interrupteur = ev.target as HTMLInputElement;
    const actif = interrupteur.checked;
    interrupteur.disabled = true;
    void modifier(() => api.reglerRappel(actif), "Le rappel n’a pas changé", false).finally(() => {
      interrupteur.disabled = false;
      interrupteur.focus();
    });
  });
  for (const radio of $$<HTMLInputElement>('input[name="theme"]')) {
    radio.addEventListener("change", () => {
      if (radio.checked) choisirTheme(radio.value === "light" || radio.value === "dark" ? radio.value : null);
    });
  }
}
