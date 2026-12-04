// Vite transforme les modules au premier appel : sous Windows, à froid, la première page met
// jusqu'à 30 s. On la demande une fois avant les tests, pour que le premier lot (lancé en
// parallèle) ne dépasse pas son délai.
export default async function prechauffer() {
  const base = "http://localhost:1421";
  for (const chemin of ["/", "/@vite/client", "/src/main.ts"]) {
    for (let essai = 0; essai < 5; essai++) {
      try {
        await fetch(base + chemin, { signal: AbortSignal.timeout(120_000) });
        break;
      } catch {
        // Serveur pas encore prêt : on réessaie.
        await new Promise((r) => setTimeout(r, 1000));
      }
    }
  }
}
