// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// SuisseTux Snap – Texte. Schlüssel ist der deutsche Text; andere Sprachen bekommen Englisch.
.pragma library

const buch = {
    "Andockhilfe": { en: "Snap assist", fr: "Assistant d’ancrage", it: "Assistente di ancoraggio" },
    "Andocklayouts": { en: "Snap layouts", fr: "Dispositions d’ancrage", it: "Layout di ancoraggio" },
    "Andocklayouts anzeigen": { en: "Show snap layouts", fr: "Afficher les dispositions d’ancrage", it: "Mostra i layout di ancoraggio" },
    "Zone wählen (1–%1)": { en: "Choose zone (1–%1)", fr: "Choisir une zone (1–%1)", it: "Scegli zona (1–%1)" },
    "Hier ablegen": { en: "Drop here", fr: "Déposer ici", it: "Rilascia qui" },
    "Diese Zone füllen": { en: "Fill this zone", fr: "Remplir cette zone", it: "Riempi questa zona" },
    "Fenster ersetzen": { en: "Replace window", fr: "Remplacer la fenêtre", it: "Sostituisci finestra" },
    "Fenster schliessen": { en: "Close window", fr: "Fermer la fenêtre", it: "Chiudi finestra" },
    "Fenster anklicken oder in eine Zone ziehen": { en: "Click a window or drag it into a zone", fr: "Cliquer sur une fenêtre ou la faire glisser dans une zone", it: "Fare clic su una finestra o trascinarla in una zona" },
    "Vorschau": { en: "Preview", fr: "Aperçu", it: "Anteprima" },
    "Fertig": { en: "Done", fr: "Terminé", it: "Fine" }
};

function sprache() {
    const liste = Qt.locale().uiLanguages || [];
    for (let i = 0; i < liste.length; ++i) {
        const kurz = String(liste[i]).slice(0, 2).toLowerCase();
        if (["de", "en", "fr", "it"].indexOf(kurz) >= 0) {
            return kurz;
        }
    }
    return "en";
}

function t(deutsch) {
    const e = buch[deutsch];
    return (e && e[sprache()]) || deutsch;
}
