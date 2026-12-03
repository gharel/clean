// Le vrai cœur, par les commandes Tauri. En mode « essai », Vite remplace ce module par
// api-simulee.ts (voir vite.config.ts).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  Api,
  AvanceeDisque,
  Avancement,
  DoublonsVue,
  LigneMesure,
  MesureSauvee,
  RapportCompactage,
  RapportVue,
  ResumeDisque,
} from "./types";

async function avecEvenement<T, E>(nom: string, rappel: (e: E) => void, action: () => Promise<T>): Promise<T> {
  const arreter = await listen<E>(nom, (e) => rappel(e.payload));
  try {
    return await action();
  } finally {
    arreter();
  }
}

export const api: Api = {
  catalogue: () => invoke("catalogue"),
  derniereMesure: () => invoke("derniere_mesure"),
  mesurer: (surLigne) =>
    avecEvenement<MesureSauvee, LigneMesure>("mesure-ligne", surLigne, () => invoke("mesurer")),
  espace: () => invoke("espace"),
  etatCorbeille: () => invoke("etat_corbeille"),
  preparer: (choix) => invoke("preparer", { regles: choix }),
  executer: (id, surAvancement) =>
    avecEvenement<RapportVue, Avancement>("avancement", surAvancement, () => invoke("executer", { id })),
  journal: () => invoke("journal"),
  demanderVidage: () => invoke("demander_vidage"),
  viderCorbeille: (jeton) => invoke("vider_corbeille", { jeton }),
  ouvrirCorbeille: () => invoke("ouvrir_corbeille"),
  ouvrirLien: (regle, cle) => invoke("ouvrir_lien", { regle, cle }),
  volumes: () => invoke("volumes"),
  scannerDisque: (volume, surAvancee) =>
    avecEvenement<ResumeDisque, AvanceeDisque>("disque-avancee", surAvancee, () => invoke("scanner_disque", { volume })),
  scanRapide: (volume, surAvancee) =>
    avecEvenement<ResumeDisque | null, AvanceeDisque>("disque-avancee", surAvancee, () => invoke("scan_rapide", { volume })),
  annulerDisque: () => invoke("annuler_disque"),
  niveauDisque: (generation, noeud) => invoke("niveau_disque", { generation, noeud }),
  ouvrirExplorateur: (generation, noeud) => invoke("ouvrir_explorateur", { generation, noeud }),
  reglages: () => invoke("reglages"),
  ajouterDossier: (liste) => invoke("ajouter_dossier", { liste }),
  retirerDossier: (liste, index) => invoke("retirer_dossier", { liste, index }),
  reglerDelai: (jours) => invoke("regler_delai", { jours }),
  reglerScanOuverture: (actif) => invoke("regler_scan_ouverture", { actif }),
  agrandirCorbeille: (go) => invoke("agrandir_corbeille", { go }),
  preparerCompactage: (disque) => invoke("preparer_compactage", { disque }),
  compacter: (id, surEtape) =>
    avecEvenement<RapportCompactage, string>("compactage", surEtape, () => invoke("compacter", { id })),
  preparerDocker: () => invoke("preparer_docker"),
  nettoyerDocker: (id) => invoke("nettoyer_docker", { id }),
  chercherDoublons: (generation, surAvancee) =>
    avecEvenement<DoublonsVue, AvanceeDisque>("doublons-avancee", surAvancee, () => invoke("chercher_doublons", { generation })),
  annulerDoublons: () => invoke("annuler_doublons"),
  preparerDoublons: (copies) => invoke("preparer_doublons", { copies }),
  grosFichiers: (generation, nombre) => invoke("gros_fichiers", { generation, nombre }),
  reglerRappel: (actif) => invoke("regler_rappel", { actif }),
};
