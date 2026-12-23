// « Espace disque » (spec 009) : les plus gros fichiers (liste virtualisée, lecture seule) ; écran
// « Doublons » (spec 026) : doublons de plus de 100 Mo (recherche annulable, copies cochées, aperçu
// de la 002), après une analyse du disque s'il n'y en a pas dans cette session.
import { compterNav } from "./nav-comptes";
import { Chrono } from "./activite";
import { avancer, commencer, estEnCours, finir } from "./analyses";
import { api } from "./api";
import { analyserPourDoublons, volumeAnalyse } from "./disque";
import { $, FAMILLES } from "./etat";
import { date, duree, echapper, nombre, pluriel, taille } from "./format";
import { I } from "./icones";
import type { AvanceeDisque, CopieVue, DoublonsVue, GrosFichier, GroupeDoublons, ResumeDisque } from "./types";
import { apercuDans, sansSaut } from "./apercu-ecran";
import { brancherBarre, rendreBarre } from "./selection";
import { accorderApercu, ouvrirApercu } from "./vider";

const HAUTEUR_RANG = 56;
const NOMBRE_GROS = 100;
/** Les plus gros fichiers montrés d'abord ; « Voir les 100 » montre le reste, sans cadre qui défile (spec 022). */
const GROS_D_ABORD = 20;

const ICONES = {
  fichier: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/></svg>',
  explorateur: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>',
  vider: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/></svg>',
  cadenas: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>',
  copies: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>',
};

const x = {
  resume: null as ResumeDisque | null,
  gros: [] as GrosFichier[],
  grosTous: false,
  doublons: null as DoublonsVue | null,
  coches: new Set<string>(),
  enCours: false,
  /** Pendant la recherche : l'analyse du disque d'abord, puis la comparaison. */
  phase: null as "disque" | "comparer" | null,
  avancee: null as AvanceeDisque | null,
  /** Des copies ont été retirées depuis la recherche : la liste est celle d’avant. */
  retire: false,
};

const pourcent = (p: number) => `${String(p).replace(".", ",")}\u00a0%`;

function alerte(titre: string, texte: string, type: "attention" | "info" = "attention") {
  return `<div class="ui-alert ui-alert--${type}">${type === "attention" ? I.alerte : I.info}<p class="ui-alert__title">${titre}</p>${texte ? `<p class="ui-alert__description">${texte}</p>` : ""}</div>`;
}

function statut(html: string) {
  $("#statut-doublons").innerHTML = html;
}

// ---------------------------------------------------------------------------------------------
// Plus gros fichiers
// ---------------------------------------------------------------------------------------------

async function chargerGros() {
  const r = x.resume;
  if (!r) return;
  try {
    x.gros = await api.grosFichiers(r.generation, NOMBRE_GROS);
  } catch {
    x.gros = [];
  }
  x.grosTous = false;
  rendreGros();
}

function grosHTML(f: GrosFichier, i: number, total: number): string {
  const meta = [echapper(f.dossier), f.modifie ? `modifié le ${date(f.modifie)}` : ""].filter(Boolean).join(" · ");
  const famille = FAMILLES.find((k) => k.id === f.famille);
  return `<div class="rang rang--gros" role="listitem" aria-posinset="${i + 1}" aria-setsize="${total}" data-index="${i}" style="top:${i * HAUTEUR_RANG}px">
    <span class="rang__principal" tabindex="0">${ICONES.fichier}<span class="rang__texte"><span class="rang__nom">${echapper(f.nom)}</span><span class="rang__meta" title="${echapper(f.dossier)}">${meta}</span></span></span>
    <span class="rang__taille"><span class="chiffre">${taille(f.taille)}</span>${famille ? `<span class="rang__pourcent rang__famille"><i class="pastille" style="--c:var(--f-${famille.id})" aria-hidden="true"></i>${famille.court}</span>` : ""}</span>
    <span class="rang__actions">
      ${f.regle ? `<button type="button" class="ui-btn ui-btn--ghost ui-btn--icon" data-voir-regle="${echapper(f.regle)}" aria-label="Voir ${echapper(f.nom)} dans Nettoyage" title="Voir dans Nettoyage">${ICONES.vider}</button>` : ""}
      <button type="button" class="ui-btn ui-btn--ghost ui-btn--icon" data-explorer="${f.noeud}" aria-label="Montrer ${echapper(f.nom)} dans l’Explorateur" title="Montrer dans l’Explorateur">${ICONES.explorateur}</button>
    </span>
  </div>`;
}

function rendreGros() {
  const total = x.gros.length;
  $("#section-gros").hidden = !x.resume;
  $("#titre-gros").textContent = total ? `Les ${nombre(total)} plus gros fichiers` : "Les plus gros fichiers";
  $("#note-gros").textContent = total
    ? `${taille(x.gros.reduce((s, f) => s + f.taille, 0))} à eux seuls. Aucune suppression ici\u00a0: un fichier couvert par le catalogue renvoie à sa ligne dans «\u00a0Nettoyage\u00a0».`
    : "Aucun fichier dans cette analyse.";
  // Cent lignes au plus : toutes dans la page, sans cadre qui défile.
  const espace = $("#gros-espace");
  const montres = x.grosTous ? total : Math.min(total, GROS_D_ABORD);
  espace.style.height = `${montres * HAUTEUR_RANG}px`;
  const debut = 0;
  const fin = montres;
  const plus = $<HTMLButtonElement>("#gros-plus");
  plus.hidden = montres >= total;
  plus.textContent = `Voir les ${nombre(total)}`;
  const actif = document.activeElement as HTMLElement | null;
  const garde = actif && espace.contains(actif) ? (actif.closest<HTMLElement>(".rang")?.dataset.index ?? null) : null;
  const quoi = actif?.dataset.voirRegle !== undefined ? "voir-regle" : actif?.dataset.explorer !== undefined ? "explorer" : null;
  espace.innerHTML = x.gros
    .slice(debut, fin)
    .map((f, k) => grosHTML(f, debut + k, montres))
    .join("");
  if (garde !== null) {
    const rang = $<HTMLElement>(`.rang[data-index="${garde}"]`, espace);
    (quoi ? $<HTMLElement>(`[data-${quoi}]`, rang ?? espace) : $<HTMLElement>(".rang__principal", rang ?? espace))?.focus({ preventScroll: true });
  }
}

// ---------------------------------------------------------------------------------------------
// Doublons
// ---------------------------------------------------------------------------------------------

/** La copie qui reste : une copie protégée, sinon la première qui ne se retélécharge pas, sinon la dernière. */
function gardeeDe(g: GroupeDoublons): CopieVue | undefined {
  const libres = g.copies.filter((c) => !c.protegee);
  return g.copies.find((c) => c.protegee) ?? libres.find((c) => !c.se_retelecharge) ?? libres[libres.length - 1];
}

/** Les copies que la case du groupe peut cocher : toutes, sauf la gardée. */
const retirables = (g: GroupeDoublons) => g.copies.filter((c) => !c.protegee && c !== gardeeDe(g));

/** Ce qui se retélécharge est proposé d’office, tant qu’une copie reste dans le groupe. */
function proposer(d: DoublonsVue) {
  x.coches.clear();
  for (const g of d.groupes) for (const c of retirables(g)) if (c.se_retelecharge) x.coches.add(c.cle);
}

const toutesLesCopies = () => (x.doublons ? x.doublons.groupes.flatMap(retirables) : []);

export async function chercherDoublons() {
  if (x.enCours) return;
  if (!x.resume && estEnCours("disque")) {
    statut(alerte("Analyse du disque en cours", "L’Espace disque analyse déjà le disque\u00a0: cherchez les doublons une fois l’analyse finie.", "info"));
    return;
  }
  x.enCours = true;
  x.avancee = null;
  x.retire = false;
  x.phase = x.resume ? "comparer" : "disque";
  statut("");
  rendreDoublons();
  $<HTMLButtonElement>('[data-action="annuler-doublons"]').focus();
  const chrono = new Chrono(() => document.querySelector<HTMLElement>("#doublons-chrono"));
  commencer("doublons");
  let complet = false;
  try {
    // Pas d'analyse dans cette session : celle de l'Espace disque d'abord, sans droits (spec 026).
    const r = x.resume ?? (await analyserPourDoublons());
    if (!r) {
      statut(alerte("Recherche non lancée", "L’analyse du disque n’a pas abouti ou a été arrêtée\u00a0: aucun fichier n’a été comparé.", "info"));
      return;
    }
    x.resume = r;
    x.phase = "comparer";
    rendreDoublons();
    const d = await api.chercherDoublons(r.generation, (a) => {
      x.avancee = a;
      chrono.maj(a.lus, a.a_lire > 0 ? a.a_lire : null);
      avancer("doublons", a.lus, a.a_lire > 0 ? a.a_lire : null);
      rendreAvancee();
    });
    x.doublons = d;
    complet = d.complet;
    proposer(d);
    if (!d.complet) statut(alerte("Recherche arrêtée", "Les groupes trouvés avant l’arrêt sont justes\u00a0; les autres fichiers n’ont pas été comparés.", "info"));
  } catch (e) {
    statut(alerte("La recherche des doublons a échoué", echapper(String(e))));
  } finally {
    finir("doublons", complet);
    chrono.arreter();
    x.enCours = false;
    x.phase = null;
    rendreDoublons();
    $<HTMLButtonElement>('[data-action="chercher-doublons"]').focus();
  }
}

function rendreAvancee() {
  const a = x.avancee;
  const part = a && a.a_lire > 0 ? Math.min(100, Math.floor((a.lus / a.a_lire) * 100)) : 0;
  $<HTMLElement>("#doublons-barre i").style.width = `${part}%`;
  $("#doublons-avancee-texte").innerHTML = a
    ? a.a_lire > 0
      ? `<span class="chiffre">${taille(a.lus)}</span> lus sur <span class="chiffre">${taille(a.a_lire)}</span> à comparer (${pourcent(part)})`
      : "Regroupement des fichiers par taille…"
    : "Regroupement des fichiers par taille…";
  if (x.resume && !$("#doublons-etape-disque").hidden) $("#doublons-avancee-texte").textContent = "";
  $("#doublons-avancee-chemin").textContent = a?.en_cours ?? "";
}

function copieHTML(c: CopieVue, g: GroupeDoublons, gi: number): string {
  const id = `copie-${gi}-${c.cle.replace(/\W/g, "-")}`;
  const badges = [
    c.se_retelecharge ? `<span class="ui-badge ui-badge--success">Se retélécharge</span>` : "",
    c.regle && !c.protegee
      ? `<button type="button" class="ui-btn ui-btn--link ui-btn--sm" data-voir-regle="${echapper(c.regle)}">Voir dans Nettoyage</button>`
      : "",
  ]
    .filter(Boolean)
    .join("");
  const explorer =
    c.noeud !== null
      ? `<button type="button" class="ui-btn ui-btn--ghost ui-btn--icon" data-explorer="${c.noeud}" aria-label="Montrer ${echapper(c.nom)} de ${echapper(c.dossier)} dans l’Explorateur" title="Montrer dans l’Explorateur">${ICONES.explorateur}</button>`
      : "";
  if (c.protegee) {
    return `<li class="copie copie--protegee"><span class="copie__case">${ICONES.cadenas}</span>
      <span class="copie__texte"><span class="mono copie__dossier">${echapper(c.dossier)}</span><span class="copie__meta">${echapper(c.protegee)}</span></span>${explorer}</li>`;
  }
  const cochees = g.copies.filter((k) => x.coches.has(k.cle)).length;
  const derniere = !x.coches.has(c.cle) && cochees >= g.copies.length - 1;
  return `<li class="copie"><span class="copie__case"><input type="checkbox" class="case" id="${id}" data-copie="${echapper(c.cle)}" ${x.coches.has(c.cle) ? "checked" : ""} ${derniere ? "disabled" : ""}></span>
    <label class="copie__texte" for="${id}"><span class="mono copie__dossier">${echapper(c.dossier)}</span>${derniere ? `<span class="copie__meta">Gardée\u00a0: la dernière copie ne part jamais</span>` : ""}</label>
    <span class="copie__actions">${badges}${explorer}</span></li>`;
}

function caseGroupe(g: GroupeDoublons, gi: number): string {
  const r = retirables(g);
  if (!r.length) return "";
  const n = r.filter((c) => x.coches.has(c.cle)).length;
  const nom = g.copies[0]?.nom ?? "";
  return `<input type="checkbox" class="case famille__case" data-groupe-case="${gi}" aria-label="Cocher toutes les copies de ${echapper(nom)} sauf celle gardée" ${n === r.length ? "checked" : ""} data-partiel="${n > 0 && n < r.length}">`;
}

function rendreDoublons() {
  accorderApercu();
  const d = x.doublons;
  $("#section-doublons").hidden = !d || x.enCours;
  $("#doublons-intro").hidden = !!d || x.enCours;
  const v = volumeAnalyse();
  $("#doublons-intro-texte").textContent = x.resume
    ? `Clean compare les fichiers de la dernière analyse de ${v} (Espace disque), sans rien modifier.`
    : `Clean cherche dans l’analyse de l’Espace disque. Sans analyse depuis l’ouverture de Clean, il analyse d’abord ${v}, sans droits, puis compare les fichiers.`;
  const chercherB = $<HTMLButtonElement>('[data-action="chercher-doublons"]');
  chercherB.hidden = x.enCours;
  chercherB.textContent = d ? "Relancer la recherche" : "Chercher les doublons";
  chercherB.className = `ui-btn ui-btn--sm${d ? " ui-btn--outline" : ""}`;
  $('[data-action="annuler-doublons"]').hidden = !x.enCours;
  $("#doublons-avancee").hidden = !x.enCours;
  $("#doublons-etape-disque").hidden = x.phase !== "disque";
  $("#doublons-etape-disque-texte").textContent = `Étape 1 sur 2\u00a0: analyse de ${v}`;
  $("#doublons-etape-comparer").hidden = x.phase !== "comparer";
  if (x.enCours) rendreAvancee();
  const zone = $("#doublons-resultat");
  if (!d || x.enCours) {
    zone.innerHTML = "";
    $("#doublons-selection").hidden = true;
    return;
  }
  const resume = `${nombre(d.candidats)} ${pluriel(d.candidats, "fichier", "fichiers")} de plus de 100\u00a0Mo comparés, ${taille(d.lus)} lus en ${duree(d.duree_ms)}${d.ignores ? `\u00a0; ${nombre(d.ignores)} ${pluriel(d.ignores, "fichier illisible laissé", "fichiers illisibles laissés")} de côté (en cours d’utilisation)` : ""}.`;
  compterNav("doublons", d.groupes.length, `${d.groupes.length} ${pluriel(d.groupes.length, "groupe de doublons", "groupes de doublons")}`);
  if (!d.groupes.length) {
    zone.innerHTML = `<p class="ui-note">Aucun doublon de plus de 100\u00a0Mo. ${resume}</p>`;
    $("#doublons-selection").hidden = true;
    return;
  }
  zone.innerHTML = `<p class="doublons__total"><span class="chiffre">${taille(d.recuperable)}</span> récupérables en gardant une copie de chaque fichier, ${nombre(d.groupes.length)} ${pluriel(d.groupes.length, "groupe", "groupes")}.</p>
    <p class="ui-note">${resume}${x.retire ? " Des copies ont été mises à la corbeille depuis\u00a0: relancez la recherche pour une liste à jour." : ""}</p>
    ${d.groupes
      .map((g, gi) => {
        const nom = g.copies[0]?.nom ?? "";
        return `<section class="doublon" aria-labelledby="doublon-${gi}">
          <h3 class="doublon__titre" id="doublon-${gi}">${caseGroupe(g, gi)}${ICONES.copies}<span class="doublon__nom">${echapper(nom)}</span><span class="chiffre">${taille(g.longueur)} × ${g.copies.length}</span></h3>
          <p class="ui-note">${g.recuperable ? `${taille(g.recuperable)} récupérables` : "Rien à récupérer\u00a0: les autres copies sont protégées"}</p>
          <ul class="doublon__copies" aria-label="Copies de ${echapper(nom)}">${g.copies.map((c) => copieHTML(c, g, gi)).join("")}</ul>
        </section>`;
      })
      .join("")}`;
  rendreAction();
}

function rendreAction() {
  const d = x.doublons;
  const barre = $("#doublons-selection");
  // Pendant l'aperçu, son pied fixe prend la place de la barre (spec 043).
  barre.hidden = !d || !d.groupes.length || x.enCours || apercuDans("doublons");
  if (!d || barre.hidden) return;
  const choisies = d.groupes.flatMap((g) => g.copies).filter((c) => x.coches.has(c.cle));
  const total = choisies.reduce((s, c) => s + c.taille, 0);
  rendreBarre(barre, {
    compte: choisies.length
      ? `${nombre(choisies.length)} ${pluriel(choisies.length, "copie cochée", "copies cochées")}, ${taille(total)}`
      : "Cochez les copies à retirer.",
    principal: "Retirer les doublons",
    icone: I.corbeille,
    principalInactif: !choisies.length,
    reinitialisable: true,
    portee: "Une copie de chaque groupe reste toujours",
  });
  for (const c of document.querySelectorAll<HTMLInputElement>("[data-groupe-case]")) c.indeterminate = c.dataset.partiel === "true";
}

function ouvrirApercuDoublons() {
  // Toujours les cases du moment : un aperçu refait ne reprend jamais une copie décochée depuis.
  void ouvrirApercu({
    preparer: () => api.preparerDoublons([...x.coches]),
    apres: apresRetrait,
    selection: () => [...x.coches].sort().join("\n"),
  });
}

// ---------------------------------------------------------------------------------------------
// Interactions
// ---------------------------------------------------------------------------------------------

/** Après une mise à la corbeille : les copies parties ne sont plus montrées ni cochées. */
function apresRetrait() {
  const d = x.doublons;
  if (d) {
    for (const g of d.groupes) g.copies = g.copies.filter((c) => !x.coches.has(c.cle));
    d.groupes = d.groupes.filter((g) => g.copies.length > 1);
    d.recuperable = d.groupes.reduce((s, g) => s + g.recuperable, 0);
  }
  x.coches.clear();
  x.retire = true;
  rendreDoublons();
}

export function brancherDoublons() {
  // Une nouvelle analyse du disque : nouvelle liste des plus gros, recherche à refaire.
  document.addEventListener("arbre-disque", (ev) => {
    x.resume = (ev as CustomEvent<ResumeDisque>).detail;
    x.doublons = null;
    x.coches.clear();
    statut("");
    rendreDoublons();
    void chargerGros();
  });
  document.addEventListener("click", (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLButtonElement>("button");
    if (!b || b.disabled) return;
    if (b.dataset.action === "chercher-doublons") void chercherDoublons();
    else if (b.dataset.action === "annuler-doublons") {
      // Pendant l'analyse du disque, c'est elle qu'on arrête.
      if (x.phase === "disque") void api.annulerDisque();
      else void api.annulerDoublons();
    }
  });
  document.addEventListener("apercu-etat", () => rendreAction());
  brancherBarre($("#doublons-selection"), {
    toutCocher: () => {
      x.coches = new Set(toutesLesCopies().map((c) => c.cle));
      rendreDoublons();
    },
    toutDecocher: () => {
      x.coches.clear();
      rendreDoublons();
    },
    reinitialiser: () => {
      if (x.doublons) proposer(x.doublons);
      rendreDoublons();
    },
    principal: ouvrirApercuDoublons,
  });
  rendreDoublons();
  $("#section-doublons").addEventListener("change", (ev) => {
    const c = ev.target as HTMLInputElement;
    if (c.dataset.groupeCase !== undefined) {
      const g = x.doublons?.groupes[Number(c.dataset.groupeCase)];
      for (const k of g ? retirables(g) : []) {
        if (c.checked) x.coches.add(k.cle);
        else x.coches.delete(k.cle);
      }
      sansSaut(c, () => {
        rendreDoublons();
        $<HTMLInputElement>(`[data-groupe-case="${c.dataset.groupeCase}"]`)?.focus({ preventScroll: true });
      });
      return;
    }
    const copie = c.dataset.copie;
    if (copie === undefined) return;
    if (c.checked) x.coches.add(copie);
    else x.coches.delete(copie);
    sansSaut(c, () => {
      rendreDoublons();
      $<HTMLInputElement>(`[data-copie="${CSS.escape(copie)}"]`)?.focus({ preventScroll: true });
    });
  });
  $("#gros-plus").addEventListener("click", () => {
    x.grosTous = true;
    rendreGros();
    // Le focus passe à la première ligne ajoutée.
    $<HTMLElement>(`#gros-espace .rang[data-index="${GROS_D_ABORD}"] .rang__principal`)?.focus();
  });
}
