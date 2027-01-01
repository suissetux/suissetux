#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
"""dateien.py <ordner> <leere OnlyOffice-Dateien>: Prüfdateien mit Umlauten, Tabelle, Präsentation, Bildern (nur Python-Bordmittel und Pillow)"""
import sys, zipfile, os, struct, zlib
Z, L = sys.argv[1], sys.argv[2]; os.makedirs(Z, exist_ok=True)
j = lambda n: os.path.join(Z, n)
open(j("Notiz mit Ümläuten.txt"), "w").write("Grüezi mitenand – äöü ÄÖÜ éàè ç œ «Zitat» „Zitat“ € 12.50\n\tEingerückt\nLange Zeile: " + "Das ist ein ziemlich langer Satz ohne Umbruch. " * 6 + "\n\nEnde ß nur hier\n")
open(j("alt-windows.txt"), "wb").write("Zürich, Gruyères, Preis 5 €\r\nZeile zwei\r\n".encode("cp1252"))
open(j("-strich.txt"), "w").write("Name beginnt mit einem Strich\n")
open(j("zwei\nzeilen.txt"), "w").write("Name mit Zeilenumbruch\n")
open(j("Liste.csv"), "w").write("Name;Ort;Betrag\nMüller;Zürich;12.50\nBéatrice;Genève;7,5\n")
open(j("Brief.rtf"), "w").write(r"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0 Arial;}}\f0\fs28 Gr\'fcezi aus Z\'fcrich, RTF\par}")
def aendern(quelle, ziel, regeln):
    with zipfile.ZipFile(quelle) as a, zipfile.ZipFile(j(ziel), "w", zipfile.ZIP_DEFLATED) as b:
        for n in a.namelist():
            d = a.read(n)
            if n in regeln: d = regeln[n](d.decode()).encode()
            b.writestr(n, d)
def nach(t, marke, neu): i = t.index(marke) + len(marke); return t[:i] + neu + t[i:]
W = lambda s, f="": f'<w:r><w:rPr>{f}</w:rPr><w:t xml:space="preserve">{s}</w:t></w:r>'
def docx(t):
    i = t.index("<w:body>") + 8; tab = "".join("<w:tr>" + "".join(f'<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr><w:p>{W(z)}</w:p></w:tc>' for z in r) + "</w:tr>" for r in (("Name", "Ort", "Betrag"), ("Müller", "Zürich", "12.50"), ("Béatrice", "Genève", "7.50")))
    rand = "".join(f'<w:{k} w:val="single" w:sz="4" w:space="0" w:color="auto"/>' for k in ("top", "left", "bottom", "right", "insideH", "insideV"))
    return t[:i] + f'<w:p>{W("Überschrift: Grüezi", "<w:b/><w:sz w:val=%s/>" % chr(34).join(["", "40", ""]))}</w:p><w:p>{W("Äpfel, Öl, Übung, naïve, façade – „Zitat“ und 5 €.")}</w:p><w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/><w:tblBorders>{rand}</w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>{tab}</w:tbl>' + t[i:]
aendern(f"{L}/new.docx", "Bericht äöü.docx", {"word/document.xml": docx})
def xlsx(t):
    z = "".join(f'<row r="{r}">' + "".join(f'<c r="{chr(65+c)}{r}" t="inlineStr"><is><t>{w}</t></is></c>' for c, w in enumerate(v)) + "</row>" for r, v in enumerate([("Monat", "Umsatz", "Büro"), ("Jänner", "1200", "Zürich"), ("Février", "980", "Genève")] + [(f"Zeile {i}", str(i * 7), "Köln") for i in range(4, 60)], 1))
    return (t.replace("<sheetData/>", f"<sheetData>{z}</sheetData>") if "<sheetData/>" in t else t.replace("<sheetData></sheetData>", f"<sheetData>{z}</sheetData>"))
aendern(f"{L}/new.xlsx", "Budget.xlsx", {"xl/worksheets/sheet1.xml": xlsx})
def pptx(t):
    f = lambda i, y, s, g: f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="T{i}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="800000" y="{y}"/><a:ext cx="9000000" cy="1200000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="de-CH" sz="{g}"/><a:t>{s}</a:t></a:r></a:p></p:txBody></p:sp>'
    i = t.index("</p:spTree>"); return t[:i] + f(90, 1000000, "Präsentation: Grüezi", 4400) + f(91, 3000000, "Übersicht für Zürich – naïve façade", 2400) + t[i:]
aendern(f"{L}/new.pptx", "Vortrag.pptx", {"ppt/slides/slide1.xml": pptx})
O = 'xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" office:version="1.2"'
for n, art, inhalt in (("Text.odt", "text", '<office:text><text:h text:outline-level="1">ODT: Grüezi Übung</text:h><text:p>Äpfel für 5 €</text:p></office:text>'), ("Tabelle.ods", "spreadsheet", '<office:spreadsheet><table:table table:name="A"><table:table-row><table:table-cell office:value-type="string"><text:p>ODS Müller</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Zürich</text:p></table:table-cell></table:table-row></table:table></office:spreadsheet>')):
    m = f"application/vnd.oasis.opendocument.{art}"
    with zipfile.ZipFile(j(n), "w") as b:
        b.writestr("mimetype", m); b.writestr("content.xml", f'<?xml version="1.0" encoding="UTF-8"?><office:document-content {O}><office:body>{inhalt}</office:body></office:document-content>')
        b.writestr("META-INF/manifest.xml", f'<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2"><manifest:file-entry manifest:full-path="/" manifest:media-type="{m}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>')
from PIL import Image, ImageDraw
def bild(b, h):
    i = Image.new("RGB", (b, h), "#cfe3ff"); d = ImageDraw.Draw(i); d.rectangle((0, 0, b - 1, h - 1), outline="red", width=12); d.polygon([(b * .5, h * .1), (b * .7, h * .4), (b * .3, h * .4)], fill="#0b5fcc"); d.rectangle((b * .1, h * .8, b * .9, h * .9), fill="#0f7b0f"); return i
bild(1600, 900).save(j("Foto quer.jpg"), quality=90); e = Image.Exif(); e[0x112] = 6; bild(1600, 900).save(j("Foto gedreht.jpg"), quality=90, exif=e); bild(500, 900).save(j("Bild hoch.png")); bild(900, 500).save(j("Netz.webp"))
Image.new("RGBA", (400, 300), (0, 0, 0, 0)).save(j("durchsichtig.png"))
bild(850, 1100).save(j("US-Letter.pdf"), resolution=100)
