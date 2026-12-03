// Thème choisi, appliqué avant le premier affichage (règle commune des outils).
(function () {
  try {
    var t = JSON.parse(localStorage.getItem('skazy-outils:theme'));
    if (t === 'light' || t === 'dark') document.documentElement.dataset.theme = t;
  } catch (e) {}
})();
