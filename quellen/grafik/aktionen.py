# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – Zeichen für Werkzeugleisten und Menüs, im Stil der weissen Zeichen auf den Ordnern: ein kräftiger Strich, runde Enden. Selbst entworfen.
# Raster 24, Strich 2; '|' trennt Striche von gefüllten Teilen. Wird von symbole.py eingebunden; die Farbe folgt dem Farbschema.   SPDX-License-Identifier: GPL-3.0-or-later
BL = 'M6 3h7.500L19 8.500V20a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z'      # Blatt
BO = 'M19 11V8.500L13.500 3H6a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h5'                    # Blatt, unten rechts offen
OR = 'M3 18.500v-13a1 1 0 0 1 1-1h5l2.500 3H20a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z'
OO = 'M21 11V8.500a1 1 0 0 0-1-1h-8.500L9 4.500H4a1 1 0 0 0-1 1v13a1 1 0 0 0 1 1h7'
TA = 'M4 4h16a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z'     # Tafel
KR = 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z'
LU = 'M10.500 3.500a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM15.700 15.700l5 5'
SI = 'M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6z'
LA = 'M4 9.500v5h3.500l5 4v-13l-5 4z'
PLU, MIN, KLX, HAK = 'M17.500 14v7M14 17.500h7', 'M14 17.500h7', 'M15 15l5.500 5.500M20.500 15L15 20.500', 'M13.500 17.500l2.500 2.500 5-5'
def pkt(*z): return ''.join(f'M{x-r} {y}a{r} {r} 0 1 1 {2*r} 0 {r} {r} 0 1 1 {-2*r} 0z' for x, y, r in z)
Z = {
 # Blätter und Ordner
 'blatt': BL + 'M13 3v6h6', 'blatt-neu': BO + 'M13 3v6h6' + PLU, 'blatt-text': BL + 'M8.500 12.500h7M8.500 16.500h7', 'blatt-weg': BO + 'M13 3v6h6' + KLX, 'blatt-gut': BO + 'M13 3v6h6' + HAK,
 'blatt-raus': BO + 'M13 3v6h6M13 17.500h8M18 14.500l3 3-3 3', 'blatt-rein': BO + 'M13 3v6h6M21 17.500h-8M16 14.500l-3 3 3 3', 'blatt-lupe': BO + 'M15.500 13a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM18 18l3 3', 'blatt-info': BO + 'M13 3v6h6M17.500 17v4|' + pkt((17.5, 13.8, 1.3)),
 'blaetter': 'M8 3h7l4 4v9a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM15 21H5a1 1 0 0 1-1-1V8', 'blatt-tausch': BO + 'M13.500 15.500H21M19 13.500l2 2-2 2M21 20h-7.500', 'blatt-code': BL + 'M10 11.500L7.500 14l2.500 2.500M14 11.500l2.500 2.500-2.500 2.500', 'blatt-stift': BO + 'M13.500 20.500l.6-2.700 5-5 2.100 2.100-5 5z',
 'ordner': OR, 'ordner-neu': OO + PLU, 'ordner-offen': 'M5.500 19.500H18a1.500 1.500 0 0 0 1.400-1l2.200-6.500a.8.800 0 0 0-.8-1H7.500a1.500 1.500 0 0 0-1.400 1zM5.500 19.500A2 2 0 0 1 3 17.500V5.500a1 1 0 0 1 1-1h4.500l2.500 3h7a1 1 0 0 1 1 1V11', 'ordner-stern': OO + 'M17 12.500l1.300 2.700 2.900.4-2.100 2 .5 2.900-2.600-1.400-2.600 1.400.5-2.900-2.100-2 2.900-.4z', 'ordner-sync': OO + 'M20.500 16a3.500 3.500 0 0 0-6-1.200M14.500 19a3.500 3.500 0 0 0 6 1.200M14.300 12.800v2.200h2.200M20.700 22.200V20h-2.200', 'ordner-stapel': 'M6 4h12M4.500 8h15M4 12h16a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1z',
 'sichern': 'M5 3.500h11.500L20.500 7.500V19.500a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V4.500a1 1 0 0 1 1-1zM8 3.500V8.500h7V3.500M8 20.500V14h8.500v6.500', 'sichern-als': 'M20.500 10V7.500L16.500 3.500H5a1 1 0 0 0-1 1v15a1 1 0 0 0 1 1h5.500M8 3.500V8.500h7V3.500M13 20.500l.6-2.900 5.200-5.200 2.300 2.300-5.200 5.200z', 'sichern-alle': 'M8 3h9l4 4v8a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM10.500 3v3.500h5M3 8v11a1 1 0 0 0 1 1h12',
 'drucken': 'M7 8V3h10v5M7 17H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1h16a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-3M7 14h10v7H7z', 'scannen': 'M4 10.500L19 4M4 11h16a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1zM7 15h7', 'teilen': 'M8.200 10.700l7.600-4M8.200 13.300l7.600 4M5.500 9.200a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600zM18.500 2.700a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600zM18.500 15.700a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600z',
 'senden': 'M3.500 4.500L21 12 3.500 19.500 6 12zM6 12h7.500', 'klammer': 'M19.500 11.500l-7.800 7.800a4.700 4.700 0 0 1-6.700-6.700l8.300-8.300a3.200 3.200 0 0 1 4.500 4.500l-8 8a1.600 1.600 0 0 1-2.300-2.300l7-7', 'brief': 'M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM3.500 6.500l8.500 7 8.500-7', 'brief-neu': 'M21 11V6a1 1 0 0 0-1-1H4a1 1 0 0 0-1 1v12a1 1 0 0 0 1 1h7M3.500 6.500l8.500 7 8.500-7' + PLU, 'antwort-alle': 'M8 6L3 11l5 5M13 6l-5 5 5 5M8 11h7a6 6 0 0 1 6 6v2',
 # Bearbeiten
 'kopieren': 'M10 8h9a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1zM5.500 16H5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1v.5', 'ausschneiden': 'M6 4l11 12.500M18 4L7 16.500M6 15.500a2.700 2.700 0 1 0 0 5.400 2.700 2.700 0 0 0 0-5.400zM18 15.500a2.700 2.700 0 1 0 0 5.400 2.700 2.700 0 0 0 0-5.400z', 'einfuegen': 'M8.500 4.500H5a1 1 0 0 0-1 1V20a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1V5.500a1 1 0 0 0-1-1h-3.500M9 3h6v4H9zM8 12h8M8 16h5',
 'eimer': 'M4 6.500h16M9 6.500V3.500h6v3M6 6.500l1 13.500a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1l1-13.500M10 11v5.500M14 11v5.500', 'eimer-leeren': 'M4 6.500h16M9 6.500V3.500h6v3M6 6.500l1 13.500a1 1 0 0 0 1 1h3M18 6.500l-.4 5M14.500 15.500l5 5M19.500 15.500l-5 5', 'stift': 'M4 20l1-4.500L16.500 4a1.500 1.500 0 0 1 2.100 0L20 5.400a1.500 1.500 0 0 1 0 2.100L8.500 19zM14 6.500l3.500 3.500', 'umbenennen': 'M13 7H4a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h9M20 7h1v10h-1M16.500 4v16M14.500 3.500a2 2 0 0 1 2 1.500 2 2 0 0 1 2-1.500M14.500 20.500a2 2 0 0 0 2-1.500 2 2 0 0 0 2 1.500M7 12h3',
 'zurueck': 'M8.500 4.500L4 9l4.500 4.500M4 9h10.500a5.500 5.500 0 0 1 0 11H9', 'vor': 'M15.500 4.500L20 9l-4.500 4.500M20 9H9.500a5.500 5.500 0 0 0 0 11H15', 'neu-laden': 'M20 11.500a8 8 0 0 0-14.500-4M4 12.500a8 8 0 0 0 14.500 4M5 3.500v4.500h4.500M19 20.500V16h-4.500', 'reset': 'M4.500 12a7.500 7.500 0 1 0 2.500-5.600L4.500 8.700M4.500 4v5h5', 'leeren': 'M9 5h11a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H9l-6-7zM12.500 9.500l5 5M17.500 9.500l-5 5', 'leeren-r': 'M15 5H4a1 1 0 0 0-1 1v12a1 1 0 0 0 1 1h11l6-7zM11.500 9.500l-5 5M6.500 9.500l5 5', 'besen': 'M20 4l-7 7M10.500 8.500l5 5c-1 4-3.500 6.500-8 7L3.500 16.500c.5-4.500 3-7 7-8zM8 17l2.500-2.500',
 'zeiger': 'M6 3.500l12.500 8.300-5.600 1.200 3.200 6.100-2.700 1.400-3.200-6.100L6 18.300z', 'auswahl': 'M4 7V5a1 1 0 0 1 1-1h2M11 4h2M17 4h2a1 1 0 0 1 1 1v2M20 11v2M20 17v2a1 1 0 0 1-1 1h-2M13 20h-2M7 20H5a1 1 0 0 1-1-1v-2M4 13v-2', 'auswahl-alle': 'M4 7V5a1 1 0 0 1 1-1h2M11 4h2M17 4h2a1 1 0 0 1 1 1v2M20 11v2M20 17v2a1 1 0 0 1-1 1h-2M13 20h-2M7 20H5a1 1 0 0 1-1-1v-2M4 13v-2M8.500 8.500h7v7h-7z', 'auswahl-keine': 'M4 7V5a1 1 0 0 1 1-1h2M11 4h2M17 4h2a1 1 0 0 1 1 1v2M20 11v2M20 17v2a1 1 0 0 1-1 1h-2M13 20h-2M7 20H5a1 1 0 0 1-1-1v-2M4 13v-2M9 9l6 6M15 9l-6 6', 'umkehren': TA + '|M4 20L20 4v15a1 1 0 0 1-1 1z',
 'verschieben': 'M12 3v18M3 12h18M9 5.500L12 3l3 2.500M9 18.500l3 2.500 3-2.500M5.500 9L3 12l2.500 3M18.500 9l2.500 3-2.500 3', 'groesse': 'M20 10V4h-6M4 14v6h6M20 4l-6.500 6.500M4 20l6.500-6.500', 'verweis': 'M10 14a4.200 4.200 0 0 0 6 0l3.500-3.500a4.200 4.200 0 0 0-6-6L12 6M14 10a4.200 4.200 0 0 0-6 0l-3.500 3.500a4.200 4.200 0 0 0 6 6L12 18', 'extern': 'M13 4h7v7M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5', 'tauschen': 'M4 8h15M15.500 4.500L19 8l-3.500 3.500M20 16H5M8.500 12.500L5 16l3.500 3.500',
 # Rechnen und Bestätigen
 'plus': 'M12 5v14M5 12h14', 'minus': 'M5 12h14', 'kreuz': 'M6 6l12 12M18 6L6 18', 'haken': 'M4.500 12.500l5 5L19.500 7', 'halt': KR + 'M9 9l6 6M15 9l-6 6', 'verboten': KR + 'M5.700 5.700l12.600 12.600', 'gut': KR + 'M8 12.500l3 3 5.500-6', 'info': KR + 'M12 11v5.500|' + pkt((12, 7.7, 1.3)), 'frage': KR + 'M9.300 9.500a2.700 2.700 0 1 1 4 2.400c-.9.500-1.300 1-1.300 2|' + pkt((12, 16.9, 1.3)), 'achtung': 'M12 4L21.500 20h-19zM12 10v4.500|' + pkt((12, 17.200, 1.2)),
 # Pfeile
 'hoch': 'M12 20V5M5.500 11.500L12 5l6.500 6.500', 'runter': 'M12 4v15M5.500 12.500L12 19l6.500-6.500', 'links': 'M20 12H5M11.500 5.500L5 12l6.500 6.500', 'rechts': 'M4 12h15M12.500 5.500L19 12l-6.500 6.500', 'w-hoch': 'M5.500 15.500L12 9l6.500 6.500', 'w-runter': 'M5.500 9l6.500 6.500L18.500 9', 'w-links': 'M15 5.500L8.500 12l6.500 6.500', 'w-rechts': 'M9 5.500l6.500 6.500L9 18.500',
 'ww-hoch': 'M6 12l6-6 6 6M6 18.500l6-6 6 6', 'ww-runter': 'M6 5.500l6 6 6-6M6 12l6 6 6-6', 'ww-links': 'M12 6l-6 6 6 6M18.500 6l-6 6 6 6', 'ww-rechts': 'M5.500 6l6 6-6 6M12 6l6 6-6 6', 'anfang': 'M5 4h14M12 20.500V9M6 14.500L12 8.500l6 6', 'ende': 'M5 20h14M12 3.500V15M6 9.500l6 6 6-6', 'ganz-links': 'M5 5v14M20 12H9M14.500 6L8.500 12l6 6', 'ganz-rechts': 'M19 5v14M4 12h11M9.500 6l6 6-6 6', 'springen': 'M4 20v-6a4 4 0 0 1 4-4h12M15.500 5.500L20 10l-4.500 4.500', 'haus': 'M4 11l8-7 8 7M6 9.500V20h12V9.500M10 20v-5.500h4V20',
 'laden': 'M12 4v11M6.500 10L12 15.500 17.500 10M4.500 20h15', 'hochladen': 'M12 16V5M6.500 10L12 4.500 17.500 10M4.500 20h15',
 # Ansicht
 'lupe': LU, 'lupe-plus': LU + 'M10.500 7.500v6M7.500 10.500h6', 'lupe-minus': LU + 'M7.500 10.500h6', 'lupe-eins': LU + 'M9 8.500l1.800-1.200v6.500', 'lupe-ersetzen': 'M9.500 3.500a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM14 14l2 2M13 20.500l.6-2.700 5-5 2.100 2.100-5 5z', 'filter': 'M3.500 4.500h17L14 12.500V19l-4 2v-8.500z', 'sortieren': 'M7 4v16M3.500 16.500L7 20l3.500-3.500M13 6h8M13 11h6M13 16h4', 'sortieren-ab': 'M7 20V4M3.500 7.500L7 4l3.500 3.500M13 18h8M13 13h6M13 8h4',
 'kacheln': 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z', 'liste': 'M9 6h12M9 12h12M9 18h12|' + pkt((4.5, 6, 1.5), (4.5, 12, 1.5), (4.5, 18, 1.5)), 'tabelle': TA + 'M3 9.500h18M3 14.500h18M9.500 9.500V20', 'baum': 'M5 3v14.500a1 1 0 0 0 1 1h5M5 10h6M14.500 7.500h6v5h-6zM14.500 16h6v5h-6zM3 3h5', 'vorschau': 'M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z', 'verborgen': 'M4 4l16 16M9.500 5.900A9 9 0 0 1 12 5.500c6 0 9.500 6.500 9.500 6.500a16 16 0 0 1-3 3.700M6 7.500A15.500 15.500 0 0 0 2.500 12S6 18.500 12 18.500a9 9 0 0 0 4-1M10 10a3 3 0 0 0 4.100 4.100',
 'teilen-lr': TA + 'M12 4v16', 'teilen-ou': TA + 'M3 12h18', 'leiste-l': TA + 'M9 4v16', 'leiste-r': TA + 'M15 4v16', 'leiste-l-zu': TA + 'M9 4v16M16.500 9.500L14 12l2.500 2.500', 'leiste-l-auf': TA + 'M9 4v16M13.500 9.500L16 12l-2.500 2.500', 'leiste-r-zu': TA + 'M15 4v16M7.500 9.500L10 12l-2.500 2.500', 'leiste-r-auf': TA + 'M15 4v16M10 9.500L7.500 12l2.500 2.500', 'vollbild': 'M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5', 'vollbild-aus': 'M9 4v5H4M20 9h-5V4M15 20v-5h5M4 15h5v5', 'einpassen': TA + 'M7.500 10.500V8H10M14 8h2.500v2.500M16.500 13.500V16H14M10 16H7.500v-2.500', 'breite': 'M3 5v14M21 5v14M6.500 12h11M9 9l-2.800 3L9 15M15 9l2.800 3L15 15', 'hoehe': 'M5 3h14M5 21h14M12 6.500v11M9 9l3-2.800L15 9M9 15l3 2.800 3-2.800',
 'praesentation': 'M3 4h18M4.500 4v11h15V4M12 15v3M8 21l4-3 4 3', 'verlauf': 'M4.500 12a7.500 7.500 0 1 0 2.500-5.600L4.500 8.700M4.500 4v5h5M12 8v4.500l3 2', 'uhr': KR + 'M12 7v5.500l3.500 2', 'kalender': 'M4 5.500h16a1 1 0 0 1 1 1V20a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6.500a1 1 0 0 1 1-1zM3 10h18M8 3v4M16 3v4', 'kalender-tag': 'M4 5.500h16a1 1 0 0 1 1 1V20a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6.500a1 1 0 0 1 1-1zM3 10h18M8 3v4M16 3v4M10.500 14h3v3h-3z',
 'menue': 'M4 6.500h16M4 12h16M4 17.500h16', 'mehr': '|' + pkt((12, 5.5, 1.8), (12, 12, 1.8), (12, 18.5, 1.8)), 'mehr-quer': '|' + pkt((5.5, 12, 1.8), (12, 12, 1.8), (18.5, 12, 1.8)), 'griff': '|' + pkt((9, 6, 1.5), (15, 6, 1.5), (9, 12, 1.5), (15, 12, 1.5), (9, 18, 1.5), (15, 18, 1.5)), 'zeilen': 'M4 6h16M4 12h11M4 18h7',
 'seite-eine': 'M7 3h10a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z', 'seiten-zwei': 'M3 5h8v14H3zM13 5h8v14h-8z', 'seiten-fort': 'M6 2.500V8h12V2.500M6 21.500V12h12v9.500', 'raender': 'M7 3v18M17 3v18M3 7h18M3 17h18',
 # Fenster und Reiter
 'fenster': TA + 'M3 9h18', 'fenster-neu': 'M21 11V5a1 1 0 0 0-1-1H4a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h7M3 9h18' + PLU, 'fenster-doppel': 'M8 8h12a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1zM16 4H4a1 1 0 0 0-1 1v10', 'fenster-gross': 'M5 5h14v14H5z', 'fenster-klein': 'M5 18h14', 'fenster-zurueck': 'M5 9h10v10H5zM9 9V5h10v10h-4', 'reiter-neu': 'M21 11V9a1 1 0 0 0-1-1h-8L10 5H4a1 1 0 0 0-1 1v13a1 1 0 0 0 1 1h7' + PLU, 'reiter-zu': 'M21 11V9a1 1 0 0 0-1-1h-8L10 5H4a1 1 0 0 0-1 1v13a1 1 0 0 0 1 1h7' + KLX, 'reiter-los': 'M11 20H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h6l2 3h8a1 1 0 0 1 1 1v1M14 21l7-7M16 14h5v5', 'nadel': 'M8.500 3.500h7M9.500 3.500V10L6 14h12l-3.500-4V3.500M12 14v7', 'nadel-aus': 'M4 4l16 16M9 3.500h6.500M14.500 3.500V10l2 2.300M9.500 9.500V10L6 14h8M12 14v7', 'flaechen': 'M3 6h11v9H3zM17 9h4v9H8',
 # Einstellen
 'regler': 'M4 7h8M17 7h3M4 17h3M12 17h8M14.500 4.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM9.500 14.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', 'tasten': 'M3 7h18v11H3zM8 14.500h8|' + pkt((7, 11, 1.1), (12, 11, 1.1), (17, 11, 1.1)), 'schraubschluessel': 'M20 7.500a5 5 0 0 1-6.700 5.200L7 19a2.100 2.100 0 0 1-3-3l6.300-6.300A5 5 0 0 1 15.500 3l-2.700 2.700.5 3 3 .5L19 6.500c.6.200 1 .6 1 1z', 'zauberstab': 'M4 20L14.500 9.500M17 3v4M15 5h4M8 4v3M6.500 5.500h3M19 12v3M17.500 13.500h3', 'kaefer': 'M8 9a4 4 0 0 1 8 0v7a4 4 0 0 1-8 0zM12 9.500V20M4 7l4 3M20 7l-4 3M3.500 14H8M16 14h4.500M4.500 20.500L8 17.500M19.500 20.500L16 17.500M9.500 3.500l1 2M14.500 3.500l-1 2', 'zahnrad': None, 'tacho': 'M5.500 18.500a9 9 0 1 1 13 0M12 13l4-4.500|' + pkt((12, 13, 1.6)),
 # Medien
 'start': 'M7 4.500v15l12.500-7.500z', 'pause': 'M8 5v14M16 5v14', 'stopp': 'M6 6h12v12H6z', 'aufnahme': '|' + pkt((12, 12, 6.5)), 'vorspulen': 'M4 6v12l8-6zM12 6v12l8-6z', 'rueckspulen': 'M20 6v12l-8-6zM12 6v12l-8-6z', 'naechstes': 'M5 5v14l11-7zM19 5v14', 'vorheriges': 'M19 5v14L8 12zM5 5v14', 'ton': LA + 'M16 9a4 4 0 0 1 0 6M18.500 6a8 8 0 0 1 0 12', 'ton-leise': LA + 'M16 9a4 4 0 0 1 0 6', 'ton-aus': LA + 'M16 9.500l5 5M21 9.500l-5 5', 'mikro': 'M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21', 'auswerfen': 'M12 5l7.500 9h-15zM4.500 19h15', 'einhaengen': 'M12 3v9M8 8.500L12 12.500 16 8.500M4 14h16a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-4a1 1 0 0 1 1-1z', 'mischen': 'M4 7h3l9 10h4M4 17h3l3-3.300M13 10.300L16 7h4M17.500 4.500L20 7l-2.500 2.500M17.500 14.500L20 17l-2.500 2.500', 'kopfhoerer': 'M4 14v-2a8 8 0 0 1 16 0v2M4 14h3v6H5a1 1 0 0 1-1-1zM20 14h-3v6h2a1 1 0 0 0 1-1z', 'untertitel': TA + 'M7 12h4M14 12h3M7 16h2M12 16h5', 'disc': KR + 'M12 9.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', 'rss': 'M5 5a14 14 0 0 1 14 14M5 11a8 8 0 0 1 8 8|' + pkt((6.2, 17.8, 1.8)),
 # Zeichnen
 'drehen-l': 'M4 11a7 7 0 1 1 2.500 6.500M4 5.500V11h5.500', 'drehen-r': 'M20 11a7 7 0 1 0-2.500 6.500M20 5.500V11h-5.500', 'spiegeln-h': 'M12 3v18M9 7v10H3.500zM15 7v10h5.500z', 'spiegeln-v': 'M3 12h18M7 9h10V3.500zM7 15h10v5.500z', 'zuschneiden': 'M7 2.500V17h14.500M2.500 7H17v14.500', 'pinsel': 'M20 4c-3 1-7.500 4.500-9.500 8l2.500 2.500c3.500-2 6.500-7 7-10.500zM9.500 13c-2.500 0-3.500 1.500-3.700 3.500-.1 1.500-.8 2.500-2.300 3 1.500 1 6 1.500 7.700-.5 1-1.200 1-2.500.5-3.500z', 'marker': 'M14.500 4l5.500 5.500-7.500 7H8L7 15.500V11.500zM7.500 16.500L4.500 20H20', 'radierer': 'M13.500 5l5.500 5.500-8 8H7l-3-3zM9 9.500l5.500 5.500M11 18.500h9.500', 'linie': 'M5 19L19 5', 'pfeil': 'M5 19L19 5M11 5h8v8', 'rechteck': 'M4 6h16v12H4z', 'ellipse': 'M12 5.500c5 0 9 2.900 9 6.500s-4 6.500-9 6.500-9-2.900-9-6.500 4-6.500 9-6.500z', 'linienzug': 'M4 18l5-9 5 5 6-9', 'frei': 'M4 15c2-6 5-9 6.500-7.500S7 16 9.500 16.500 14 9 16 10s-1 6 4 5.500', 'text': 'M5 7V4.500h14V7M12 4.500v15M9 19.500h6', 'fuellen': 'M11 4L4 11.500l6.500 6.500L18 10.500zM11 4L9 2.500M4.500 11.500h13|M20.500 14s2 2.800 2 4.300a2 2 0 0 1-4 0c0-1.500 2-4.300 2-4.300z', 'pipette': 'M13 7l4 4M11 9l-6.500 6.500V19.500h4L15 13M14.500 8l3-3.500a2 2 0 0 1 2.900 0 2 2 0 0 1 0 2.900L17 10.500', 'farbe': 'M12 3C8.500 7 6 10.500 6 14a6 6 0 0 0 12 0c0-3.500-2.500-7-6-11z', 'nummer': KR + 'M10.300 9.500L12.500 8v8', 'pixel': 'M4 4h5.300v5.300H4zM14.700 4H20v5.300h-5.300zM9.300 9.300h5.400v5.400H9.300zM4 14.700h5.300V20H4zM14.700 14.700H20V20h-5.300z', 'bild': TA + 'M3 17l5-5.500 4 4 3-3 6 5.500|' + pkt((15.5, 8.8, 1.6)), 'augen-rot': 'M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12z|' + pkt((12, 12, 3)), 'formen': 'M4 13h7v7H4zM16.500 3.500a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM17 14.500l4 6h-8zM7.500 3.500v6M4.500 6.500h6', 'sonne': 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.500v2M12 19.500v2M2.500 12h2M19.500 12h2M5.300 5.300l1.400 1.400M17.300 17.300l1.400 1.400M5.300 18.700l1.400-1.400M17.300 6.700l1.400-1.400', 'deckkraft': 'M12 3C8.500 7 6 10.500 6 14a6 6 0 0 0 12 0c0-3.500-2.500-7-6-11z|M12 5v14a5 5 0 0 0 5-5c0-3-2-6-5-9z',
 # Text
 'fett': 'M7 4.500h5.500a3.700 3.700 0 0 1 0 7.500H7zM7 12h6.500a3.800 3.800 0 0 1 0 7.500H7z', 'kursiv': 'M10 4.500h8M6 19.500h8M14 4.500l-4 15', 'unterstrichen': 'M7 4v7a5 5 0 0 0 10 0V4M5 20.500h14', 'durchgestrichen': 'M17 7.500C16.500 5.500 14.500 4.500 12 4.500c-3 0-5 1.500-5 3.700 0 1.500 1 2.600 3 3.300M4 12h16M15.500 14.500c1 .6 1.500 1.300 1.500 2.300 0 2-2 3.200-5 3.200-2.800 0-4.700-1.200-5-3.300', 'links-b': 'M4 5.500h16M4 10h10M4 14.500h16M4 19h10', 'mitte-b': 'M4 5.500h16M7 10h10M4 14.500h16M7 19h10', 'rechts-b': 'M4 5.500h16M10 10h10M4 14.500h16M10 19h10', 'block-b': 'M4 5.500h16M4 10h16M4 14.500h16M4 19h16', 'einzug': 'M4 5h16M11 10h9M11 14.500h9M4 19.500h16M4 9.500l3 2.700-3 2.700', 'auszug': 'M4 5h16M11 10h9M11 14.500h9M4 19.500h16M7 9.500l-3 2.700 3 2.700', 'nummern': 'M10 6h11M10 12h11M10 18h11M3.500 4.500L5 3.500v5M3.500 13.500a1.500 1.500 0 1 1 2.700 1l-2.700 3.500h3', 'hoch-t': 'M4 7l8 12M12 7L4 19M16 5.500a1.700 1.700 0 1 1 3 1.200L16 10.500h4', 'tief-t': 'M4 4l8 12M12 4L4 16M16 15.500a1.700 1.700 0 1 1 3 1.200L16 20.500h4', 'gross-t': 'M3 18l4.500-12L12 18M4.500 14h6M14 18l3.500-9 3.500 9M15.200 15h4.600', 'groesser': 'M3 19L8 6l5 13M4.800 15h6.400M18 6v6M15 9h6', 'kleiner': 'M3 19L8 6l5 13M4.800 15h6.400M15 9h6', 'umbruch': 'M4 6h16M4 12h13a3 3 0 0 1 0 6h-4M15 15.500L12.500 18l2.500 2.500M4 18h4', 'code': 'M8 6.500L2.500 12 8 17.500M16 6.500l5.500 5.500-5.500 5.500', 'rechtschreibung': 'M3 14L7 4l4 10M4.500 10.500h5M12.500 17l3 3L21 13', 'kommentar': 'M4 4.500h16a1 1 0 0 1 1 1V16a1 1 0 0 1-1 1h-8l-4.500 4v-4H4a1 1 0 0 1-1-1V5.500a1 1 0 0 1 1-1zM7.500 9h9M7.500 12.500h6', 'schrift': 'M3 19L8.500 5 14 19M5 14.500h7M18.500 13a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM21.500 13v6', 'formel': 'M18 5H6l6.500 7L6 19h12',
 # System
 'schloss': 'M6 11h12a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1zM8 11V7.500a4 4 0 0 1 8 0V11', 'schloss-auf': 'M6 11h12a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1zM8 11V7a4 4 0 0 1 7.700-1.500', 'aus': 'M12 3v8M6.500 6.500a8 8 0 1 0 11 0', 'neustart': 'M20 12a8 8 0 1 1-2.500-5.800M20 3.500V8h-4.500', 'abmelden': 'M10 4H5a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h5M9.500 12H21M17 7.500l4 4.500-4 4.500', 'mond': 'M20 14A8.500 8.500 0 1 1 10 4a7 7 0 0 0 10 10z', 'ruhezustand': 'M20 14A8.500 8.500 0 1 1 10 4a7 7 0 0 0 10 10zM15 4h5l-5 5h5', 'person': 'M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4.500 20.500a7.500 7.500 0 0 1 15 0', 'personen': 'M9 5a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7zM2.500 19.500a6.500 6.500 0 0 1 13 0M16 5.500a3.300 3.300 0 0 1 0 6.300M18.500 14.500a6 6 0 0 1 3 5', 'finger': 'M12 11v3.500a8 8 0 0 0 1 4M8.500 17.500a11 11 0 0 1-.500-4V11a4 4 0 0 1 8 0v2a9 9 0 0 0 .6 4M5 14.500V11a7 7 0 0 1 14 0v2.500', 'schild': SI, 'zertifikat': 'M12 3a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM8.500 14L7.500 21l4.500-2.500 4.500 2.500-1-7', 'glocke': 'M6 17V10.500a6 6 0 0 1 12 0V17l1.500 1.500h-15zM10 21h4M12 3v1.500', 'glocke-aus': 'M4 4l16 16M8 6a6 6 0 0 1 10 4.500V14M6 9.500V17l-1.500 1.500H18M10 21h4', 'netz-an': 'M9 3v5M15 3v5M6 8h12v3.500a6 6 0 0 1-12 0zM12 17.500V21', 'netz-ab': 'M4 4l16 16M9 3v2M15 3v5M10.500 8H18v3.500c0 .8-.2 1.500-.4 2.200M6 8v3.500a6 6 0 0 0 8.500 5.400M12 17.500V21', 'welt': KR + 'M3 12h18M12 3c5 5 5 13 0 18M12 3c-5 5-5 13 0 18', 'terminal': TA + 'M7 9.500L10 12.500 7 15.500M12.500 16H17', 'lauf': 'M4 6l6 6-6 6M12 18h8', 'telefon': 'M6 4h3l1.500 4.500-2 1.500a11 11 0 0 0 5.500 5.500l1.500-2L20 15v3a2 2 0 0 1-2 2A14 14 0 0 1 4 6a2 2 0 0 1 2-2z', 'spenden': 'M12 20S4 15 4 9.500A4.300 4.300 0 0 1 12 7a4.300 4.300 0 0 1 8 2.500C20 15 12 20 12 20z', 'geldbeutel': 'M4 7h15a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a2 2 0 0 1 2-2h12v3M20 11.500h-4.500a2 2 0 0 0 0 4H20', 'fahne': 'M5 21V4M5 4.500h13l-3 4.500 3 4.500H5', 'bauen': 'M4 20l8-8M9.500 6.500L14 4l6 6-2.500 4.500z', 'wolke-hoch': 'M7 18a4.500 4.500 0 0 1-.5-9 6 6 0 0 1 11.500 1.500A3.800 3.800 0 0 1 18 18M12 20v-8M9 14.500L12 11.500l3 3', 'maus-l': 'M12 3a6 6 0 0 0-6 6v6a6 6 0 0 0 12 0V9a6 6 0 0 0-6-6zM12 3v7M6 10h12|M12 3v7H6V9a6 6 0 0 1 6-6z', 'maus-m': 'M12 3a6 6 0 0 0-6 6v6a6 6 0 0 0 12 0V9a6 6 0 0 0-6-6zM12 7v4', 'maus-r': 'M12 3a6 6 0 0 0-6 6v6a6 6 0 0 0 12 0V9a6 6 0 0 0-6-6zM12 3v7M6 10h12|M12 3a6 6 0 0 1 6 6v1h-6z', 'hand': 'M8 12V6a1.500 1.500 0 0 1 3 0v5M11 10.500V4.500a1.500 1.500 0 0 1 3 0v6M14 10.500V6a1.500 1.500 0 0 1 3 0v8.500a6.500 6.500 0 0 1-6.500 6.500c-2.500 0-4-1-5.300-3L3.300 14.500a1.500 1.500 0 0 1 2.500-1.600L8 15.500', 'ort': 'M12 21s-7-6-7-11a7 7 0 0 1 14 0c0 5-7 11-7 11zM12 7.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', 'kompass': KR + 'M15.500 8.500l-2 5-5 2 2-5z', 'archiv': 'M4 4h16v5H4zM5.500 9v10a1 1 0 0 0 1 1h11a1 1 0 0 0 1-1V9M10 13h4', 'archiv-raus': 'M4 12V20h16V12M12 15V4M7.500 8L12 3.500 16.500 8', 'archiv-rein': 'M4 12V20h16V12M12 3.500V15M7.500 10.500L12 15l4.500-4.500', 'laufwerk': 'M4 13h16a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-5a1 1 0 0 1 1-1zM3.500 13L7 5h10l3.500 8|' + pkt((17, 16.500, 1.2)), 'usb': 'M8 9h8v11a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1zM9.500 9V3h5v6', 'bildschirm': 'M4 4h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM12 16v4M8 20.500h8', 'handy': 'M8 3h8a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM11 18h2',
 # Lesezeichen, Verzweigungen
 'lesezeichen': 'M7 3.500h10a1 1 0 0 1 1 1V20.500l-6-4.500-6 4.500V4.500a1 1 0 0 1 1-1z', 'lesezeichen-neu': 'M12 16l-6 4.500V4.500a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1V11' + PLU, 'lesezeichen-weg': 'M12 16l-6 4.500V4.500a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1V11' + MIN, 'stern': 'M12 3.500l2.600 5.400 5.900.8-4.300 4.100 1 5.900L12 16.900l-5.200 2.800 1-5.900L3.500 9.700l5.900-.8z', 'zweig': 'M7 8.500v7M17 8.500c0 4-4 4.500-7.500 6M7 3.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM17 3.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM7 15.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', 'stand': 'M3 12h5M16 12h5M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z', 'vergleich': 'M8 4v9M3.500 8.500h9M3.500 19h9M16 4l4.500 16', 'zusammen': 'M7 8.500v7M7 8.500c1 4 4 5.500 7.500 5.500M7 3.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM17 11.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM7 15.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', 'etikett': 'M4 4h8.500L21 12.500 12.500 21 4 12.500z|' + pkt((8.5, 8.5, 1.6)), 'zuklappen': 'M4 12h16M8 3.500l4 4 4-4M8 20.500l4-4 4 4', 'aufklappen': 'M4 12h16M8 7l4-4 4 4M8 17l4 4 4-4', 'schritt-ueber': 'M4 13a8 8 0 0 1 15-3.500M20 4.500V10h-5.500|' + pkt((12, 18, 2)), 'schritt-rein': 'M12 3v9M7.500 8L12 12.500 16.500 8|' + pkt((12, 18, 2)), 'schritt-raus': 'M12 13V4M7.500 8L12 3.500 16.500 8|' + pkt((12, 18, 2)), 'blitz': 'M13 3L5 13.500h6L10 21l8-10.500h-6z', 'messen': 'M3 15L15 3l6 6L9 21zM7 11l2 2M10 8l3 3M13 5l2 2',
}
del Z['zahnrad']
N = {}
def _n(t):
    for z in t.strip().splitlines():
        g, _, v = z.partition(':'); assert g.strip() in Z, g
        for n in v.split(): N[n] = g.strip()
_n('''
blatt-neu: document-new document-new-from-template message-new resource-group-new entry-edit
ordner-offen: document-open document-open-folder project-open document-open-symbolic open-for-editing
sichern: document-save
sichern-als: document-save-as
sichern-alle: document-save-all
blatt-weg: document-close
blatt-raus: document-export document-export-table ps2pdf dvipng dvips
blatt-rein: document-import
blatt-lupe: document-preview document-preview-archive document-print-preview view-preview dialog-icon-preview
blatt-info: document-properties dialog-object-properties
blatt-stift: document-edit-sign edit-entry
blatt-tausch: document-swap document-replace
blatt-code: dialog-scripts texcompiler latex
drucken: document-print
scannen: document-scan
teilen: document-share
senden: document-send mail-send
reset: document-revert edit-reset
brief: mail-unread mail-unread-new mail-sent mail-tagged
brief-neu: mail-message-new
antwort-alle: mail-reply-all
klammer: mail-attachment
kopieren: edit-copy edit-duplicate tab-duplicate
verweis: edit-link insert-link link
stift: document-edit edit-image draw-freehand edit-select-text
umbenennen: edit-rename auto-type insert-text
ausschneiden: edit-cut
einfuegen: edit-paste
eimer: edit-delete edit-delete-remove trash
eimer-leeren: trash-empty
leeren: edit-clear edit-clear-locationbar-rtl
leeren-r: edit-clear-locationbar-ltr
besen: edit-clear-all edit-clear-history run-build-clean
zurueck: edit-undo
vor: edit-redo
neu-laden: view-refresh
lupe: edit-find system-search
lupe-ersetzen: edit-find-replace
zeiger: edit-select
auswahl: select-rectangular view-choose
auswahl-alle: edit-select-all
auswahl-keine: edit-select-none
umkehren: edit-select-invert invertimage color-mode-invert-image color-mode-invert-text
verboten: edit-none action-unavailable
verschieben: edit-move transform-move transform-browse
groesse: transform-scale transform-crop-and-resize
hoehe: transform-move-vertical zoom-fit-height resizerow
breite: zoom-fit-width resizecol distribute-horizontal-x
zuschneiden: transform-crop trim-to-selection
raender: trim-margins
tauschen: exchange-positions swap-panels
kopieren: edit-copy-path
kommentar: edit-comment view-conversation-balloon
extern: open-link
plus: list-add value-increase folder-add
minus: list-remove value-decrease
kreuz: dialog-close window-close view-close mobile-close-app
halt: dialog-cancel
haken: dialog-ok dialog-ok-apply
gut: approved
stopp: media-playback-stop
halt: process-stop
aus: application-exit gtk-quit system-shutdown
abmelden: system-log-out
neustart: system-reboot
mond: system-suspend
ruhezustand: system-suspend-hibernate
schloss: system-lock-screen object-locked lock
schloss-auf: object-unlocked
personen: system-switch-user user-others view-group im-user
person: user-identity identity system-user-list system-user-prompt
info: help-about question-info
frage: help-contents help-contextual question help-hint
spenden: help-donate
kaefer: tools-report-bug
zauberstab: tools-wizard quickwizard restoration
rechtschreibung: tools-check-spelling
disc: tools-media-optical-burn tools-media-optical-burn-image tools-media-optical-copy
schraubschluessel: tools
regler: settings-configure configure games-config-options preferences-other configure-toolbars
tasten: configure-shortcuts dialog-input-devices
hoch: go-up arrow-up go-up-search
runter: go-down arrow-down go-down-search
links: go-previous go-previous-view arrow-left
rechts: go-next go-next-view arrow-right
ww-hoch: arrow-up-double
ww-runter: arrow-down-double
ww-links: arrow-left-double
ww-rechts: arrow-right-double
w-hoch: pan-up
w-runter: pan-down
w-links: pan-start
w-rechts: pan-end
anfang: go-top go-first-view-page
ende: go-bottom go-last-view-page
ganz-links: go-first-view
ganz-rechts: go-last-view
hoch: go-previous-view-page
runter: go-next-view-page
springen: go-jump newline
haus: go-home
kalender-tag: change-date
kalender: view-calendar
lesezeichen: bookmarks bookmarks-organize
lesezeichen-neu: bookmark-new
lesezeichen-weg: bookmark-remove
stern: favorite
kacheln: view-list-icons view-pages-overview view-app-grid
liste: view-list-details-compact format-list-unordered
tabelle: view-list-details view-list-text
baum: view-list-tree view-sidetree
sortieren: view-sort view-sort-ascending
sortieren-ab: view-sort-descending
filter: view-filter filter
teilen-lr: view-split-left-right
teilen-ou: view-split-top-bottom
leiste-l: view-left-new sidebar-show
leiste-l-zu: view-left-close sidebar-collapse-left
leiste-l-auf: sidebar-expand-left
leiste-r: view-right-new
leiste-r-zu: view-right-close sidebar-collapse-right
leiste-r-auf: sidebar-expand-right
vorschau: view-visible password-show-on followmouse
verborgen: view-hidden password-show-off
vollbild: view-fullscreen
vollbild-aus: view-restore
einpassen: zoom-fit-best zoom-fit-page view_fit_to_page
lupe-plus: zoom-in page-zoom
lupe-minus: zoom-out
lupe-eins: zoom-original
praesentation: view-presentation
verlauf: view-history document-open-recent folder-open-recent
uhr: player-time
menue: application-menu show-menu
mehr: overflow-menu view-more
mehr-quer: view-more-horizontal
griff: handle-sort
seite-eine: view-pages-single
seiten-zwei: view-pages-facing view-pages-facing-first-centered page-2sides
seiten-fort: view-pages-continuous
fenster-neu: window-new
fenster-doppel: window-duplicate
fenster-gross: window-maximize
fenster-klein: window-minimize
fenster-zurueck: window-restore
anfang: window-keep-above
ende: window-keep-below
liste: window-list
nadel: window-pin
nadel-aus: window-unpin
reiter-neu: tab-new
reiter-zu: tab-close tab-close-other
reiter-los: tab-detach
flaechen: virtual-desktops mobile-task-switcher
start: media-playback-start
pause: media-playback-pause
aufnahme: media-record
vorspulen: media-seek-forward
rueckspulen: media-seek-backward
naechstes: media-skip-forward
vorheriges: media-skip-backward
liste: media-playlist-append
mischen: shuffle randomize media-playlist-shuffle
ton: player-volume audio-volume-high audio-volume-overamplified text-speak
ton-leise: audio-volume-low audio-volume-medium
ton-aus: player-volume-muted audio-volume-muted
mikro: irc-voice
kopfhoerer: headphones
auswerfen: media-eject
einhaengen: media-mount
untertitel: media-view-subtitles kt-show-statusbar
rss: rss
drehen-l: object-rotate-left
drehen-r: object-rotate-right
spiegeln-h: object-flip-horizontal
spiegeln-v: object-flip-vertical
pinsel: draw-brush format-stroke-color
marker: draw-highlight
radierer: draw-eraser draw-eraser-delete-objects
linie: draw-line edit-line-width insert-horizontal-rule
pfeil: draw-arrow
rechteck: draw-rectangle
ellipse: draw-ellipse
linienzug: draw-polyline
nummer: draw-number
text: draw-text tool-text dialog-text-and-font typewriter
fuellen: fill-color color-fill format-fill-color
pipette: color-picker
farbe: format-text-color color-management colormanagement paper-color colors-luma
deckkraft: edit-opacity color-mode-black-white
pixel: pixelate
bild: insert-image image-navigator
augen-rot: redeyes
formen: shapes
sonne: brightness-high
messen: measure
fett: format-text-bold
kursiv: format-text-italic
unterstrichen: format-text-underline format-text-underline-squiggle
durchgestrichen: format-text-strikethrough
links-b: format-justify-left format-text-direction-ltr
mitte-b: format-justify-center
rechts-b: format-justify-right format-text-direction-rtl
block-b: format-justify-fill
einzug: format-indent-more
auszug: format-indent-less
nummern: format-list-ordered
hoch-t: format-text-superscript
tief-t: format-text-subscript
gross-t: format-text-uppercase format-text-lowercase format-text-capitalize character-set
groesser: format-font-size-more
kleiner: format-font-size-less
umbruch: text-wrap
schrift: font-face
code: code-context code-block code-function code-class code-variable code-typedef format-text-code verbatim
formel: formula
finger: fingerprint
schild: security
zertifikat: view-certificate
glocke: notification-active notification-inactive notification-empty
glocke-aus: notification-disabled
netz-an: network-connect
netz-ab: network-disconnect
welt: globe internet-services
lauf: system-run
kaefer: debug-run
start: run-build debug-run-cursor
schritt-ueber: debug-step-over
schritt-rein: debug-step-into
schritt-raus: debug-step-out
telefon: call-start
geldbeutel: wallet-open wallet-closed
fahne: flag flag-green
wolke-hoch: cloud-upload
maus-l: input-mouse-click-left
maus-m: input-mouse-click-middle
maus-r: input-mouse-click-right
hand: hand
ort: gps
kompass: compass
archiv-raus: archive-extract
archiv-rein: archive-insert archive-insert-directory
eimer: archive-remove
laden: vcs-pull get-hot-new-stuff
hochladen: vcs-push
zweig: vcs-branch
stand: vcs-commit
vergleich: vcs-diff
zusammen: vcs-merge
archiv: vcs-stash folder-stash
archiv-raus: vcs-stash-pop
etikett: tag-new
zuklappen: collapse-all
aufklappen: expand-all
blitz: flash quickopen boost
tacho: speedometer kt-speed-limits
ordner-neu: folder-new
ordner-sync: folder-sync
ordner-stern: folder-bookmark
''')
# Namen, die GTK-Programme mit der Endung -symbolic verlangen (Dateiauswahl, Laufwerke, Timeshift …)
SYM = {}
def _s(t):
    for z in t.strip().splitlines():
        g, _, v = z.partition(':'); assert g.strip() in Z, g
        for n in v.split(): SYM[n + '-symbolic'] = g.strip()
_s('''
ordner: folder inode-directory folder-documents folder-download folder-music folder-pictures folder-videos folder-publicshare folder-templates folder-remote
haus: user-home
bildschirm: user-desktop video-display computer
eimer: user-trash user-trash-full
laufwerk: drive-harddisk drive drive-harddisk-system drive-multidisk drive-harddisk-solidstate
usb: drive-removable-media drive-removable-media-usb drive-removable-media-usb-pendrive media-removable media-flash
disc: drive-optical media-optical
drucken: printer
tasten: input-keyboard
maus-m: input-mouse
handy: phone smartphone
kopfhoerer: audio-headphones
mikro: audio-input-microphone
blatt-text: text-x-generic
blatt: x-office-document
bild: image-x-generic
ton: audio-x-generic
kacheln: applications-all
regler: applications-system preferences-system emblem-system
welt: applications-internet web-browser
info: dialog-information
achtung: dialog-warning
frage: dialog-question
halt: dialog-error
schloss: dialog-password channel-secure changes-prevent
schloss-auf: changes-allow channel-insecure
person: avatar-default
haken: object-select emblem-ok
stern: starred
terminal: utilities-terminal
teilen: emblem-shared
verweis: emblem-symbolic-link
uhr: preferences-system-time
glocke: preferences-system-notifications
bildschirm: preferences-desktop-display
schild: security-high
achtung: security-medium
''')
# ---------- Was sonst in fremdem Stil aus Breeze oder Adwaita käme: Akku, Funk, Wetter, Wertung, Gesichter, Geräte ----------
_ALT = (dict(Z), dict(N), dict(SYM))   # was es schon gab, behält sein Zeichen
STRICH = 'M4 4l16 16'
def akku(p, laden=False):
    b = 11.5 * p / 100; y = 9.500 if laden else 7
    return f'M4 {y}h13.500a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1zM21.300 {y+3.500}v3|' + (f'M5 {y+2}h{b:g}v6h{-b:g}z' if p else '') + ('M15.500 .8l-4.300 4.700h2.900l-1.300 3.300 4.700-4.700h-2.900z' if laden else '')
BOGEN = ['M8.800 15.300a4.500 4.500 0 0 1 6.400 0', 'M5.800 11.800a8.800 8.800 0 0 1 12.400 0', 'M2.800 8.300a13 13 0 0 1 18.400 0']
def funk(n, mehr=''): return ''.join(BOGEN[:n]) + mehr + '|' + pkt((12, 19, 1.7)) + '|' + ''.join(BOGEN[n:])
def balken(n, mehr=''):
    b = [f'M{3+4.700*i:g} {21-h}h3.200v{h}h-3.200z' for i, h in enumerate((5, 9, 13, 18))]; return mehr + '|' + ''.join(b[:n]) + '|' + ''.join(b[n:]).replace('h3.200', 'h3.200')
def gesicht(mund, augen=pkt((9, 10, 1.3), (15, 10, 1.3))): return KR + mund + '|' + augen
STERN5 = 'M12 3.500l2.600 5.400 5.900.8-4.300 4.100 1 5.900L12 16.900l-5.200 2.800 1-5.900-4.300-4.100 5.900-.8z'
W_ = 'M7 17.500a4 4 0 0 1-.4-8 5.500 5.500 0 0 1 10.600 1.300 3.400 3.400 0 0 1-.2 6.700z'; WH = 'M7 14.500a4 4 0 0 1-.4-8 5.500 5.500 0 0 1 10.600 1.300 3.400 3.400 0 0 1-.2 6.700z'
PERSON = 'M9.500 4a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7zM3 20c0-3.500 2.700-5.500 6.500-5.500 1.300 0 2.400.2 3.400.7'
MI = 'M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21M8.500 21h7'
BT = 'M7 7.500l10 9-5 4.500V3l5 4.500-10 9'; NETZ = 'M9 3h6v5H9zM12 8v4M5 16v-3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v3M2.500 16h5v5h-5zM16.500 16h5v5h-5z'
KA = 'M4 7.500h3.500L9 5h6l1.500 2.500H20a1 1 0 0 1 1 1V18a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8.500a1 1 0 0 1 1-1z'
Z.update({f'akku-{p}': akku(p) for p in range(0, 101, 10)}); Z.update({f'akku-{p}-laden': akku(p, True) for p in range(0, 101, 10)})
Z.update({f'funk-{n}': funk(n) for n in range(4)}); Z.update({f'balken-{n}': balken(n) for n in range(5)})
Z.update({
 'akku-fehlt': 'M4 7h13.500a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1zM21.300 10.500v3M8.500 9.800l4.500 4.500M13 9.800l-4.500 4.500', 'funk-aus': BOGEN[0] + BOGEN[1] + BOGEN[2] + STRICH, 'balken-aus': 'M14.500 4.500l5 5M19.500 4.500l-5 5' + balken(1),
 'netz': NETZ, 'netz-aus': 'M9 3h6v5H9zM12 8v4M5 16v-3a1 1 0 0 1 1-1h7M2.500 16h5v5h-5zM15 15l5.500 5.500M20.500 15L15 20.500', 'bluetooth': BT, 'bluetooth-aus': 'M12 3l5 4.500-3 2.700M12 3v5M7 16.500l4.500-4M12 14.500V21l3-2.700' + STRICH,
 'flugzeug': 'M10.500 8.500v-4a1.500 1.500 0 0 1 3 0v4l7.500 5v2l-7.500-2v4l2.500 2V21l-4-1-4 1v-1.500l2.500-2v-4L3 15.500v-2z', 'mikro-an': MI, 'mikro-aus': MI + STRICH, 'kamera': KA + 'M12 9.500a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z', 'kamera-aus': KA + STRICH, 'video': 'M4 6h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1zM15 11l6-3.500v9L15 13',
 'stern-voll': STERN5 + '|' + STERN5, 'stern-halb': STERN5 + '|M12 3.500v13.400l-5.200 2.800 1-5.900-4.300-4.100 5.900-.8z', 'stern-neu': 'M14.500 18.200L12 16.900l-5.200 2.800 1-5.900-4.300-4.100 5.900-.8L12 3.500l2.600 5.400 5.900.8-3 2.900M18.500 15v6M15.500 18h6',
 'puzzle': 'M10 6.500V6a2 2 0 1 1 4 0v.5h3.500a1 1 0 0 1 1 1V11h-.5a2 2 0 1 0 0 4h.5v3.500a1 1 0 0 1-1 1H14V19a2 2 0 1 0-4 0v.5H6.500a1 1 0 0 1-1-1V7.500a1 1 0 0 1 1-1z',
 'wetter-sonne': 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.500v2M12 19.500v2M2.500 12h2M19.500 12h2M5.300 5.300l1.400 1.400M17.300 17.300l1.400 1.400M5.300 18.700l1.400-1.400M17.300 6.700l1.400-1.400', 'wetter-wolke': W_, 'wetter-heiter': 'M6 20a3.500 3.500 0 0 1-.3-7 5 5 0 0 1 9.500 1.200 3 3 0 0 1-.2 5.800zM12.500 5.800a4 4 0 1 1 6 5M15.500 1.800v1M21.500 9h1M20.300 4.200l.7-.7M10.700 4.200l-.7-.7',
 'wetter-nacht-heiter': 'M6 20a3.500 3.500 0 0 1-.3-7 5 5 0 0 1 9.500 1.200 3 3 0 0 1-.2 5.800zM13.500 6.500A5 5 0 0 1 16 2.500a5 5 0 0 0 5 7.300 5 5 0 0 1-2 1.700', 'wetter-regen': WH + 'M8 17.500l-1.300 3M12.500 17.500l-1.300 3M17 17.500l-1.300 3', 'wetter-schnee': WH + '|' + pkt((7, 18.500, 1.2), (12, 18.500, 1.2), (17, 18.500, 1.2), (9.500, 21.700, 1.2), (14.500, 21.700, 1.2)), 'wetter-gewitter': WH + 'M12.500 11l-3 5h4l-2.500 5',
 'wetter-nebel': 'M7 12.500a3.500 3.500 0 0 1-.3-7 5 5 0 0 1 9.600 1.200 3 3 0 0 1-.1 5.800zM4 16.500h16M6.500 20.500h11', 'wind': 'M3 9h11a3 3 0 1 0-3-3M3 13.500h15a3 3 0 1 1-3 3M3 18h7',
 'froh': gesicht('M8 14c.8 1.700 2.200 2.500 4 2.500s3.200-.8 4-2.500'), 'lachend': gesicht('M7.500 13.500h9c-.5 2.500-2.200 4-4.500 4s-4-1.500-4.500-4z'), 'neutral': gesicht('M8.500 15.500h7'), 'traurig': gesicht('M8 16.500c.8-1.700 2.200-2.500 4-2.500s3.200.8 4 2.500'), 'zwinkern': gesicht('M8 14c.8 1.700 2.200 2.500 4 2.500s3.200-.8 4-2.500M13.500 10h3', pkt((9, 10, 1.3))), 'erstaunt': gesicht('M12 13.500a2 2 0 1 0 0 4 2 2 0 0 0 0-4z'), 'cool': gesicht('M8.500 15.500c2 1.300 5 1.300 7 0M4 9h16', 'M6 9h5v1.500a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2zM13 9h5v1.500a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2z'), 'boese': gesicht('M8 16.500c.8-1.700 2.200-2.500 4-2.500s3.200.8 4 2.500M7.500 7.500l3 1.500M16.500 7.500l-3 1.500', pkt((9, 11, 1.2), (15, 11, 1.2))),
 'laub': 'M5 19C4 10 9 4 20 4c0 11-6 16-14 14M5 20.500c1-5 4-8.500 8.500-10.500', 'tasse': 'M4 9h13v6a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zM17 10.500h1.500a2.500 2.500 0 0 1 0 5H17M8 3v2.500M12.500 3v2.500', 'ball': KR + 'M12 8l3.800 2.800-1.500 4.400H9.700l-1.500-4.400zM12 8V3.300M15.800 10.800l4.500-1.300M14.300 15.200l2.700 3.900M9.700 15.200L7 19.100M8.200 10.800L3.700 9.500', 'birne': 'M9 17c0-2-3-3.500-3-7.500a6 6 0 0 1 12 0c0 4-3 5.500-3 7.500zM9.500 20.500h5', 'auto': 'M4 16v-3.500l2-5.500a1.500 1.500 0 0 1 1.400-1h9.200A1.500 1.500 0 0 1 18 7l2 5.500V16zM4 12.500h16M5.500 16v2.500M18.500 16v2.500',
 'kasten': 'M6 5h12a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z', 'kasten-haken': 'M6 5h12a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM8.500 12l2.500 2.500 4.500-5', 'kasten-strich': 'M6 5h12a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM8.500 12h7', 'kreis': KR, 'kreis-voll': KR + '|' + pkt((12, 12, 4.5)),
 'antwort': 'M9.500 5.500L4 11l5.500 5.500M4 11h9.500c4 0 6.500 2.500 6.500 7', 'weiter': 'M14.500 5.500L20 11l-5.500 5.500M20 11h-9.500C6.500 11 4 13.500 4 18', 'brief-offen': 'M4 9.500l8-6 8 6V19a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1zM4.500 10l7.500 5.500 7.500-5.500', 'brief-holen': 'M21 12V6a1 1 0 0 0-1-1H4a1 1 0 0 0-1 1v12a1 1 0 0 0 1 1h8M3.500 6.500l8.500 7 8.500-7M18 14.500v6.500M15 18l3 3 3-3',
 'touchpad': 'M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM3 14.500h18M12 14.500V19', 'touchpad-aus': 'M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z' + STRICH, 'tablett': 'M6 3h12a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM10.500 17.500h3', 'spiel': 'M8 7h8a5 5 0 0 1 5 4.500l.5 4.500a2.500 2.500 0 0 1-4.600 1.500L15.500 15h-7l-1.400 2.500A2.500 2.500 0 0 1 2.500 16l.5-4.500A5 5 0 0 1 8 7zM8.500 9.500v3M7 11h3|' + pkt((15.500, 11, 1.3)), 'box': 'M7 3h10a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM12 11a3 3 0 1 0 0 6 3 3 0 0 0 0-6z|' + pkt((12, 7, 1.4)),
 'server': 'M4 4h16v7H4zM4 13h16v7H4z|' + pkt((7.500, 7.500, 1.2), (7.500, 16.500, 1.2)), 'daten': 'M12 3c4.500 0 7.500 1.300 7.500 3S16.500 9 12 9 4.500 7.700 4.500 6 7.500 3 12 3zM4.500 6v12c0 1.700 3 3 7.500 3s7.500-1.300 7.500-3V6M4.500 12c0 1.700 3 3 7.500 3s7.500-1.300 7.500-3', 'chip': 'M7 7h10v10H7zM10 3.500V7M14 3.500V7M10 17v3.500M14 17v3.500M3.500 10H7M3.500 14H7M17 10h3.500M17 14h3.500', 'paket': 'M12 3l8.500 4.500v9L12 21l-8.500-4.500v-9zM3.500 7.500L12 12l8.500-4.500M12 12v9', 'beamer': 'M4 7h16a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1zM14.500 9a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM6.500 11.500H9M7 16v2.500M17 16v2.500', 'radio': 'M5 8.500h14a1 1 0 0 1 1 1V19a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V9.500a1 1 0 0 1 1-1zM7 8.500L17 4M9 11.500a2.700 2.700 0 1 0 0 5.400 2.700 2.700 0 0 0 0-5.400zM14.500 12.500H17M14.500 16H17', 'telefon-alt': 'M5 10c0-3 3-5 7-5s7 2 7 5v1.500h-4V9.500H9v2H5zM8 12.500h8l2.500 6.500h-13z',
 'neu-hoch': KR + 'M12 16.500v-8M8.500 11.500L12 8l3.500 3.500', 'neu-runter': KR + 'M12 7.500v8M8.500 12.500L12 16l3.500-3.500', 'ebenen': 'M12 4l9 5-9 5-9-5zM3.500 13.500l8.500 5 8.500-5', 'raster': 'M4 4h16v16H4zM4 9.500h16M4 14.500h16M9.500 4v16M14.500 4v16', 'dreieck': 'M12 4.500l8.500 15h-17z', 'vieleck': 'M12 3.500l8.500 6-3.200 10H6.700l-3.200-10z', 'sprechblase': 'M5 4h14a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1h-6l-5 4.500V16H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z',
 'haftnotiz': 'M5 4h14a1 1 0 0 1 1 1v9l-6 6H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM20 14h-5a1 1 0 0 0-1 1v5', 'unterschrift': 'M3.500 17c3-8 5-11 6.500-10s-3 8.500-1.500 9.500S12 12 13 12.500s-1 3 .5 3 2-1.500 3.500-1.500 1.500 1 3.500 1M3.500 20.500h17', 'blatt-schloss': BO + 'M13 3v6h6M14 16h7v5h-7zM15.500 16v-1a2 2 0 0 1 4 0v1', 'blatt-schloss-auf': BO + 'M13 3v6h6M14 16.500h7V21h-7zM15.500 16.500V14a2 2 0 0 1 3.800-.8', 'inhalt': 'M4 6h11M4 12h11M4 18h11|' + pkt((19.500, 6, 1.4), (19.500, 12, 1.4), (19.500, 18, 1.4)), 'zeilenabstand': 'M11 6h10M11 12h10M11 18h10M5.500 4v16M3 6.500L5.500 4 8 6.500M3 17.500L5.500 20 8 17.500',
 'lasso': 'M12 4c5 0 9 2.300 9 5.500S17 15 12 15 3 12.700 3 9.500 7 4 12 4zM7 14.300c-2 .7-2.500 3-.5 3.500s2.500 2 .5 3.200', 'fadenkreuz': 'M12 5a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM12 2v5M12 17v5M2 12h5M17 12h5', 'lesen': 'M12 6.500C10 5 7 4.500 3.500 5v13c3.500-.5 6.500 0 8.500 1.500 2-1.500 5-2 8.500-1.500V5C17 4.500 14 5 12 6.500zM12 6.500v13', 'person-neu': PERSON + PLU, 'person-weg': PERSON + MIN, 'landkarte': 'M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14', 'sprachen': 'M3 6h9M7.500 4v2M10 6c-.5 4-3 6.500-6.500 8M5 9c1 2.500 3 4 5.500 5M11.500 20.500L16 10l4.500 10.500M13 17h6',
 'waage': 'M12 4v16M8 20.500h8M5 7h14M5 7l-2.500 6.500a3 3 0 0 0 5 0zM19 7l-2.500 6.500a3 3 0 0 0 5 0z', 'projekt': 'M4 4h16a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM8 8v8M12 8v4.500M16 8v6', 'querformat': 'M3.500 7h17a.5.500 0 0 1 .5.500v9a.5.500 0 0 1-.5.500h-17a.5.500 0 0 1-.5-.5v-9a.5.500 0 0 1 .5-.5zM18 10.500v3', 'drehen': 'M4.500 12a7.500 7.500 0 0 1 13-5.200L20 9M20 4v5h-5M19.500 12a7.500 7.500 0 0 1-13 5.200L4 15M4 20v-5h5', 'wiederholen': 'M17 3l3 3-3 3M20 6H7a3 3 0 0 0-3 3v2M7 21l-3-3 3-3M4 18h13a3 3 0 0 0 3-3v-2', 'wiederholen-eins': 'M17 3l3 3-3 3M20 6H7a3 3 0 0 0-3 3v2M7 21l-3-3 3-3M4 18h13a3 3 0 0 0 3-3v-2M11 10.500l1.500-1V14.500',
 'album': KR + 'M12 9.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', 'musik': 'M9 18V6l10-2.500V15.500M6.500 15.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM16.500 13a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', 'rechner': 'M6 3h12a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM8.500 7h7|' + pkt((9, 12, 1.2), (12, 12, 1.2), (15, 12, 1.2), (9, 16.500, 1.2), (12, 16.500, 1.2), (15, 16.500, 1.2)), 'becher': 'M7 4h10v6a5 5 0 0 1-10 0zM7 5.500H4V7a3 3 0 0 0 3 3M17 5.500h3V7a3 3 0 0 1-3 3M12 15v4M8 20.500h8', 'zahlenschloss': 'M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6zM12 10.500v4|' + pkt((12, 10, 1.700)), 'schild-aus': SI + STRICH, 'schild-ruf': SI + 'M12 8v4.500|' + pkt((12, 15.700, 1.3)),
 'ton-warn': LA + 'M18 8.500V13|' + pkt((18, 16.500, 1.3)), 'glocke-uhr': 'M12 6a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM12 9.500V13l2.500 1.500M4 6l3-2.500M20 6l-3-2.500', 'hoch-runter': 'M8 20V5M4 9l4-4 4 4M16 4v15M12 15l4 4 4-4', 'warten': 'M7 3h10M7 21h10M8 3v4c0 2 4 3.500 4 5s-4 3-4 5v4M16 3v4c0 2-4 3.500-4 5s4 3 4 5v4', 'ausweis': 'M4 5.500h16a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1zM8.500 9a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM5.700 16c.5-1.300 1.500-2 2.800-2s2.300.7 2.800 2M14.500 10H18M14.500 13.500H18', 'karte-sim': 'M7 3h7l4 4v13a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM9 12h6v5.500H9z',
})
_n("""
eimer: delete remove entry-delete edit-delete-shred tag-delete document-cleanup
kreuz: gtk-close gtk-cancel remove-link
ordner-offen: document-open-data document-open-remote folder-open project-development
ordner-neu: project-development-new-template
projekt: project-defaults projectgrep dashboard-show office-report view-task
lupe: search edit-find-project edit-find-user edit-find-mail quickopen-file quickopen-function quickopen-class file-search filegrep zoom zoom-draw zoom-select zoom-select-fit zoom-fit-selection
lupe-plus: file-zoom-in zoom-in-large
lupe-minus: file-zoom-out zoom-out-large
haus: home go-home-large go-parent-folder
person: user user-properties contact-new-from-user actor
person-neu: list-add-user contact-new address-book-new user-group-new
person-weg: list-remove-user user-group-delete
personen: group group-edit edit-group user-group-properties resource-group
person-neu: group-new
person-weg: group-delete
info: info documentinfo showinfo help-whatsthis state-information kdocumentinfo dialog-messages
frage: dontknow
birne: hint games-hint
sprechblase: help-feedback comment dialog-messages-chat note-speech
tasten: help-keybord-shortcuts key-enter input-keyboard-virtual-on input-keyboard-virtual-show keyboard-layout
lesen: documentation view-readermode view-readermode-active accessories-dictionary
haken: gtk-apply gtk-ok gtk-yes dialog-ok-all answer-correct state-ok
halt: error state-error script-error messagebox_warning
achtung: state-warning
plus: gtk-add spinbox-increase zoom-double-size
minus: spinbox-decrease
stern: non-starred rating-unrated bookmarks-bookmarked-off
stern-voll: starred rating favorite-favorited bookmarks-bookmarked draw-star star-shape
stern-halb: semi-starred rating-half
stern-neu: star-new
verborgen: view-visible-off hidemouse visibility-off layer-visible-off view-private
vorschau: visibility layer-visible-on preview quickview fileview-preview
schloss: document-encrypted-lock password-generate state-locked
blatt-schloss: document-encrypt document-encrypted document-edit-encrypt document-edit-sign-encrypt mail-encrypted
blatt-schloss-auf: document-decrypt document-edit-decrypt document-edit-decrypt-verify
schloss-auf: unlock
kopieren: password-copy username-copy edit-clone document-duplicate selection-make-bitmap-copy copy-coordinates
einfuegen: edit-paste-style edit-paste-in-place special_paste
unterschrift: document-sign draw-calligraphic calligraphy
drucken: document-print-direct document-print-frame
sichern-als: document-save-as-template
blatt-code: scriptnew scriptopen xml-node-duplicate
blatt: document-single template page-simple
laden: download edit-download install run-build-install run-install state-download
uhr: clock download-later upload-later chronometer smallclock
glocke-uhr: appointment-reminder appointment-soon task-reminder kalarm alarm
kalender: appointment-new view-calendar-month view-calendar-upcoming-events view-pim-calendar
kalender-tag: view-calendar-week view-calendar-workweek view-calendar-agenda view-calendar-list
besen: edit-clear-list run-clean
verlauf: edit-undo-history appointment-recurring task-recurring
lasso: edit-select-lasso tool_free_form_selection
auswahl: selection select tool_rect_selection
fadenkreuz: crosshairs find-location mark-location cursor-cross
zeiger: cursor-arrow pointer tool-pointer
raster: view-grid grid-rectangular
kacheln: view-list-icons-large
inhalt: view-table-of-contents-ltr contents insert-table-of-contents view-file-columns
teilen-lr: view-split-effect view-split-auto
fenster: window view-unsplit-effect
fenster-neu: tab-new-background-window
reiter-neu: tab-new-background gtk-tab-new
ww-rechts: window-next go-next-skip
ww-links: window-previous go-previous-skip
w-hoch: window-shade collapse sidebar-collapse
w-runter: window-unshade expand sidebar-expand
nadel: pin
rechts: go-next-use go-next-context zoom-next bboxnext
links: go-previous-use go-previous-context zoom-previous bboxprev
anfang: go-first layer-top
ende: go-last layer-bottom
springen: go-jump-definition go-jump-declaration go-jump-locationbar
hoch: layer-raise selection-raise
runter: layer-lower selection-lower
ebenen: dialog-layers layer-new overlay-layers
lesezeichen-neu: bookmark-add-folder
stift: bookmark-edit tag-edit entry-edit-pen tool_pen draw-path edit-symbolic-pen gtk-edit
rechteck: draw-rectangle-rounded draw-square-inverted-corners tool_rectangle tool_rounded_rectangle
ellipse: draw-circle draw-ellipse-whole tool_ellipse
dreieck: draw-triangle draw-triangle1 draw-triangle2 draw-triangle3 draw-triangle4
vieleck: draw-polygon draw-polygon-star hexagon-shape pentagon-shape tool_polygon
linie: tool_line format-node-line lines-connector
linienzug: draw-bezier-curves draw-connector tool_polyline tool_curve
pinsel: tool_brush backgroundtool
fuellen: tool_flood_fill
pipette: tool_color_picker gtk-color-picker color-select
radierer: tool_eraser
farbe: color-profile color-gradient colorfx paint-swatch whitebalance
deckkraft: contrast
pixel: blurimage blurfx blur
pfeil: draw-arrow-forward
hoch: draw-arrow-up
runter: draw-arrow-down
links: draw-arrow-back
text: tool_text font edittext x-shape-text insert-text-frame
schrift: gtk-select-font font-select list-add-font
haftnotiz: note journal-new pdf-annotations view-pim-notes stickers insert-more-mark knotes_date
tabelle: table insert-table
zeilenabstand: format-line-spacing-normal format-line-spacing-double format-line-spacing-triple
gross-t: format-text-symbol symbols
kommentar: format-text-blockquote
bild: photo viewimage x-shape-image view-media-album-cover insert-image-area
zuschneiden: ratiocrop
kamera: tools-camera
musik: media-default-track media-album-track view-media-track
album: media-album-cover media-default-album
wiederholen: media-playlist-repeat media-repeat-all repeat
wiederholen-eins: media-playlist-repeat-song media-repeat-single
rechts: media-playlist-normal media-repeat-none media-playlist-consecutive media-playlist-no-shuffle
start: media-playback-playing run-build-file debug-execute-to-cursor media-playlist-play notification-progress-active
pause: media-playback-paused state-pause
stopp: media-playback-stopped gtk-stop
rechtschreibung: autocorrection
sprachen: languages language-chooser set-language translate
landkarte: map-flat edit-map routeplanning
welt: map-globe services
ort: map-flat-pin
regler: gtk-preferences run-build-configure adjustlevels dialog-filters view-media-equalizer offline-settings
schraubschluessel: project-development-tools kt-tools
paket: package box
neu-hoch: system-upgrade update-high update-medium system-shutdown-update system-reboot-update
neu-runter: update-low
gut: update-none
eimer-leeren: uninstall
etikett: label tag-properties tag-folder tag-places tag-people tag-events action-rss_tag category
stand: svn-commit
neu-laden: svn-update state-sync update-busy
zweig: branch vcs-branch-delete project-fork
ruhezustand: system-hibernate xfsm-hibernate
sichern: system-save-session backup
mond: system-suspend-inhibited redshift-status-on
sonne: redshift-status-day system-suspend-uninhibited flashlight-on brightness-low high-brightness low-brightness input-keyboard-brightness video-display-brightness keyboard-brightness
antwort: mail-reply-sender mail-replied
weiter: mail-forward mail-forwarded
brief-offen: mail-read mail-mark-read
brief: mail-mark-unread mail-message view-pim-mail
brief-holen: mail-receive mail-folder-inbox
senden: mail-folder-outbox mail-folder-sent mail-queue
achtung: mail-mark-important
verboten: mail-mark-junk
telefon: call-incoming call-outgoing
halt: call-stop call-missed call-end
ton: audio-on audio-ready audio-volume-high-rtl
ton-warn: audio-volume-high-warning audio-volume-high-danger
ton-aus: audio-off
mikro-an: mic-on mic-ready microphone-sensitivity-high microphone-sensitivity-medium microphone-sensitivity-low
mikro-aus: mic-off microphone-sensitivity-muted
kamera: camera-on camera-ready
kamera-aus: camera-off video-off
touchpad: input-touchpad-on touchpad_enabled
touchpad-aus: input-touchpad-off touchpad_disabled
gross-t: input-caps-on keyboard-caps-enabled keyboard-caps-locked
funk-3: network-wireless network-wireless-connected-100 network-wireless-connected-75 network-wireless-100 network-wireless-80 network-wireless-signal-excellent nm-signal-100 nm-signal-75 network-wireless-hotspot
funk-2: network-wireless-connected-50 network-wireless-60 network-wireless-signal-good nm-signal-50
funk-1: network-wireless-connected-25 network-wireless-40 network-wireless-20 network-wireless-signal-ok network-wireless-signal-weak nm-signal-25
funk-0: network-wireless-connected-00 network-wireless-0 network-wireless-signal-none network-wireless-acquiring nm-signal-00 network-wireless-available
funk-aus: network-wireless-disconnected network-wireless-disabled network-wireless-off
netz: network-wired-activated network-wired-available nm-device-wired network-limited
netz-aus: network-wired-disconnected network-wired-unavailable network-offline network-unavailable nm-no-connection offline state-offline
bluetooth: network-bluetooth network-bluetooth-activated network-wireless-bluetooth bluetooth-active
bluetooth-aus: network-bluetooth-inactive bluetooth-disabled
schild: network-vpn
flugzeug: network-flightmode-on flightmode-on transport-mode-flight airplane-mode
netz-an: network-modem
handy: kdeconnect-tray
drehen: rotation-allowed
schloss: rotation-locked-portrait rotation-locked-landscape
karte-sim: auth-sim-locked auth-sim-missing
glocke: notifications
glocke-aus: notifications-disabled
froh: smiley smiley-add
""")
for _t, _p in {'000': 0, '010': 10, '020': 20, '030': 30, '040': 40, '050': 50, '060': 60, '070': 70, '080': 80, '090': 90, '100': 100, 'empty': 0, 'caution': 10, 'low': 20, 'good': 60, 'full': 100}.items():
    for _q in ('', '-profile-balanced', '-profile-performance', '-profile-powersave'): N[f'battery-{_t}{_q}'] = f'akku-{_p}'; N[f'battery-{_t}-charging{_q}'] = f'akku-{_p}-laden'
N['battery-missing'], N['battery-full-charged'] = 'akku-fehlt', 'akku-100-laden'
for _p in range(0, 101, 10): SYM[f'battery-level-{_p}-symbolic'] = f'akku-{_p}'; SYM[f'battery-level-{_p}-charging-symbolic'] = SYM[f'battery-level-{_p}-plugged-in-symbolic'] = f'akku-{_p}-laden'
SYM['battery-level-100-charged-symbolic'] = 'akku-100-laden'
_s("""
akku-100: battery battery-action battery-ups uninterruptible-power-supply input-mouse-battery phone-battery gnome-power-manager
netz-an: ac-adapter
rechner: accessories-calculator
gross-t: accessories-character-map
stift: accessories-text-editor text-editor applications-graphics applications-office document-edit-pen
person-neu: contact-new-person system-users-new
personen: system-users preferences-system-users preferences-system-parental-controls
ausweis: x-office-address-book x-office-addressbook user-info goa-panel auth-smartcard
flugzeug: airplane-mode emoji-travel
kamera: applets-screenshooter camera-photo camera-switch emblem-photos
video: camera-video video-x-generic applications-multimedia emblem-videos folder-videos-film
kamera: camera-web
kamera-aus: camera-disabled camera-hardware-disabled
zertifikat: application-certificate
rss: application-rss+xml
puzzle: application-x-addon extension
chip: application-x-firmware audio-card application-x-appliance
terminal: application-x-executable
paket: package-x-generic application-x-sharedlib software-update-available-box media-zip system-software-install emoji-objects-box
schraubschluessel: applications-engineering applications-utilities applications-development applications-accessories applications-other
spiel: applications-games input-gaming input-gamepad emoji-activities-game
laub: applications-science emoji-nature power-profile-power-saver
lesen: applications-education applications-education-language applications-education-mathematics applications-education-science
welt: applications-network
glocke-uhr: appointment-missed task-due task-past-due
kopfhoerer: audio-headset
box: audio-speakers
radio: audio-radio radio
person: auth-face user-available user-identity emoji-body emoji-people user-away user-busy user-idle user-invisible user-offline user-status-pending user-not-tracked
finger: auth-fingerprint
karte-sim: auth-sim
bluetooth: bluetooth bluetooth-acquiring bluetooth-hardware-active preferences-system-bluetooth preferences-system-bluetooth-activated preferences-system-bluetooth-battery
bluetooth-aus: bluetooth-disconnected bluetooth-hardware-disabled preferences-system-bluetooth-inactive
sprechblase: chat-message-new
kasten: checkbox
kasten-haken: checkbox-checked selection-mode
kasten-strich: checkbox-mixed radio-mixed
kreis: radio-unchecked
kreis-voll: radio-checked
tablett: computer-apple-ipad tablet pda multimedia-player-apple-ipod-touch input-tablet view-paged
bildschirm: computer-laptop computer-fail monitor video-single-display video-display-monitor tv video-television preferences-desktop-remote-desktop screen-shared preferences-desktop-screensaver video-joined-displays preferences-system-details desktop
warten: content-loading image-loading
wetter-sonne: daytime-sunrise weather-clear preferences-desktop-appearance display-brightness
mond: daytime-sunset night-light weather-clear-night-moon
wetter-sonne: night-light-disabled
beamer: display-projector
eimer: folder-trash
laufwerk: drive-harddisk-ieee1394 drive-harddisk-usb drive-harddisk-encrypted drive-harddisk-root drive-multipartition drive-partition media-floppy disk-quota
usb: media-flash-memory-stick media-flash-sd-mmc thunderbolt-usb preferences-system-devices
album: media-optical-bd media-optical-cd media-optical-cd-audio media-optical-dvd media-optical-data media-optical-audio media-optical-video media-optical-mixed-cd media-optical-recordable media-write-cd media-write-dvd media-tape
achtung: emblem-important weather-severe-alert software-update-urgent printer-error printer-warning security-low
haken: emblem-default emblem-checked
neu-laden: emblem-synchronizing mail-send-receive
blatt-text: emblem-documents format-text-plaintext x-office-document-text
musik: emblem-music audio-x-music multimedia-player folder-music-note
stern: emblem-favorite favorites
ball: emoji-activities
fahne: emoji-flags
tasse: emoji-food
birne: emoji-objects help-faq
uhr: emoji-recent
spenden: emoji-symbols emote-love
froh: face-smile face-angel face-monkey emoji-smile preferences-desktop-emoticons
lachend: face-laugh face-smile-big face-raspberry
neutral: face-plain face-shutmouth face-uncertain face-tired
traurig: face-sad face-crying face-sick face-worried face-confused face-embarrassed
zwinkern: face-wink face-smirk face-kiss
erstaunt: face-surprise face-yawn
cool: face-cool face-glasses
boese: face-angry face-devilish
fenster: focus-windows focus-top-bar focus-legacy-systray
ordner-offen: folder-visiting folder-drag-accept folder-open
lupe: folder-saved-search preferences-system-search
schrift: font-x-generic preferences-desktop-font
gross-t: format-text-rich format-text-direction
frage: help-browser system-help image-missing
tasten: input-dialpad preferences-desktop-keyboard preferences-desktop-keyboard-shortcuts preferences-desktop-keyboard-shortcut input-keyboard-virtual
touchpad: input-touchpad
hand: input-touchscreen
touchpad-aus: touchpad-disabled touch-disabled
paket: insert-object
griff: list-drag-handle drag-handle
eimer-leeren: list-remove-all
ort: location-services-active mark-location-pin
verboten: location-services-disabled
brief-holen: mail-inbox
gut: mail-mark-notjunk software-update-installed
mikro-aus: microphone-disabled microphone-hardware-disabled
netz-an: modem network-idle network-rj11-female network-rj45-female
regler: multimedia-volume-control preferences-other open-menu-settings preferences-plugin
balken-4: network-cellular network-cellular-connected network-cellular-signal-excellent network-cellular-2g network-cellular-3g network-cellular-4g network-cellular-5g network-cellular-edge network-cellular-gprs network-cellular-hspa
balken-3: network-cellular-signal-good
balken-2: network-cellular-signal-ok
balken-1: network-cellular-signal-weak
balken-0: network-cellular-signal-none network-cellular-acquiring
balken-aus: network-cellular-disabled network-cellular-hardware-disabled network-cellular-no-route network-cellular-offline
netz-aus: network-error network-no-route network-wired-no-route
hoch-runter: network-transmit-receive
runter: network-receive
hoch: network-transmit
schild: network-vpn-acquiring preferences-security security-medium-shield
schild-aus: network-vpn-disabled network-vpn-disconnected network-vpn-no-route
netz: network-wired network-wired-acquiring network-workgroup preferences-system-network preferences-system-network-proxy
server: network-server certificate-server
daten: network-server-database server-database
funk-3: network-wireless-connected network-wireless-encrypted
funk-aus: network-wireless-hardware-disabled network-wireless-no-route network-wireless-offline
menue: open-menu
querformat: orientation-landscape orientation-landscape-inverse
handy: orientation-portrait-left orientation-portrait-right phone-apple-iphone kdeconnect
telefon-alt: phone-old
waage: power-profile-balanced
tacho: power-profile-performance
farbe: preferences-color colorimeter-colorhug
hand: preferences-desktop-accessibility
kacheln: preferences-desktop-apps
sprachen: preferences-desktop-locale
flaechen: preferences-desktop-multitasking
glocke: preferences-desktop-notification
pinsel: preferences-desktop-theme-global x-office-drawing
bild: preferences-desktop-wallpaper
verborgen: preferences-system-privacy view-conceal
vorschau: view-reveal
teilen: preferences-system-sharing send-to
drucken: printer-network printer-printing cups cupsprinter
scannen: scanner preferences-devices-scanner
schloss: rotation-locked
ganz-rechts: selection-end
ganz-links: selection-start
leiste-r: sidebar-show-right
start: start-here-start
ordner: system-file-manager stock_folder document-multiple
blitz: thunderbolt thunderbolt-acquiring
seiten-fort: view-continuous
seiten-zwei: view-dual
liste: view-list view-list-bullet view-list-compact
nummern: view-list-ordered
spiegeln-h: view-mirror
nadel: view-pin
umbruch: view-wrapped
wetter-heiter: weather-few-clouds
wetter-nacht-heiter: weather-few-clouds-night
mond: weather-clear-night
wetter-nebel: weather-fog
wetter-wolke: weather-overcast
wetter-regen: weather-showers weather-showers-scattered
wetter-schnee: weather-snow
wetter-gewitter: weather-storm
wind: weather-windy weather-tornado
kalender: x-office-calendar
praesentation: x-office-presentation applications-presentation
tabelle: x-office-spreadsheet
lesezeichen: user-bookmarks
""")
_n("""
kasten-haken: checkbox view-task-add task-new
lesezeichen-neu: bookmark-new-list
tauschen: convert exchange-positions-zorder
spenden: donate love help-donate-chf help-donate-eur help-donate-usd help-donate-gbp help-donate-sek help-donate-jpy
blatt-info: exifinfo gtk-properties
fahne: flag-black mail-flag milestone
kleiner: font-size-down
groesser: font-size-up
ganz-rechts: go-down-skip
ganz-links: go-up-skip
fett: gtk-bold
album: gtk-cdrom tools-rip-audio-cd
besen: gtk-clear
netz-an: gtk-connect
netz-aus: gtk-disconnect
schloss: gtk-authentication gpg gpgsm secure-card
start: gtk-execute
kreuz: gtk-no
farbe: gtk-select-color
sichern: gtk-floppy
blatt-text: license viewlog
eimer: mail-deleted layer-delete delete-comment
brief-holen: mail-download-now
unterschrift: mail-signed mail-signed-full mail-signed-fully mail-signed-verified view-certificate-sign
frage: mail-signature-unknown presence_unknown
zusammen: merge
stift: modified edit-node
fuellen: object-fill
ebenen: object-group layer-duplicate
verborgen: object-hidden
vorschau: object-visible
hoch: object-order-front object-order-raise
runter: object-order-back object-order-lower
breite: object-width panel-fit-width
hoehe: object-height panel-fit-height
puzzle: plugins
raster: show-grid
hoch-runter: network-connect-transfer torrents
teilen-lr: split
messen: tool-measure
eimer-leeren: tools-media-optical-erase
hochladen: upload-media
tabelle: view-table view-form
personen: view-process-users view-pim-contacts
baum: view-process-tree view-process-all-tree structure
kalender: view-calendar-birthday view-calendar-holiday
stern: view-media-favorite games-achievements
liste: view-media-playlist view-pim-tasks view-calendar-tasks
person: view-media-artist view-process-own im-user
praesentation: view-statistics view-media-chart office-chart-bar
info: view-media-lyrics
untertitel: add-subtitle
fenster-klein: window-minimize-pip
fenster-zurueck: window-restore-pip
lupe-plus: zoom-in-x zoom-in-y zoom-in-map x-zoom-in y-zoom-in
lupe-minus: zoom-out-x zoom-out-y zoom-out-map x-zoom-out y-zoom-out
lupe-eins: zoom-pixels zoom-half-size zoom-1-to-2 zoom-2-to-1
einpassen: zoom-all zoom-fit-drawing zoom-selection
uhr: chronometer-start clock-large resource-calendar-insert
uhr: network-mobile-available
balken-0: network-mobile-0 network-mobile-on
balken-aus: network-mobile-off
balken-1: network-mobile-20
balken-2: network-mobile-40 network-mobile-60
balken-3: network-mobile-80
balken-4: network-mobile-100
funk-1: network-wireless-connected-20
funk-2: network-wireless-connected-40 network-wireless-connected-60
funk-3: network-wireless-connected-80 network-wireless-on network-wireless-100-locked network-wireless-80-locked
funk-2: network-wireless-60-locked
funk-1: network-wireless-40-locked network-wireless-20-locked
funk-0: network-wireless-0-locked
netz: network-wired-activated-locked
achtung: network-wired-activated-limited network-wireless-100-limited network-wireless-80-limited network-wireless-60-limited network-wireless-40-limited network-wireless-20-limited network-wireless-0-limited
bluetooth: network-bluetooth-activated-locked
waage: battery-profile-balanced
tacho: battery-profile-performance
laub: battery-profile-powersave
neu-hoch: kpackagekit-updates package-upgrade package-upgrade-auto package-installed-outdated outdated
schild: kpackagekit-security firewall-applet
schild-aus: firewall-applet-error
schild-ruf: kpackagekit-important firewall-applet-panic
paket: kpackagekit-inactive package-available package-available-locked package-new repository
halt: package-broken plasmavault_error
neu-runter: package-downgrade
laden: package-install package-install-auto cloud-download
gut: installed package-installed-locked package-installed-updated
verboten: noninstalled im-ban-user
eimer: package-purge package-remove package-remove-auto
neu-laden: package-reinstall
stern-neu: newer
nummer: input-num-on
tasten: input-combo-on input-keyboard-virtual-off
lauf: task-process-0 task-process-1 task-process-2 task-process-3 task-process-4
sonne: redshift-status-off flashlight-off
flugzeug: network-flightmode-off flightmode-off
laufwerk: disk-quota-low disk-quota-high
warten: notification-progress-inactive
personen: groups
daten: network-server-database server-database
teilen: social
""")
_s("""
ordner: folder-activities folder-android folder-appimage folder-black folder-blender folder-blue folder-book folder-bookmark folder-brown folder-build folder-calculate folder-chart folder-cloud folder-comic folder-crash folder-cyan folder-database folder-deb folder-decrypted folder-design folder-desktop folder-development folder-docker folder-downloads folder-drawing folder-dropbox folder-encrypted folder-extension folder-favorites folder-flatpak folder-games folder-gdrive folder-git folder-godot folder-green folder-grey folder-html folder_html folder-image-people folder-image folder-images folder-important folder-java folder-language folder-library folder-locked folder-log folder-mac folder-magenta folder-mail folder-network folder-notes folder-onedrive folder-orange folder-owncloud folder-paint folder-picture folder-podcast folder-presentation folder-print folder-public folder-recent folder-red folder-root folder-rpm folder-script folder-sign folder-snap folder-sound folder-table folder-tar folder-temp folder-text folder-txt folder-unlocked folder-video folder-violet folder-windows folder-yellow
musik: library-music
uhr: document-open-recent
blatt-info: document-page-setup
rechtschreibung: error-correct
flugzeug: airplane-mode-disabled
neu-laden: emblem-synchronizing
neu-hoch: software-update-available
terminal: system-run
senden: mail-outbox
bildschirm: preferences-desktop-display-randr
start: start-here start-here-kde start-here-kde-plasma
schloss: kgpg kleopatra
laden: kget
teilen: krfb
verlauf: klipper
stift: kate
brief: kmail internet-mail
welt: internet-web-browser
glocke-uhr: kalarm
hoch-runter: ktorrent
""")
for _m, _a in zip((Z, N, SYM), _ALT): _m.update(_a)
KOPF = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><defs><style type="text/css" id="current-color-scheme">.ColorScheme-Text{color:#232629;}</style></defs>'
def zeichnen(ziel, werkzeug, vorhanden=()):
    """schreibt actions/<name>.svg; werkzeug: Programm, das Striche in Umrisse umrechnet. Gibt die Zahl der Namen zurück."""
    import os, subprocess
    # Teil 1 Striche, Teil 2 Flächen, Teil 3 schwache Striche (etwa die leeren Bögen beim Funknetz)
    ein = ''.join(f'{n}{e}\t2\t{t}\n' for n, d in Z.items() for e, t in (('', d.split('|')[0]), ('~', (d.split('|') + ['', ''])[2])) if t)
    um = dict(z.split('\t') for z in subprocess.run([werkzeug], input=ein, capture_output=True, text=True, check=True).stdout.splitlines())
    os.makedirs(ziel, exist_ok=True); erste = {}
    alle = dict(N); alle.update({n + '-symbolic': g for n, g in N.items() if not n.endswith('-symbolic')}); alle.update(SYM)
    for n, g in list(alle.items()):   # GTK sucht bei Schrift von rechts nach links eigene Namen
        if n.startswith(('go-next', 'go-previous', 'open-link')) and n.endswith('-symbolic'): alle[n + '-rtl'] = {'links': 'rechts', 'rechts': 'links'}.get(g, g)
    for n, g in sorted(alle.items()):
        p = os.path.join(ziel, n + '.svg')
        if g in erste: os.symlink(erste[g] + '.svg', p); continue
        d = um.get(g, '') + (Z[g].split('|')[1] if '|' in Z[g] else ''); erste[g] = n; schwach = f'<path d="{um[g + "~"]}" fill="currentColor" fill-opacity=".3" class="ColorScheme-Text"/>' if g + '~' in um else ''
        with open(p, 'w', encoding='utf-8') as f: f.write(KOPF + schwach + (f'<path d="{d}" fill="currentColor" class="ColorScheme-Text"/>' if d else '') + '</svg>\n')
    return len(alle), sorted(set(Z) - set(alle.values()))
