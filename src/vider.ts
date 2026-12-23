// Écran « Nettoyage » : mesure au fil de l'eau, cases, aperçu exact, mise à la corbeille.
import { compterNav } from "./nav-comptes";
import { api } from "./api";
import {
  $,
  $$,
  choisissables,
  choixPourLeCoeur,
  cleDe,
  cocher,
  apresNettoyage,
  appliquerSelection,
  cocherRegle,
  cochesDe,
  etat,
  FAMILLES,
  NIVEAUX,
  nettoyerCoches,
  projetEnCours,
  regle,
  reglerCocherRecree,
  reglerMasquerVides,
  reprendreOuverture,
  sauverSelection,
  selectionChangee,
  tailleCochee,
  tailleDe,
} from "./etat";
import { accord, age, date, duree, echapper, nombre, pluriel, taille } from "./format";
import { barre, frise, jauge, legende, TONS } from "./graphiques";
import { I } from "./icones";
import { apercuDans, sansSaut, signalerApercu } from "./apercu-ecran";
import { brancherBarre, rendreBarre } from "./selection";
import { Chrono, demarrer, etapesDe, type Fin } from "./activite";
import { avancer, commencer, finir, noter } from "./analyses";
import { erreurNettoyage, expliquerRefus, regrouperRefus, relancable, resumeGroupe, sousEnsemble } from "./activite-calcul";
import type { ApercuVue, AvanceeApercu, EcarteVue, EmplacementMesure, Fermeture, LigneMesure, RapportVue, RegleVue } from "./types";

// ---------------------------------------------------------------------------------------------
// Mesure
// ---------------------------------------------------------------------------------------------

export async function chargerDerniereMesure(): Promise<void> {
  const mesure = await api.derniereMesure().catch(() => null);
  if (!mesure) return;
  etat.lignes = new Map(mesure.lignes.map((l) => [l.id, l]));
  etat.horodatage = mesure.horodatage;
  etat.dureeMs = mesure.duree_ms;
  noter("nettoyage", mesure.horodatage);
  appliquerSelection();
}

export async function mesurer(): Promise<void> {
  if (etat.mesureEnCours) return;
  etat.mesureEnCours = true;
  etat.erreurMesure = null;
  delete $("#statut-vider").dataset.message;
  etat.enAttente = new Set(etat.regles.map((r) => r.id));
  rendreVider();
  const n = etat.regles.length;
  $("#chrono-vider").hidden = false;
  const chrono = new Chrono(() => document.querySelector<HTMLElement>("#chrono-vider"));
  commencer("nettoyage");
  let abouti = false;
  try {
    const mesure = await api.mesurer((ligne: LigneMesure) => {
      etat.lignes.set(ligne.id, ligne);
      etat.enAttente.delete(ligne.id);
      chrono.maj(n - etat.enAttente.size, n);
      avancer("nettoyage", n - etat.enAttente.size, n);
      appliquerSelection();
      rendreVider();
    });
    etat.lignes = new Map(mesure.lignes.map((l) => [l.id, l]));
    etat.horodatage = mesure.horodatage;
    etat.dureeMs = mesure.duree_ms;
    nettoyerCoches();
    appliquerSelection();
    abouti = true;
  } catch (e) {
    etat.erreurMesure = String(e);
  } finally {
    finir("nettoyage", abouti, etat.horodatage ?? undefined);
    chrono.arreter();
    $("#chrono-vider").hidden = true;
    etat.mesureEnCours = false;
    etat.enAttente.clear();
    rendreVider();
  }
}

// ---------------------------------------------------------------------------------------------
// Affichage
// ---------------------------------------------------------------------------------------------

/** Une ligne mesurée à 0 octet (dont « Absent de ce PC ») : cachée par l'interrupteur (spec 026). */
const vide = (id: string) => etat.lignes.has(id) && tailleDe(id) === 0;
const presentes = () => etat.regles.filter((r) => etat.lignes.has(r.id) || etat.enAttente.has(r.id));
const visibles = () => presentes().filter((r) => !(etat.masquerVides && vide(r.id)));
const sansDonnees = () => etat.lignes.size === 0;

function rendreNote() {
  const n = etat.regles.length;
  const volume = etat.espace?.volume.replace(/\\$/, "") ?? "C:";
  let quand: string;
  if (etat.mesureEnCours) {
    const faites = n - etat.enAttente.size;
    quand = `analyse en cours, ${faites} sur ${n}`;
  } else if (etat.horodatage && etat.dureeMs !== null) {
    quand = `analysés en ${duree(etat.dureeMs)}`;
  } else {
    quand = "";
  }
  $("#note-vider").textContent = `Disque ${volume}, ${n} emplacements connus${quand ? `, ${quand}` : ""}.`;
  const bouton = $<HTMLButtonElement>('[data-action="relancer"]');
  bouton.disabled = etat.mesureEnCours;
  const statut = $("#statut-vider");
  if (etat.erreurMesure && !statut.dataset.message) {
    statut.innerHTML = `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">La mesure a échoué</p><p class="ui-alert__description">${echapper(etat.erreurMesure)}</p></div>`;
  } else if (!etat.erreurMesure && !statut.dataset.message) {
    statut.innerHTML = "";
  }
}

function rendreDisque() {
  const espace = etat.espace;
  $("#titre-disque").textContent = `Disque ${espace?.volume.replace(/\\$/, "") ?? ""}`.trim();
  if (!espace) {
    $("#disque-libre").textContent = "";
    $("#disque-barre").innerHTML = "";
    $("#disque-legende").innerHTML = "";
    return;
  }
  const utilise = espace.total - espace.libre;
  const parFamille = FAMILLES.map((f) => ({
    ...f,
    t: etat.regles.filter((r) => r.famille === f.id).reduce((s, r) => s + tailleDe(r.id), 0),
  })).filter((f) => f.t > 0);
  const connu = parFamille.reduce((s, f) => s + f.t, 0);
  const segments = [
    ...parFamille.map((f) => ({ nom: f.nom, t: f.t, c: `var(--f-${f.id})` })),
    { nom: "Autres fichiers", t: Math.max(0, utilise - connu), c: "var(--f-autres)" },
  ];
  $("#disque-libre").innerHTML = `<span class="chiffre">${taille(espace.libre)}</span>libres sur ${taille(espace.total)}`;
  const barre = $("#disque-barre");
  barre.innerHTML = segments
    .map((s) => `<span style="width:${(s.t / espace.total) * 100}%;background:${s.c}"></span>`)
    .join("");
  barre.setAttribute(
    "aria-label",
    `${taille(utilise)} utilisés sur ${taille(espace.total)}, dont ${segments.map((s) => `${s.nom} ${taille(s.t)}`).join(", ")}`,
  );
  $("#disque-legende").innerHTML =
    segments
      .map(
        (s) =>
          `<li><span class="pastille" style="--c:${s.c}"></span>${s.nom} <span class="chiffre">${taille(s.t)}</span></li>`,
      )
      .join("") +
    `<li><span class="pastille" style="--c:var(--muted);outline:1px solid var(--border)"></span>Libre <span class="chiffre">${taille(espace.libre)}</span></li>`;
}

/**
 * La place qu'une règle propose de libérer, comptée comme au Bilan : sans ses emplacements en
 * information ni ses disques virtuels, qui se compactent sans passer par la corbeille (spec 022).
 */
function tailleProposee(id: string): number {
  const r = regle(id);
  if (!r || r.compacter) return 0;
  if (r.niveau === "information") return tailleDe(id);
  return (etat.lignes.get(id)?.emplacements ?? []).filter((e) => !e.information && !e.virtuel).reduce((s, e) => s + e.taille, 0);
}

function rendreNiveaux() {
  const niveaux = Object.entries(NIVEAUX) as [keyof typeof NIVEAUX, (typeof NIVEAUX)[keyof typeof NIVEAUX]][];
  const tailles = niveaux.map(([id]) => etat.regles.filter((r) => r.niveau === id).reduce((s, r) => s + tailleProposee(r.id), 0));
  const tout = tailles.reduce((s, t) => s + t, 0);
  // L'explication du niveau passe dans l'info-bulle (et reste dans l'aide des badges) ; la barre dit sa part.
  $("#niveaux").innerHTML = niveaux
    .map(([id, n], i) => {
      const t = tailles[i] ?? 0;
      return `<button type="button" class="niveau" data-niveau="${id}" aria-pressed="${etat.niveau === id}" title="${echapper(n.texte)}">
      <span class="niveau__titre"><i style="--c:${n.c}"></i>${n.nom}</span>
      <span class="chiffre">${sansDonnees() ? "…" : taille(t)}</span>${barre(tout ? t / tout : 0, n.c)}</button>`;
    })
    .join("");
  // Les disques virtuels, à part : ils se compactent par leur bouton, hors corbeille.
  const virtuels = etat.regles.filter((r) => r.compacter).reduce((s, r) => s + tailleDe(r.id), 0);
  const note = $("#niveaux-virtuels");
  note.hidden = sansDonnees() || !virtuels;
  note.textContent = virtuels ? `En plus\u00a0: ${taille(virtuels)} de disques virtuels, à compacter par leur bouton (hors corbeille).` : "";
  const vert = etat.regles.filter((r) => r.niveau === "se-recree").reduce((s, r) => s + tailleProposee(r.id), 0);
  // Le compteur de la navigation (spec 040) : les emplacements qui proposent de la place.
  const proposes = etat.regles.filter((r) => r.niveau !== "information" && tailleProposee(r.id) > 0).length;
  compterNav(
    "vider",
    sansDonnees() ? null : proposes,
    `${proposes} ${pluriel(proposes, "élément à nettoyer", "éléments à nettoyer")}, dont ${taille(vert)} qui se recréent seuls`,
  );
}

function rendreFiltres() {
  const presentes = FAMILLES.filter((f) => etat.regles.some((r) => r.famille === f.id));
  const onglets = [{ id: "tout", court: "Tout" }, ...presentes];
  $("#filtre-familles").innerHTML = onglets
    .map(
      (f) =>
        `<button type="button" role="tab" class="ui-tabs__trigger" data-famille="${f.id}" aria-selected="${etat.famille === f.id}">${f.court}</button>`,
    )
    .join("");
}

/** Les emplacements d'une même appli (Cache, Code Cache, GPUCache…) forment une seule ligne. */
function grouper(liste: EmplacementMesure[]): EmplacementMesure[][] {
  const groupes = new Map<string, EmplacementMesure[]>();
  for (const e of liste) {
    const nom =
      e.libelle && !e.lien && !e.projet_modifie && !e.virtuel ? `n:${e.libelle}${e.information ? ":i" : ""}` : `c:${e.cle}`;
    groupes.set(nom, [...(groupes.get(nom) ?? []), e]);
  }
  return [...groupes.values()].sort((a, b) => somme(b) - somme(a));
}

const somme = (g: EmplacementMesure[]) => g.reduce((s, e) => s + e.taille, 0);
const dernier = (chemin: string) => chemin.split("\\").pop() ?? chemin;
const parent = (chemin: string) => chemin.slice(0, Math.max(0, chemin.lastIndexOf("\\")));

function emplacementHTML(r: RegleVue, groupe: EmplacementMesure[]): string {
  const e = groupe[0] as EmplacementMesure;
  const plusieurs = groupe.length > 1;
  const nom = e.libelle ?? e.chemin;
  const peut = r.niveau !== "information" && !e.information;
  const cles = groupe.filter((x) => x.taille > 0).map((x) => cleDe(r.id, x));
  const cochees = cles.filter((c) => etat.coches.has(c)).length;
  const v = e.virtuel ?? null;
  const caseHTML = r.compacter
    ? `<span class="ligne__case ligne__case--info" title="Se compacte, ne passe pas par la corbeille">${I.info}</span>`
    : peut
    ? `<label class="ligne__case"><input type="checkbox" class="case" data-cles="${echapper(cles.join(" "))}" ${cles.length && cochees === cles.length ? "checked" : ""} ${cochees > 0 && cochees < cles.length ? "data-partiel" : ""} ${cles.length === 0 ? "disabled" : ""} aria-label="Cocher ${echapper(nom)}"></label>`
    : `<span class="ligne__case ligne__case--info" title="Information seulement">${I.info}</span>`;
  const meta = [
    plusieurs
      ? `<span class="mono">${echapper(parent(e.chemin))}</span><span>${groupe.map((x) => echapper(dernier(x.chemin))).join(", ")}</span>`
      : e.libelle
        ? `<span class="mono">${echapper(e.chemin)}</span>`
        : "",
    e.projet_modifie ? `<span>Projet modifié le ${date(e.projet_modifie)}</span>` : "",
    e.dormant ? `<span class="ui-badge ui-badge--warning">Projet dormant, coché d’office</span>` : "",
    peut && projetEnCours(r.id, e)
      ? `<span class="ui-badge ui-badge--outline" title="Jamais coché d’office ni par « Tout cocher »">${e.projet_modifie ? "Projet en cours" : "Sert à vos projets en cours"}</span>`
      : "",
    e.date ? `<span>Dernière partie le ${date(e.date)}</span>` : "",
    e.utilise_le ? `<span>Dernière utilisation le ${date(e.utilise_le)}</span>` : "",
    e.utilise_le && Date.now() / 1000 - e.utilise_le > 90 * 86400
      ? `<span class="ui-badge ui-badge--warning">Inutilisée depuis plus de 90\u00a0jours</span>`
      : "",
    e.information && r.niveau !== "information" ? "<span>Gardé\u00a0: partagé ou en usage</span>" : "",
    v
      ? `<span>Utilisé à l’intérieur\u00a0: ${
          v.utilise !== null
            ? taille(v.utilise)
            : v.id === "docker"
              ? "inconnu tant que Docker Desktop est quitté"
              : "inconnu tant que la distribution est arrêtée"
        }</span>`
      : "",
    v && v.utilise !== null && e.taille > v.utilise
      ? `<span class="ui-badge ui-badge--warning">Environ ${taille(e.taille - v.utilise)} récupérables (estimation)</span>`
      : "",
  ].join("");
  const virtuel = v
    ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-compacter="${echapper(v.id)}" aria-label="Compacter ${echapper(nom)}">Compacter…</button>${
        v.id === "docker"
          ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-docker aria-label="Retirer les données Docker inutilisées">Retirer les données inutilisées…</button>`
          : ""
      }`
    : "";
  const lien =
    e.lien && r.lien_texte
      ? `<button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-lien="${r.id}" data-lien-cle="${echapper(e.cle)}" aria-label="${echapper(r.lien_texte)} : ${echapper(nom)}">${echapper(r.lien_texte)}</button>`
      : "";
  const dossier = `<button type="button" class="ui-btn ui-btn--ghost ui-btn--icon" data-emplacement="${r.id}" data-emplacement-cle="${echapper(e.cle)}" aria-label="Ouvrir le dossier de ${echapper(nom)}" title="Ouvrir le dossier\u00a0: ${echapper(e.chemin)}">${I.dossier}</button>`;
  const commandes = e.commandes?.length
    ? `<details class="enfant__commandes"><summary>Commandes pour la retirer vous-même</summary><p class="ui-note">À lancer dans PowerShell. Définitif\u00a0: tout ce qui n’est pas exporté est perdu. Clean ne les lance jamais.</p><pre id="cmd-${echapper(e.cle)}">${echapper(e.commandes.join("\n"))}</pre><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-copier="cmd-${echapper(e.cle)}">Copier les commandes</button></details>`
    : "";
  return `<li class="enfant">
    ${caseHTML}
    <div class="enfant__corps"><span class="enfant__nom">${echapper(nom)}</span>${meta ? `<span class="enfant__meta">${meta}</span>` : ""}${commandes}</div>
    <div class="enfant__droite"><span class="enfant__chiffre"><span class="chiffre">${taille(somme(groupe))}</span>${dossier}</span>${lien}${virtuel}</div>
  </li>`;
}

/** Une case de groupe (règle, catégorie) : ce que le prochain clic fait. Elle décoche quand tout ce
 * qui se coche en groupe l'est déjà ; elle est inerte s'il n'y a que des projets en cours (spec 042). */
const attributsGroupe = (n: number, groupe: number, nGroupe: number) =>
  `${n > 0 && nGroupe === groupe ? "data-decocher" : ""} ${groupe === 0 && n === 0 ? "disabled" : ""}`;

/** Les projets en cours d'une règle : à cocher un par un. */
function mentionEnCours(n: number, outil: boolean): string {
  if (!n) return "";
  if (outil) return "<span>Sert à vos projets en cours\u00a0: à cocher un par un</span>";
  return `<span>${n} ${pluriel(n, "projet en cours, à cocher un par un", "projets en cours, à cocher un par un")}</span>`;
}

/** La plus grosse taille affichée : chaque ligne s'y compare (barre fine à la couleur de sa famille). */
let plusGros = 0;

function ligneHTML(r: RegleVue): string {
  const mesure = etat.lignes.get(r.id);
  const attente = etat.enAttente.has(r.id);
  const info = r.niveau === "information";
  const n = NIVEAUX[r.niveau];
  const { n: cochees, sur, groupe, nGroupe } = cochesDe(r.id);
  const caseHTML = info
    ? `<span class="ligne__case ligne__case--info" title="Information seulement">${I.info}</span>`
    : r.compacter
    ? `<span class="ligne__case ligne__case--info" title="Se compacte, ne passe pas par la corbeille">${I.info}</span>`
    : `<label class="ligne__case"><input type="checkbox" class="case" data-regle="${r.id}" ${cochees > 0 && cochees === sur ? "checked" : ""} ${cochees > 0 && cochees < sur ? "data-partiel" : ""} ${attributsGroupe(cochees, groupe, nGroupe)} aria-label="Cocher ${echapper(r.nom)}"></label>`;
  const emplacements = mesure?.emplacements ?? [];
  const ouvert = etat.ouverts.has(r.id);
  const vieux = mesure?.modifie ? age(mesure.modifie) : null;
  const dormants = emplacements.filter((e) => e.dormant).length;
  const meta = [
    mesure ? `<span>${nombre(mesure.fichiers)} ${pluriel(mesure.fichiers, "fichier", "fichiers")}</span>` : "",
    mesure?.modifie ? `<span>Modifié le ${date(mesure.modifie)}</span>` : "",
    vieux ? `<span class="ancien">${vieux}</span>` : "",
    dormants
      ? `<span class="ancien">${dormants} ${pluriel(dormants, "projet dormant, coché d’office", "projets dormants, cochés d’office")}</span>`
      : "",
    info ? "" : mentionEnCours(sur - groupe, !!r.sert_aux_projets),
    cochees > 0 && cochees < sur ? `<span>${cochees} sur ${sur} cochés</span>` : "",
    mesure && emplacements.length === 0 ? "<span>Absent de ce PC</span>" : "",
    r.compacter && emplacements.length ? "<span>Se compacte\u00a0: aucune donnée retirée</span>" : "",
  ].join("");
  const groupes = grouper(etat.masquerVides ? emplacements.filter((e) => e.taille > 0) : emplacements);
  const deplier = groupes.length
    ? `<button type="button" class="deplier" data-deplier="${r.id}" aria-expanded="${ouvert}">${I.chevron}${groupes.length} ${pluriel(groupes.length, "emplacement", "emplacements")}</button>`
    : "";
  const liste =
    ouvert && groupes.length
      ? `<ul class="enfants" aria-label="${echapper(r.nom)} : emplacements">${groupes.map((g) => emplacementHTML(r, g)).join("")}</ul>`
      : "";
  const tailleTexte = mesure ? taille(mesure.taille) : "…";
  return `<li class="ligne" data-attente="${attente}" data-id="${r.id}">
    ${caseHTML}
    <div class="ligne__corps">
      <div class="ligne__titre"><span class="ligne__nom">${echapper(r.nom)}</span><span class="ui-badge ui-badge--${n.badge}">${n.nom}</span></div>
      ${r.explication ? `<p class="ligne__explication">${echapper(r.explication)}</p>` : ""}
      <p class="ligne__desc">${echapper(r.consequence)}</p>
      <p class="ligne__meta">${meta}</p>
      ${deplier}
    </div>
    <div class="ligne__droite"><span class="chiffre ligne__taille" ${attente ? 'aria-label="En cours de mesure"' : ""}>${tailleTexte}</span>${mesure && mesure.taille > 0 && plusGros ? barre(tailleDe(r.id) / plusGros, `var(--f-${r.famille})`) : ""}</div>
    ${liste}
  </li>`;
}

function rendreFamilles() {
  const familles = FAMILLES.filter((f) => etat.famille === "tout" || etat.famille === f.id);
  plusGros = Math.max(
    0,
    ...visibles()
      .filter((r) => familles.some((f) => f.id === r.famille) && (!etat.niveau || r.niveau === etat.niveau))
      .map((r) => tailleDe(r.id)),
  );
  const html = familles
    .map((f) => {
      const regles = visibles()
        .filter((r) => r.famille === f.id && (!etat.niveau || r.niveau === etat.niveau))
        .sort((a, b) => tailleDe(b.id) - tailleDe(a.id));
      if (!regles.length) return "";
      const total = regles.reduce((s, r) => s + tailleDe(r.id), 0);
      // Une case par catégorie (spec 040) : coche ou décoche toutes ses lignes affichées.
      const comptes = regles.map((r) => cochesDe(r.id));
      const sur = comptes.reduce((s, c) => s + c.sur, 0);
      const n = comptes.reduce((s, c) => s + c.n, 0);
      const groupe = comptes.reduce((s, c) => s + c.groupe, 0);
      const nGroupe = comptes.reduce((s, c) => s + c.nGroupe, 0);
      const caseFamille = sur
        ? `<label class="ligne__case famille__case"><input type="checkbox" class="case" data-famille-case="${f.id}" ${n === sur ? "checked" : ""} ${n > 0 && n < sur ? "data-partiel" : ""} ${attributsGroupe(n, groupe, nGroupe)} aria-label="Cocher toute la catégorie ${echapper(f.nom)}"></label>`
        : `<span class="ligne__case famille__case" aria-hidden="true"></span>`;
      return `<section class="famille" aria-labelledby="fam-${f.id}">
      <div class="famille__tete">${caseFamille}<span class="famille__icone" style="--c:var(--f-${f.id})">${I[f.id]}</span><h2 id="fam-${f.id}">${f.nom}</h2>${n ? `<span class="famille__coches">${n} sur ${sur} cochés</span>` : ""}<span class="chiffre famille__total">${taille(total)}</span></div>
      <ul class="liste ui-card">${regles.map(ligneHTML).join("")}</ul></section>`;
    })
    .join("");
  const zone = $("#familles");
  // Garder le focus sur la case ou le bouton qu'on vient d'utiliser.
  const actif = document.activeElement as HTMLElement | null;
  const cle = actif?.dataset.familleCase
    ? `[data-famille-case="${actif.dataset.familleCase}"]`
    : actif?.dataset.regle
    ? `[data-regle="${actif.dataset.regle}"]`
    : actif?.dataset.cles
      ? `[data-cles="${CSS.escape(actif.dataset.cles)}"]`
      : actif?.dataset.deplier
        ? `[data-deplier="${actif.dataset.deplier}"]`
        : null;
  const caches = etat.masquerVides
    ? presentes().filter((r) => vide(r.id) && familles.some((f) => f.id === r.famille) && (!etat.niveau || r.niveau === etat.niveau)).length
    : 0;
  const note = caches
    ? `<p class="ui-note familles__caches">${caches} ${pluriel(caches, "élément vide masqué", "éléments vides masqués")} (0\u00a0octet).</p>`
    : "";
  zone.innerHTML =
    (html ? html + note : "") ||
    (sansDonnees()
      ? `<div class="vide">${I.info}<span>Analyse en cours\u00a0: les emplacements apparaissent dès qu’ils sont mesurés.</span></div>`
      : `<p class="ui-note">Rien dans cette catégorie.</p>${note}`);
  for (const c of $$<HTMLInputElement>("input[data-partiel]", zone)) c.indeterminate = true;
  if (cle && zone.contains(actif) === false) $<HTMLElement>(cle, zone)?.focus();
}

const ICONE_BALAI = `<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="m16 22-1-4"/><path d="M19 13.99a1 1 0 0 0 1-1V12a2 2 0 0 0-2-2h-3a1 1 0 0 1-1-1V4a2 2 0 0 0-4 0v5a1 1 0 0 1-1 1H6a2 2 0 0 0-2 2v.99a1 1 0 0 0 1 1"/><path d="M5 14h14l1.973 6.767A1 1 0 0 1 20 22H4a1 1 0 0 1-.973-1.233z"/><path d="m8 22 1-4"/></svg>`;

export function rendreAction() {
  accorderApercu();
  const barre = $("#barre-action");
  // Pendant l'aperçu, son pied fixe (modifier, mettre à la corbeille) prend la place de la barre.
  barre.hidden = etat.regles.length === 0 || apercuDans("vider");
  if (barre.hidden) return;
  const total = tailleCochee();
  const n = etat.coches.size;
  // Un emplacement coché d'office (projet dormant) : la barre le dit (spec 022).
  const doffice = etat.regles.reduce(
    (s, r) => s + choisissables(r.id).filter((e) => e.dormant && etat.coches.has(cleDe(r.id, e))).length,
    0,
  );
  rendreBarre(barre, {
    compte: n
      ? `${taille(total)} cochés dans ${n} ${pluriel(n, "emplacement", "emplacements")}${doffice ? `, dont ${doffice} ${pluriel(doffice, "projet dormant coché d’office", "projets dormants cochés d’office")}` : ""}`
      : "Rien de coché. Vos cases sont retenues pour la prochaine fois.",
    principal: "Lancer le nettoyage",
    icone: ICONE_BALAI,
    principalInactif: n === 0,
    reinitialisable: selectionChangee(),
    portee: "Agit sur les emplacements affichés (famille, niveau et interrupteurs en cours). Les projets en cours se cochent un par un.",
  });
}

/** Les règles affichées par les filtres en cours. */
const affichees = () =>
  visibles().filter((r) => (etat.famille === "tout" || r.famille === etat.famille) && (!etat.niveau || r.niveau === etat.niveau));

/** « Préparer le nettoyage » du Bilan : la sélection retenue, sinon les « Se recrée seul ». */
export function preparerDepuisBilan() {
  if (etat.coches.size === 0) {
    for (const r of etat.regles) if (r.niveau === "se-recree") cocherRegle(r.id, true);
    sauverSelection();
  }
  rendreFamilles();
  rendreAction();
}

export function rendreVider() {
  const interrupteur = $<HTMLInputElement>("#masquer-vides");
  if (interrupteur) interrupteur.checked = etat.masquerVides;
  const recree = $<HTMLInputElement>("#cocher-recree");
  if (recree) recree.checked = etat.cocherRecree;
  rendreNote();
  rendreDisque();
  rendreNiveaux();
  rendreFiltres();
  rendreFamilles();
  rendreAction();
}

/** Depuis « Espace disque » : montre la ligne d'une règle, dépliée, et y place le focus. */
export function montrerRegle(id: string) {
  etat.famille = "tout";
  etat.niveau = null;
  etat.ouverts.add(id);
  rendreVider();
  const ligne = $<HTMLElement>(`.ligne[data-id="${CSS.escape(id)}"]`);
  if (!ligne) return;
  ligne.scrollIntoView({ block: "center" });
  ligne.classList.add("ligne--montree");
  setTimeout(() => ligne.classList.remove("ligne--montree"), 2000);
  $<HTMLElement>("[data-deplier], .case", ligne)?.focus({ preventScroll: true });
}

// ---------------------------------------------------------------------------------------------
// Aperçu puis corbeille
// ---------------------------------------------------------------------------------------------

let apercu: ApercuVue | null = null;
let enAction = false;
/** Le bouton qui a ouvert l'aperçu : le focus y revient à la fermeture. */
let declencheur: HTMLElement | null = null;
/** Le numéro de l'aperçu affiché : une réponse du cœur arrivée après sa fermeture est ignorée. */
let numero = 0;
/** Les cases cochées quand l'aperçu a été demandé (spec 043). */
let selectionApercu: string | null = null;

/** L'aperçu est un panneau de l'écran où le geste a été lancé (spec 041), jamais une fenêtre
 * modale : il vient s'insérer sous l'en-tête de cet écran et y reste si vous naviguez. */
const panneauOuvert = () => !$("#dlg-apercu").hidden;

function ouvrirPanneau() {
  const p = $("#dlg-apercu");
  const ecran = document.getElementById(`ecran-${etat.ecran}`);
  // Un aperçu resté ouvert dans un autre écran vient ici : il n'y en a qu'un.
  const nouveau = p.hidden || !ecran?.contains(p);
  if (nouveau) declencheur = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const tete = ecran?.querySelector(".ecran__tete");
  if (nouveau && tete && p.previousElementSibling !== tete) tete.after(p);
  p.hidden = false;
  if (nouveau) {
    p.scrollIntoView({ block: "nearest" });
    $("#apercu-titre").focus();
    signalerApercu();
  }
}

export function fermerPanneau() {
  const p = $("#dlg-apercu");
  if (p.hidden) return;
  const avait = p.contains(document.activeElement);
  p.hidden = true;
  apercu = null;
  selectionApercu = null;
  numero++;
  rendreFamilles();
  rendreAction();
  signalerApercu();
  if (avait && declencheur?.isConnected) declencheur.focus({ preventScroll: true });
  else if (avait) document.querySelector<HTMLElement>(`#ecran-${etat.ecran} h1`)?.focus();
}

/** Une case a changé depuis l'aperçu : il se referme, pour ne jamais retirer autre chose que la
 * sélection affichée (spec 043). */
export function accorderApercu() {
  if (panneauOuvert() && source.selection && source.selection() !== selectionApercu) fermerPanneau();
}
let rafraichir: () => Promise<void> = async () => {};

/** Comment préparer : laisser de côté ce que retiennent les programmes ouverts, et la progression. */
export interface OptionsApercu {
  laisser: boolean;
  surAvancee: (a: AvanceeApercu) => void;
  /** Les choix à laisser hors de cette exécution (relance, spec 031) ; les cases ne changent pas. */
  exclure?: string[];
}

/** D’où vient l’aperçu : le catalogue coché, ou les copies cochées des doublons (spec 009). */
export interface Source {
  preparer: (o: OptionsApercu) => Promise<ApercuVue>;
  /** Après une mise à la corbeille réussie ; `garder` : les choix écartés ou exclus (spec 031). */
  apres: (garder: string[]) => void;
  /** Les cases cochées, en un texte comparable ; absent : la liste ne change pas sous l'aperçu. */
  selection?: () => string;
}
const sourceCatalogue: Source = {
  preparer: (o) =>
    api.preparer(
      choixPourLeCoeur().filter((c) => !o.exclure?.includes(c)),
      o.laisser,
      o.surAvancee,
    ),
  apres: apresNettoyage,
  selection: () => [...etat.coches].sort().join("\n"),
};
let source = sourceCatalogue;

function nomCourt(chemin: string) {
  const morceaux = chemin.split("\\");
  return morceaux[morceaux.length - 1] || chemin;
}

function alerte(titre: string, texte: string, type: "attention" | "info" = "attention") {
  return `<div class="ui-alert ui-alert--${type}">${type === "attention" ? I.alerte : I.info}<p class="ui-alert__title">${titre}</p>${texte ? `<p class="ui-alert__description">${texte}</p>` : ""}</div>`;
}

function rendreApercu(a: ApercuVue) {
  $("#apercu-titre").textContent = `Mettre ${taille(a.taille)} à la corbeille\u00a0?`;
  $("#apercu-groupes").innerHTML = a.groupes
    .map((g) => {
      const elements = g.elements
        .slice()
        .sort((x, y) => y.taille - x.taille)
        .map(
          (e) =>
            `<li><span>${echapper(nomCourt(e.chemin))}<small>${nombre(e.fichiers)} ${pluriel(e.fichiers, "fichier", "fichiers")}</small></span><span class="chiffre">${taille(e.taille)}</span></li>`,
        );
      const laisses = g.laisses.map(
        (l) =>
          `<li class="laisse"><span>${echapper(nomCourt(l.chemin))}<small>Laissé en place\u00a0: ${echapper(l.raison)}</small></span><span></span></li>`,
      );
      const deCote = g.refus?.startsWith("laissé de côté");
      const corps = g.refus
        ? `<p class="ui-note">${deCote ? `Laissé de côté\u00a0: ${echapper(g.refus.replace(/^laissé de côté\s*:\s*/, ""))}` : `Refusé\u00a0: ${echapper(g.refus)}`}</p>${expliquerRefus(g.refus) ? `<p class="ui-note">${echapper(expliquerRefus(g.refus) ?? "")}</p>` : ""}`
        : elements.length + laisses.length
          ? `<ul class="dialogue__liste" tabindex="0" aria-label="${echapper(g.nom)} : fichiers sélectionnés">${[...elements, ...laisses].join("")}</ul>`
          : `<p class="ui-note">Rien à mettre à la corbeille ici.</p>`;
      return `<section class="groupe-apercu"><h3><span>${echapper(g.nom)}</span><span class="chiffre">${taille(g.taille)}</span></h3>
        <p class="ui-note mono">${echapper(g.emplacement)}</p>${corps}</section>`;
    })
    .join("");
  // Ce qui bloque l'action vient en tête, avant la liste ; sa raison est redite dans le pied (spec 022).
  const bloque = a.bloquants.length > 0;
  const autres = bloque ? a.blocages.filter((b) => !b.startsWith("Fermez d’abord")) : a.blocages;
  const blocages = [
    ...(bloque ? [carteBloquants(a)] : []),
    ...autres.map((b) => alerte("Clean ne peut pas agir maintenant", echapper(b))),
    ...a.corbeilles.flatMap((c) => (c.alerte ? [alerte("Suppression définitive à prévoir", echapper(c.alerte))] : [])),
    ...(a.agrandir
      ? [
          `<div class="agrandir"><button type="button" class="ui-btn ui-btn--outline" data-agrandir="${a.agrandir}">Agrandir la corbeille à ${a.agrandir}\u00a0Go</button><p class="ui-note">Une corbeille plus grande ne réserve aucune place\u00a0: elle fixe seulement ce qu’elle peut garder. L’aperçu sera refait.</p></div>`,
        ]
      : []),
  ];
  $("#apercu-blocages").innerHTML = blocages.join("") + noteEcartes(a);
  raison(a.blocages[0] ?? null);
  const alertes: string[] = [];
  for (const c of a.blocages.length ? [] : a.corbeilles) {
    const volume = c.volume.replace(/\\$/, "");
    const lot: keyof typeof TONS = c.alerte ? "attention" : "marque";
    alertes.push(
      `<div class="apercu-corbeille"><p class="ui-note">La corbeille de ${echapper(volume)} garde ${taille(c.max)} au plus${c.max_par_defaut ? "\u00a0: une estimation, 5\u00a0% du disque, car Windows n’indique pas sa taille maximale" : ""}.</p>${jauge({
        parts: [
          { part: c.max ? c.occupee / c.max : 0, ton: "doux" },
          { part: c.max ? c.lot / c.max : 0, ton: lot },
        ],
        nom: `Corbeille de ${volume}\u00a0: ${taille(c.occupee)} déjà dedans, ${taille(c.lot)} de ce lot, ${taille(c.max)} au plus`,
      })}${legende([
        { nom: "Déjà dedans", couleur: TONS.doux, texte: taille(c.occupee) },
        { nom: "Ce lot", couleur: TONS[lot], texte: taille(c.lot) },
      ])}</div>`,
    );
  }
  if (a.laisser) {
    $("#apercu-blocages").insertAdjacentHTML(
      "afterbegin",
      alerte(
        "Fichiers des programmes ouverts laissés en place",
        "Les éléments concernés sont marqués «\u00a0Laissé en place\u00a0» ou «\u00a0Laissé de côté\u00a0». Fermez ces programmes plus tard pour les vider aussi.",
        "info",
      ),
    );
  }
  $("#apercu-alertes").innerHTML = alertes.join("");
  const valider = $<HTMLButtonElement>("#apercu-valider");
  valider.innerHTML = `${I.corbeille}Mettre ${taille(a.taille)} à la corbeille`;
  valider.disabled = a.blocages.length > 0;
  valider.dataset.mode = "agir";
}

/** Les éléments cochés écartés à la préparation (spec 031), repliés, avec le geste. */
function noteEcartes(a: ApercuVue): string {
  if (!a.ecartes.length) return "";
  const n = a.ecartes.length;
  const titre = `${nombre(n)} ${pluriel(n, "élément écarté", "éléments écartés")}`;
  return `<div class="ui-alert ui-alert--info ecartes">${I.info}<p class="ui-alert__title">${titre}</p><div class="ui-alert__description"><details><summary>${pluriel(n, "Voir la raison", "Voir les raisons")}</summary><ul>${a.ecartes
    .map((e) => `<li><strong>${echapper(e.nom)}</strong>\u00a0: ${echapper(e.raison)}</li>`)
    .join("")}</ul></details><p class="ui-note">Les autres éléments restent dans l’aperçu, et leurs cases restent cochées.</p><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-action="relancer-depuis-apercu">Relancer l’analyse</button></div></div>`;
}

/** Les programmes ouverts qui bloquent (spec 023) : ce que chacun retient, et les deux issues. */
function carteBloquants(a: ApercuVue) {
  const lignes = a.bloquants.map((b) => {
    const exemplaires = b.exemplaires > 1 ? ` · ${nombre(b.exemplaires)} exemplaires` : "";
    const de = b.regles.length ? ` de ${b.regles.map((r) => echapper(r)).join(", ")}` : "";
    const retient = b.elements
      ? `Utilise ${nombre(b.elements)} ${pluriel(b.elements, "élément", "éléments")} (${taille(b.taille)})${de}`
      : "Doit être fermé avant de vider";
    const etat = b.fermable ? "" : `<span class="ui-badge ui-badge--outline">À fermer vous-même</span>`;
    // Sans fenêtre (spec 028) : souvent resté en arrière-plan après avoir fermé sa fenêtre.
    const fond = b.fermable
      ? ""
      : `<small class="bloquants__fond">Tourne sans fenêtre, en arrière-plan. Un navigateur reste actif tant que son réglage «\u00a0Continuer à exécuter les applications en arrière-plan\u00a0» est allumé (Paramètres, Système), et peut se relancer seul à l’ouverture de session (écran Démarrage). Éteignez ce réglage, quittez-le depuis son icône près de l’horloge ou le Gestionnaire des tâches, puis cliquez sur «\u00a0Vérifier à nouveau\u00a0».</small>`;
    return `<li><span><strong>${echapper(b.nom)}</strong>${exemplaires}<small>${retient}</small>${fond}</span>${etat}</li>`;
  });
  const fermables = a.bloquants.filter((b) => b.fermable).length;
  const boutons = [
    fermables
      ? `<button type="button" class="ui-btn" data-action="fermer-bloquants">Fermer ${fermables > 1 ? "les programmes" : "le programme"}</button>`
      : "",
    `<button type="button" class="ui-btn ui-btn--outline" data-action="reverifier">Vérifier à nouveau</button>`,
    fermables < a.bloquants.length
      ? `<button type="button" class="ui-btn ui-btn--outline" data-action="gestionnaire">Ouvrir le Gestionnaire des tâches</button>`
      : "",
    `<button type="button" class="ui-btn ui-btn--outline" data-action="laisser-de-cote">Laisser ces éléments de côté</button>`,
  ].join("");
  const note = fermables
    ? "Clean demande à chaque programme de se fermer, comme un clic sur sa croix, et ne force jamais\u00a0: enregistrez d’abord votre travail."
    : "";
  return `<div class="ui-alert ui-alert--attention bloquants">${I.alerte}<p class="ui-alert__title">Des programmes ouverts utilisent ces fichiers</p><div class="ui-alert__description"><ul class="bloquants__liste">${lignes.join("")}</ul>${boutons ? `<div class="bloquants__actions">${boutons}</div>` : ""}${note ? `<p class="ui-note">${note}</p>` : ""}</div></div>`;
}

/** Ce qu'a donné « Fermer les programmes », affiché en tête du nouvel aperçu. */
function messageFermeture(r: Fermeture) {
  const morceaux: string[] = [];
  if (r.fermes.length) {
    morceaux.push(alerte(`Fermé à votre demande\u00a0: ${r.fermes.map((n) => echapper(n)).join(", ")}`, "L’aperçu a été refait.", "info"));
  }
  if (r.restes.length) {
    morceaux.push(
      alerte(
        `Toujours ouvert\u00a0: ${r.restes.map((n) => echapper(n)).join(", ")}`,
        "Une question attend peut-être votre réponse dans sa fenêtre (enregistrer\u00a0?). Répondez-y, puis revoyez l’aperçu.",
      ),
    );
  }
  return morceaux.join("");
}

/** « Fermer les programmes » : Clean les prie de se fermer, attend, puis refait l'aperçu. */
async function fermerBloquants(bouton: HTMLElement) {
  if (!apercu || enAction) return;
  const id = apercu.id;
  apercu = null;
  const carte = bouton.closest(".bloquants");
  for (const b of carte ? $$<HTMLButtonElement>("button", carte as HTMLElement) : []) b.disabled = true;
  bouton.textContent = "Fermeture demandée…";
  carte?.querySelector(".ui-alert__description")?.insertAdjacentHTML(
    "beforeend",
    `<div class="progression progression--continue"><i></i></div><p class="ui-note" role="status">Clean attend que les programmes se ferment (8\u00a0secondes au plus).</p>`,
  );
  const n = numero;
  let message: string;
  try {
    message = messageFermeture(await api.fermerBloquants(id));
  } catch (e) {
    message = alerte("Fermeture impossible", echapper(String(e)));
  }
  if (n === numero) await ouvrirApercu(source, false, message);
}

/** « Vérifier à nouveau » (spec 028) : relit les programmes ouverts, sans remesurer. */
async function reverifier(bouton: HTMLButtonElement) {
  if (!apercu || enAction) return;
  const id = apercu.id;
  apercu = null;
  bouton.disabled = true;
  bouton.textContent = "Vérification…";
  const n = numero;
  try {
    const a = await api.reverifier(id);
    if (n !== numero) return;
    apercu = a;
    rendreApercu(a);
    if (a.bloquants.length === 0) $("#apercu-blocages").insertAdjacentHTML("afterbegin", alerte("Plus aucun programme ne bloque", "Vous pouvez mettre à la corbeille.", "info"));
  } catch {
    if (n === numero) await ouvrirApercu(source, false);
  }
}

/** Laisse de côté ce que retiennent les programmes ouverts, sans remesurer (spec 025). */
async function laisserDeCote(bouton: HTMLButtonElement) {
  if (!apercu || enAction) return;
  const id = apercu.id;
  apercu = null;
  bouton.disabled = true;
  bouton.textContent = "Mise à l’écart…";
  const n = numero;
  try {
    const a = await api.laisserDeCote(id);
    if (n !== numero) return;
    apercu = a;
    rendreApercu(a);
  } catch {
    // Aperçu périmé ou inconnu : il est refait, en laissant de côté.
    if (n === numero) await ouvrirApercu(source, true);
  }
}

/** La raison d'un bouton grisé, à côté de lui : la première phrase du blocage. */
function raison(blocage: string | null) {
  const p = $("#apercu-raison");
  p.hidden = !blocage;
  p.textContent = blocage ? `${blocage.split(/\.\s/)[0].replace(/\.$/, "")}.` : "";
}

/** Le parcours d'un nettoyage : seule la dernière étape, le vidage de la corbeille, est définitive. */
const ETAPES = ["Cocher", "Aperçu", "Corbeille", "Vider la corbeille"];

/** La préparation (spec 023) : une barre, un pourcentage qui ne recule jamais, la règle en cours. */
function suivrePreparation() {
  $("#apercu-groupes").innerHTML = `<div class="apercu-preparation">
    <div class="progression" role="progressbar" aria-label="Préparation de l’aperçu" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><i></i></div>
    <p class="apercu-preparation__texte"><strong class="chiffre" data-part>0\u00a0%</strong><span data-detail>Clean mesure exactement les fichiers sélectionnés. Rien ne bouge.</span></p>
    <p class="ui-note chrono" data-chrono></p>
  </div>`;
  let max = 0;
  const chrono = new Chrono(() => document.querySelector<HTMLElement>("#apercu-groupes .apercu-preparation [data-chrono]"));
  return (a: AvanceeApercu) => {
    const zone = $<HTMLElement>("#apercu-groupes .apercu-preparation");
    if (!zone) return;
    chrono.maj(a.fait, a.total || null);
    max = Math.max(max, a.total ? Math.min(100, Math.floor((a.fait / a.total) * 100)) : 0);
    const barre = $<HTMLElement>(".progression", zone);
    barre.setAttribute("aria-valuenow", String(max));
    $<HTMLElement>("i", barre).style.width = `${max}%`;
    $("[data-part]", zone).textContent = `${max}\u00a0%`;
    const fichiers = `${nombre(a.fichiers)} ${pluriel(a.fichiers, "fichier mesuré", "fichiers mesurés")}`;
    $("[data-detail]", zone).textContent = a.nom ? `${a.nom} · ${fichiers}` : fichiers;
  };
}

export async function ouvrirApercu(s: Source = source, laisser = false, message = "") {
  source = s;
  apercu = null;
  selectionApercu = s.selection?.() ?? null;
  const n = ++numero;
  $("#apercu-frise").innerHTML = frise(ETAPES, 1, "Étapes du nettoyage");
  $("#apercu-titre").textContent = "Préparation de l’aperçu…";
  const surAvancee = suivrePreparation();
  $("#apercu-alertes").innerHTML = "";
  $("#apercu-blocages").innerHTML = "";
  raison(null);
  $("#apercu-progression").hidden = true;
  const valider = $<HTMLButtonElement>("#apercu-valider");
  valider.disabled = true;
  valider.textContent = "Mettre à la corbeille";
  ouvrirPanneau();
  try {
    const a = await s.preparer({ laisser, surAvancee: (x) => n === numero && surAvancee(x) });
    if (n !== numero) return;
    apercu = a;
    rendreApercu(a);
    if (message) $("#apercu-blocages").insertAdjacentHTML("afterbegin", message);
  } catch (e) {
    if (n !== numero) return;
    $("#apercu-titre").textContent = "Aperçu impossible";
    $("#apercu-groupes").innerHTML = alerte("Rien n’a été déplacé", echapper(String(e)));
  }
}

/** « Agrandir la corbeille à N Go » depuis l’aperçu bloqué, puis l’aperçu est refait. */
async function agrandir(go: number, bouton: HTMLButtonElement) {
  bouton.disabled = true;
  const n = numero;
  try {
    await api.agrandirCorbeille(go);
    if (n !== numero) return;
    await ouvrirApercu();
    $<HTMLButtonElement>("#apercu-valider").focus();
  } catch (e) {
    bouton.disabled = false;
    $("#apercu-blocages").insertAdjacentHTML("beforeend", alerte("La corbeille n’a pas été agrandie", echapper(String(e))));
  }
}

/** Ce qui s'est passé avant la mise à la corbeille (spec 031) : écartés et relances. */
export interface Contexte {
  ecartes: EcarteVue[];
  relances: string[];
}

function liste(titre: string, lignes: string[], explication = ""): string {
  return `<details><summary><strong>${titre}</strong>\u00a0: ${nombre(lignes.length)}</summary>${explication ? `<p class="ui-note">${explication}</p>` : ""}<ul>${lignes.map((l) => `<li>${l}</li>`).join("")}</ul></details>`;
}

/** Le bilan d'une mise à la corbeille (spec 025) : refus regroupés par raison, à déplier. Quatre
 * groupes (spec 031) : mis à la corbeille, laissés de côté, écartés, refusés ; « Échec » seulement
 * si rien n'est parti. */
export function bilanCorbeille(rapport: RapportVue, contexte: Contexte = { ecartes: [], relances: [] }): Fin {
  const morceaux: string[] = [];
  if (rapport.definitifs.length) {
    morceaux.push(
      alerte(
        "Windows a supprimé sans passer par la corbeille",
        `Clean s’est arrêté aussitôt. Concerné\u00a0: ${rapport.definitifs.map((c) => echapper(c)).join(", ")}.`,
      ),
    );
  }
  for (const r of contexte.relances) morceaux.push(`<p class="ui-note">${echapper(r)}</p>`);
  if (rapport.deplaces) morceaux.push(`<p>Pour les récupérer\u00a0: ouvrez la corbeille de Windows et restaurez-les.</p>`);
  if (rapport.disparus) {
    morceaux.push(
      `<p class="ui-note">${nombre(rapport.disparus)} ${pluriel(rapport.disparus, "élément était déjà supprimé par son programme", "éléments étaient déjà supprimés par leur programme")}\u00a0: rien à faire.</p>`,
    );
  }
  if (rapport.mis_de_cote.length) {
    morceaux.push(
      liste(
        "Laissés de côté",
        rapport.mis_de_cote.map((m) => `${echapper(m.nom)}${m.chemin ? ` <span class="mono">${echapper(m.chemin)}</span>` : ""}\u00a0: ${echapper(m.raison)}`),
        "Fermez le programme concerné ou relancez la recherche, puis videz-les une prochaine fois.",
      ),
    );
  }
  if (contexte.ecartes.length) {
    morceaux.push(
      liste(
        "Écartés à la préparation",
        contexte.ecartes.map((e) => `${echapper(e.nom)}\u00a0: ${echapper(e.raison)}`),
        "Relancez l’analyse du Nettoyage pour les retrouver.",
      ),
    );
  }
  if (rapport.sautes.length) {
    const groupes = regrouperRefus(rapport.sautes)
      .map(
        (g) =>
          `<details><summary><strong>${echapper(g.raison.charAt(0).toUpperCase() + g.raison.slice(1))}</strong>\u00a0: ${resumeGroupe(g)}</summary>${g.explication ? `<p class="ui-note">${echapper(g.explication)}</p>` : ""}<ul>${g.chemins.map((c) => `<li>${echapper(c)}</li>`).join("")}</ul></details>`,
      )
      .join("");
    morceaux.push(`<p><strong>${taille(rapport.saute)} non ${accord(rapport.saute, "retiré", "retirés")}</strong></p>${groupes}`);
  }
  if (rapport.erreurs.length) {
    morceaux.push(
      liste(
        "Refusés par Windows",
        rapport.erreurs.map((e) => {
          const pourquoi = expliquerRefus(e);
          return `${echapper(e)}${pourquoi ? `<br><small class="ui-note">${echapper(pourquoi)}</small>` : ""}`;
        }),
      ),
    );
  }
  const deCote = rapport.mis_de_cote.length + contexte.ecartes.length;
  const resume = [
    `${nombre(rapport.deplaces)} ${pluriel(rapport.deplaces, "élément mis", "éléments mis")} à la corbeille`,
    deCote ? `${nombre(deCote)} ${pluriel(deCote, "laissé", "laissés")} de côté` : "",
    rapport.sautes.length ? `${taille(rapport.saute)} non ${accord(rapport.saute, "retiré", "retirés")}` : "",
    rapport.definitifs.length ? "Windows a supprimé sans corbeille : Clean s’est arrêté" : "",
    rapport.erreurs.length ? `${nombre(rapport.erreurs.length)} ${pluriel(rapport.erreurs.length, "refus", "refus")} de Windows` : "",
  ].filter(Boolean);
  const rien = rapport.deplaces === 0 && (deCote > 0 || rapport.erreurs.length > 0);
  return {
    // Rien ne se libère avant le vidage : le dire, et proposer l'étape suivante (spec 043).
    suite: rapport.deplaces
      ? `<p>La place sera libérée quand vous viderez la corbeille.</p><button type="button" class="ui-btn ui-btn--sm" data-action="vider-corbeille">${I.corbeille}Vider la corbeille</button>`
      : undefined,
    resume: `${resume.join(", ")}.`,
    titre: rien ? "Rien n’a été déplacé" : `${taille(rapport.deplace)} dans la corbeille`,
    ton: rapport.definitifs.length || rien ? "erreur" : "succes",
    corps: morceaux.join(""),
  };
}

/** Met à la corbeille ce que l'aperçu listait. Le dialogue se ferme : la mise à la corbeille se
 * suit dans le panneau des activités, sans bloquer la navigation (spec 025). Un aperçu expiré ou
 * un élément en cause : Clean refait l'aperçu sans lui et repart sans redemander s'il ne fait que
 * retirer, au plus trois fois ; sinon l'aperçu se rouvre (spec 031). */
async function agir() {
  if (!apercu || enAction) return;
  enAction = true;
  const valide = apercu;
  apercu = null;
  const s = source;
  // Les emplacements gardés, dans l'ordre où le cœur les traite.
  const gardes = valide.groupes.filter((g) => g.refus === null);
  const etapes = (courante: number, fini = false) =>
    etapesDe(
      gardes.map((g) => g.nom),
      courante,
      fini,
    ).map((e, i) => ({ ...e, detail: taille(gardes[i].taille) }));
  fermerPanneau();
  const activite = demarrer("corbeille", "Mise à la corbeille");
  activite.avancer({ fait: 0, total: Math.max(1, gardes.length), action: gardes[0]?.nom ?? "", etapes: etapes(0) });
  let courant = valide;
  const exclus: string[] = [];
  const relances: string[] = [];
  const echec = (resume: string) => {
    activite.terminer({
      titre: "Rien n’a été déplacé",
      ton: "erreur",
      resume: [...relances, resume].join(" "),
      actions: `<button type="button" class="ui-btn ui-btn--sm" data-revoir-apercu>Revoir l’aperçu</button>`,
    });
    activite.element.querySelector("[data-revoir-apercu]")?.addEventListener("click", () => {
      activite.fermer();
      void ouvrirApercu(s);
    });
  };
  try {
    for (;;) {
      try {
        const rapport = await api.executer(courant.id, (x) => {
          activite.avancer({ fait: x.fait, total: x.total, action: x.nom, etapes: etapes(x.fait) });
        });
        activite.avancer({ etapes: etapes(gardes.length, true) });
        activite.terminer(bilanCorbeille(rapport, { ecartes: valide.ecartes, relances }));
        s.apres([...exclus, ...valide.ecartes.map((e) => (e.cle ? `${e.regle}/${e.cle}` : e.regle))]);
        break;
      } catch (e) {
        const err = erreurNettoyage(e);
        if (!relancable(err, relances.length)) {
          echec(err.message);
          break;
        }
        const sans = err.cle ? nomDuChoix(err.cle, valide) : null;
        if (err.cle) exclus.push(err.cle);
        activite.avancer({ action: sans ? `Relance sans ${sans}…` : "Aperçu refait…" });
        let nouveau: ApercuVue;
        try {
          nouveau = await s.preparer({ laisser: courant.laisser, surAvancee: () => {}, exclure: exclus });
        } catch (e2) {
          echec(erreurNettoyage(e2).message);
          break;
        }
        if (!sousEnsemble(nouveau, valide)) {
          // Quelque chose de nouveau : l'aperçu se rouvre pour validation.
          activite.terminer({ titre: "Aperçu à revoir", ton: "info", resume: `${err.message} Le nouvel aperçu diffère : validez-le de nouveau.` });
          source = s;
          selectionApercu = s.selection?.() ?? null;
          numero++;
          apercu = nouveau;
          ouvrirPanneau();
          rendreApercu(nouveau);
          $("#apercu-blocages").insertAdjacentHTML("afterbegin", alerte("Aperçu refait", echapper(err.message), "info"));
          break;
        }
        relances.push(sans ? `Relancé sans ${sans} (${err.message.replace(/\.$/, "")}).` : `Aperçu refait sans rien ajouter (${err.message.replace(/\.$/, "")}).`);
        courant = nouveau;
      }
    }
  } finally {
    enAction = false;
    rendreFamilles();
    rendreAction();
    void rafraichir();
  }
}

/** Le nom d'un choix (« regle » ou « regle/cle ») dans l'aperçu validé, sinon la règle. */
function nomDuChoix(choix: string, a: ApercuVue): string {
  const regle = choix.split("/")[0];
  return a.groupes.find((g) => g.regle === regle)?.nom ?? etat.regles.find((r) => r.id === regle)?.nom ?? regle;
}

async function ouvrirEmplacement(regle: string, cle: string) {
  try {
    await api.ouvrirEmplacement(regle, cle);
  } catch (err) {
    const statut = $("#statut-vider");
    statut.dataset.message = "1";
    statut.innerHTML = alerte("Dossier non ouvert", echapper(String(err)));
  }
}

async function ouvrirLien(regle: string, cle: string | null) {
  const statut = $("#statut-vider");
  try {
    await api.ouvrirLien(regle, cle);
  } catch (e) {
    statut.dataset.message = "1";
    statut.innerHTML = alerte("Impossible d’ouvrir l’outil", echapper(String(e)));
  }
}

// ---------------------------------------------------------------------------------------------
// Interactions
// ---------------------------------------------------------------------------------------------

export function brancherVider(apresAction: () => Promise<void>) {
  rafraichir = apresAction;
  document.addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    if (c.id === "cocher-recree") {
      sansSaut(c, () => {
        reglerCocherRecree(c.checked);
        sauverSelection();
        rendreFamilles();
        rendreAction();
      });
      return;
    }
    if (c.id === "masquer-vides") {
      reglerMasquerVides(c.checked);
      rendreFamilles();
      return;
    }
    if (c.dataset.familleCase) {
      for (const r of affichees().filter((x) => x.famille === c.dataset.familleCase)) cocherRegle(r.id, c.dataset.decocher === undefined);
    } else if (c.dataset.regle) cocherRegle(c.dataset.regle, c.dataset.decocher === undefined);
    else if (c.dataset.cles !== undefined) {
      for (const cle of c.dataset.cles.split(" ").filter(Boolean)) cocher(cle, c.checked);
    } else return;
    sansSaut(c, () => {
      sauverSelection();
      rendreFamilles();
      rendreAction();
    });
  });
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>("button");
    if (!b) return;
    if (b.dataset.famille) {
      etat.famille = b.dataset.famille as typeof etat.famille;
      rendreFiltres();
      rendreFamilles();
      $<HTMLElement>(`[data-famille="${etat.famille}"]`)?.focus();
    } else if (b.dataset.niveau) {
      const n = b.dataset.niveau as NonNullable<typeof etat.niveau>;
      etat.niveau = etat.niveau === n ? null : n;
      rendreNiveaux();
      rendreFamilles();
      $<HTMLElement>(`[data-niveau="${n}"]`)?.focus();
    } else if (b.dataset.deplier) {
      const id = b.dataset.deplier;
      if (etat.ouverts.has(id)) etat.ouverts.delete(id);
      else etat.ouverts.add(id);
      rendreFamilles();
      $<HTMLElement>(`[data-deplier="${id}"]`)?.focus();
    } else if (b.dataset.action === "relancer") {
      void mesurer();
    } else if (b.dataset.action === "relancer-depuis-apercu") {
      fermerPanneau();
      void mesurer();
    } else if (b.dataset.action === "gestionnaire") {
      api.ouvrirOutil("gestionnaire-processus").catch((err) => {
        const statut = $("#statut-vider");
        statut.dataset.message = "1";
        statut.innerHTML = alerte("Gestionnaire des tâches non ouvert", echapper(String(err)));
      });
    } else if (b.dataset.emplacement) {
      void ouvrirEmplacement(b.dataset.emplacement, b.dataset.emplacementCle ?? "");
    } else if (b.dataset.lien) {
      void ouvrirLien(b.dataset.lien, b.dataset.lienCle ?? null);
    } else if (b.dataset.agrandir) {
      void agrandir(Number(b.dataset.agrandir), b as HTMLButtonElement);
    } else if (b.dataset.action === "fermer-bloquants") {
      void fermerBloquants(b);
    } else if (b.dataset.action === "laisser-de-cote") {
      void laisserDeCote(b as HTMLButtonElement);
    } else if (b.dataset.action === "reverifier") {
      void reverifier(b as HTMLButtonElement);
    }
  });
  $("#apercu-valider").addEventListener("click", (e) => {
    const mode = (e.currentTarget as HTMLElement).dataset.mode;
    if (mode === "fermer") fermerPanneau();
    else if (mode === "revoir") void ouvrirApercu();
    else void agir();
  });
  // Les emplacements affichés : famille, niveau et interrupteur en cours (spec 026).
  const majSelection = () => {
    sauverSelection();
    rendreFamilles();
    rendreAction();
  };
  brancherBarre($("#barre-action"), {
    toutCocher: () => {
      for (const r of affichees()) cocherRegle(r.id, true);
      majSelection();
    },
    toutDecocher: () => {
      for (const r of affichees()) cocherRegle(r.id, false);
      majSelection();
    },
    reinitialiser: () => {
      reprendreOuverture();
      rendreFamilles();
      rendreAction();
    },
    principal: () => void ouvrirApercu(sourceCatalogue),
  });
  document.addEventListener("apercu-etat", () => rendreAction());
  $("#dlg-apercu").addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !enAction) fermerPanneau();
  });
  $("#dlg-apercu [data-fermer-apercu]").addEventListener("click", () => fermerPanneau());
}
