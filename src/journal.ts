// Écran « Journal et corbeille », rappel de la corbeille et son vidage (seul geste définitif).
import { api } from "./api";
import { demarrer } from "./activite";
import { $, $$, etat } from "./etat";
import { date, echapper, taille } from "./format";
import { colonnes, jauge } from "./graphiques";
import { I } from "./icones";
import { placeParJour } from "./journal-jours";
import type { EntreeJournal } from "./types";

let entrees: EntreeJournal[] = [];
let jeton: number | null = null;
let apresVidage: () => Promise<void> = async () => {};

export async function chargerCorbeille() {
  etat.corbeille = await api.etatCorbeille().catch(() => null);
  rendreCorbeille();
}

export async function chargerJournal() {
  entrees = await api.journal().catch(() => []);
  rendreJournal();
}

export function rendreCorbeille() {
  const c = etat.corbeille;
  const occupee = c?.occupee ?? 0;
  for (const e of $$("[data-corbeille]")) e.textContent = c ? taille(occupee) : "";
  // Le nom accessible commence par le texte visible (WCAG 2.5.3).
  $("#bouton-corbeille").setAttribute(
    "aria-label",
    c ? `${taille(occupee)} dans la corbeille, ouvrir le journal` : "Corbeille, ouvrir le journal",
  );
  for (const b of $$<HTMLButtonElement>('[data-action="vider-corbeille"]')) b.disabled = !c || occupee === 0;
  // Au Journal, une corbeille vide est dite, plutôt qu'un bouton grisé (spec 022).
  const vide = !!c && occupee === 0;
  $<HTMLButtonElement>('#ecran-journal [data-action="vider-corbeille"]').hidden = vide;
  $("#corbeille-vide").hidden = !vide;
  const part = c?.max ? occupee / c.max : 0;
  $("#jauge-corbeille").innerHTML = c
    ? jauge({
        parts: [{ part, ton: part >= 0.9 ? "attention" : "marque" }],
        nom: `Corbeille\u00a0: ${taille(occupee)} sur ${taille(c.max)} au plus${part >= 0.9 ? ", presque pleine" : ""}`,
        epaisse: true,
      })
    : "";
  $("#capacite-corbeille").textContent = c
    ? `${part >= 0.9 ? "Presque pleine. " : ""}Sur ${taille(c.max)} au plus${c.max_par_defaut ? " (valeur par défaut de Windows)" : ""}. La place ne se libère qu’au vidage.${c.desactivee ? " Attention\u00a0: cette corbeille est désactivée." : ""}`
    : "État de la corbeille illisible.";
  // Le texte seul : la tuile d'icône du titre reste (spec 018).
  const titre = $("#titre-corbeille");
  const texte = c ? `Corbeille de ${c.volume.replace(/\\$/, "")}` : "Corbeille";
  if (titre.lastChild?.nodeType === Node.TEXT_NODE) titre.lastChild.textContent = texte;
  else titre.append(texte);
}

function heure(secondes: number) {
  const d = new Date(secondes * 1000);
  return `${date(secondes)}, ${String(d.getHours()).padStart(2, "0")}\u00a0h\u00a0${String(d.getMinutes()).padStart(2, "0")}`;
}

/** Résultat court, une ligne : le détail long va sous le nom, dans « Quoi » (spec 027). */
export function resultat(e: EntreeJournal): string {
  const d = e.detail ?? "";
  switch (e.action) {
    case "compacte":
    case "definitif":
      return taille(e.libere);
    case "desinstalle":
      return "Désinstallé";
    case "demarrage-desactive":
      return "Désactivé";
    case "demarrage-reactive":
      return "Réactivé";
    case "fermeture":
      return "Fermés";
    case "mis-a-jour":
      return /échec/i.test(d) ? "Échec" : /redémarrage/i.test(d) ? "Au redémarrage" : "Mis à jour";
    case "geste":
      return /^échec/i.test(d) ? "Échec" : "Fait";
    default:
      return taille(e.deplace);
  }
}

/** Ce qui s'est passé, sous le nom : le détail, la note de compactage, les fichiers laissés. */
function precisions(e: EntreeJournal): string {
  const notes = [
    e.detail ?? "",
    e.action === "compacte" ? "Compacté, aucune donnée retirée." : "",
    e.action === "definitif" ? "Retiré par Docker, définitif." : "",
    e.saute ? `${taille(e.saute)} laissés\u00a0: fichiers en cours d’utilisation` : "",
  ].filter(Boolean);
  return notes.map((n) => `<br><small class="ui-note">${echapper(n)}</small>`).join("");
}

function colonnesJournal(): string {
  const points = placeParJour(entrees);
  return points ? colonnes({ points, nom: "Place retirée par jour sur 30 jours" }) : "";
}

export function rendreJournal() {
  const corbeille = entrees.filter((e) => (e.action ?? "corbeille") === "corbeille");
  const total = corbeille.reduce((s, e) => s + e.deplace, 0);
  const compacte = entrees.filter((e) => e.action === "compacte").reduce((s, e) => s + e.libere, 0);
  $("#total-libere").textContent =
    (corbeille.length
      ? `${taille(total)} mis à la corbeille par Clean en ${corbeille.length} fois.`
      : "Rien n’a encore été mis à la corbeille.") +
    (compacte ? ` ${taille(compacte)} rendus à Windows en compactant des disques virtuels.` : "");
  $("#journal-colonnes").innerHTML = colonnesJournal();
  $("#historique").innerHTML = entrees.length
    ? `<div class="defile-tableau" tabindex="0" role="region" aria-label="Tableau de l’historique"><table class="tableau"><thead><tr><th scope="col">Quand</th><th scope="col">Quoi</th><th scope="col">Résultat</th></tr></thead><tbody>${entrees
        .map(
          (e) =>
            `<tr><td>${heure(e.horodatage)}</td><td class="tableau__quoi">${echapper(e.nom)}${precisions(e)}</td><td class="chiffre">${resultat(e)}</td></tr>`,
        )
        .join("")}</tbody></table></div>`
    : `<div class="vide">${I.historique}<span>Aucun nettoyage pour l’instant. Cochez des emplacements dans «\u00a0Nettoyage\u00a0».</span></div>`;
}

async function ouvrirVidage() {
  const dialogue = $<HTMLDialogElement>("#dlg-vider");
  const valider = $<HTMLButtonElement>("#vider-valider");
  jeton = null;
  valider.disabled = true;
  try {
    const demande = await api.demanderVidage();
    jeton = demande.jeton;
    $("#vider-titre").textContent = `Vider la corbeille de ${demande.volume.replace(/\\$/, "")} ?`;
    $("#vider-texte").textContent = `${taille(demande.taille)} seront supprimés définitivement, y compris les fichiers que d’autres programmes y ont mis. C’est le seul geste de Clean qu’on ne peut pas annuler.`;
    valider.disabled = demande.taille === 0;
  } catch (e) {
    $("#vider-texte").textContent = `État de la corbeille illisible\u00a0: ${String(e)}`;
  }
  dialogue.showModal();
  $<HTMLButtonElement>("#dlg-vider [data-fermer]").focus();
}

/** Vide la corbeille. Le dialogue ne sert qu'à confirmer : le vidage se suit dans le panneau
 * des activités, sans bloquer la navigation (spec 025). */
async function vider() {
  if (jeton === null) return;
  const j = jeton;
  jeton = null;
  $<HTMLDialogElement>("#dlg-vider").close();
  const boutons = $$<HTMLButtonElement>('[data-action="vider-corbeille"]');
  for (const b of boutons) b.disabled = true;
  const activite = demarrer("vidage", "Vidage de la corbeille");
  activite.avancer({ action: "Windows supprime les fichiers de la corbeille…" });
  let message: string;
  try {
    const recupere = await api.viderCorbeille(j, (a) =>
      activite.avancer({ fait: a.fait, total: a.total, action: a.total ? `${taille(a.fait)} sur ${taille(a.total)}` : "" }),
    );
    activite.terminer({ titre: `${taille(recupere)} récupérés`, resume: "La corbeille est vide." });
    message = `<div class="ui-alert ui-alert--info">${I.coche}<p class="ui-alert__title">${taille(recupere)} récupérés</p><p class="ui-alert__description">La corbeille est vide.</p></div>`;
  } catch (e) {
    activite.terminer({ titre: "Corbeille non vidée", ton: "erreur", resume: String(e) });
    message = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Corbeille non vidée</p><p class="ui-alert__description">${echapper(String(e))}</p></div>`;
  }
  for (const b of boutons) b.disabled = false;
  const zone = etat.ecran === "journal" ? $("#statut-journal") : $("#statut-vider");
  zone.innerHTML = message;
  zone.dataset.message = "1";
  await apresVidage();
}

export function brancherJournal(rafraichir: () => Promise<void>) {
  apresVidage = rafraichir;
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button");
    if (!b) return;
    if (b.dataset.action === "vider-corbeille") void ouvrirVidage();
    else if (b.dataset.action === "ouvrir-corbeille") void api.ouvrirCorbeille();
  });
  $("#vider-valider").addEventListener("click", () => void vider());
}
