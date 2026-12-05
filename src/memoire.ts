// Mémoire de la fenêtre (spec 026) : préférences d'affichage gardées d'un lancement à l'autre,
// dans le stockage local, comme le thème. Rien de ce que le cœur accepte n'en dépend.

export function lire<T>(cle: string, defaut: T): T {
  try {
    const v = localStorage.getItem(cle);
    return v === null ? defaut : (JSON.parse(v) as T);
  } catch {
    return defaut;
  }
}

export function ecrire(cle: string, valeur: unknown) {
  try {
    localStorage.setItem(cle, JSON.stringify(valeur));
  } catch {
    // Stockage plein ou refusé : la préférence vaut pour cette session seulement.
  }
}
