// Notes de version montrées dans l'appli (Réglages, « Notes de version »), la plus récente d'abord.
// À chaque version : son entrée en tête, écrite pour l'utilisateur, 8 points au plus ; les 10
// dernières versions suffisent. Le détail reste dans CHANGELOG.md.
import type { NoteVersion } from "./notes";

export const NOTES: NoteVersion[] = [
  {
    version: "0.18.3",
    date: "27 décembre 2026",
    points: [
      "Journal et corbeille\u00a0: le total de l’historique compte vos nettoyages, et non plus chaque emplacement vidé.",
      "Le bas du menu dit aussi que Clean demande à GitHub, à l’ouverture et si vous l’avez accepté, s’il existe une nouvelle version.",
      "Les conseils de Vitesse, du Démarrage et de Sécurité ont la bonne apostrophe partout.",
      "Clean passe à une version à jour de l’un de ses composants internes.",
    ],
  },
  {
    version: "0.18.2",
    date: "24 décembre 2026",
    points: [
      "Sécurité\u00a0: «\u00a0Tout vérifier\u00a0» ne dit plus «\u00a0Rien à signaler\u00a0» quand une recherche a échoué ou a été arrêtée. Il affiche «\u00a0Vérification incomplète\u00a0» et dit ce qui manque.",
      "Il signale aussi les fichiers non lus et les exclusions de Defender pas encore lues, et compte les exclusions larges.",
      "Bilan\u00a0: «\u00a0Tout analyser\u00a0» compte comme non abouties une recherche de secrets ou une lecture des ports qui ont échoué.",
    ],
  },
  {
    version: "0.18.1",
    date: "24 décembre 2026",
    points: [
      "Mises à jour\u00a0: dès que vous changez une case, l’aperçu ouvert se referme. Clean ne lance plus la mise à jour d’un programme que vous venez de décocher.",
      "Démarrage\u00a0: l’aperçu qui règle plusieurs entrées se referme quand vous changez un interrupteur, pour ne régler que les entrées affichées.",
    ],
  },
  {
    version: "0.18.0",
    date: "24 décembre 2026",
    points: [
      "Nettoyage et Doublons\u00a0: dès que vous changez une case, l’aperçu ouvert se referme. Clean ne peut plus mettre à la corbeille un élément que vous venez de décocher.",
      "Pendant l’aperçu, «\u00a0Modifier la sélection\u00a0» et «\u00a0Mettre à la corbeille\u00a0» restent visibles en bas de l’écran, sans parcourir toute la liste.",
      "Après un nettoyage, Clean rappelle que la place se libère au vidage de la corbeille, et un bouton vous y mène.",
      "Sécurité\u00a0: «\u00a0Tout vérifier\u00a0» compte aussi les secrets à surveiller\u00a0; «\u00a0Rien à signaler\u00a0» n’apparaît que s’il n’y en a aucun.",
      "Avant de vider la corbeille, Clean dit que deux de ses gestes sont définitifs\u00a0: celui-ci et le retrait des données inutilisées de Docker.",
      "Fenêtre étroite\u00a0: les textes du Démarrage gardent leur largeur, et les plus gros fichiers montrent leur nom et leur chemin en entier.",
      "À la taille d’ouverture de la fenêtre, le menu de gauche tient sans défiler\u00a0; une taille nulle s’écrit «\u00a00 octet\u00a0».",
      "Nouveau dans les Réglages\u00a0: cette fenêtre, «\u00a0Notes de version\u00a0».",
    ],
  },
  {
    version: "0.17.1",
    date: "23 décembre 2026",
    points: [
      "Vos projets en cours ne sont plus jamais cochés en groupe\u00a0: ils se cochent un par un, avec la mention «\u00a0Projet en cours\u00a0».",
      "Un dossier d’un dépôt git où vous travaillez n’est plus pris pour un projet dormant.",
      "Corbeille presque pleine\u00a0: l’aperçu prévient quand Windows supprimerait définitivement d’anciens éléments, et propose d’agrandir la corbeille.",
      "Le module de mise à jour de Clean ne contient plus un composant inutile qui avait une faille.",
    ],
  },
  {
    version: "0.16.1",
    date: "16 décembre 2026",
    points: ["Programmes\u00a0: l’emplacement s’affiche aussi pour les applis du Store."],
  },
  {
    version: "0.16.0",
    date: "16 décembre 2026",
    points: ["Programmes\u00a0: l’emplacement de chaque programme s’affiche en clair sur sa ligne."],
  },
  {
    version: "0.15.1",
    date: "11 décembre 2026",
    points: ["Les boutons et les notes en haut des écrans sont mieux alignés."],
  },
  {
    version: "0.15.0",
    date: "10 décembre 2026",
    points: [
      "L’aperçu du Nettoyage, des Doublons, des fichiers laissés et des mises à jour s’ouvre dans l’écran\u00a0: vous pouvez naviguer pendant ce temps.",
      "Nettoyage et Doublons partagent la même barre pour tout cocher et tout décocher, et chaque groupe de doublons garde toujours une copie.",
      "Les recherches de mises à jour des logiciels et des pilotes se distinguent mieux.",
    ],
  },
  {
    version: "0.14.0",
    date: "10 décembre 2026",
    points: [
      "«\u00a0Tout analyser\u00a0», dans le Bilan, lance toutes les analyses de votre PC d’un coup.",
      "Pendant une analyse ou un geste, le menu montre où il en est.",
    ],
  },
];
