// Écran « Espace disque » (spec 005) : parcours sans droits, carte de l'espace en canvas,
// classement « Les plus gros » en liste virtualisée. Aucune suppression depuis cet écran.
import { Chrono } from "./activite";
import { avancer, commencer, finir } from "./analyses";
import { api } from "./api";
import { $, $$, FAMILLES } from "./etat";
import { carte, type Case, type Rect, sous } from "./carte";
import { date, duree, echapper, nombre, pluriel, taille } from "./format";
import { I } from "./icones";
import type { AvanceeDisque, ElementDisque, Famille, NiveauDisque, PartFamille, ResumeDisque, SousElement, VolumeDisque } from "./types";

const HAUTEUR_RANG = 56;

const d = {
  volumes: [] as VolumeDisque[],
  volume: "",
  /** Le parcours en cours est un scan rapide (table des fichiers). */
  rapide: false,
  resume: null as ResumeDisque | null,
  niveau: null as NiveauDisque | null,
  enCours: false,
  avancee: null as AvanceeDisque | null,
  /** Élément montré sur la carte (survol de la souris ou focus d'une ligne). */
  actif: -1,
};
let cases: Case<ElementDisque>[] = [];
let allerVers: (regle: string) => void = () => {};

const volumeCourt = (v: string) => v.replace(/\\$/, "");
const heure = (s: number) => new Date(s * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
const part = (t: number, total: number) => (total > 0 ? Math.round((t / total) * 1000) / 10 : 0);
const pourcent = (p: number) => `${String(p).replace(".", ",")}\u00a0%`;

const ICONES = {
  dossier: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></svg>',
  fichier: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/></svg>',
  lien: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>',
  explorateur: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>',
  vider: '<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/></svg>',
};

// ---------------------------------------------------------------------------------------------
// Parcours
// ---------------------------------------------------------------------------------------------

export async function chargerVolumes() {
  if (d.volumes.length) return;
  d.volumes = await api.volumes().catch(() => [{ racine: "C:\\", ntfs: true }]);
  d.volume = d.volumes[0]?.racine ?? "C:\\";
  rendreDisque();
}

const volumeNtfs = () => d.volumes.find((v) => v.racine === d.volume)?.ntfs ?? false;
/** Vrai quand l'utilisateur a arrêté l'analyse (sinon, un scan rapide sans résultat est une invite refusée). */
let arretDemande = false;

/** Analyse standard (sans droits) ou scan rapide (invite UAC, table des fichiers). */
async function scanner(rapide = false) {
  if (d.enCours) return;
  d.enCours = true;
  d.rapide = rapide;
  d.avancee = null;
  arretDemande = false;
  statut("");
  rendreDisque();
  $<HTMLButtonElement>('[data-action="annuler-disque"]').focus();
  // Temps restant (spec 025) : la table des fichiers lue (scan rapide), sinon la taille lue sur
  // celle de la dernière analyse de ce disque.
  const avant = d.resume && d.resume.racine === d.volume ? d.resume.taille : null;
  const chrono = new Chrono(() => document.querySelector<HTMLElement>("#avancee-chrono"));
  const suivre = (a: AvanceeDisque) => {
    d.avancee = a;
    if (a.a_lire > 0) {
      chrono.maj(a.lus, a.a_lire);
      avancer("disque", a.lus, a.a_lire);
    } else if (!rapide) {
      chrono.maj(Math.min(a.taille, avant ?? 0), avant);
      avancer("disque", Math.min(a.taille, avant ?? 0), avant);
    }
    rendreAvancee();
  };
  commencer("disque");
  let fin: number | null = null;
  try {
    const resume = rapide ? await api.scanRapide(d.volume, suivre) : await api.scannerDisque(d.volume, suivre);
    d.enCours = false;
    // Invite refusée (ou scan rapide arrêté) : rien ne change ; un refus est dit, avec l'analyse sans droits (spec 022).
    if (!resume) {
      rendreDisque();
      if (rapide && !arretDemande) {
        const v = echapper(volumeCourt(d.volume || "C:"));
        statut(
          `<div class="ui-alert ui-alert--info">${I.info}<p class="ui-alert__title">Scan rapide non lancé</p><div class="ui-alert__description"><p>L’invite de Windows a été refusée ou fermée\u00a0: rien n’a été lu. L’analyse standard ne demande aucun droit.</p><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-action="scanner-sans-droits">Analyser ${v} sans droits</button></div></div>`,
        );
      }
      $<HTMLButtonElement>('[data-action="scan-rapide"]').focus();
      return;
    }
    d.resume = resume;
    if (resume.complet) fin = resume.date;
    await ouvrir(0);
    // Les plus gros fichiers et les doublons (doublons.ts) repartent de ce nouvel arbre.
    document.dispatchEvent(new CustomEvent("arbre-disque", { detail: resume }));
    if (!resume.complet) {
      statut(alerte("Analyse arrêtée", "La carte montre la partie lue avant l’arrêt.", "info"));
    }
  } catch (e) {
    d.enCours = false;
    if (rapide) {
      // Spec 023 : la cause précise, et l'analyse sans droits à portée de clic.
      const v = echapper(volumeCourt(d.volume || "C:"));
      const cause = String(e).replace(/\s*:\s*utilisez l’analyse standard\.?$/, "");
      statut(
        `<div class="ui-alert ui-alert--attention">${I.alerte}<p class="ui-alert__title">Le scan rapide n’a pas abouti</p><div class="ui-alert__description"><p>${echapper(cause.charAt(0).toUpperCase() + cause.slice(1))}.</p><p>L’analyse standard lit le même disque, sans droits, plus lentement.</p><button type="button" class="ui-btn ui-btn--outline ui-btn--sm" data-action="scanner-sans-droits">Analyser ${v} sans droits</button></div></div>`,
      );
    } else {
      statut(alerte("L’analyse du disque a échoué", echapper(String(e))));
    }
  } finally {
    finir("disque", fin !== null, fin ?? undefined);
    d.enCours = false;
    rendreDisque();
  }
}

/** L'écran « Doublons » sans analyse dans cette session : analyse sans droits du volume système. */
export async function analyserPourDoublons(): Promise<ResumeDisque | null> {
  await chargerVolumes();
  await scanner(false);
  return d.resume?.complet ? d.resume : null;
}

/** Le volume que l'analyse lira (pour les libellés de l'écran « Doublons »). */
export const volumeAnalyse = () => volumeCourt(d.resume?.racine ?? (d.volume || "C:"));

async function ouvrir(noeud: number) {
  if (!d.resume) return;
  try {
    d.niveau = await api.niveauDisque(d.resume.generation, noeud);
    d.actif = -1;
    rendreDisque();
    $("#liste-disque").scrollTop = 0;
    rendreListe();
  } catch (e) {
    statut(alerte("Impossible d’ouvrir ce dossier", echapper(String(e))));
  }
}

// ---------------------------------------------------------------------------------------------
// Affichage
// ---------------------------------------------------------------------------------------------

function alerte(titre: string, texte: string, type: "attention" | "info" = "attention") {
  return `<div class="ui-alert ui-alert--${type}">${type === "attention" ? I.alerte : I.info}<p class="ui-alert__title">${titre}</p>${texte ? `<p class="ui-alert__description">${texte}</p>` : ""}</div>`;
}

function statut(html: string) {
  $("#statut-disque").innerHTML = html;
}

function rendreAvancee() {
  const a = d.avancee;
  $("#titre-avancee").textContent = d.rapide ? "Scan rapide en cours" : "Analyse en cours";
  $("#avancee-texte").innerHTML =
    a && a.a_lire > 0
      ? `Table des fichiers lue à <span class="chiffre">${pourcent(Math.floor((a.lus / a.a_lire) * 100))}</span>, <span class="chiffre">${nombre(a.fichiers)}</span> ${pluriel(a.fichiers, "fichier", "fichiers")}`
      : a && !d.rapide
        ? `<span class="chiffre">${nombre(a.fichiers)}</span> ${pluriel(a.fichiers, "fichier", "fichiers")} lus, <span class="chiffre">${taille(a.taille)}</span>`
        : d.rapide
          ? "Windows demande l’autorisation…"
          : "Lecture des dossiers…";
  $("#avancee-chemin").textContent = a?.en_cours ?? "";
}

export function rendreDisque() {
  const r = d.resume;
  const v = volumeCourt(d.volume || "C:");
  const choix = $<HTMLSelectElement>("#choix-volume");
  if (choix.options.length !== d.volumes.length) {
    choix.innerHTML = d.volumes.map((x) => `<option value="${echapper(x.racine)}">${echapper(volumeCourt(x.racine))}</option>`).join("");
  }
  choix.value = d.volume;
  choix.disabled = d.enCours;
  $("#choix-volume-zone").hidden = d.volumes.length < 2;
  const lancer = $<HTMLButtonElement>('[data-action="scanner"]');
  lancer.hidden = d.enCours;
  lancer.textContent = r ? `Relancer l’analyse de ${v}` : `Analyser ${v}`;
  const rapide = $<HTMLButtonElement>('[data-action="scan-rapide"]');
  const ntfs = volumeNtfs();
  rapide.hidden = d.enCours;
  rapide.disabled = !ntfs;
  $("#aide-rapide").textContent = ntfs
    ? "Scan rapide : Windows vous demandera l’autorisation. Clean ne fera que lire le disque."
    : `Scan rapide indisponible\u00a0: ${v} n’est pas en NTFS, seul système que Clean sait lire directement. L’analyse standard reste possible.`;
  $('[data-action="annuler-disque"]').hidden = !d.enCours;
  $("#avancee-disque").hidden = !d.enCours;
  if (d.enCours) rendreAvancee();
  $("#accueil-disque").hidden = d.enCours || !!d.niveau;
  $("#vue-disque").hidden = d.enCours || !d.niveau;
  $("#note-disque").textContent = r
    ? `${volumeCourt(r.racine)} occupe ${taille(r.taille)} sur le disque, ${nombre(r.fichiers)} ${pluriel(r.fichiers, "fichier", "fichiers")}, lus en ${duree(r.duree_ms)}${r.rapide ? ` par le scan rapide, à ${heure(r.date)}` : ""}${r.illisibles ? `\u00a0; ${nombre(r.illisibles)} ${pluriel(r.illisibles, "dossier illisible", "dossiers illisibles")} sans droits` : ""}${r.rejetes ? `\u00a0; ${nombre(r.rejetes)} ${pluriel(r.rejetes, "enregistrement illisible ignoré", "enregistrements illisibles ignorés")}` : ""}.`
    : "Occupation du disque, dossier par dossier. Rien n’est modifié.";
  if (!d.niveau || d.enCours) return;
  rendreFil();
  rendreLegende();
  dessinerCarte();
  rendreListe();
}

function rendreFil() {
  const n = d.niveau;
  if (!n) return;
  $("#fil-disque").innerHTML = n.fil
    .map((f, i) => {
      const nom = echapper(i === 0 ? volumeCourt(f.nom) : f.nom);
      return i === n.fil.length - 1
        ? `<li><span aria-current="page">${nom}</span></li>`
        : `<li><button type="button" class="fil__lien" data-entrer="${f.noeud}">${nom}</button></li>`;
    })
    .join("");
  const plusGros = n.elements[0];
  $("#titre-plus-gros").textContent = `Les plus gros dossiers de ${n.fil.length > 1 ? n.fil[n.fil.length - 1]?.nom : volumeCourt(n.chemin)}`;
  $("#total-niveau").textContent = `${taille(n.taille)}, ${nombre(n.elements.length + n.autres)} ${pluriel(n.elements.length + n.autres, "élément", "éléments")}`;
  $("#carte").setAttribute(
    "aria-label",
    plusGros
      ? `Carte de ${n.chemin} : ${n.elements.length} éléments ; le plus gros, ${plusGros.nom}, occupe ${taille(plusGros.taille)} (${pourcent(part(plusGros.taille, n.taille))}).`
      : `Carte de ${n.chemin} : vide.`,
  );
}

// ---------------------------------------------------------------------------------------------
// Carte (canvas)
// ---------------------------------------------------------------------------------------------

function couleurs() {
  const s = getComputedStyle(document.documentElement);
  const v = (nom: string) => s.getPropertyValue(nom).trim() || "#888";
  const familles: Record<string, string> = Object.fromEntries(FAMILLES.map((f) => [f.id, v(`--f-${f.id}`)]));
  return { familles, autres: v("--f-autres"), fond: v("--card"), texte: v("--foreground"), bord: v("--card") };
}

/** Tranches d'une case, une par famille, le reste en gris : le long du plus grand côté (spec 027). */
function tranches(r: Rect, parts: PartFamille[], total: number): { famille: Famille | null; r: Rect }[] {
  const sorties: { famille: Famille | null; r: Rect }[] = [];
  const large = r.w >= r.h;
  const longueur = large ? r.w : r.h;
  let pos = 0;
  for (const p of parts) {
    if (total <= 0) break;
    const l = Math.min(longueur - pos, (longueur * p.taille) / total);
    if (l <= 0) continue;
    sorties.push({ famille: p.famille, r: large ? { x: r.x + pos, y: r.y, w: l, h: r.h } : { x: r.x, y: r.y + pos, w: r.w, h: l } });
    pos += l;
  }
  if (longueur - pos > 0.01) {
    const l = longueur - pos;
    sorties.push({ famille: null, r: large ? { x: r.x + pos, y: r.y, w: l, h: r.h } : { x: r.x, y: r.y + pos, w: r.w, h: l } });
  }
  return sorties;
}

/** Les familles présentes dans le niveau affiché, avec leur taille ; le reste en « Autres ». */
function familles(n: NiveauDisque): { famille: Famille | null; nom: string; taille: number }[] {
  const somme = new Map<Famille, number>();
  for (const e of n.elements) for (const p of e.parts) somme.set(p.famille, (somme.get(p.famille) ?? 0) + p.taille);
  const liste = FAMILLES.filter((f) => somme.get(f.id)).map((f) => ({ famille: f.id as Famille | null, nom: f.court, taille: somme.get(f.id) ?? 0 }));
  liste.sort((a, b) => b.taille - a.taille);
  const reste = n.taille - liste.reduce((s, x) => s + x.taille, 0);
  if (reste > 0) liste.push({ famille: null, nom: "Autres", taille: reste });
  return liste;
}

function rendreLegende() {
  const n = d.niveau;
  if (!n) return;
  const liste = familles(n);
  const l = $("#legende-carte");
  l.hidden = !liste.some((x) => x.famille);
  l.innerHTML = liste
    .map(
      (x) =>
        `<li><span class="pastille" style="--c:var(--f-${x.famille ?? "autres"})"></span>${echapper(x.nom)} <span class="chiffre">${taille(x.taille)}</span></li>`,
    )
    .join("");
}

const nomFamille = (f: Famille) => FAMILLES.find((x) => x.id === f)?.court ?? f;

/** « IA 39 Go, Développement 3 Go » : les familles d'un élément, en mots (la couleur ne suffit pas). */
function texteParts(parts: PartFamille[]): string {
  return parts.map((p) => `${nomFamille(p.famille)} ${taille(p.taille)}`).join(", ");
}

/** Disposition gardée tant que le niveau et la taille ne changent pas. */
let disposition: { niveau: NiveauDisque | null; w: number; h: number; sous: Case<SousElement>[][] } = { niveau: null, w: 0, h: 0, sous: [] };

function disposer(largeur: number, hauteur: number) {
  const n = d.niveau;
  if (disposition.niveau === n && disposition.w === largeur && disposition.h === hauteur) return;
  cases = n ? carte(n.elements, (e) => e.taille, { x: 0, y: 0, w: largeur, h: hauteur }) : [];
  // Un niveau d'avance : les plus gros enfants de chaque dossier assez grand, dans sa case.
  const sousCases = cases.map((k) =>
    k.element.genre === "dossier" && k.element.sous.length && k.w > 40 && k.h > 34
      ? carte(k.element.sous, (x) => x.taille, { x: k.x + 3, y: k.y + 20, w: k.w - 6, h: k.h - 23 })
      : [],
  );
  disposition = { niveau: n, w: largeur, h: hauteur, sous: sousCases };
}

/** Dessine le niveau affiché, tracés regroupés par couleur ; rend la durée (ms), pour le test de charge. */
export function dessinerCarte(): number {
  const debut = performance.now();
  const n = d.niveau;
  const toile = $<HTMLCanvasElement>("#carte");
  const calque = $<HTMLCanvasElement>("#carte-survol");
  const zone = toile.parentElement as HTMLElement;
  const largeur = Math.max(0, zone.clientWidth);
  const hauteur = Math.round(Math.min(440, Math.max(220, largeur * 0.55)));
  const dpr = window.devicePixelRatio || 1;
  for (const c of [toile, calque]) {
    if (c.width !== Math.round(largeur * dpr) || c.height !== Math.round(hauteur * dpr)) {
      c.width = Math.round(largeur * dpr);
      c.height = Math.round(hauteur * dpr);
      c.style.height = `${hauteur}px`;
    }
  }
  const ctx = toile.getContext("2d");
  if (!ctx || !n) return 0;
  disposer(largeur, hauteur);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const c = couleurs();
  ctx.fillStyle = c.fond;
  ctx.fillRect(0, 0, largeur, hauteur);
  const traces = new Map<string, { dossiers: Path2D; fichiers: Path2D; sous: Path2D }>();
  const trace = (f: Famille | null) => {
    const teinte = f ? (c.familles[f] ?? c.autres) : c.autres;
    let t = traces.get(teinte);
    if (!t) {
      t = { dossiers: new Path2D(), fichiers: new Path2D(), sous: new Path2D() };
      traces.set(teinte, t);
    }
    return t;
  };
  const bords = new Path2D();
  for (const [i, k] of cases.entries()) {
    if (k.w < 0.5 || k.h < 0.5) continue;
    const e = k.element;
    // Une teinte par famille, en tranches proportionnelles ; le reste en gris (spec 027).
    for (const x of tranches(k, e.parts, e.taille)) (e.genre === "dossier" ? trace(x.famille).dossiers : trace(x.famille).fichiers).rect(x.r.x, x.r.y, x.r.w, x.r.h);
    for (const s of disposition.sous[i] ?? []) {
      if (s.w < 1 || s.h < 1) continue;
      const se = s.element;
      for (const x of tranches({ x: s.x + 0.5, y: s.y + 0.5, w: s.w - 1, h: s.h - 1 }, se.parts, se.taille)) trace(x.famille).sous.rect(x.r.x, x.r.y, x.r.w, x.r.h);
    }
    if (k.w >= 2 && k.h >= 2) bords.rect(k.x + 0.5, k.y + 0.5, k.w - 1, k.h - 1);
  }
  for (const [teinte, t] of traces) {
    ctx.fillStyle = teinte;
    ctx.globalAlpha = 0.5;
    ctx.fill(t.dossiers);
    ctx.globalAlpha = 0.9;
    ctx.fill(t.fichiers);
    ctx.globalAlpha = 0.85;
    ctx.fill(t.sous);
  }
  ctx.globalAlpha = 1;
  ctx.strokeStyle = c.bord;
  ctx.lineWidth = 1;
  ctx.stroke(bords);
  ctx.font = "500 12px Inter, system-ui, sans-serif";
  ctx.textBaseline = "top";
  ctx.fillStyle = c.texte;
  for (const k of cases) {
    if (k.w <= 64 || k.h <= 18) continue;
    ctx.save();
    ctx.beginPath();
    ctx.rect(k.x, k.y, k.w - 4, k.h);
    ctx.clip();
    ctx.fillText(`${k.element.nom}  ${taille(k.element.taille)}`, k.x + 6, k.y + 5);
    ctx.restore();
  }
  dessinerSurvol();
  const temps = performance.now() - debut;
  (window as unknown as { __dessinCarte: number }).__dessinCarte = temps;
  return temps;
}

/** Le contour de l'élément montré, sur un calque à part : survoler ne redessine pas la carte. */
function dessinerSurvol() {
  const calque = $<HTMLCanvasElement>("#carte-survol");
  const ctx = calque.getContext("2d");
  if (!ctx) return;
  const dpr = window.devicePixelRatio || 1;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, calque.width, calque.height);
  const k = cases[d.actif];
  if (!k) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.strokeStyle = getComputedStyle(document.documentElement).getPropertyValue("--foreground").trim() || "#000";
  ctx.lineWidth = 2;
  ctx.strokeRect(k.x + 1, k.y + 1, Math.max(0, k.w - 2), Math.max(0, k.h - 2));
}

function bulle(e: ElementDisque | null, x = 0, y = 0) {
  const b = $("#bulle-carte");
  if (!e || !d.niveau) {
    b.hidden = true;
    return;
  }
  const familles = e.parts.length ? `<span class="bulle__parts">${e.parts.map((p) => `<span><span class="pastille" style="--c:var(--f-${p.famille})"></span>${echapper(nomFamille(p.famille))} <span class="chiffre">${taille(p.taille)}</span></span>`).join("")}</span>` : "";
  b.innerHTML = `<strong>${echapper(e.nom)}</strong><span class="chiffre">${taille(e.taille)}</span><span>${pourcent(part(e.taille, d.niveau.taille))} de ${echapper(d.niveau.fil[d.niveau.fil.length - 1]?.nom ?? "")}</span>${familles}`;
  b.hidden = false;
  const zone = (b.parentElement as HTMLElement).getBoundingClientRect();
  const l = b.offsetWidth;
  b.style.left = `${Math.min(Math.max(0, x + 12), zone.width - l - 4)}px`;
  b.style.top = `${Math.min(y + 16, zone.height - b.offsetHeight - 4)}px`;
}

// ---------------------------------------------------------------------------------------------
// Liste virtualisée
// ---------------------------------------------------------------------------------------------

function rangHTML(e: ElementDisque, i: number, total: number): string {
  const n = d.niveau as NiveauDisque;
  const p = part(e.taille, n.taille);
  const entrer = e.genre === "dossier" && !e.illisible && e.nombre > 0;
  const meta = [
    e.genre === "lien" ? "Lien, non suivi" : "",
    e.illisible ? "Illisible sans droits" : "",
    e.exclu ? "Exclu par les réglages, jamais lu" : "",
    e.genre === "dossier" && !e.illisible && !e.exclu ? `${nombre(e.nombre)} ${pluriel(e.nombre, "élément", "éléments")}` : "",
    e.modifie ? `modifié le ${date(e.modifie)}` : "",
    e.famille ? "" : e.parts.length === 1 && e.parts[0]?.taille === e.taille ? nomFamille(e.parts[0].famille) : e.parts.length ? `dont ${texteParts(e.parts)}` : "",
  ]
    .filter(Boolean)
    .join(" · ");
  const nom = `${ICONES[e.genre]}<span class="rang__texte"><span class="rang__nom">${echapper(e.nom)}</span><span class="rang__meta">${meta}</span></span>`;
  // La barre de part montre aussi la répartition par famille (spec 027).
  const barres = e.parts.length
    ? e.parts.map((x) => `<i style="--c:var(--f-${x.famille});width:${(p * x.taille) / Math.max(1, e.taille)}%"></i>`).join("") +
      `<i style="width:${Math.max(0, p - e.parts.reduce((s, x) => s + (p * x.taille) / Math.max(1, e.taille), 0))}%"></i>`
    : `<i style="${e.famille ? `--c:var(--f-${e.famille});` : ""}width:${p}%"></i>`;
  return `<div class="rang" role="listitem" aria-posinset="${i + 1}" aria-setsize="${total}" data-index="${i}" style="top:${i * HAUTEUR_RANG}px">
    ${entrer ? `<button type="button" class="rang__principal" data-entrer="${e.noeud}">${nom}</button>` : `<span class="rang__principal" tabindex="0">${nom}</span>`}
    <span class="rang__part" aria-hidden="true">${barres}</span>
    <span class="rang__taille"><span class="chiffre">${taille(e.taille)}</span><span class="rang__pourcent">${pourcent(p)}</span></span>
    <span class="rang__actions">
      ${e.regle ? `<button type="button" class="ui-btn ui-btn--ghost ui-btn--icon" data-voir-regle="${echapper(e.regle)}" aria-label="Voir ${echapper(e.nom)} dans Nettoyage" title="Voir dans Nettoyage">${ICONES.vider}</button>` : ""}
      <button type="button" class="ui-btn ui-btn--ghost ui-btn--icon" data-explorer="${e.noeud}" aria-label="Montrer ${echapper(e.nom)} dans l’Explorateur" title="Montrer dans l’Explorateur">${ICONES.explorateur}</button>
    </span>
  </div>`;
}

function rendreListe() {
  const n = d.niveau;
  const liste = $("#liste-disque");
  if (!n) return;
  const total = n.elements.length;
  const espace = $("#liste-espace");
  espace.style.height = `${total * HAUTEUR_RANG}px`;
  const debut = Math.max(0, Math.floor(liste.scrollTop / HAUTEUR_RANG) - 4);
  const fin = Math.min(total, debut + Math.ceil(liste.clientHeight / HAUTEUR_RANG) + 8);
  const actif = document.activeElement as HTMLElement | null;
  const garde = actif && espace.contains(actif) ? (actif.closest<HTMLElement>(".rang")?.dataset.index ?? null) : null;
  const quoi = actif?.dataset.entrer ? "entrer" : actif?.dataset.explorer ? "explorer" : null;
  espace.innerHTML = n.elements
    .slice(debut, fin)
    .map((e, k) => rangHTML(e, debut + k, total))
    .join("");
  if (garde !== null) {
    const rang = $<HTMLElement>(`.rang[data-index="${garde}"]`, espace);
    (quoi ? $<HTMLElement>(`[data-${quoi}]`, rang ?? espace) : $<HTMLElement>(".rang__principal", rang ?? espace))?.focus({ preventScroll: true });
  }
  $("#autres-disque").textContent = n.autres
    ? `Et ${nombre(n.autres)} ${pluriel(n.autres, "autre élément", "autres éléments")}, ${taille(n.autres_taille)} en tout.`
    : "";
  $("#vide-disque").hidden = total > 0;
}

// ---------------------------------------------------------------------------------------------
// Interactions
// ---------------------------------------------------------------------------------------------

function activer(i: number) {
  if (d.actif === i) return;
  d.actif = i;
  dessinerSurvol();
}

/** Scan rapide à l’ouverture (réglage) : sur le volume système, s’il est en NTFS. */
export async function scanRapideOuverture() {
  await chargerVolumes();
  if (volumeNtfs()) await scanner(true);
}

export function brancherDisque(voirRegle: (regle: string) => void) {
  allerVers = voirRegle;
  document.addEventListener("click", (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLElement>("button");
    if (!b) return;
    if (b.dataset.action === "scanner" || b.dataset.action === "scanner-sans-droits") void scanner();
    else if (b.dataset.action === "scan-rapide") void scanner(true);
    else if (b.dataset.action === "annuler-disque") {
      arretDemande = true;
      void api.annulerDisque();
    }
    else if (b.dataset.entrer !== undefined) void ouvrir(Number(b.dataset.entrer));
    else if (b.dataset.explorer !== undefined && d.resume) {
      api.ouvrirExplorateur(d.resume.generation, Number(b.dataset.explorer)).catch((e) => {
        statut(alerte("Impossible d’ouvrir l’Explorateur", echapper(String(e))));
      });
    } else if (b.dataset.voirRegle) allerVers(b.dataset.voirRegle);
  });
  $<HTMLSelectElement>("#choix-volume").addEventListener("change", (ev) => {
    d.volume = (ev.target as HTMLSelectElement).value;
    rendreDisque();
  });
  const liste = $("#liste-disque");
  let image = 0;
  liste.addEventListener("scroll", () => {
    cancelAnimationFrame(image);
    image = requestAnimationFrame(rendreListe);
  });
  liste.addEventListener("focusin", (ev) => {
    const rang = (ev.target as HTMLElement).closest<HTMLElement>(".rang");
    if (rang) activer(Number(rang.dataset.index));
  });
  liste.addEventListener("mouseover", (ev) => {
    const rang = (ev.target as HTMLElement).closest<HTMLElement>(".rang");
    if (rang) activer(Number(rang.dataset.index));
  });
  const toile = $<HTMLCanvasElement>("#carte");
  toile.addEventListener("mousemove", (ev) => {
    const k = sous(cases, ev.offsetX, ev.offsetY);
    activer(k ? cases.indexOf(k) : -1);
    bulle(k?.element ?? null, ev.offsetX, ev.offsetY);
    toile.style.cursor = k && k.element.genre === "dossier" && k.element.nombre > 0 ? "pointer" : "default";
  });
  toile.addEventListener("mouseleave", () => {
    activer(-1);
    bulle(null);
  });
  toile.addEventListener("click", (ev) => {
    const k = sous(cases, ev.offsetX, ev.offsetY);
    if (k && k.element.genre === "dossier" && !k.element.illisible && k.element.nombre > 0) void ouvrir(k.element.noeud);
  });
  let redessin = 0;
  new ResizeObserver(() => {
    cancelAnimationFrame(redessin);
    redessin = requestAnimationFrame(() => {
      if (d.niveau && !$("#vue-disque").hidden) dessinerCarte();
    });
  }).observe(toile.parentElement as HTMLElement);
  // Le thème change les couleurs de la carte.
  new MutationObserver(() => d.niveau && dessinerCarte()).observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-theme", "class"],
  });
}

// Pour le test de charge : redessiner la carte à la demande et mesurer.
(window as unknown as { __redessinerCarte: () => number }).__redessinerCarte = dessinerCarte;

export const etatDisque = d;
export const lignesDisque = () => $$(".rang");
