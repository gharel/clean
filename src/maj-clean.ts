// Mises à jour de Clean par GitHub (spec 024, ADR 0012). Au premier lancement, une question ;
// ensuite, à chaque ouverture et seulement avec votre accord, le cœur demande à GitHub s'il existe
// une version plus récente. Un bandeau la propose, sans rien bloquer ; rien ne s'installe sans clic.
import { api } from "./api";
import { $ } from "./etat";
import { echapper } from "./format";
import { I } from "./icones";
import type { NouvelleVersion } from "./types";

let trouvee: NouvelleVersion | null = null;
let enCours = false;

/** Les nouveautés du CHANGELOG (« - **Titre** : texte ») en liste, texte échappé. */
export function nouveautes(notes: string): string {
  const lignes = notes
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.startsWith("- "))
    .map((l) => echapper(l.slice(2)).replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>"));
  return lignes.length ? `<ul class="maj-clean__notes">${lignes.map((l) => `<li>${l}</li>`).join("")}</ul>` : "";
}

function alerteErreur(titre: string, texte: string) {
  return `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">${titre}</p><p class="ui-alert__description">${echapper(texte)}</p></div>`;
}

function rendreBandeau(erreur = "") {
  const zone = $<HTMLElement>("#maj-clean");
  if (!trouvee) {
    zone.hidden = true;
    zone.innerHTML = "";
    return;
  }
  const v = trouvee;
  const notes = nouveautes(v.notes);
  const action = v.installable
    ? `<button type="button" class="ui-btn ui-btn--sm" data-maj-clean="installer">${I.telecharger}Mettre à jour et relancer</button>`
    : `<button type="button" class="ui-btn ui-btn--sm" data-maj-clean="page">${I.globe}Ouvrir la page de la version</button>`;
  zone.innerHTML = `<div class="maj-clean__tete">
      <span class="tuile-icone" aria-hidden="true">${I.telecharger}</span>
      <p class="maj-clean__titre" id="maj-clean-titre"><strong>Clean ${echapper(v.version)} est disponible</strong><span class="ui-note">Vous avez la ${echapper(v.actuelle)}.${v.installable ? "" : " Cette copie est la version portable."}</span></p>
    </div>
    ${notes ? `<details class="maj-clean__details"><summary>Voir les nouveautés</summary>${notes}</details>` : ""}
    ${erreur ? alerteErreur("Mise à jour non installée", erreur) : ""}
    <div class="maj-clean__actions">${action}<button type="button" class="ui-btn ui-btn--ghost ui-btn--sm" data-maj-clean="plus-tard">Plus tard</button></div>`;
  zone.hidden = false;
}

function suivreTelechargement() {
  const zone = $<HTMLElement>("#maj-clean");
  $<HTMLElement>(".maj-clean__actions", zone).outerHTML = `<div class="maj-clean__avancee">
      <div class="progression" role="progressbar" aria-label="Téléchargement de Clean ${echapper(trouvee?.version ?? "")}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><i></i></div>
      <p class="ui-note" data-maj-clean-texte>Téléchargement…</p>
    </div>`;
  return (recu: number, total: number | null) => {
    const barre = $<HTMLElement>("#maj-clean .progression");
    const texte = $<HTMLElement>("#maj-clean [data-maj-clean-texte]");
    if (!barre || !texte) return;
    const part = total ? Math.min(100, Math.floor((recu / total) * 100)) : 0;
    barre.setAttribute("aria-valuenow", String(part));
    $<HTMLElement>("i", barre).style.width = `${part}%`;
    texte.textContent =
      total && recu >= total ? "Installation… Clean va se relancer." : `Téléchargement\u00a0: ${part}\u00a0%`;
  };
}

async function installer() {
  if (!trouvee || enCours) return;
  enCours = true;
  const surAvancee = suivreTelechargement();
  try {
    await api.installerMiseAJourClean(({ recu, total }) => surAvancee(recu, total));
  } catch (e) {
    rendreBandeau(String(e));
  } finally {
    enCours = false;
  }
}

/** Vérifie et montre le bandeau ; à l'ouverture, une erreur (pas d'Internet) reste silencieuse. */
async function verifier(ouverture: boolean): Promise<NouvelleVersion | null> {
  trouvee = await api.verifierMiseAJourClean(ouverture);
  rendreBandeau();
  return trouvee;
}

function interrupteur() {
  return $<HTMLInputElement>("#verif-maj-clean");
}

async function repondre(oui: boolean) {
  const d = $<HTMLDialogElement>("#dlg-maj-clean");
  try {
    await api.reglerVerifMajClean(oui);
  } catch {
    // Non enregistré : la question reviendra à la prochaine ouverture.
  }
  d.close();
  interrupteur().checked = oui;
  if (oui) void verifier(true).catch(() => {});
}

/** À l'ouverture de Clean : la question, ou la vérification si vous l'avez acceptée. */
export async function lancerMajClean() {
  try {
    const r = await api.reglages();
    interrupteur().checked = r.verifier_maj_clean === true;
    if (r.verifier_maj_clean === null) {
      $<HTMLDialogElement>("#dlg-maj-clean").showModal();
      $<HTMLButtonElement>('#dlg-maj-clean [data-maj-clean-reponse="oui"]').focus();
    } else if (r.verifier_maj_clean) {
      await verifier(true);
    }
  } catch {
    // Pas d'Internet, GitHub injoignable : rien à dire à l'ouverture.
  }
}

export function brancherMajClean() {
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("[data-maj-clean], [data-maj-clean-reponse], #verifier-maj-clean");
    if (!b) return;
    if (b.dataset.majCleanReponse) void repondre(b.dataset.majCleanReponse === "oui");
    else if (b.dataset.majClean === "installer") void installer();
    else if (b.dataset.majClean === "page") void api.ouvrirPageVersion().catch(() => {});
    else if (b.dataset.majClean === "plus-tard") {
      trouvee = null;
      rendreBandeau();
    } else if (b.id === "verifier-maj-clean") void verifierMaintenant(b as HTMLButtonElement);
  });
  interrupteur().addEventListener("change", async (ev) => {
    const i = ev.target as HTMLInputElement;
    i.disabled = true;
    try {
      await api.reglerVerifMajClean(i.checked);
    } catch {
      i.checked = !i.checked;
    } finally {
      i.disabled = false;
    }
  });
}

async function verifierMaintenant(bouton: HTMLButtonElement) {
  const statut = $<HTMLElement>("#statut-maj-clean");
  bouton.disabled = true;
  statut.innerHTML = `<span class="ui-note">Vérification auprès de GitHub…</span>`;
  try {
    const v = await verifier(false);
    statut.innerHTML = v
      ? `<span class="ui-note">Clean ${echapper(v.version)} est disponible\u00a0: le bandeau en haut de l’écran la propose.</span>`
      : `<span class="ui-note">${I.coche}Clean ${echapper(__VERSION__)} est à jour.</span>`;
  } catch (e) {
    statut.innerHTML = alerteErreur("Vérification impossible", String(e));
  } finally {
    bouton.disabled = false;
  }
}
