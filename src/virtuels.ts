// Disques virtuels de WSL et Docker (spec 008) : compacter (aucune donnée retirée) et, pour
// Docker, retirer ce qui ne sert plus (définitif). La fenêtre ne donne que `wsl:{GUID}` ou
// `docker` ; préparer n’arrête rien, et rien ne s’arrête sans le clic de validation.
import { api } from "./api";
import { $ } from "./etat";
import { echapper, taille } from "./format";
import { I } from "./icones";
import type { CompactageVue, DockerVue } from "./types";

type Ouvert = { genre: "compacter"; vue: CompactageVue } | { genre: "docker"; vue: DockerVue } | null;

let ouvert: Ouvert = null;
let enCours = false;
let rafraichir: () => Promise<void> = async () => {};

const GENRES_DOCKER: Record<string, string> = {
  Images: "Images inutilisées (seules celles sans nom partent)",
  Containers: "Conteneurs arrêtés",
  "Build Cache": "Cache de construction",
};

function alerte(titre: string, texte: string, type: "attention" | "info" = "attention") {
  return `<div class="ui-alert ui-alert--${type}">${type === "attention" ? I.alerte : I.info}<p class="ui-alert__title">${titre}</p>${texte ? `<p class="ui-alert__description">${texte}</p>` : ""}</div>`;
}

const liste = (titre: string, items: string[]) =>
  items.length
    ? `<section class="virtuel-section"><h3>${titre}</h3><ul>${items.map((t) => `<li>${echapper(t)}</li>`).join("")}</ul></section>`
    : "";

function preparerDialogue(titre: string, texte: string, bouton: string) {
  ouvert = null;
  $("#virtuel-titre").textContent = titre;
  $("#virtuel-corps").innerHTML = `<p class="ui-note">${texte}</p>`;
  $("#virtuel-alertes").innerHTML = "";
  $("#virtuel-progression").hidden = true;
  const valider = $<HTMLButtonElement>("#virtuel-valider");
  valider.disabled = true;
  valider.className = "ui-btn";
  valider.textContent = bouton;
  valider.dataset.mode = "";
  const annuler = $<HTMLButtonElement>("#dlg-virtuel [data-fermer]");
  annuler.hidden = false;
  annuler.textContent = "Annuler";
  const dialogue = $<HTMLDialogElement>("#dlg-virtuel");
  if (!dialogue.open) dialogue.showModal();
}

// ---------------------------------------------------------------------------------------------
// Compacter
// ---------------------------------------------------------------------------------------------

export async function ouvrirCompactage(disque: string) {
  preparerDialogue("Préparation de l’aperçu…", "Clean regarde les programmes ouverts. Rien ne s’arrête.", "Compacter");
  try {
    const vue = await api.preparerCompactage(disque);
    ouvert = { genre: "compacter", vue };
    rendreCompactage(vue);
  } catch (e) {
    $("#virtuel-titre").textContent = "Aperçu impossible";
    $("#virtuel-corps").innerHTML = alerte("Rien n’a été arrêté", echapper(String(e)));
  }
}

function rendreCompactage(a: CompactageVue) {
  $("#virtuel-titre").textContent = `Compacter ${a.disque}\u00a0?`;
  const docker = a.disque === "Docker Desktop";
  const utilise =
    a.utilise !== null
      ? taille(a.utilise)
      : docker
        ? "inconnu tant que Docker Desktop est quitté"
        : "inconnu tant que la distribution est arrêtée";
  const estimation =
    a.utilise !== null ? `environ ${taille(Math.max(0, a.taille - a.utilise))}` : "inconnu avant le compactage";
  $("#virtuel-corps").innerHTML = `
    <p><span class="ui-badge ui-badge--success">Aucune donnée retirée</span> Seul l’espace libre du disque virtuel est rendu à Windows.</p>
    <p class="ui-note mono">${echapper(a.chemin)}</p>
    <dl class="virtuel-chiffres">
      <div><dt>Taille du fichier</dt><dd>${taille(a.taille)}</dd></div>
      <div><dt>Utilisé à l’intérieur</dt><dd>${utilise}</dd></div>
      <div><dt>Récupérable (estimation)</dt><dd>${estimation}</dd></div>
    </dl>
    ${liste("Programmes arrêtés pendant le compactage", a.arrets)}
    ${a.programmes.length ? liste("Programmes Linux en cours, arrêtés avec WSL", a.programmes) : ""}
    <section class="virtuel-section"><h3>Durée probable</h3><p>${echapper(a.duree)}</p></section>`;
  $("#virtuel-alertes").innerHTML = [
    ...a.blocages.map((b) => alerte("Clean ne peut pas compacter maintenant", echapper(b))),
    ...a.avertissements.map((t) => alerte(echapper(t), "", "info")),
  ].join("");
  const valider = $<HTMLButtonElement>("#virtuel-valider");
  valider.textContent = "Arrêter WSL et compacter";
  valider.disabled = a.blocages.length > 0;
  valider.dataset.mode = "compacter";
}

const METHODES: Record<string, string> = {
  creux: "mode creux de WSL, puis fstrim",
  classique: "compactage classique, par l’aide autorisée par Windows",
};

async function compacter(vue: CompactageVue) {
  enCours = true;
  ouvert = null;
  const valider = $<HTMLButtonElement>("#virtuel-valider");
  const annuler = $<HTMLButtonElement>("#dlg-virtuel [data-fermer]");
  valider.disabled = true;
  annuler.disabled = true;
  const zone = $("#virtuel-progression");
  zone.hidden = false;
  const texte = $(".ui-note", zone);
  texte.textContent = "Préparation…";
  try {
    const r = await api.compacter(vue.id, (etape) => {
      texte.textContent = `${etape}…`;
    });
    const rendu = Math.max(0, r.avant - r.apres);
    $("#virtuel-titre").textContent = rendu > 0 ? `${taille(rendu)} rendus à Windows` : "Rien n’a été rendu";
    $("#virtuel-corps").innerHTML = `
      <dl class="virtuel-chiffres">
        <div><dt>Avant</dt><dd>${taille(r.avant)}</dd></div>
        <div><dt>Après (mesuré)</dt><dd>${taille(r.apres)}</dd></div>
      </dl>
      <p>${echapper(r.disque)} compacté par ${METHODES[r.methode] ?? echapper(r.methode)}. Aucune donnée n’a été retirée\u00a0; WSL redémarre au prochain usage.</p>`;
    $("#virtuel-alertes").innerHTML = r.notes.map((n) => alerte(echapper(n), "", "info")).join("");
    valider.textContent = "Fermer";
    valider.dataset.mode = "fermer";
    annuler.hidden = true;
    void rafraichir();
  } catch (e) {
    $("#virtuel-alertes").innerHTML = alerte("Rien n’a été compacté", echapper(String(e)));
    valider.textContent = "Revoir l’aperçu";
    valider.dataset.mode = "revoir-compactage";
  } finally {
    zone.hidden = true;
    valider.disabled = false;
    annuler.disabled = false;
    enCours = false;
    valider.focus();
  }
}

// ---------------------------------------------------------------------------------------------
// Docker : retirer les données inutilisées (définitif)
// ---------------------------------------------------------------------------------------------

export async function ouvrirDocker() {
  preparerDialogue("Préparation de l’aperçu…", "Clean demande à Docker ses données inutilisées. Rien ne part.", "Retirer");
  try {
    const vue = await api.preparerDocker();
    ouvert = { genre: "docker", vue };
    rendreDocker(vue);
  } catch (e) {
    $("#virtuel-titre").textContent = "Aperçu impossible";
    $("#virtuel-corps").innerHTML = alerte("Rien n’a été retiré", echapper(String(e)));
  }
}

function rendreDocker(a: DockerVue) {
  $("#virtuel-titre").textContent = "Retirer les données Docker inutilisées\u00a0?";
  const lignes = a.lignes
    .map(
      (l) =>
        `<tr><td>${echapper(GENRES_DOCKER[l.genre] ?? l.genre)}</td><td class="chiffre">${taille(l.recuperable)}</td></tr>`,
    )
    .join("");
  $("#virtuel-corps").innerHTML = `
    <p><span class="ui-badge ui-badge--destructive">Définitif</span> Sans corbeille&nbsp;: rien ne se récupère. Docker retélécharge une image au besoin.</p>
    ${
      lignes
        ? `<div class="defile-tableau"><table class="tableau"><thead><tr><th scope="col">D’après docker system df</th><th scope="col">Au plus</th></tr></thead><tbody>${lignes}</tbody></table></div>`
        : ""
    }
    <p>Les volumes, qui contiennent des données, n’en font jamais partie.</p>
    <section class="virtuel-section virtuel-commandes"><h3>Commandes lancées</h3>${a.commandes.map((c) => `<code>${echapper(c)}</code>`).join("")}</section>`;
  $("#virtuel-alertes").innerHTML = [
    ...a.blocages.map((b) => alerte("Rien à faire maintenant", echapper(b))),
    alerte("La place reste d’abord dans le disque virtuel de Docker", "Elle revient à Windows après un compactage.", "info"),
  ].join("");
  const valider = $<HTMLButtonElement>("#virtuel-valider");
  valider.className = "ui-btn ui-btn--destructive";
  valider.textContent = a.recuperable ? `Retirer définitivement (au plus ${taille(a.recuperable)})` : "Retirer définitivement";
  valider.disabled = a.blocages.length > 0;
  valider.dataset.mode = "docker";
}

async function nettoyer(vue: DockerVue) {
  enCours = true;
  ouvert = null;
  const valider = $<HTMLButtonElement>("#virtuel-valider");
  const annuler = $<HTMLButtonElement>("#dlg-virtuel [data-fermer]");
  valider.disabled = true;
  annuler.disabled = true;
  const zone = $("#virtuel-progression");
  zone.hidden = false;
  $(".ui-note", zone).textContent = "Docker retire les données inutilisées…";
  try {
    const r = await api.nettoyerDocker(vue.id);
    $("#virtuel-titre").textContent = `${taille(r.recupere)} retirés par Docker`;
    $("#virtuel-corps").innerHTML = `<p>${echapper(r.note)}</p>
      <p><button type="button" class="ui-btn ui-btn--outline" data-compacter="docker">Compacter Docker Desktop…</button></p>`;
    $("#virtuel-alertes").innerHTML = "";
    valider.className = "ui-btn";
    valider.textContent = "Fermer";
    valider.dataset.mode = "fermer";
    annuler.hidden = true;
    void rafraichir();
  } catch (e) {
    $("#virtuel-alertes").innerHTML = alerte("Rien n’a été retiré", echapper(String(e)));
    valider.className = "ui-btn";
    valider.textContent = "Revoir l’aperçu";
    valider.dataset.mode = "revoir-docker";
  } finally {
    zone.hidden = true;
    valider.disabled = false;
    annuler.disabled = false;
    enCours = false;
    valider.focus();
  }
}

// ---------------------------------------------------------------------------------------------
// Interactions
// ---------------------------------------------------------------------------------------------

/** Dernier disque ouvert, pour « Revoir l’aperçu ». */
let dernier = "";

export function brancherVirtuels(apres: () => Promise<void>) {
  rafraichir = apres;
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button");
    if (!b || enCours) return;
    if (b.dataset.compacter) {
      dernier = b.dataset.compacter;
      void ouvrirCompactage(dernier);
    } else if (b.dataset.docker !== undefined) {
      void ouvrirDocker();
    }
  });
  $("#virtuel-valider").addEventListener("click", (e) => {
    const mode = (e.currentTarget as HTMLElement).dataset.mode;
    const actuel = ouvert;
    if (mode === "fermer") $<HTMLDialogElement>("#dlg-virtuel").close();
    else if (mode === "revoir-compactage") void ouvrirCompactage(dernier);
    else if (mode === "revoir-docker") void ouvrirDocker();
    else if (mode === "compacter" && actuel?.genre === "compacter") void compacter(actuel.vue);
    else if (mode === "docker" && actuel?.genre === "docker") void nettoyer(actuel.vue);
  });
  const dialogue = $<HTMLDialogElement>("#dlg-virtuel");
  // Pendant l’opération, la fenêtre ne se ferme pas (Échap compris).
  dialogue.addEventListener("cancel", (e) => {
    if (enCours) e.preventDefault();
  });
  dialogue.addEventListener("close", () => {
    ouvert = null;
  });
}
