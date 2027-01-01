// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// gjs abstand.js <pfad zu Abstand.js>: prüft die Regel „erst ab 1 cm“
const { GLib } = imports.gi; const A = new Function(new TextDecoder().decode(GLib.file_get_contents(ARGV[0])[1]).replace('.pragma library', '') + ';return {zentimeter,stand}')();
let n = 0; const gleich = (a, b) => { ++n; if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`Fall ${n}: ${JSON.stringify(a)} statt ${JSON.stringify(b)}`); };
const zu = { near: false, expanded: false }, auf = { near: false, expanded: true }, cm = 40;
gleich(Math.round(A.zentimeter(3840 / 700)), 55); gleich(A.zentimeter(0), 37.8); gleich(A.zentimeter(1920 / 16), 37.8); // echte Masse, keine Angabe, Unsinn
gleich(A.stand(zu, 41, cm, true, 60, 100), zu);                              // mehr als 1 cm: nichts, auch wenn der Zeiger dort ist
gleich(A.stand(zu, 40, cm, false, 60, 100), { near: true, expanded: false }); // genau 1 cm: erscheint
gleich(A.stand(zu, -8, cm, true, 5, 100), auf);                              // über den Rand gezogen, Zeiger in der Leiste
gleich(A.stand(auf, 90, cm, true, 110, 100), auf);                           // Zone wählen: bleibt offen
gleich(A.stand(auf, 300, cm, false, 320, 100), zu);                          // weggezogen: verschwindet
print(`Andockregel: ${n} Fälle gut`);
