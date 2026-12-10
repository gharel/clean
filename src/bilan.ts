// Écran « Bilan » (spec 014, visuels de la spec 017) : l'état du PC en une page, d'après des
// mesures et ce que Windows rapporte. Ni note globale, ni pourcentage de « santé », et aucune
// recherche réseau sans clic.
import { compterNav } from "./nav-comptes";
import { api } from "./api";
import { $, NIVEAUX } from "./etat";
import { echapper, nombre, pluriel, taille } from "./format";
import { jauge, segments } from "./graphiques";
import { I } from "./icones";
import { chargerIcones } from "./icones-programmes";
import { chercherTout, resumeMisesAJour, vignettesLogiciels } from "./majs";
import { pile } from "./reperes";
import { toutAnalyser } from "./tout-analyser";
import type { BilanVue, DemarrageVue, SanteVue, VitesseVue } from "./types";
import { pastilles, vitessePourBilan } from "./vitesse";

let bilan: BilanVue | null = null;
let sante: SanteVue[] | null = null;
let vitesse: VitesseVue | null = null;
let vitesseDemandee = false;
let santeErreur = false;

/** Le rappel que Windows ajoute à un disque sain : dit une fois sous la liste, pas à chaque disque. */
const SAUVEGARDE = /\s*Cela ne remplace pas une sauvegarde\.?$/;

function rendreDisques() {
  const zone = $("#bilan-disques");
  if (!bilan) return;
  let rappel = false;
  const disques = bilan.volumes
    .map((v) => {
      const s = sante?.find((x) => x.volume.toUpperCase() === v.volume.toUpperCase());
      const occupe = v.total ? (v.total - v.libre) / v.total : 0;
      let etat: string;
      if (s?.alerte) {
        etat = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">${echapper(s.phrase)}</p><p class="ui-alert__description"><button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-outil="stockage">Ouvrir la page Stockage de Windows</button></p></div>`;
      } else if (s) {
        rappel ||= SAUVEGARDE.test(s.phrase);
        const sain = s.etat === "sain";
        etat = `<p class="bilan-disque__etat${sain ? "" : " bilan-disque__etat--inconnu"}">${sain ? I.coche : I.info}${echapper(s.phrase.replace(SAUVEGARDE, ""))}</p>`;
      } else {
        etat = `<p class="ui-note">${santeErreur ? "État non communiqué par Windows." : "État demandé à Windows…"}</p>`;
      }
      return `<div class="bilan-disque">
        <div class="bilan-disque__tete"><span class="bilan-disque__nom">${echapper(v.volume)}${s?.support ? ` <span class="ui-note">${echapper(s.support)}</span>` : ""}</span><span class="bilan-disque__place"><span class="chiffre">${taille(v.libre)}</span> libres sur ${taille(v.total)}</span></div>
        ${jauge({ parts: [{ part: occupe }], nom: `${v.volume}\u00a0: ${Math.round(occupe * 100)}\u00a0% occupé` })}
        ${etat}
      </div>`;
    })
    .join("");
  zone.innerHTML = disques + (rappel ? `<p class="ui-note">Cela ne remplace pas une sauvegarde.</p>` : "");
}

/** Le disque de Windows en une barre : ce qui se recrée, ce qui est à vérifier, le reste, la place libre. */
function espaceDisque(b: BilanVue): string {
  const v = b.volumes.find((x) => /^C:/i.test(x.volume)) ?? b.volumes[0];
  if (!v?.total || b.recuperable === null) return "";
  const occupe = Math.max(0, v.total - v.libre);
  const recuperable = Math.min(b.recuperable, occupe);
  const seRecree = Math.min(b.se_recree ?? 0, recuperable);
  const part = (nom: string, valeur: number, couleur: string) => ({ nom, valeur, couleur, texte: taille(valeur) });
  return segments({
    nom: `Disque ${v.volume.replace(/\\$/, "")}`,
    haute: true,
    parts: [
      part(NIVEAUX["se-recree"].nom, seRecree, NIVEAUX["se-recree"].c),
      part(NIVEAUX["a-verifier"].nom, recuperable - seRecree, NIVEAUX["a-verifier"].c),
      part("Autres fichiers", occupe - recuperable, "var(--f-autres)"),
      part("Libre", v.libre, "var(--muted)"),
    ],
  });
}

function rendreVider() {
  if (!bilan) return;
  const b = bilan;
  if (b.recuperable !== null && b.mesure_le !== null) {
    const quand = b.corbeille ? `Corbeille\u00a0: ${taille(b.corbeille)}` : "";
    $("#bilan-vider").innerHTML = `<span class="chiffre bilan__chiffre">${taille(b.recuperable)}</span> peuvent partir<span class="ui-note bilan__quand">${quand}</span>`;
  } else {
    $("#bilan-vider").textContent = "Analyse en cours…";
  }
  $("#bilan-espace").innerHTML = espaceDisque(b);
  // Dépôts git (spec 033) : seulement après une lecture faite dans la session.
  const d = b.depots;
  $("#bilan-depots").hidden = !d;
  $("#bilan-ouvrir-depots").hidden = !d || d.copies === 0;
  if (d)
    $("#bilan-depots").textContent = d.copies
      ? `Dépôts git\u00a0: ${d.copies} ${d.copies > 1 ? "copies de travail fusionnées" : "copie de travail fusionnée"}, ${taille(d.place)}.`
      : "Dépôts git\u00a0: aucune copie de travail fusionnée.";
  $("#bilan-total").textContent = b.total_retire
    ? `Retiré avec Clean depuis le début\u00a0: ${taille(b.total_retire)} (corbeille, compactage et Docker).`
    : "";
}

/** Sécurité (spec 034) : un compte par carte, seulement après une lecture faite dans la session. */
function rendreSecuriteBilan() {
  const s = bilan?.securite;
  const morceaux: string[] = [];
  const n = (x: number, un: string, plusieurs: string) => `${x} ${x > 1 ? plusieurs : un}`;
  if (s?.secrets != null) morceaux.push(n(s.secrets, "secret à protéger", "secrets à protéger"));
  if (s?.exclusions_larges != null) morceaux.push(n(s.exclusions_larges, "exclusion large", "exclusions larges"));
  if (s?.programmes_reseau != null) morceaux.push(n(s.programmes_reseau, "programme ouvert au réseau", "programmes ouverts au réseau"));
  $("#bilan-securite").textContent = morceaux.length ? `${morceaux.join(" · ")}.` : "Pas encore lue.";
}

export function rendreMisesAJourBilan() {
  const r = resumeMisesAJour();
  const zone = $("#bilan-maj");
  if (r.enCours) {
    zone.textContent = "Recherche en cours…";
    return;
  }
  if (r.logiciels === null && r.pilotes === null) {
    zone.textContent = "Pas encore cherchées.";
    return;
  }
  const chiffre = (n: number | null, un: string, plusieurs: string) =>
    n === null
      ? ""
      : `<p class="bilan-chiffre"><span class="bilan-chiffre__n">${nombre(n)}</span> <span>${pluriel(n, un, plusieurs)}</span></p>`;
  const v = vignettesLogiciels();
  zone.innerHTML = `<div class="bilan-chiffres">${chiffre(r.logiciels, "logiciel à mettre à jour", "logiciels à mettre à jour")}${chiffre(r.pilotes, "pilote proposé par Windows Update", "pilotes proposés par Windows Update")}</div>
    ${pile(v, `${v.length} ${pluriel(v.length, "logiciel à mettre à jour", "logiciels à mettre à jour")}`)}
    <p class="ui-note"><a href="#maj" class="lien">Ouvrir Mises à jour</a></p>`;
  chargerIcones(zone);
}

export function rendreDemarrageBilan(v: DemarrageVue) {
  compterNav("demarrage", v.desactivables, `${v.desactivables} ${pluriel(v.desactivables, "entrée désactivable", "entrées désactivables")}`);
  $("#bilan-demarrage").textContent = `${v.actives} ${pluriel(v.actives, "programme se lance", "programmes se lancent")} à l’ouverture de session, dont ${v.desactivables} ${pluriel(v.desactivables, "désactivable", "désactivables")}.`;
}

/** La carte « Vitesse » : le nombre de points à régler et une pastille par point, jamais une note. */
export function rendreVitesseBilan(v: VitesseVue) {
  vitesse = v;
  const aRegler = v.constats.filter((c) => c.verdict === "a-regler");
  compterNav("vitesse", aRegler.length, `${aRegler.length} ${pluriel(aRegler.length, "point à régler", "points à régler")}`);
  // Rien de lu : jamais « Aucun point à régler » (spec 022).
  const rienLu = v.constats.length > 0 && v.constats.every((c) => c.verdict === "non-lu");
  $("#bilan-vitesse").textContent = rienLu
    ? "Mesure impossible\u00a0: Windows n’a communiqué aucun point."
    : aRegler.length
      ? `${aRegler.length} ${pluriel(aRegler.length, "point à régler", "points à régler")}\u00a0: ${aRegler.map((c) => c.nom).join(", ")}.`
      : "Aucun point à régler.";
  $("#bilan-points").innerHTML = rienLu ? "" : pastilles(v.constats, true);
}

export function rendreProgrammesBilan(n: number, anciennes = 0, inutilises = 0) {
  compterNav("programmes", anciennes, `${anciennes} ${pluriel(anciennes, "ancienne version à désinstaller", "anciennes versions à désinstaller")}`);
  const parts = [
    anciennes ? `${nombre(anciennes)} ${pluriel(anciennes, "ancienne version", "anciennes versions")} à côté d’une plus récente` : "",
    inutilises ? `${nombre(inutilises)} ${pluriel(inutilises, "pas utilisé", "pas utilisés")} depuis 6 mois` : "",
  ].filter(Boolean);
  const dont = parts.length ? `, dont ${parts.join(" et ")}` : "";
  $("#bilan-programmes").textContent = `${nombre(n)} ${pluriel(n, "programme installé", "programmes installés")}${dont}.`;
}

/** La partie rapide tout de suite, l'état des disques à côté (quelques secondes). */
export async function chargerBilan() {
  bilan = await api.bilan().catch(() => null);
  rendreDisques();
  rendreVider();
  rendreMisesAJourBilan();
  rendreSecuriteBilan();
  if (sante === null) {
    try {
      sante = await api.santeDisques();
    } catch {
      santeErreur = true;
    }
    rendreDisques();
  }
  // La vitesse sans le processeur (le lancement de Clean le fausserait), une fois par session ;
  // l'écran « Vitesse » la remplace par sa propre mesure.
  if (vitesse === null && !vitesseDemandee) {
    vitesseDemandee = true;
    try {
      const v = await vitessePourBilan();
      if (vitesse === null) rendreVitesseBilan(v);
    } catch {
      $("#bilan-vitesse").textContent = "Mesure impossible.";
      $("#bilan-points").innerHTML = "";
      vitesseDemandee = false;
    }
  }
}

export function brancherBilan(allerAVider: () => void) {
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button, a");
    if (!b) return;
    if (b.dataset.action === "voir-a-vider") allerAVider();
    else if (b.dataset.action === "tout-analyser") void toutAnalyser().then(() => chargerBilan());
    else if (b.dataset.action === "bilan-chercher-maj") {
      const promesse = chercherTout();
      rendreMisesAJourBilan();
      void promesse.then(rendreMisesAJourBilan);
    }
  });
}
