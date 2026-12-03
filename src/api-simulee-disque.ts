// Faux disque pour le mode « essai » (spec 005) : un arbre anonymisé, construit en mémoire.
// `?scenario=charge` ajoute un dossier de 5 000 éléments (test de charge de la carte et de la
// liste) ; `?scenario=lent` fait durer l'analyse jusqu'à ce qu'on l'arrête ; `?scenario=uac-refusee`
// refuse l'invite du scan rapide (spec 006).
import type { AvanceeDisque, ElementDisque, Famille, GenreDisque, NiveauDisque, ResumeDisque, VolumeDisque } from "./types";

const GO = 1024 ** 3;
const MO = 1024 ** 2;
const scenario = new URLSearchParams(location.search).get("scenario") ?? "normal";
const attendre = (ms: number) => new Promise((r) => setTimeout(r, ms));
const jours = (n: number) => Math.floor(Date.now() / 1000) - n * 86400;

interface Faux {
  id: number;
  parent: number;
  nom: string;
  genre: GenreDisque;
  taille: number;
  modifie: number;
  illisible?: boolean;
  regle?: [string, Famille];
  enfants: Faux[];
}

const tous: Faux[] = [];

function f(nom: string, taille: number, age = 30): Faux {
  return { id: 0, parent: -1, nom, genre: "fichier", taille, modifie: jours(age), enfants: [] };
}
function d(nom: string, enfants: Faux[], regle?: [string, Famille]): Faux {
  return { id: 0, parent: -1, nom, genre: "dossier", taille: 0, modifie: 0, enfants, ...(regle ? { regle } : {}) };
}
function lien(nom: string): Faux {
  return { id: 0, parent: -1, nom, genre: "lien", taille: 0, modifie: jours(900), enfants: [] };
}

function photos(n: number): Faux[] {
  return Array.from({ length: n }, (_, i) => f(`photo-${String(i + 1).padStart(4, "0")}.jpg`, (2 + ((i * 37) % 9)) * MO, 200 + i));
}

function construire(): Faux {
  const charge =
    scenario === "charge"
      ? [
          d("Gros dossier", [
            ...Array.from({ length: 4950 }, (_, i) => f(`fichier-${i}.bin`, ((i * 7919) % 10007) * 1024 + 4096, i % 400)),
            ...Array.from({ length: 50 }, (_, i) =>
              d(`sous-dossier-${i}`, Array.from({ length: 40 }, (_, j) => f(`f-${j}.bin`, (j + 1) * 3 * MO))),
            ),
          ]),
        ]
      : [];
  return d("C:\\", [
    d("Users", [
      d("Utilisateur", [
        d("AppData", [
          d("Local", [
            d("npm-cache", [d("_cacache", [f("index-v5", 900 * MO, 5)])], ["npm", "dev"]),
            d("Temp", [f("vieux.tmp", 3.2 * GO, 60), d("claude", [f("sortie.txt", 8.1 * GO, 1)])], ["temp", "systeme"]),
            d("uv", [d("cache", [f("archive-v0", 22.9 * GO, 2)])], ["uv", "dev"]),
            d("ms-playwright", [d("chromium-1200", [f("chrome.exe", 3.1 * GO, 120)])], ["playwright", "dev"]),
            d("Google", [d("DriveFS", [f("content_cache", 91.3 * GO, 0)], ["google-drive", "sync"])]),
          ]),
          d("Roaming", [d("Claude", [d("Cache", [f("data_0", 1.2 * GO, 0)], ["caches-applis", "nav"]), f("config.json", 4096, 1)])]),
        ]),
        d("www", [
          d("projet-rust", [d("target", [f("app.exe", 61.4 * GO, 2)], ["rust-target", "dev"]), f("Cargo.toml", 1024, 2)]),
          d("site", [d("node_modules", [f("paquets", 1.8 * GO, 40)], ["node-modules", "dev"]), f("package.json", 2048, 40)]),
        ]),
        d(".cache", [d("huggingface", [d("hub", [f("modele.gguf", 39.1 * GO, 1)])], ["huggingface", "ia"])]),
        d("Images", photos(300)),
        d("Vidéos", [f("export-final.mp4", 8.4 * GO, 400), f("brouillon.mp4", 2.2 * GO, 420)]),
        d("Documents", [f("rapport.pdf", 3 * MO, 10)]),
        ...charge,
      ]),
      d("Public", [f("desktop.ini", 1024, 900)]),
    ]),
    d("Windows", [d("System32", [f("ntoskrnl.exe", 12 * MO, 30), d("DriverStore", [f("pilotes", 4.1 * GO, 30)])]), d("WinSxS", [f("composants", 9.8 * GO, 30)])]),
    d("Program Files", [d("Appli A", [f("appli.exe", 1.4 * GO, 90)]), d("Appli B", [f("appli.exe", 820 * MO, 300)])]),
    { ...d("System Volume Information", []), illisible: true },
    lien("Documents and Settings"),
    f("hiberfil.sys", 25.4 * GO, 0),
    f("pagefile.sys", 4 * GO, 0),
  ]);
}

function numeroter(n: Faux, parent: number): number {
  n.id = tous.length;
  n.parent = parent;
  tous.push(n);
  let taille = n.genre === "fichier" ? n.taille : 0;
  let modifie = n.modifie;
  for (const e of n.enfants) {
    taille += numeroter(e, n.id);
    modifie = Math.max(modifie, e.modifie);
  }
  n.taille = taille;
  n.modifie = modifie;
  return taille;
}

const racine = construire();
numeroter(racine, -1);
const fichiers = tous.filter((n) => n.genre === "fichier").length;
const dossiers = tous.filter((n) => n.genre === "dossier").length;
let generation = 0;
let arreter = false;

function couverture(n: Faux): [string, Famille] | null {
  for (let c: Faux | undefined = n; c; c = tous[c.parent]) if (c.regle) return c.regle;
  return null;
}

const tries = (n: Faux) => [...n.enfants].sort((a, b) => b.taille - a.taille);

export const disqueSimule = {
  async volumes(): Promise<VolumeDisque[]> {
    return [
      { racine: "C:\\", ntfs: true },
      { racine: "D:\\", ntfs: false },
    ];
  },
  async scanner(volume: string, surAvancee: (a: AvanceeDisque) => void): Promise<ResumeDisque> {
    if (!/^[A-Za-z]:\\?$/.test(volume)) throw `Clean ne parcourt pas ce volume : « ${volume} » n’est pas un volume.`;
    arreter = false;
    const etapes = scenario === "lent" ? 400 : 6;
    let i = 0;
    for (; i < etapes && !arreter; i++) {
      await attendre(80);
      const part = (i + 1) / (etapes === 400 ? 40 : etapes);
      surAvancee({
        fichiers: Math.floor(Math.min(1, part) * 3_147_000),
        taille: Math.floor(Math.min(1, part) * racine.taille),
        dossiers: Math.floor(Math.min(1, part) * 560_000),
        en_cours: String.raw`C:\Users\Utilisateur\AppData\Local\Temp`,
        lus: 0,
        a_lire: 0,
      });
    }
    generation++;
    return {
      generation,
      racine: "C:\\",
      taille: racine.taille,
      fichiers: scenario === "charge" ? 2_000_000 : fichiers,
      dossiers,
      illisibles: 1,
      liens: 1,
      complet: !arreter,
      duree_ms: 21_200,
      rapide: false,
      date: Math.floor(Date.now() / 1000),
      rejetes: 0,
    };
  },
  async rapide(volume: string, surAvancee: (a: AvanceeDisque) => void): Promise<ResumeDisque | null> {
    if (!/^[A-Za-z]:\\?$/.test(volume)) throw `Clean ne parcourt pas ce volume : « ${volume} » n’est pas un volume.`;
    if (volume.toUpperCase().startsWith("D")) throw "Le scan rapide n’a pas abouti : D:\\ n’est pas en NTFS.";
    await attendre(150);
    if (scenario === "uac-refusee") return null;
    arreter = false;
    const total = 3_800 * MO;
    for (let i = 1; i <= 5 && !arreter; i++) {
      await attendre(80);
      surAvancee({ fichiers: i * 630_000, taille: 0, dossiers: 0, en_cours: "C:\\ (table des fichiers)", lus: (total * i) / 5, a_lire: total });
    }
    if (arreter) return null;
    generation++;
    return {
      generation,
      racine: "C:\\",
      taille: racine.taille,
      fichiers,
      dossiers,
      illisibles: 0,
      liens: 1,
      complet: true,
      duree_ms: 3_100,
      rapide: true,
      date: Math.floor(Date.now() / 1000),
      rejetes: 0,
    };
  },
  async annuler(): Promise<void> {
    arreter = true;
  },
  async niveau(gen: number, noeud: number): Promise<NiveauDisque> {
    if (gen !== generation) throw "Cette analyse a été remplacée par une plus récente.";
    const n = tous[noeud];
    if (!n) throw "Élément inconnu : relancez l’analyse.";
    if (n.genre !== "dossier") throw "Cet élément n’est pas un dossier.";
    const fil: { noeud: number; nom: string }[] = [];
    for (let c: Faux | undefined = n; c; c = tous[c.parent]) fil.unshift({ noeud: c.id, nom: c.nom });
    const liste = tries(n);
    const elements: ElementDisque[] = liste.slice(0, 5000).map((e) => {
      const r = couverture(e);
      return {
        noeud: e.id,
        nom: e.nom,
        genre: e.genre,
        taille: e.taille,
        modifie: e.modifie,
        illisible: !!e.illisible,
        exclu: false,
        nombre: e.enfants.length,
        regle: r?.[0] ?? null,
        famille: r?.[1] ?? null,
        sous: tries(e)
          .slice(0, 40)
          .map((s) => ({ nom: s.nom, taille: s.taille, genre: s.genre })),
      };
    });
    const reste = liste.slice(5000);
    return {
      generation: gen,
      noeud,
      chemin: fil.map((x) => x.nom).join("\\").replace("\\\\", "\\"),
      fil,
      taille: n.taille,
      elements,
      autres: reste.length,
      autres_taille: reste.reduce((s, e) => s + e.taille, 0),
    };
  },
};
