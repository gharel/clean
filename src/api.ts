// Le vrai cœur, par les commandes Tauri. En mode « essai », Vite remplace ce module par
// api-simulee.ts (voir vite.config.ts).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ApercuVue,
  Api,
  AvanceeApercu,
  AvanceeDisque,
  AvanceeMiseAJourClean,
  AvanceeVidage,
  Avancement,
  DesinstallationVue,
  DoublonsVue,
  EtapeMiseAJour,
  LigneMesure,
  MesureSauvee,
  RapportCompactage,
  RapportVue,
  ResumeDisque,
  ResumeMisesAJour,
  TailleProgramme,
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
  icones: (cles) => invoke("icones", { cles }),
  catalogue: () => invoke("catalogue"),
  derniereMesure: () => invoke("derniere_mesure"),
  mesurer: (surLigne) =>
    avecEvenement<MesureSauvee, LigneMesure>("mesure-ligne", surLigne, () => invoke("mesurer")),
  espace: () => invoke("espace"),
  etatCorbeille: () => invoke("etat_corbeille"),
  preparer: (choix, laisser = false, surAvancee = () => {}) =>
    avecEvenement<ApercuVue, AvanceeApercu>("apercu-avancee", surAvancee, () =>
      invoke("preparer", { regles: choix, laisser }),
    ),
  fermerBloquants: (id) => invoke("fermer_bloquants", { id }),
  laisserDeCote: (id) => invoke("laisser_de_cote", { id }),
  reverifier: (id) => invoke("reverifier_apercu", { id }),
  executer: (id, surAvancement) =>
    avecEvenement<RapportVue, Avancement>("avancement", surAvancement, () => invoke("executer", { id })),
  journal: () => invoke("journal"),
  demanderVidage: () => invoke("demander_vidage"),
  viderCorbeille: (jeton, surAvancee = () => {}) =>
    avecEvenement<number, AvanceeVidage>("vidage-avancee", surAvancee, () => invoke("vider_corbeille", { jeton })),
  ouvrirCorbeille: () => invoke("ouvrir_corbeille"),
  ouvrirLien: (regle, cle) => invoke("ouvrir_lien", { regle, cle }),
  ouvrirEmplacement: (regle, cle) => invoke("ouvrir_emplacement", { regle, cle }),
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
  reglerConservation: (jours) => invoke("regler_conservation", { jours }),
  reglerScanOuverture: (actif) => invoke("regler_scan_ouverture", { actif }),
  verifierMiseAJourClean: (ouverture) => invoke("verifier_mise_a_jour_clean", { ouverture }),
  installerMiseAJourClean: (surAvancee) =>
    avecEvenement<void, AvanceeMiseAJourClean>("maj-clean-avancee", surAvancee, () => invoke("installer_mise_a_jour_clean")),
  ouvrirPageVersion: () => invoke("ouvrir_page_version"),
  reglerVerifMajClean: (actif) => invoke("regler_verif_maj_clean", { actif }),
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
  bilan: () => invoke("bilan"),
  santeDisques: () => invoke("sante_disques"),
  programmes: () => invoke("programmes"),
  mesurerProgrammes: (surTaille) =>
    avecEvenement<void, TailleProgramme>("programme-taille", surTaille, () => invoke("mesurer_programmes")),
  desinstallerProgramme: (id) => invoke<DesinstallationVue>("desinstaller_programme", { id }),
  ouvrirDossierProgramme: (id) => invoke("ouvrir_dossier_programme", { id }),
  inscriptionsSecurite: () => invoke("inscriptions_securite"),
  verifierProgramme: (id) => invoke("verifier_programme", { id }),
  restesProgramme: (id) => invoke("restes_programme", { id }),
  preparerRestes: (id, cles) => invoke("preparer_restes", { id, cles }),
  demarrage: () => invoke("demarrage"),
  reglerDemarrage: (id, activer) => invoke("regler_demarrage", { id, activer }),
  reglerDemarrageEleve: (ids, activer) => invoke("regler_demarrage_eleve", { ids, activer }),
  lotDemarrage: (activer) => invoke("lot_demarrage", { activer }),
  retirerDemarrage: (id) => invoke("retirer_demarrage", { id }),
  remettreDemarrage: (id) => invoke("remettre_demarrage", { id }),
  depots: () => invoke("depots"),
  nettoyerDepots: (cles) => invoke("nettoyer_depots", { cles }),
  remettreBranche: (cle) => invoke("remettre_branche", { cle }),
  chercherSecrets: () => invoke("chercher_secrets"),
  annulerSecrets: () => invoke("annuler_secrets"),
  etatDefender: () => invoke("etat_defender"),
  lireExclusions: () => invoke("lire_exclusions"),
  ports: () => invoke("ports"),
  ouvrirDossierSecurite: (cle) => invoke("ouvrir_dossier_securite", { cle }),
  chercherLogiciels: (accepterSources) => invoke("chercher_logiciels", { accepterSources }),
  annulerLogiciels: () => invoke("annuler_logiciels"),
  nePlusProposer: (id, oui) => invoke("ne_plus_proposer", { id, oui }),
  mettreAJourLogiciels: (ids, accepterLicences, surEtape) =>
    avecEvenement<ResumeMisesAJour, EtapeMiseAJour>("mise-a-jour-etape", surEtape, () =>
      invoke("mettre_a_jour_logiciels", { ids, accepterLicences }),
    ),
  arreterMisesAJour: () => invoke("arreter_mises_a_jour"),
  chercherPilotes: () => invoke("chercher_pilotes"),
  annulerPilotes: () => invoke("annuler_pilotes"),
  mesurerVitesse: (processus) => invoke("mesurer_vitesse", { processus }),
  annulerVitesse: () => invoke("annuler_vitesse"),
  ouvrirOutil: (outil) => invoke("ouvrir_outil", { outil }),
  faireGesteVitesse: (geste) => invoke("faire_geste_vitesse", { geste }),
  lireDureeDemarrage: () => invoke("lire_duree_demarrage"),
};
