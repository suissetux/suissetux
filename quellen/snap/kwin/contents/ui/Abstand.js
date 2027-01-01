// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Wann die Andockleiste beim Ziehen erscheint. SPDX-License-Identifier: GPL-3.0-or-later
.pragma library

// 1 cm in logischen Bildpunkten. dichte = Bildpunkte je Millimeter laut Bildschirm.
// Fernseher, Projektoren und virtuelle Bildschirme melden oft keine oder falsche Masse: dann gilt der übliche Wert von 96 dpi.
function zentimeter(dichte) {
    const px = dichte * 10;
    return px >= 20 && px <= 120 ? px : 37.8;
}

// vorher: { near, expanded }; oben: Abstand Fensteroberkante zum oberen Bildschirmrand; zeiger: Abstand des Mauszeigers
// Erscheinen darf die Leiste nur, wenn die Fensteroberkante höchstens 1 cm vom Rand entfernt ist.
// Ist sie schon aufgeklappt, bleibt sie offen, solange der Zeiger darin eine Zone auswählt.
function stand(vorher, oben, cm, zeigerDrin, zeiger, leistenHoehe) {
    const nah = oben <= cm;
    const offen = vorher.expanded ? (zeigerDrin || zeiger < leistenHoehe + 44) : (nah && zeigerDrin);
    return { near: !offen && nah, expanded: offen };
}
