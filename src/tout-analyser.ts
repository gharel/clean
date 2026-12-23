// « Tout analyser » du Bilan (spec 040) : les analyses et recherches locales d'un clic, en
// parallèle quand elles ne se gênent pas, à la suite sinon. Sans réseau ni invite de Windows :
// les mises à jour (winget, Windows Update) et les exclusions de Defender restent à leur bouton.
import { Activite, type Etape } from "./activite";
import { chargerDemarrage } from "./demarrage";
import { chargerDepots } from "./depots";
import { chercherDoublons } from "./doublons";
import { pluriel } from "./format";
import { chargerProgrammes } from "./programmes";
import { analyserPorts, analyserSecrets } from "./securite";
import { mesurer } from "./vider";
import { chargerVitesse } from "./vitesse";

interface Tache {
  nom: string;
  lancer: () => Promise<unknown>;
}

/** Par vagues : chaque vague en parallèle ; la vitesse seule (une charge fausserait sa mesure),
 * puis le disque entier et les doublons, qui lisent beaucoup. */
export const VAGUES: Tache[][] = [
  [
    { nom: "Nettoyage", lancer: mesurer },
    { nom: "Programmes", lancer: chargerProgrammes },
    { nom: "Démarrage", lancer: chargerDemarrage },
    { nom: "Dépôts git", lancer: chargerDepots },
    { nom: "Secrets en clair", lancer: analyserSecrets },
    { nom: "Ports en écoute", lancer: analyserPorts },
  ],
  [{ nom: "Vitesse", lancer: chargerVitesse }],
  [{ nom: "Espace disque et doublons", lancer: chercherDoublons }],
];

let enCours: Promise<void> | null = null;

export function toutAnalyser(): Promise<void> {
  if (enCours) return enCours;
  const taches = VAGUES.flat();
  const etats = new Map<Tache, Etape["etat"]>(taches.map((t) => [t, "a-venir"]));
  const activite = new Activite("tout-analyser", "Tout analyser");
  const etapes = (): Etape[] => taches.map((t) => ({ nom: t.nom, etat: etats.get(t) ?? "a-venir" }));
  const faites = () => [...etats.values()].filter((e) => e === "fait" || e === "echec").length;
  const avancer = (action: string) => activite.avancer({ fait: faites(), total: taches.length, action, etapes: etapes() });
  const boutons = document.querySelectorAll<HTMLButtonElement>("[data-action='tout-analyser']");
  for (const b of boutons) b.disabled = true;
  enCours = (async () => {
    for (const vague of VAGUES) {
      for (const t of vague) etats.set(t, "en-cours");
      avancer(vague.map((t) => t.nom).join(", "));
      await Promise.all(
        vague.map(async (t) => {
          try {
            await t.lancer();
            etats.set(t, "fait");
          } catch {
            // Une analyse en échec n'arrête pas les autres.
            etats.set(t, "echec");
          }
          avancer(vague.filter((x) => etats.get(x) === "en-cours").map((x) => x.nom).join(", "));
        }),
      );
    }
    const echecs = [...etats.values()].filter((e) => e === "echec").length;
    activite.avancer({ etapes: etapes() });
    activite.terminer({
      titre: echecs ? `${taches.length - echecs} analyses sur ${taches.length}` : "Tout est analysé",
      ton: echecs ? "erreur" : "succes",
      resume: echecs
        ? `${echecs} ${pluriel(echecs, "analyse n’a pas abouti", "analyses n’ont pas abouti")} : ouvrez son écran pour la relancer.`
        : "Les compteurs de la navigation montrent ce qui attend dans chaque écran. Mises à jour et exclusions de Defender : à leur bouton.",
    });
  })().finally(() => {
    enCours = null;
    for (const b of boutons) b.disabled = false;
  });
  return enCours;
}
