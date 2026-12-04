// Écran « Bilan » (spec 014) : l'état du PC en une page, d'après des mesures et ce que Windows
// rapporte. Ni note globale, ni pourcentage de « santé », et aucune recherche réseau sans clic.
import { api } from "./api";
import { $ } from "./etat";
import { date, depuis, echapper, nombre, pluriel, taille } from "./format";
import { I } from "./icones";
import { chercherTout, resumeMisesAJour } from "./majs";
import type { BilanVue, DemarrageVue, SanteVue, VitesseVue } from "./types";
import { vitessePourBilan } from "./vitesse";

let bilan: BilanVue | null = null;
let sante: SanteVue[] | null = null;
let vitesse: VitesseVue | null = null;
let vitesseDemandee = false;
let santeErreur = false;

function rendreDisques() {
  const zone = $("#bilan-disques");
  if (!bilan) return;
  zone.innerHTML = bilan.volumes
    .map((v) => {
      const s = sante?.find((x) => x.volume.toUpperCase() === v.volume.toUpperCase());
      const occupe = v.total ? Math.round(((v.total - v.libre) / v.total) * 100) : 0;
      const etat = s
        ? s.alerte
          ? `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">${echapper(s.phrase)}</p><p class="ui-alert__description"><button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-outil="stockage">Ouvrir la page Stockage de Windows</button></p></div>`
          : `<p class="ui-note">${echapper(s.phrase)}</p>`
        : santeErreur
          ? `<p class="ui-note">État non communiqué par Windows.</p>`
          : `<p class="ui-note">État demandé à Windows…</p>`;
      return `<div class="bilan-disque">
        <div class="bilan-disque__tete"><span class="bilan-disque__nom">${echapper(v.volume)}${s?.support ? ` <span class="ui-note">${echapper(s.support)}</span>` : ""}</span><span class="chiffre">${taille(v.libre)} libres sur ${taille(v.total)}</span></div>
        <div class="jauge" role="img" aria-label="${occupe}\u00a0% occupé"><i style="width:${occupe}%"></i></div>
        ${etat}
      </div>`;
    })
    .join("");
}

function rendreVider() {
  if (!bilan) return;
  const morceaux: string[] = [];
  if (bilan.recuperable !== null && bilan.mesure_le !== null) {
    const dont = bilan.se_recree !== null && bilan.se_recree < bilan.recuperable ? `, dont ${taille(bilan.se_recree)} qui se recréent seuls` : "";
    morceaux.push(`<span class="chiffre bilan__chiffre">${taille(bilan.recuperable)}</span> peuvent partir d’après la mesure ${depuis(bilan.mesure_le)}${dont}.`);
  } else {
    morceaux.push("Analyse en cours…");
  }
  if (bilan.corbeille) morceaux.push(`La corbeille contient ${taille(bilan.corbeille)}.`);
  $("#bilan-vider").innerHTML = morceaux.join(" ");
  $("#bilan-total").textContent = bilan.total_retire
    ? `Retiré avec Clean depuis le début\u00a0: ${taille(bilan.total_retire)} (corbeille, compactage et Docker).`
    : "";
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
  const morceaux = [
    r.logiciels !== null ? `${r.logiciels} ${pluriel(r.logiciels, "logiciel à mettre à jour", "logiciels à mettre à jour")}` : null,
    r.pilotes !== null ? `${r.pilotes} ${pluriel(r.pilotes, "pilote proposé", "pilotes proposés")} par Windows Update` : null,
  ].filter(Boolean);
  const phrase = `${morceaux.join(", ")}${r.date ? `, cherchés le ${date(r.date)}` : ""}`;
  // « 4 déc. » finit déjà par un point.
  zone.innerHTML = `${phrase}${phrase.endsWith(".") ? "" : "."} <a href="#maj" class="lien">Voir les mises à jour</a>`;
}

export function rendreDemarrageBilan(v: DemarrageVue) {
  $("#bilan-demarrage").textContent = `${v.actives} ${pluriel(v.actives, "programme se lance", "programmes se lancent")} à l’ouverture de session, dont ${v.desactivables} ${pluriel(v.desactivables, "désactivable", "désactivables")}.`;
}

/** La carte « Vitesse » : le nombre de points à régler, jamais une note. */
export function rendreVitesseBilan(v: VitesseVue) {
  vitesse = v;
  const aRegler = v.constats.filter((c) => c.verdict === "a-regler");
  $("#bilan-vitesse").textContent = aRegler.length
    ? `${aRegler.length} ${pluriel(aRegler.length, "point à régler", "points à régler")}\u00a0: ${aRegler.map((c) => c.nom).join(", ")}.`
    : "Aucun point à régler.";
}

export function rendreProgrammesBilan(n: number) {
  $("#bilan-programmes").textContent = `${nombre(n)} ${pluriel(n, "programme installé", "programmes installés")}.`;
}

/** La partie rapide tout de suite, l'état des disques à côté (quelques secondes). */
export async function chargerBilan() {
  bilan = await api.bilan().catch(() => null);
  rendreDisques();
  rendreVider();
  rendreMisesAJourBilan();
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
      vitesseDemandee = false;
    }
  }
}

export function brancherBilan(allerAVider: () => void) {
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button, a");
    if (!b) return;
    if (b.dataset.action === "voir-a-vider") allerAVider();
    else if (b.dataset.action === "bilan-chercher-maj") {
      const promesse = chercherTout();
      rendreMisesAJourBilan();
      void promesse.then(rendreMisesAJourBilan);
    }
  });
}
