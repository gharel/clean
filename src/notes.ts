// Code commun de la fenêtre « Notes de version » : la version la plus récente d’abord, ouverte, puis les précédentes
// repliées. Fichier maître : perso/socle/notes.ts (styles : notes.css). Chaque appli en garde une copie identique, sans la
// modifier ; toute évolution se fait ici puis se recopie (vérifier avec cmp). Pages sans construction : notes.js, tiré de
// ce fichier. Aucune dépendance, aucun framework ; rien n’est écrit en HTML brut.

export interface NoteVersion {
  version: string;
  /** Date en clair : « 23 décembre 2026 ». */
  date: string;
  /** Une phrase par nouveauté, du point de vue de l’utilisateur, la plus importante d’abord. */
  points: string[];
}

function el(nom: string, classe: string, texte?: string): HTMLElement {
  const e = document.createElement(nom);
  if (classe) e.className = classe;
  if (texte !== undefined) e.textContent = texte;
  return e;
}

function liste(points: string[]): HTMLElement {
  const ul = el('ul', 'notes-liste');
  for (const p of points) ul.append(el('li', '', p));
  return ul;
}

/** Ouvre la fenêtre. `notes` va de la version la plus récente à la plus ancienne. */
export function ouvrirNotes(appli: string, notes: NoteVersion[]): void {
  if (document.querySelector('dialog.notes-version')) return;
  const retour = document.activeElement;
  const d = document.createElement('dialog');
  d.className = 'notes-version';
  d.setAttribute('aria-labelledby', 'notes-titre');

  const tete = el('div', 'notes-tete');
  const titre = el('h2', '', 'Notes de version');
  titre.id = 'notes-titre';
  const fermer = el('button', 'notes-fermer', 'Fermer') as HTMLButtonElement;
  fermer.type = 'button';
  fermer.addEventListener('click', () => d.close());
  tete.append(titre, fermer);

  const corps = el('div', 'notes-corps');
  corps.tabIndex = 0;
  corps.setAttribute('role', 'region');
  corps.setAttribute('aria-label', `Nouveautés de ${appli}`);
  const [derniere, ...avant] = notes;
  if (derniere) {
    const s = el('section', 'notes-derniere');
    s.append(
      el('p', 'notes-pastille', 'Dernière version'),
      el('h3', '', `Version ${derniere.version}`),
      el('p', 'notes-date', derniere.date),
      liste(derniere.points),
    );
    corps.append(s);
  }
  if (avant.length > 0) corps.append(el('h3', 'notes-avant', 'Versions précédentes'));
  for (const n of avant) {
    const x = el('details', '');
    const r = el('summary', '');
    r.append(el('span', '', `Version ${n.version}`), el('span', 'notes-date', n.date));
    x.append(r, liste(n.points));
    corps.append(x);
  }

  d.append(tete, corps);
  d.addEventListener('click', (e) => {
    if (e.target === d) d.close();
  });
  d.addEventListener('close', () => {
    d.remove();
    if (retour instanceof HTMLElement) retour.focus();
  });
  document.body.append(d);
  d.showModal();
  fermer.focus();
}
