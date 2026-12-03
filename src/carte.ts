// Carte de l'espace (spec 005) : rectangles proches du carré (algorithme « squarified » de
// Bruls, Huizing et van Wijk), du plus gros au plus petit. Calcul pur, testé à part.

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Case<T> extends Rect {
  element: T;
}

/** Range `elements` dans `zone`, chaque aire proportionnelle à son poids (poids nuls ignorés). */
export function carte<T>(elements: readonly T[], poids: (e: T) => number, zone: Rect): Case<T>[] {
  const items = elements
    .map((e) => ({ e, p: Math.max(0, poids(e)) }))
    .filter((i) => i.p > 0)
    .sort((a, b) => b.p - a.p);
  const total = items.reduce((s, i) => s + i.p, 0);
  if (!total || zone.w <= 0 || zone.h <= 0) return [];
  const echelle = (zone.w * zone.h) / total;
  const resultat: Case<T>[] = [];
  let reste: Rect = { ...zone };
  let debut = 0;
  while (debut < items.length) {
    // Une rangée le long du petit côté, tant que l'ajout améliore le pire rapport largeur/hauteur.
    const cote = Math.min(reste.w, reste.h);
    let somme = 0;
    let min = Infinity;
    let max = 0;
    let pire = Infinity;
    let fin = debut;
    while (fin < items.length) {
      const a = (items[fin] as { p: number }).p * echelle;
      const s = somme + a;
      const mi = Math.min(min, a);
      const ma = Math.max(max, a);
      const ratio = Math.max((cote * cote * ma) / (s * s), (s * s) / (cote * cote * mi));
      if (fin > debut && ratio > pire) break;
      somme = s;
      min = mi;
      max = ma;
      pire = ratio;
      fin++;
    }
    reste = poser(items.slice(debut, fin), echelle, somme, reste, resultat);
    debut = fin;
  }
  return resultat;
}

function poser<T>(rangee: { e: T; p: number }[], echelle: number, somme: number, zone: Rect, resultat: Case<T>[]): Rect {
  if (zone.w >= zone.h) {
    const largeur = zone.h > 0 ? somme / zone.h : 0;
    let y = zone.y;
    for (const r of rangee) {
      const h = largeur > 0 ? (r.p * echelle) / largeur : 0;
      resultat.push({ x: zone.x, y, w: largeur, h, element: r.e });
      y += h;
    }
    return { x: zone.x + largeur, y: zone.y, w: Math.max(0, zone.w - largeur), h: zone.h };
  }
  const hauteur = zone.w > 0 ? somme / zone.w : 0;
  let x = zone.x;
  for (const r of rangee) {
    const w = hauteur > 0 ? (r.p * echelle) / hauteur : 0;
    resultat.push({ x, y: zone.y, w, h: hauteur, element: r.e });
    x += w;
  }
  return { x: zone.x, y: zone.y + hauteur, w: zone.w, h: Math.max(0, zone.h - hauteur) };
}

/** La case sous le point, s'il y en a une. */
export function sous<T>(cases: readonly Case<T>[], x: number, y: number): Case<T> | undefined {
  return cases.find((c) => x >= c.x && x < c.x + c.w && y >= c.y && y < c.y + c.h);
}
