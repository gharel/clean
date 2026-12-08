/**
 * « Copier » partout dans la fenêtre : un bouton `data-copier="id"` copie le texte de l'élément
 * `id` (une commande que vous lancez vous-même : Clean ne la lance jamais). Un seul écouteur.
 */
export function brancherCopie() {
  document.addEventListener("click", (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-copier]");
    if (!b?.dataset.copier) return;
    const texte = document.getElementById(b.dataset.copier)?.textContent ?? "";
    const avant = b.dataset.texteAvant ?? b.textContent ?? "";
    b.dataset.texteAvant = avant;
    void navigator.clipboard
      .writeText(texte)
      .then(() => (b.textContent = "Copié"))
      .catch(() => (b.textContent = "Copie impossible\u00a0: sélectionnez le texte"))
      .finally(() => setTimeout(() => (b.textContent = avant), 2500));
  });
}
