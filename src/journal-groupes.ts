// Le journal regroupé par minute (spec 030) : groupes, intertitres de jour, résumé et résultat
// d'un groupe. Sans DOM : testé par Vitest. Le fichier journal ne change pas.
import { date, NB, nombre, pluriel, taille } from "./format";
import { retire } from "./journal-jours";
import type { EntreeJournal } from "./types";

export interface GroupeMinute {
  /** L'horodatage arrondi à la minute (`Math.floor(horodatage / 60)`), unique par groupe. */
  cle: number;
  /** Les entrées de la minute, de la plus récente à la plus ancienne. */
  entrees: EntreeJournal[];
}

export interface JourJournal {
  titre: string;
  groupes: GroupeMinute[];
}

/** Une mise à jour ou un geste de Vitesse qui a échoué. */
export function estEchec(e: EntreeJournal): boolean {
  const d = e.detail ?? "";
  if (e.action === "mis-a-jour") return /échec/i.test(d);
  if (e.action === "geste") return /^échec/i.test(d);
  return false;
}

/** Résultat court d'une entrée, une ligne : le détail long va sous le nom (spec 027). */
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
    case "demarrage-retire":
      return "Retiré";
    case "demarrage-remis":
      return "Remis";
    case "demarrage-non-retire":
    case "branche-non-retiree":
      return "Échec";
    case "branche-retiree":
      return "Branche retirée";
    case "branche-remise":
      return "Branche remise";
    case "fermeture":
      return "Fermés";
    case "mis-a-jour":
      return estEchec(e) ? "Échec" : /redémarrage/i.test(d) ? "Au redémarrage" : "Mis à jour";
    case "geste":
      return estEchec(e) ? "Échec" : "Fait";
    default:
      return taille(e.deplace);
  }
}

const cleJour = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;

/** « Aujourd’hui », « Hier », puis la date. */
function titreJour(secondes: number, maintenant: Date): string {
  const d = new Date(secondes * 1000);
  if (cleJour(d) === cleJour(maintenant)) return "Aujourd’hui";
  const hier = new Date(maintenant);
  hier.setHours(12, 0, 0, 0);
  hier.setDate(hier.getDate() - 1);
  if (cleJour(d) === cleJour(hier)) return "Hier";
  return date(secondes, maintenant);
}

/** Les groupes d'une minute, du plus récent au plus ancien, rangés par jour local. Deux minutes
 * voisines ne sont jamais fusionnées, même le jour du changement d'heure. */
export function grouperParMinute(entrees: EntreeJournal[], maintenant = new Date()): JourJournal[] {
  const tries = [...entrees].sort((a, b) => b.horodatage - a.horodatage);
  const jours: JourJournal[] = [];
  let groupe: GroupeMinute | null = null;
  let jour: { cle: string; valeur: JourJournal } | null = null;
  for (const e of tries) {
    const cle = Math.floor(e.horodatage / 60);
    if (groupe && groupe.cle === cle) {
      groupe.entrees.push(e);
      continue;
    }
    const k = cleJour(new Date(e.horodatage * 1000));
    if (!jour || jour.cle !== k) {
      jour = { cle: k, valeur: { titre: titreJour(e.horodatage, maintenant), groupes: [] } };
      jours.push(jour.valeur);
    }
    groupe = { cle, entrees: [e] };
    jour.valeur.groupes.push(groupe);
  }
  return jours;
}

/** Le nombre de nettoyages : une minute du tableau, quel que soit le nombre d'emplacements. */
export const nombreMinutes = (entrees: EntreeJournal[]) => new Set(entrees.map((e) => Math.floor(e.horodatage / 60))).size;

/** « 14 h 32 », en heure locale. */
export function heureMinute(cle: number): string {
  const d = new Date(cle * 60 * 1000);
  return `${String(d.getHours()).padStart(2, "0")}${NB}h${NB}${String(d.getMinutes()).padStart(2, "0")}`;
}

const n = (x: number, un: string, plusieurs: string) => `${nombre(x)} ${pluriel(x, un, plusieurs)}`;

/** Le résumé d'un groupe, un morceau par type d'action dans un ordre fixe. */
export function resumeGroupe(entrees: EntreeJournal[]): string {
  const compte = (f: (e: EntreeJournal) => boolean) => entrees.filter(f).length;
  const de = (action: EntreeJournal["action"]) => compte((e) => (e.action ?? "corbeille") === action);
  const morceaux: string[] = [];
  const corbeille = de("corbeille");
  if (corbeille) morceaux.push(`${n(corbeille, "emplacement", "emplacements")} mis à la corbeille`);
  const compacte = de("compacte");
  if (compacte) morceaux.push(n(compacte, "disque compacté", "disques compactés"));
  if (de("definitif")) morceaux.push("données Docker retirées");
  const desinstalle = de("desinstalle");
  if (desinstalle) morceaux.push(n(desinstalle, "programme désinstallé", "programmes désinstallés"));
  const desactive = de("demarrage-desactive");
  const reactive = de("demarrage-reactive");
  if (desactive && reactive)
    morceaux.push(`${n(desactive, "entrée du démarrage désactivée", "entrées du démarrage désactivées")}, ${n(reactive, "réactivée", "réactivées")}`);
  else if (desactive) morceaux.push(n(desactive, "entrée du démarrage désactivée", "entrées du démarrage désactivées"));
  else if (reactive) morceaux.push(n(reactive, "entrée du démarrage réactivée", "entrées du démarrage réactivées"));
  const retire = de("demarrage-retire");
  if (retire) morceaux.push(n(retire, "entrée du démarrage retirée", "entrées du démarrage retirées"));
  const remis = de("demarrage-remis");
  if (remis) morceaux.push(n(remis, "entrée du démarrage remise", "entrées du démarrage remises"));
  const branches = de("branche-retiree");
  if (branches) morceaux.push(n(branches, "branche git retirée", "branches git retirées"));
  const branchesRemises = de("branche-remise");
  if (branchesRemises) morceaux.push(n(branchesRemises, "branche git remise", "branches git remises"));
  const majs = entrees.filter((e) => e.action === "mis-a-jour");
  const majsEchec = majs.filter(estEchec).length;
  const majsOk = majs.length - majsEchec;
  if (majsOk && majsEchec) morceaux.push(`${n(majsOk, "logiciel mis à jour", "logiciels mis à jour")}, ${n(majsEchec, "échec", "échecs")}`);
  else if (majsOk) morceaux.push(n(majsOk, "logiciel mis à jour", "logiciels mis à jour"));
  else if (majsEchec) morceaux.push(n(majsEchec, "mise à jour en échec", "mises à jour en échec"));
  const gestes = de("geste");
  if (gestes) morceaux.push(n(gestes, "geste de Vitesse", "gestes de Vitesse"));
  const fermetures = de("fermeture");
  if (fermetures) morceaux.push(n(fermetures, "fermeture de programmes", "fermetures de programmes"));
  const texte = morceaux.join(", ");
  return texte.charAt(0).toUpperCase() + texte.slice(1);
}

/** La place retirée du disque dans la minute : la somme de `retire()` de ses entrées. */
export const placeGroupe = (entrees: EntreeJournal[]) => entrees.reduce((s, e) => s + retire(e), 0);

/** Le résultat d'un groupe : les échecs d'abord, puis la place retirée, sinon le mot court
 * d'un seul type d'action, sinon « Fait ». */
export function resultatGroupe(entrees: EntreeJournal[]): string {
  const echecs = entrees.filter(estEchec).length;
  if (echecs) return n(echecs, "échec", "échecs").replace(/^./, (c) => c.toUpperCase());
  const place = placeGroupe(entrees);
  if (place > 0) return taille(place);
  const actions = new Set(entrees.map((e) => e.action ?? "corbeille"));
  return actions.size === 1 ? resultat(entrees[0]) : "Fait";
}
