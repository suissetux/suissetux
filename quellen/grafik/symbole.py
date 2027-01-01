#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – schreibt die beiden Symbolthemen. Namen und Regeln sind für beide gleich, nur die Zeichnungen sind verschieden:
#   kiesel     neuer weicher Satz (kiesel*.py) → symbole/suissetux (blaue Ordner, ab Werk), symbole/suissetux-<farbe> (nur Ordner in dieser Farbe), symbole/hicolor
#   klassisch  „Klassisch Modern“ (stil.py)     → symbole/suissetux-klassisch (Ordner je nach Art), symbole/suissetux-klassisch-blau
# Alles selbst entworfen, keine fremden Logos.
# SPDX-License-Identifier: GPL-3.0-or-later
# Aufruf: python3 -I symbole.py <zielordner> <werkzeug striche> <kiesel|klassisch>   (alles zusammen: bau/werkzeug/symbole-erzeugen)
import glob, os, sys, re, shutil
NEU = {'kiesel': True, 'klassisch': False}[sys.argv[3]]; L = 'suissetux' if NEU else 'suissetux-klassisch'      # Name des Hauptthemas
Z = os.path.join(sys.argv[1], 'symbole'); N = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'namen')
for o in glob.glob(Z + '/suissetux*') + [Z + '/hicolor']:
    if ('klassisch' in os.path.basename(o)) != NEU and (NEU or not o.endswith('/hicolor')): shutil.rmtree(o, ignore_errors=True)
def lies(n): return [l.strip() for l in open(os.path.join(N, n), encoding='utf-8') if l.strip() and l[0] != '#']
def w(p, s):
    p = os.path.join(Z, p); os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, 'w', encoding='utf-8') as f: f.write(s)
def link(p, ziel):
    p = os.path.join(Z, p); os.makedirs(os.path.dirname(p), exist_ok=True)
    if not os.path.lexists(p): os.symlink(ziel, p)
def lg(i, a, b, x1=0, y1=0, x2=0, y2=1): return f'<linearGradient id="{i}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>'
def svg(defs, body): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48"><defs>{defs}</defs>{body}</svg>\n'
import types
HIER = os.path.dirname(os.path.abspath(__file__))
def modul(n): m = types.ModuleType(n); m.__file__ = os.path.join(HIER, n + '.py'); exec(open(m.__file__, encoding='utf-8').read(), m.__dict__); return m
Stil = modul('kiesel' if NEU else 'stil')

# ---------- Beschriftung: eigene Strichschrift, damit keine Schriftart nötig ist ----------
A = {'A':'M0 6V2.200A2 2.200 0 0 1 4 2.200V6M0 4H4','B':'M0 0V6H2.400A1.500 1.500 0 0 0 2.400 3H0M2.200 3A1.500 1.500 0 0 0 2.200 0H0','C':'M4 1.400A2 2 0 0 0 0 2V4A2 2 0 0 0 4 4.600','D':'M0 0V6H1.600A2.400 2.400 0 0 0 4 3.600V2.400A2.400 2.400 0 0 0 1.600 0Z',
 'E':'M3.700 0H0V6H3.700M0 3H3.200','F':'M3.700 0H0V6M0 3H3.200','G':'M4 1.400A2 2 0 0 0 0 2V4A2 2 0 0 0 4 4V3.300H2.500','H':'M0 0V6M4 0V6M0 3H4','I':'M0 0V6','J':'M3.200 0V4.300A1.600 1.700 0 0 1 0 4.500','K':'M0 0V6M3.800 0L0 3.600M1.400 2.400L4 6','L':'M0 0V6H3.500',
 'M':'M0 6V0L2.300 3.600L4.600 0V6','N':'M0 6V0L4 6V0','O':'M0 2A2 2 0 0 1 4 2V4A2 2 0 0 1 0 4Z','P':'M0 6V0H2.300A1.700 1.700 0 0 1 2.300 3.400H0','Q':'M0 2A2 2 0 0 1 4 2V4A2 2 0 0 1 0 4ZM2.600 4.400L4.200 6.300','R':'M0 6V0H2.300A1.700 1.700 0 0 1 2.300 3.400H0M2 3.400L4 6',
 'S':'M3.800 1.300C3.600 .4 2.900 0 2 0C.8 0 .1 .6 .1 1.500C.1 3.400 3.900 2.600 3.900 4.500C3.900 5.400 3.100 6 2 6C.9 6 .2 5.500 0 4.600','T':'M0 0H4M2 0V6','U':'M0 0V4A2 2 0 0 0 4 4V0','V':'M0 0L2 6L4 0','W':'M0 0L1.300 6L2.700 1.400L4.100 6L5.400 0','X':'M0 0L4 6M4 0L0 6','Y':'M0 0L2 3L4 0M2 3V6','Z':'M0 0H4L0 6H4',
 '0':'M0 2A2 2 0 0 1 4 2V4A2 2 0 0 1 0 4Z','1':'M0 1.200L1.500 0V6','2':'M.1 1.600A1.900 1.700 0 0 1 3.900 1.700C3.900 3.200 0 4.400 0 6H4','3':'M.2 .8C1.200 -.3 3.700 -.1 3.700 1.500A1.600 1.500 0 0 1 2 3A1.800 1.500 0 0 1 2 6C1 6 .3 5.600 0 5','4':'M3 6V0L0 4.200H4','5':'M3.700 0H.6L.3 2.600C1.500 2 4 2.200 4 4.100C4 6.200 1.100 6.500 0 5.200',
 '6':'M3.500 .4C1.500 -.4 0 1.500 0 4A2 2 0 1 0 2 2.200C1 2.200 .3 2.800 0 3.600','7':'M0 0H4L1.500 6','8':'M2 3A1.500 1.500 0 1 1 2.010 3M2 3A1.700 1.500 0 1 0 2.010 3','9':'M.5 5.600C2.500 6.400 4 4.500 4 2A2 2 0 1 0 2 3.800C3 3.800 3.700 3.200 4 2.400','+':'M.2 3H3.800M2 1.200V4.800'}
Br = dict(I=0, M=4.6, W=5.4, J=3.2, L=3.5, E=3.7, F=3.7); Br['1'] = 1.5
def schrift(t, cx, cy, hoehe, maxb, farbe='#FFFFFF'):
    ab = 1.9; b = sum(Br.get(c, 4) for c in t) + ab * (len(t) - 1); f = min(hoehe / 6, maxb / b); x = cx - b * f / 2; r = ''
    for c in t: r += f'<path d="{A[c]}" transform="translate({x:.2f} {cy-3*f:.2f}) scale({f:.3f})"/>'; x += (Br.get(c, 4) + ab) * f
    return f'<g fill="none" stroke="{farbe}" stroke-width="{1.25:.2f}" stroke-linecap="round" stroke-linejoin="round">{r}</g>'

# (Muster für Ordnernamen, Zeichen, Farbe)
OR = [('^folder-projects$','projekt','marine'),('desktop','monitor','tisch'),('appimage','rakete','orange'),('design','pinsel','pink'),('document|text|txt','text','grau'),('download','pfeil-ab','gruen'),('music|sound','note','musik'),('picture|image|photo','bild','azur'),('video','film','lila'),('game|godot','spiel','violett'),('cloud|dropbox|gdrive|onedrive|owncloud|mega','wolke','blau'),
 ('network|remote','netz','tuerkis'),('public|people','personen','orange'),('templat','vorlage','schiefer'),('temp','uhr','grau'),('recent','uhr','orange'),('favorit|important','stern','rot'),('bookmark','lesezeichen','rot'),('mail','mail','azur'),('unlocked|decrypted','schloss-auf','gruen'),
 ('locked|encrypted|root','schloss','schiefer'),('sign','schluessel','gruen'),('database','datenbank','violett'),('table|calculate','tabelle','gruen'),('chart','diagramm','gruen'),('presentation','praesentation','orange'),('book|library|comic','buch','braun'),('notes','stift','orange'),('print','drucker','schiefer'),
 ('podcast','podcast','lila'),('language','sprache','violett'),('html','welt','azur'),('script|development|java|build|git','code','marine'),('docker|appimage|flatpak|snap|deb|rpm|tar|extension','paket','orange'),('design|drawing|paint|blender','pinsel','pink'),('android|mac|windows','telefon','grau'),('activit','kacheln','violett'),('log|crash','warnung','orange'),('trash','kreuz','rot')]
FARBNAMEN = {'blue':'blau','cyan':'azur','green':'gruen','grey':'grau','orange':'orange','red':'rot','violet':'lila','magenta':'pink','yellow':'gelb','brown':'braun','black':'schiefer'}

# Zeichnungen der eigenen Programme (Papierkorb, Wetter, Programmsymbole)
def eigen(n): return Stil.appbild(Stil.SCHALE, n) if NEU else open(os.path.join(HIER, '../symbole/bilder/klassisch/schale', n + '.svg'), encoding='utf-8').read()
def kachel(z, f): return Stil.ding(z, f) if NEU else Stil.ding_(z, f)
def seite(z, f, text='', klein=False): return Stil.seite(z, f, text, schrift, klein) if NEU else Stil.seite_(z, f, text, schrift, klein)
Logo = modul('logo')
def startlogo(): return Logo.abzeichen() + '\n'   # auf rundem Nachthimmel, damit es auf hellem und dunklem Grund gleich gut zu sehen ist

# ---------- Dokumenttypen: Regeln (Muster auf den MIME-Namen → Zeichen, Farbe) ----------
MR = [('^text-plain$|markdown|readme|x-log$|x-nfo','text','grau'),('pdf','text','rot'),('spreadsheet|excel|sheet|csv|tab-separated|gnumeric|calc|wps-office.xl|quattro|applix-s|siag|dif$|lotus','tabelle','gruen'),('presentation|powerpoint|impress|slide|wps-office.p|kpresenter|keynote','praesentation','orange'),
 ('msword|wordprocessing|ms-word|wps-office.do|opendocument.text|writer|abiword|kword|wordperfect|mswrite|applix-w|rtf|office-document|libreoffice.*(text|master)|pages','text','blau'),('epub|fictionbook|fb2|mobi|chm|comic|cbr|cbz|viewbib|audiobook','buch','braun'),
 ('opendocument.(draw|graph|image)|libreoffice.*drawing|sun.xml.draw|stardivision.draw|visio|office-drawing|dwg|dgn|dxf|cad|step|stl|3mf|^model','pinsel','pink'),('formula|math|kformula','formel','violett'),('database|access|sqlite|sql|kexi|dbf|mdb','datenbank','violett'),
 ('chart','diagramm','gruen'),('calendar','kalender','rot'),('vcard|address|contact|directory','person','azur'),('message|mail|outlook|mbox|smtp|tnef','mail','azur'),
 ('certificate|x509|pkix|pkcs|pem|pgp|gpg|kleopatra|signature|encrypted|crypt|keepass|openvpn|cisco','schluessel','gelb'),('font|ttf|otf|afm|pcf','schrift','violett'),('playlist|mpegurl|scpls|cue$','note','lila'),('^audio|audacity|x-cda','note','pink'),
 ('subtitle|srt|subrip|sami|vtt|ssa|microdvd|subviewer|mpsub','blase','lila'),('^video|kdenlive|flash-video|matroska|realmedia|mplayer|ogm','film','lila'),('svg|illustrator|postscript|eps|xfig|krita|xcf|psd|photoshop|openraster|scribus|publisher','pinsel','pink'),('^image|djvu|dicom','bild','tuerkis'),
 ('appimage','rakete','orange'),('iso|cd-image|raw-disk|disk-image|diskimage|qemu|vdi|vmdk|vhd|virtualbox|squashfs|ms-wim|floppy|disc|partition','disc','grau'),('debian|x-deb|rpm|flatpak|appimage|snap$|android|package|appx|msix|addin|extension|xpinstall|java-archive|x-jar','paket','orange'),
 ('zip|compress|tar|rar|7z|lzma|xz|zst|bzip|gzip|archive|lha|cpio|arj|arc$|zoo|lz4|lrz|x-ace|x-ar$|cab|stuffit|macbinary|brotli|x-it87','paket','gelb'),('torrent|nzb|kgetlist|metalink|partial','pfeil-ab','gruen'),
 ('rom$|-rom|gameboy|nintendo|genesis|sega|playstation|doom|gamecube|wii|-pak$|saturn|xbox|amiga','spiel','violett'),('html|xhtml|php|wiki|mhtml|mimearchive|uri|url$|wml|rss|atom|opml|desktop-?shortcut','welt','azur'),
 ('shellscript|x-script|executable|msdownload|dosexec|ms-dos|msi$|bat$|powershell|sharedlib|object$|x-core|pie-|x-desktop','terminal','schiefer'),
 ('css|sass|scss|less','palette','azur'),('javascript|json|typescript|jsx|coffee','code','gelb'),('python|ipynb','code','marine'),('rust','code','orange'),('ruby|perl|lua|haskell|scala|kotlin|swift|dart|erlang|elixir|clojure|julia|groovy','code','rot'),
 ('java|csharp|c\\+\\+|csrc|chdr|objc|x-go|nim|vala|fortran|pascal|adasrc|assembl|tcl|basic|cobol|ocaml|scheme|lisp|dsrc|eiffel|verilog|vhdl|qml|gdscript|cmake|makefile|meson|docker|awk|m4|sagemath|glsl|opencl|patch|diff|-r$|matlab|octave|typst|x-tex|texinfo|lyx|bibtex|x-src|source','code','blau'),
 ('xml|yaml|toml|ini|config|xsl|dtd|sgml|rdf|relaxng|desktop|designer|qt|theme|gvfs|property','zahnrad','grau'),('markdown|readme|changelog|copying|authors|credits|install|log|nfo|^text|plain','text','grau'),('kml|gpx|marble|geo|google-earth','karte','gruen')]
FEST = {'text/vcard':'VCF','application/vnd.ms-excel':'XLS','application/vnd.ms-powerpoint':'PPT','application/msword':'DOC','video/mp4':'MP4','application/javascript':'JS','text/javascript':'JS','application/xml':'XML','application/vnd.debian.binary-package':'DEB','application/pgp-keys':'KEY','text/calendar':'ICS','application/vnd.sqlite3':'DB','application/vnd.appimage':'APPIMG','application/x-iso9660-appimage':'APPIMG','application/x-bittorrent':'TORRENT','text/rust':'RS','application/x-java-archive':'JAR','application/vnd.rar':'RAR','application/x-7z-compressed':'7Z','application/x-tar':'TAR','application/zstd':'ZST','application/x-xz':'XZ','application/x-bzip2':'BZ2','image/heif':'HEIC','image/svg+xml':'SVG','audio/x-wav':'WAV','audio/vnd.wave':'WAV','audio/mp4':'M4A','audio/ogg':'OGG','audio/x-vorbis+ogg':'OGG','video/x-msvideo':'AVI','video/vnd.avi':'AVI','video/x-ms-wmv':'WMV','text/x-java':'JAVA','text/x-csharp':'CS','text/x-go':'GO','application/toml':'TOML','application/x-php':'PHP','application/x-ruby':'RB','text/plain':'TXT','text/markdown':'MD','text/html':'HTML','image/jpeg':'JPG','image/tiff':'TIFF','audio/mpeg':'MP3','audio/midi':'MIDI','application/gzip':'GZ','application/x-shellscript':'SH','application/x-executable':'BIN','application/x-sharedlib':'SO','text/x-python':'PY','text/x-c++src':'CPP','text/x-c++hdr':'HPP','text/x-csrc':'C','text/x-chdr':'H','application/yaml':'YAML','application/x-yaml':'YAML','application/zip':'ZIP','video/quicktime':'MOV','video/x-matroska':'MKV','video/mpeg':'MPG','application/postscript':'PS','application/x-ms-dos-executable':'EXE','application/vnd.microsoft.portable-executable':'EXE','text/x-makefile':'MAKE','application/x-desktop':'APP','application/xhtml+xml':'XHTML','application/x-compressed-tar':'TGZ','application/x-xz-compressed-tar':'TXZ','application/x-bzip-compressed-tar':'TBZ','application/x-zstd-compressed-tar':'TZST','application/vnd.efi.iso':'ISO','application/x-perl':'PL','text/x-log':'LOG','text/csv':'CSV'}
def regel(n):
    for m, a, b in MR:
        if re.search(m, n): return a, b
    return None
endung = {a: b.upper() for a, b in (l.split(':') for l in lies('endungen.txt'))}   # bevorzugte Endung laut shared-mime-info
for l in lies('globs2.txt'):
    t = l.split(':'); m = re.fullmatch(r'\*\.([A-Za-z0-9+]+)', t[2])
    if m and t[1] not in endung and len(m[1]) <= 8: endung[t[1]] = m[1].upper()
endung.update(FEST)
generisch = dict(l.split(':') for l in lies('generic-icons.txt') if ':' in l)
namen = {}
for t in lies('types.txt') + list(endung): namen[t.replace('/', '-')] = t
for n in lies('mimetypes.txt'): namen.setdefault(n, None)
alias = {}
for l in lies('aliases.txt'):
    a, b = l.split(); alias[a.replace('/', '-')] = b.replace('/', '-')
OB = {'libreoffice-text':'ODT','libreoffice-oasis-text':'ODT','libreoffice-spreadsheet':'ODS','libreoffice-oasis-spreadsheet':'ODS','libreoffice-presentation':'ODP','libreoffice-oasis-presentation':'ODP','libreoffice-drawing':'ODG','libreoffice-oasis-drawing':'ODG','libreoffice-formula':'ODF','libreoffice-database':'ODB','application-wps-office.doc':'DOC','application-wps-office.docx':'DOCX','application-wps-office.xls':'XLS','application-wps-office.xlsx':'XLSX','application-wps-office.ppt':'PPT','application-wps-office.pptx':'PPTX'}

SETZ = [('user-password','schloss','marine'),('accessib|kaccess','mensch','blau'),('activit','kacheln','violett'),('animation|effects|launch-feedback','rakete','pink'),('baloo|search|krunner','lupe','azur'),('display-color|desktop-color|color','palette','pink'),('crypto|password|sudo|kerberos','schluessel','gelb'),('cursor','verschieben','grau'),('default-app','stern','gelb'),
 ('randr|desktop-display|display','monitor','azur'),('emotic|smile','emoji','gelb'),('feedback','blase','gruen'),('filetype|document','vorlage','blau'),('filter','lupe','violett'),('font','schrift','violett'),('gaming','spiel','violett'),('screenedge|gesture|navigation','verschieben','tuerkis'),('icons','kacheln','orange'),
 ('keyboard|shortcut','tastatur','schiefer'),('locale|language|timezone-','sprache','tuerkis'),('menu-edit|menu','text','azur'),('mouse|scroll','maus','grau'),('multimedia|mediacontrol|amarok','film','lila'),('notification','glocke','orange'),('peripheral|thunderbolt','usb','tuerkis'),('screensaver|lock','schloss','marine'),('sound|speech','lautsprecher','pink'),
 ('tablet','stift','violett'),('windowdeco|system-windows|virtual$|window','fenster','azur'),('theme-global|plasma-theme|desktop-theme|desktop-plasma|kde-gtk|gtk','pinsel','pink'),('touchpad|touchscreen','finger','tuerkis'),('online-acc','wolke','azur'),('user','person','gruen'),('wallpaper','bild','tuerkis'),('cpu|kernel|hwinfo|hardware','chip','tuerkis'),
 ('optical|media','disc','lila'),('printer','drucker','schiefer'),('scanner','scanner','grau'),('git|devel','code','schiefer'),('kde-?connect','telefon','azur'),('releasenotes|log|journal|messages','text','grau'),('plugin|addon|extension','puzzle','lime'),('firewall|apparmor|security|adblock','schild','gruen'),('smart|performance|status|energy','puls','rot'),
 ('backup|snapper','sicherung','gruen'),('bluetooth','bluetooth','blau'),('partition|disk','platte','grau'),('linux|support|help','frage','azur'),('login|session|startup|splash|bootloader','rakete','violett'),('mail','mail','azur'),('power','batterie','lime'),('time|ntp|schedule|calend','uhr','orange'),('container|docker','container','azur'),('virtual|vm','monitor','violett'),
 ('server|nfs|samba|share|ldap|nis|iscsi|dns|dhcp|ftp|http','server','marine'),('cookies|cache|web|identif|stylesheet|ssl','welt','azur'),('network|proxy|vpn|dsl|lan|ethernet|remote|host|wol','netz','tuerkis'),('update|sw_source|software','neu','blau'),('services|sysconfig|system-group|misc','zahnrad','grau'),('wireless|wifi','wlan','azur'),('.','zahnrad','grau')]
KAT = {'accessories':('kacheln','orange'),'all':('kacheln','azur'),'development':('code','violett'),'education':('hut','marine'),'education-language':('sprache','tuerkis'),'education-mathematics':('formel','violett'),'education-science':('kolben','gruen'),'engineering':('chip','tuerkis'),'games':('spiel','violett'),'graphics':('palette','pink'),'internet':('welt','azur'),'multimedia':('film','lila'),'network':('netz','tuerkis'),'office':('text','blau'),'other':('puzzle','lime'),'science':('kolben','gruen'),'system':('zahnrad','grau'),'utilities':('kacheln','orange')}
# `system-run` steht in der Startdatei von kdialog: Auswahl- und Fragefenster zeigen ein Fenster, kein Terminal
# `kde-frameworks` gehört kded: Sein einziges Fenster bei SuisseTux fragt nach dem Passwort eines verschlüsselten Laufwerks
APP = [('system-run','fenster','azur'),('calculator|kcalc|kalk','rechner','gruen'),('character-map|kcharselect','schrift','violett'),('screenshot|spectacle|ksnapshot','ausschnitt','lila'),('text-editor|kate$|kwrite|words|kword','stift','orange'),('terminal|konsole|yakuake','terminal','schiefer'),('^ark$|\\.ark$|file-archiver','paket','orange'),('okular|graphics-viewer','buch','rot'),
 ('gwenview|kphotoalbum|digikam|showfoto|koko|kuiviewer','bild','tuerkis'),('kolourpaint|karbon|krita','pinsel','pink'),('elisa|juk|vvave|amarok|kwave|minuet','note','pink'),('dragon|kaffeine|kmplayer|haruna|media-center|kdenlive|subtitlecomposer','film','lila'),('kamoso','kamera','rot'),('file-manager|dolphin|krusader|system-file','ordner','blau'),
 ('systemsettings|breeze-settings|^systemsettings$','zahnrad','grau'),('system-software-update|kup$','neu','blau'),('software-install|muon|discover|apper|appstore','paket','azur'),('korganizer|office-calendar|calindori|kongress|zanshin|korg','kalender','rot'),('kaddressbook|address-book|office-address','person','azur'),('kmail|internet-mail|mail-client|kontact|kube','mail','azur'),
 ('kdeconnect|telephon|plasma-mobile','telefon','azur'),('ksysguard|system-monitor|plasma-systemmonitor|energy-monitor|massif','puls','gruen'),('filelight','torte','orange'),('partition|ntfs|kfloppy|usb-creator|k3b','platte','grau'),('kalarm|ktimer|kronometer|kteatime|clock','uhr','orange'),('kfind|baloo|kmag|cuttlefish|ikona|iconexplorer','lupe','azur'),
 ('kget|ktorrent','pfeil-ab','gruen'),('krdc|krfb','monitor','tuerkis'),('smb4k|knetattach|network-manager','netz','tuerkis'),('kwallet|vault|kleopatra|kgpg','schluessel','gelb'),('kcolorchooser|kontrast','palette','pink'),('firewall|sweeper','schild','gruen'),('kfontview|font-installer','schrift','violett'),('kdevelop|cervisia|kompare|kdiff|kdesvn|umbrello|lokalize|kapptemplate|kcachegrind|kirigami-gallery','code','marine'),
 ('skanlite|skanpage|scanner','scanner','grau'),('konversation|kopete|neochat|telepathy|choqok|blog','blase','gruen'),('kmymoney|skrooge|calligrasheets|labplot|kchart|kexi|kspread|^sheets|^nota$','tabelle','gruen'),('calligrastage|kpresenter|^stage','praesentation','orange'),('kmix|volume-control','lautsprecher','pink'),('klipper|knotes|kjots','vorlage','gelb'),
 ('konqueror|falkon|web-browser|rekonq|qupzilla','welt','azur'),('help|khelpcenter','frage','azur'),('log-viewer|kjournald','text','grau'),('kmenuedit','text','azur'),('kmousetool|kmouth','maus','grau'),('ktouch','tastatur','orange'),('kuser','personen','gruen'),('crow-translate|crowtranslate|parley|kiten|khangman|kanagram','sprache','tuerkis'),('kalzium|step$','kolben','gruen'),('kalgebra|kmplot|kig$|cantor|kbruch','formel','violett'),('marble|kgeography|kstars|puremaps|ktrip','karte','gruen'),
 ('bomber|bovo|granatier|kajongg|kapman|katomic|kblackbox|kblocks|kbreakout|kdiamond|kfourinline|kigo|killbots|kiriki|kjumpingcube|klines|kmahjongg|knights|kolf|kollision|konquest|kpat|kreversi|kshisen|ksirk|ksnakeduel|kspaceduel|ksquares|ksudoku|kubrick|palapeli|picmi|fifteenpuzzle|blinken|skladnik','spiel','violett')]
# Eigenständige Programme, die nicht mitgeliefert werden: Sie zeigen ihr Original-Logo (aus Breeze oder dem Paket), nie ein Bild von uns.
MARKEN = r'(org\.kde\.)?(kdenlive|digikam|showfoto|krita|kdevelop|labplot2?|amarok|vvave|juk|kaffeine|haruna|kmplayer|k3b|ktorrent|kmymoney|skrooge(-.*)?|falkon|konqueror|rekonq|qupzilla|krusader(_.*)?|kstars|kphotoalbum|subtitlecomposer|umbrello|cantor|octave|crow-translate|neochat|konversation|kopete|choqok|kile|karbon|calligra.*|minuet|puremaps|gcompris-qt|kleopatra|parley|kontact)'
GER = [('external-ssd','ssd','blau'),('harddisk-external','hdd','schiefer'),('media-flash','sdkarte','violett'),('drive-harddisk|^drive$|multidisk|multipartition|drive-partition','platte','grau'),('removable|pendrive|media-flash|media-floppy','usb','tuerkis'),('optical|write-cd|write-dvd','disc','lila'),('headset|headphone','kopfhoerer','violett'),('speaker|audio-card','lautsprecher','pink'),('microphone','mikro','rot'),('radio','radio','braun'),('camera','kamera','schiefer'),
 ('gam(epad|ing)','spiel','violett'),('keyboard','tastatur','schiefer'),('mouse','maus','grau'),('touchpad|touchscreen','finger','tuerkis'),('input-tablet','stift','violett'),('tvremote|dialpad','fernbed','schiefer'),('printer|cups','drucker','schiefer'),('scanner','scanner','grau'),('phone|smartphone','telefon','azur'),('^tablet','tablett','azur'),('^computer|laptop|television|^tv|^monitor$|^video-display$','monitor','azur'),('cpu|memory','chip','tuerkis'),('multimedia-player','note','pink')]
def erste(L, n):
    for m, a, b in L:
        if re.search(m, n): return a, b
class Satz:
    """schreibt jede Zeichnung nur einmal, gleiche Bilder werden zu Verknüpfungen. Kiesel hat dazu je eine Fassung für 16 bis 27 Punkte (Ordner 16 und 48)"""
    def __init__(s, d, zwei=NEU): s.d = d; s.da = {}; s.kl = Satz(d + '/16', False) if zwei else None; s.d += '/48' if zwei else ''
    def gib(s, name, schl, bau, neu=False):
        """neu: eine schon vorhandene Zeichnung unter diesem Namen ersetzen; Namen, die darauf verweisen, zeigen dann auch die neue"""
        if s.kl: s.kl.gib(name, schl, lambda: Stil.klein(bau), neu)
        if neu:
            o = os.path.join(Z, f'{s.d}/{name}.svg')
            if os.path.isfile(o) and not os.path.islink(o): w(f'{s.d}/{name}.svg', bau()); return
            if os.path.islink(o): os.remove(o)
        p = f'{s.d}/{name}.svg'
        if os.path.lexists(os.path.join(Z, p)): return
        if schl in s.da: link(p, s.da[schl] + '.svg')
        else: s.da[schl] = name; w(p, bau())
mt, mk = Satz(f'{L}/mimetypes/48', False), Satz(f'{L}/mimetypes/16', False)
for n, t in sorted(namen.items()):
    if t and t.startswith(('inode/', 'x-content/', 'x-scheme-handler/')) or n == 'inode-directory': continue
    r = regel(t.replace('/', '-') if t else n) or erste([('executable|addon','terminal','schiefer'),('package','paket','gelb'),('spreadsheet','tabelle','gruen'),('presentation','praesentation','orange'),('office','text','blau'),('image','bild','tuerkis'),('video','film','lila'),('script','code','blau'),('font','schrift','violett'),('.','vorlage','grau')], generisch.get(t or '', 'x'))
    text = OB.get(n) or (endung.get(t) if t else None) or endung.get((alias.get(n) or '').replace('-', '/', 1)) or ''
    if not text and n in alias:
        text = endung.get(namen.get(alias[n]) or '', '')
    if not t and not text: text = {'application-x-rar':'RAR','application-x-trash':'BAK','text-x-generic':'','x-office-document':'','application-msword':'DOC'}.get(n, '')
    mt.gib(n, (r, text), lambda: seite(*r, text)); mk.gib(n, (r,), lambda: seite(*r, klein=True))
for a, b in alias.items():
    for s, k in ((mt, 48), (mk, 16)):
        if os.path.lexists(os.path.join(Z, f'{L}/mimetypes/{k}/{b}.svg')): link(f'{L}/mimetypes/{k}/{a}.svg', b + '.svg')

# Einträge der Seitenleiste von Dolphin und den Dateidialogen, für die KDE sonst farblose Zeichen nimmt
# Heute und Gestern geändert sind Dateien: Kalenderblätter gehören nur SuiCalendar (Nutzer, 31.12.2026)
FARBIG = {'go-jump-today':('geaendert','azur'),'view-calendar-day':('geaendert-gestern','azur'),'tag':('etikett','gruen')}
# Ordner. ORTE: alle Namen; für jeden sagt ort(), was er zeigt
ORTE = [x for x in lies('places.txt') if x != 'folder-new'] + ['document-open-recent','inode-directory','folder-home','user-home-open','folder-visiting','folder-drag-accept','folder-open-recent','folder-drive','folder-projects','folder-bookmarks','user-bookmarks'] + list(FARBIG)
def ort(n):
    if n.startswith('start-here'): return 'logo', None
    if n.startswith('folder-') and n[7:] in FARBNAMEN: return 'farbe', FARBNAMEN[n[7:]]
    if n in ('folder','inode-directory','stock_folder','folder-visiting','document-multiple'): return 'leer', None
    if n in ('folder-open','folder-drag-accept'): return 'offen', None
    if n in ('user-home','folder-home','user-home-open'): return 'heim', None
    if n == 'document-open-recent': return 'zuletzt', None
    if n in FARBIG: return 'farbig', FARBIG[n]
    if n == 'user-identity': return 'ich', None
    if n in ('user-trash','user-trash-full','folder-trash'): return 'korb', 'korb-voll' if n.endswith('full') else 'korb-leer'
    if n in ('user-desktop','desktop'): return 'tisch', None
    if n.startswith(('folder','user-','library')): r = erste(OR, n); return ('art', r) if r else ('leer', None)
    return None, None
# In kleinen Listen (16–27 px) zeigt Klassisch Modern gut erkennbare Einzelbilder statt Ordner
KLEIN = {'projekt':('projekt','marine'),'text':('text','grau'),'pfeil-ab':('pfeil-ab','gruen'),'note':('note','musik'),'bild':('bild','azur'),'film':('film','lila'),'monitor':('monitor','azur'),'netz':('netz','tuerkis')}
def orte_klassisch(th, leer):
    gr, kl = Satz(f'{th}/places/48', False), Satz(f'{th}/places/16', False)
    def beide(n, s, a, b=None): gr.gib(n, s, a); kl.gib(n, s, b or a)
    for n in ORTE:
        was, r = ort(n)
        if was == 'logo': beide(n, was, startlogo)
        elif was == 'farbe': beide(n, ('f', r), lambda: Stil.ordner(r))
        elif was == 'leer': beide(n, was, lambda: Stil.ordner(leer))
        elif was == 'offen': beide(n, was, lambda: Stil.ordner(leer, '', True))
        elif was == 'heim': beide(n, was, lambda: Stil.ordner_('haus', 'blau'), lambda: kachel('haus', 'blau'))
        elif was == 'zuletzt': beide(n, was, lambda: kachel('zuletzt', 'azur'))
        elif was == 'farbig': beide(n, r, lambda: kachel(*r))
        elif was == 'ich': beide(n, was, lambda: kachel('person', 'gruen'))
        elif was == 'korb': beide(n, r, lambda: eigen(r))
        elif was == 'tisch': beide(n, was, lambda: Stil.ordner_('monitor', 'tisch'), lambda: kachel('monitor', 'azur'))
        elif was == 'art':
            gr.gib(n, r, lambda: Stil.ordner_(*r))
            if r[0] in KLEIN: kl.gib(n, r, lambda: kachel(*KLEIN[r[0]]))
            else: kl.gib(n, r, lambda: Stil.ordner(r[1]))
def netzordner(farbe): return Stil.ordner(farbe, 'netz')
def orte_kiesel(th, farbe):
    """alle Ordner in einer Farbe, das Zeichen sagt, was drin ist. Die kleinen Themen enthalten nur, was von der Farbe abhängt; der Rest kommt vom Hauptthema"""
    pl, haupt = Satz(f'{th}/places'), th == L
    for n in ORTE:
        was, r = ort(n)
        if was in ('logo', 'farbe', 'zuletzt', 'farbig', 'ich', 'korb') and not haupt: continue
        if was == 'logo': pl.gib(n, was, startlogo)
        elif was == 'farbe': pl.gib(n, ('f', r), lambda: Stil.ordner(Stil.FARBORDNER[r]))
        elif was == 'leer': pl.gib(n, was, lambda: Stil.ordner(farbe))
        elif was == 'offen': pl.gib(n, was, lambda: Stil.ordner(farbe, None, True))
        elif was == 'heim': pl.gib(n, was, lambda: Stil.ordner(farbe, 'haus'))
        elif was == 'zuletzt': pl.gib(n, was, lambda: kachel('zuletzt', 'azur'))
        elif was == 'farbig': pl.gib(n, r, lambda: kachel(*r))
        elif was == 'ich': pl.gib(n, was, lambda: kachel('person', 'gruen'))
        elif was == 'korb': pl.gib(n, r, lambda: eigen(r))
        elif was == 'tisch': pl.gib(n, 'monitor', lambda: Stil.ordner(farbe, 'monitor'))
        elif was == 'art': pl.gib(n, r[0], lambda: Stil.ordner(farbe, r[0]))
    # Programme, deren Bild ein Ordner ist
    ap = Satz(f'{th}/apps')
    for n in DATEIEN: ap.gib(n, 'dateien', lambda: Stil.appbild(Stil.SCHALE, 'files', farbe))
    ap.gib('suissetux-netzlaufwerk', 'netz', lambda: netzordner(farbe))
DATEIEN = ('org.kde.dolphin','system-file-manager','file-manager','dolphin')
if NEU:
    for f in Stil.ORDNERFARBEN: orte_kiesel(L if f == 'blau' else f'{L}-{f}', f)
else: orte_klassisch(L, 'gelb'); orte_klassisch(L + '-blau', 'blau')
ap = Satz(f'{L}/apps')
for n in ('suissetux', 'start-here-suissetux'): ap.gib(n, 'logo', startlogo)
ap.gib('suissetux-einstellungen', ('zahnrad','grau'), lambda: kachel('zahnrad','grau'))
# „Netzlaufwerk verbinden“ zeigt den Netzordner; auch in hicolor, damit das Bild in jedem Symbolthema da ist
for o in (ap,) + ((Satz('hicolor/scalable/apps', False),) if NEU else ()): o.gib('suissetux-netzlaufwerk', 'netzlaufwerk', lambda: netzordner('blau') if NEU else Stil.ordner_(*erste(OR, 'folder-remote')))
ausgelassen = []
for n in lies('apps.txt') + ['org.kde.kcalc','org.kde.konsole','org.kde.dolphin','org.kde.kate','org.kde.spectacle','org.kde.kwrite','org.kde.discover','org.kde.korganizer','org.kde.kalk','org.kde.kmail','org.kde.kmail2','kdeconnect','org.kde.kdeconnect.app','system-users','org.kde.koko','org.kde.haruna','org.kde.plasma-systemmonitor','org.kde.partitionmanager','org.kde.filelight','org.kde.kfind','org.kde.khelpcenter','kcharselect','file-manager','update-manager','accessories-screenshot','accessories-dictionary','baloo','klipper','kmenuedit','system-search']:
    if re.fullmatch(MARKEN, n): continue
    r = erste(APP, n)
    if r: ap.gib(n, r, lambda: kachel(*r))
    else: ausgelassen.append(n)
pr = Satz(f'{L}/preferences')
extra = ['preferences-desktop-apps','preferences-desktop-notification-bell','preferences-desktop-user-password','preferences-system-splash','preferences-system-windows-tiling','preferences-system-windows-effect-flipswitch','preferences-system-tabbox','preferences-system-hotcorners','preferences-system','preferences-desktop-font-installer','preferences-system-search','preferences-system-privacy','preferences-system-details','system-users','preferences-desktop-theme-applications']
for n in lies('preferences.txt') + extra:
    if n in ('plasma','plasmagik','plasmashell','kded5','device-notifier','mediacontrol','system-lock-screen','window-duplicate','kdeconnect','face-smile','drive-removable-media'): continue
    r = erste([('desktop-apps','kacheln','orange'),('privacy','schild','gruen'),('details','monitor','azur'),('screenedges|hotcorners|tiling|tabbox','fenster','azur')] + SETZ, n); pr.gib(n, r, lambda: kachel(*r))
ka = Satz(f'{L}/categories')
for n in lies('categories.txt'):
    r = KAT.get(n.replace('applications-', ''))
    if r: ka.gib(n, r, lambda: kachel(*r))
de = Satz(f'{L}/devices')
for n in lies('devices.txt') + ['drive-harddisk-system','drive-harddisk-solidstate','drive-harddisk-external','drive-harddisk-external-ssd']:
    r = None if re.search('^network|^battery|brightness|caps|enter|spacebar|virtual|auth', n) else erste(GER, n)
    if r: de.gib(n, r, lambda: kachel(*r))
st = Satz(f'{L}/status')
for n, r in {'security-high':('haken','gruen'),'security-medium':('warnung','gelb'),'security-low':('kreuz','rot'),'dialog-information':('info','azur'),'dialog-question':('frage','azur'),'dialog-password':('schluessel','gelb'),
 'dialog-warning':('warnung','gelb'),'dialog-error':('kreuz','rot'),'dialog-positive':('haken','gruen'),'data-warning':('warnung','gelb'),'data-error':('kreuz','rot'),'data-success':('haken','gruen'),'data-information':('info','azur'),'image-missing':('bild','grau'),'task-complete':('haken','gruen'),'checkmark':('haken','gruen'),
 'printer-error':('drucker','rot'),'printer-warning':('drucker','orange'),'software-updates-additional':('neu','blau'),'software-updates-important':('neu','orange'),'software-updates-security':('neu','rot'),'software-updates-updates':('neu','blau'),'software-updates-release':('neu','gruen'),'software-updates-inactive':('neu','grau'),
 'user-online':('person','gruen'),'user-away':('person','gelb'),'user-away-extended':('person','orange'),'user-busy':('person','rot'),'user-idle':('person','gelb'),'user-invisible':('person','grau'),'user-offline':('person','grau')}.items(): st.gib(n, r, lambda: kachel(*r))
# Verbundene Geräte in KDE Connect: gekoppelt blau, verbunden grün, nicht erreichbar grau
for g, z in {'smartphone':'telefon','tablet':'tablett','laptop':'monitor','desktop':'monitor','tv':'monitor'}.items():
    for a, f in {'connected':'gruen','trusted':'azur','disconnected':'grau'}.items(): st.gib(g + a, (z, f), lambda: kachel(z, f))
# Eigene Namen für die SuisseTux-Einstellungen; auch in hicolor, damit sie bei jedem gewählten Symbolthema erscheinen
EIGEN = {'fensterverhalten':('fensterverhalten','azur'),'fensterwechsel':('fensterwechsel','azur'),'fensterregeln':('fensterregeln','azur'),'sitzung':('sitzung','rot'),'secureboot':('startschutz','gruen'),'tpm':('chip','violett'),'apparmor':('begrenzt','azur'),
 'verschluesselung':('laufwerkschloss','grau'),'auslagerung':('auslagerung','gruen'),'verlauf':('zuletzt','azur'),'mobilfunk':('mobil','gruen'),'anzeige':('monitor','azur'),'verbindungen':('kabel','tisch'),'grafik':('grafik','violett'),'dienste':('zahnrad','schiefer'),'nachtlicht':('nachtlicht','marine'),'x11':('fensterwechsel','schiefer')}
hi = Satz('hicolor/scalable/apps', False)
for n, r in EIGEN.items():
    ap.gib('suissetux-' + n, r, lambda: kachel(*r))
    if NEU: hi.gib('suissetux-' + n, r, lambda: kachel(*r))
# Diese Apps zeigen überall dasselbe Bild wie in der Leiste und im Startmenü (Zeichnungen der Schale)
for q, namen in {'files':DATEIEN if NEU else DATEIEN[:2],'photos':('org.kde.gwenview','gwenview'),'calc':('org.kde.kcalc','accessories-calculator','kcalc'),'scan':('org.kde.skanpage','skanpage'),'cam':('org.kde.kamoso','kamoso'),'music':('org.kde.elisa','elisa')}.items():
    if q == 'files' and NEU: continue       # schon bei den Ordnern gezeichnet
    for n in namen: ap.gib(n, ('schale', q), lambda: eigen(q), True)
# Programmsymbole unserer eigenen Apps: dieselben Bilder wie in hicolor, damit der gewählte Satz auch für sie gilt
EIGENE_APPS = {'suieinstellungen':('schale','set'),'suisoftware':('schale','store'),'suicalc':('rechner','suicalc'),'suiscanner':('scanner','suiscanner'),'suisysteminfo':('systeminfo','betriebssystem'),'suidialog':('dialoge','suidialog'),'suicalendar':('schale','cal'),'suissetux-willkommen':('schale','willkommen')}
for n, (g, q) in EIGENE_APPS.items(): ap.gib(n, (g, q), lambda: Stil.appbild(Stil.GRUPPEN[g], q) if NEU else open(os.path.join(HIER, '../symbole/bilder/klassisch', g, q + '.svg'), encoding='utf-8').read(), True)
if NEU:
    for n, (g, q) in EIGENE_APPS.items(): hi.gib(n, (g, q), lambda: Stil.appbild(Stil.GRUPPEN[g], q))
# Rest, der sonst in fremdem Stil aus Breeze käme: einzelne Programme, Netz, Wetter, Effekte
for n, r in {'akregator':('blase','orange'),'org.kde.akregator':('blase','orange'),'alligator':('blase','orange'),'xorg':('fensterwechsel','schiefer'),'wayland':('fensterwechsel','azur'),'kwin':('fensterwechsel','blau'),'kde':('zahnrad','blau'),'kde-frameworks':('schluessel','gelb'),'kdeapp':('zahnrad','blau'),'sharedlib':('puzzle','grau'),'hwinfo':('chip','tuerkis'),'okteta':('code','schiefer'),'org.kde.okteta':('code','schiefer'),
 'krename':('stift','blau'),'org.kde.krename':('stift','blau'),'kruler':('ausschnitt','gelb'),'org.kde.kruler':('ausschnitt','gelb'),'calamares':('platte','blau'),'ktimetracker':('uhr','orange'),'org.kde.ktimetracker':('uhr','orange'),'plasma-browser-integration':('welt','azur'),'org.xfce.screenshooter':('ausschnitt','lila'),'applets-screenshooter':('ausschnitt','lila'),'fingerprint-gui':('schluessel','gruen'),'octave':('formel','orange'),'gcompris-qt':('hut','orange'),'kile':('text','gruen'),'org.kde.kile':('text','gruen'),
 'org.gnome.DiskUtility':('platte','azur'),'gnome-disks':('platte','azur'),'timeshift':('sicherung','gruen'),'preferences-system-network-connection':('kabel','tisch'),'input-keyboard-virtual':('tastatur','azur'),'apport':('warnung','rot'),'disk-quota':('platte','grau')}.items(): re.fullmatch(MARKEN, n) or ap.gib(n, r, lambda: kachel(*r))
for n, r in {'face-smile':('emoji','gelb'),'kded5':('zahnrad','schiefer'),'plasma':('pinsel','blau'),'plasmashell':('pinsel','blau'),'mediacontrol':('film','lila'),'device-notifier':('usb','tuerkis')}.items(): pr.gib(n, r, lambda: kachel(*r))
for n in ('blur','contrast','coverswitch','cubeslide','desktopgrid','dialog-parent','diminactive','dimscreen','fade','fadedesktop','fallapart','glide','highlightwindow','invert','kscreen','login','logout','magiclamp','magnifier','maximize','minimize','mouseclick','mousemark','presentwindows','resize','scale-in','screenedge','screenshot','showfps','showpaint','slide','slideback','slidingpopups','startupfeedback','thumbnailaside','trackmouse','translucency','windowaperture','wobblywindows','zoom'):
    r = erste([('magnifier|zoom','lupe','azur'),('mouse','maus','grau'),('screenshot','ausschnitt','lila'),('contrast|invert|blur|paint','palette','pink'),('login|logout','sitzung','rot'),('kscreen|dimscreen','monitor','azur'),('fps','puls','rot'),('.','fensterwechsel','azur')], n); pr.gib('preferences-system-windows-effect-' + n, r, lambda: kachel(*r))
for n, r in {'network-server':('server','marine'),'network-workgroup':('server','tuerkis'),'certificate-server':('server','gelb'),'favorites':('stern','gelb'),'battery':('batterie','lime'),'battery-ups':('batterie','gruen'),'network-card':('kabel','tisch'),'network-wired':('kabel','tisch'),'network-rj45-female':('kabel','tisch'),'network-rj11-female':('kabel','grau'),'auth-sim':('chip','gelb')}.items(): de.gib(n, r, lambda: kachel(*r))
we = Satz(f'{L}/wetter')
for t in ('storm','storm-day','storm-night','showers','showers-day','showers-night','showers-scattered','showers-scattered-day','showers-scattered-night','snow','snow-day','snow-night','snow-scattered','snow-scattered-day','snow-scattered-night','snow-rain','hail','freezing-rain','fog','mist','many-clouds','overcast','clouds','clouds-night','few-clouds','few-clouds-day','few-clouds-night','clear','clear-day','clear-night','none-available','windy'):
    q = erste([('storm','gewitter',0),('snow|hail|freezing','schnee',0),('shower','regen',0),('few-clouds-night|^clouds-night','nacht-heiter',0),('few-clouds','heiter',0),('clear-night','nacht',0),('^clear','sonne',0),('.','wolke',0)], t)[0]; we.gib('weather-' + t, q, lambda: eigen('wetter-' + q))
# Kleine Marken auf Symbolen: farbiger Punkt mit weissem Zeichen, heller Rand
def marke(z, f):
    if NEU: o = Stil.B(); o.p(Stil.k(24, 24, 23), '#FFFFFF').k(Stil.k(24, 24, 19.3), f); return o.g({'ruf': 'warnung'}.get(z, z), ('#FFFFFF', '#04101F'), 24, 24, 1.1, 1.15).svg()
    h, d = Stil.F[f]; z = MA[z]; return Stil.svg(Stil.lg('a', h, d, .15, .1, .85, .9), Stil._c(24, 24, 23, '#FFFFFF') + Stil._c(24, 24, 20, 'url(#a)') + z)
MA = {} if NEU else dict(plus=Stil.l('M24 14v20M14 24h20','#FFFFFF',5), minus=Stil.l('M14 24h20','#FFFFFF',5), haken=Stil.l('M14.500 24.500l6.500 6.500 12.500-13','#FFFFFF',5), kreuz=Stil.l('M17 17l14 14M31 17L17 31','#FFFFFF',5), ruf=Stil.l('M24 13v13','#FFFFFF',5.4)+Stil._c(24,34.500,3), info=Stil.l('M24 22v13','#FFFFFF',5.4)+Stil._c(24,13.500,3), frage=Stil.l('M18.500 19a5.500 5.500 0 1 1 8.500 4.600c-2 1.200-3 2-3 4','#FFFFFF',4.6)+Stil._c(24,35,3),
 schloss=Stil._r(15,22,18,13,2)+Stil.l('M18.500 22v-3.500a5.500 5.500 0 0 1 11 0V22','#FFFFFF',3.6), offen=Stil._r(15,22,18,13,2)+Stil.l('M18.500 22v-4.500a5.500 5.500 0 0 1 10.500-2.200','#FFFFFF',3.6), verweis=Stil.l('M17 32L31 18M20.500 17H31.500V28','#FFFFFF',4.6), stern=Stil._p('M24 11.500l3.700 7.700 8.400 1.200-6.100 5.900 1.500 8.400L24 30.700l-7.500 4 1.500-8.400-6.100-5.900 8.400-1.200z'), teilen=Stil.l('M19.500 22.500l9-5M19.500 25.500l9 5','#FFFFFF',3)+Stil._c(17,24,4)+Stil._c(31,16.500,4)+Stil._c(31,31.500,4), pause=Stil.l('M19 16v16M29 16v16','#FFFFFF',5), punkt=Stil._c(24,24,7))
em = Satz(f'{L}/emblems', False)
for n, r in {'emblem-added':('plus','gruen'),'emblem-checked':('haken','gruen'),'emblem-success':('haken','gruen'),'emblem-mounted':('haken','gruen'),'emblem-unmounted':('minus','grau'),'emblem-remove':('minus','rot'),'emblem-error':('kreuz','rot'),'emblem-unavailable':('kreuz','rot'),'emblem-important':('ruf','rot'),'emblem-warning':('ruf','orange'),'emblem-information':('info','azur'),'emblem-question':('frage','azur'),'emblem-favorite':('stern','orange'),'emblem-pause':('pause','grau'),
 'emblem-locked':('schloss','orange'),'emblem-readonly':('schloss','grau'),'emblem-encrypted-locked':('schloss','marine'),'emblem-encrypted-unlocked':('offen','gruen'),'emblem-unlocked':('offen','gruen'),'emblem-shared':('teilen','tuerkis'),'emblem-symbolic-link':('verweis','blau'),'vcs-added':('plus','gruen'),'vcs-removed':('minus','rot'),'vcs-conflicting':('ruf','rot'),'vcs-normal':('haken','gruen'),'vcs-locally-modified':('punkt','orange'),'vcs-locally-modified-unstaged':('punkt','gelb'),'vcs-update-required':('ruf','orange')}.items(): em.gib(n, r, lambda: marke(*r))
# Was GTK-Programme (Adwaita) und Chats (Breeze) sonst in fremdem Stil zeigen
if NEU:
    ge = Satz(f'{L}/emotes')
    for a, l in dict(froh='face-smile-grin face-hug-left face-hug-right', lachend='face-laughing face-laugh', grinsen='face-smile-big', neutral='face-plain face-quiet face-shutmouth', traurig='face-sad face-worried face-confused face-uncertain face-sick', zwinkern='face-wink face-smirk', erstaunt='face-surprise face-embarrassed', cool='face-cool', brille='face-glasses', boese='face-angry face-devilish', muede='face-sleeping face-yawn face-tired', weinend='face-crying', kuss='face-kiss', verliebt='face-in-love', engel='face-angel', zunge='face-raspberry').items():
        for n in l.split(): ge.gib(n, a, lambda: Stil.gesicht(a))
    for n, r in {'avatar-default':('person','azur'),'image-loading':('bild','grau'),'media-removable':('usb','tuerkis'),'microphone':('mikro','grau'),'printer-network':('drucker','schiefer'),'ebook-reader':('buch','braun'),'x-package-repository':('server','orange'),'applications-accessories':('kacheln','orange')}.items():
        if Stil.DING.get(r[0], r[0]) in Stil.D: de.gib(n, r, lambda: kachel(*r))
        else: print('kein Ding:', r[0])
    for n, r in {'application-x-addon':('paket','lime'),'application-x-firmware':('zahnrad','schiefer'),'application-x-generic':('leer','grau'),'font-x-generic':('schrift','violett'),'model':('paket','pink'),'text-x-preview':('text','grau'),'x-office-addressbook':('person','azur'),'x-office-document-template':('text','blau'),'x-office-presentation-template':('praesentation','orange'),'x-office-spreadsheet-template':('tabelle','gruen'),'inode-symlink':('verweis','blau'),'emblem-unreadable':('schloss','grau')}.items():
        mt.gib(n, (r, ''), lambda: seite(*r, '')); mk.gib(n, (r,), lambda: seite(*r, klein=True))
# Werkzeugleisten und Menüs
Akt = modul('aktionen')
schon = {f[:-4] for o, _, fs in os.walk(os.path.join(Z, L)) for f in fs}
for n in [n for n in Akt.N if n in schon]: del Akt.N[n]
zahl, ungenutzt = Akt.zeichnen(os.path.join(Z, L, 'actions'), sys.argv[2]); print(zahl, 'Zeichen für Werkzeugleisten; ungenutzt:', *ungenutzt)
def index(name, kommentar, erbt, dirs):
    k = {'places':'Places','apps':'Applications','preferences':'Applications','categories':'Categories','devices':'Devices','status':'Status','mimetypes':'MimeTypes','actions':'Actions','emblems':'Emblems','wetter':'Status','emotes':'Emotes'}
    t = f'[Icon Theme]\nName={name}\n{kommentar}Inherits={erbt}\nFollowsColorScheme=true\nExample=folder\nDesktopDefault=48\nDesktopSizes=16,22,32,48,64,128,256\nToolbarDefault=22\nMainToolbarDefault=22\nSmallDefault=16\nPanelDefault=48\nDialogDefault=48\nDirectories={",".join(dirs)}\n'
    for d in dirs:
        a, b, c = (16, 16, 27) if d.endswith('/16') else (48, 28, 512) if d.endswith('/48') else (48, 16, 512) if d not in ('actions', 'emblems') else (22, 8, 512)
        t += f'\n[{d}]\nContext={k[d.split("/")[0]]}\nSize={a}\nMinSize={b}\nMaxSize={c}\nType=Scalable\n'
    return t
def worte(de, fr, it, en): return f'Comment={en}\nComment[de]={de}\nComment[fr]={fr}\nComment[it]={it}\n'
def zwei(*namen): return [f'{n}/{g}' for n in namen for g in (16, 48)]
EINZEL = ('apps','preferences','categories','devices','status','wetter')
if NEU:
    w(f'{L}/index.theme', index('SuisseTux', worte('Kiesel: weiche, runde Symbole, Ordner blau', 'Galet : icônes douces et rondes, dossiers bleus', 'Ciottolo: icone morbide e rotonde, cartelle blu', 'Pebble: soft, round icons, blue folders'), 'breeze,hicolor', zwei('places', *EINZEL, 'emotes') + ['emblems','actions'] + zwei('mimetypes')))
    FARBWORTE = dict(gelb=('Gelb','jaune','giallo','yellow'), tuerkis=('Türkis','turquoise','turchese','turquoise'), indigo=('Indigo','indigo','indaco','indigo'), smaragd=('Smaragd','émeraude','smeraldo','emerald'), rose=('Rosé','rosé','rosé','rosé'), kupfer=('Kupfer','cuivre','rame','copper'), graphit=('Graphit','graphite','grafite','graphite'))
    for f, (de, fr, it, en) in FARBWORTE.items(): w(f'{L}-{f}/index.theme', index(f'SuisseTux {de}', worte(f'Kiesel, Ordner in {de}', f'Galet, dossiers en {fr}', f'Ciottolo, cartelle in {it}', f'Pebble, {en} folders'), f'{L},breeze,hicolor', zwei('places', 'apps')))
else:
    w(f'{L}/index.theme', index('SuisseTux Klassisch Modern', worte('Klassisch Modern, Ordner je nach Art farbig', 'Classique moderne, dossiers colorés selon leur type', 'Classico moderno, cartelle colorate secondo il tipo', 'Classic Modern, folders coloured by type'), 'suissetux,breeze,hicolor', zwei('places') + [*EINZEL, 'emblems', 'actions'] + zwei('mimetypes')))
    w(f'{L}-blau/index.theme', index('SuisseTux Klassisch Modern Blau', worte('Klassisch Modern, Ordner blau', 'Classique moderne, dossiers bleus', 'Classico moderno, cartelle blu', 'Classic Modern, blue folders'), f'{L},suissetux,breeze,hicolor', zwei('places')))
print('ohne eigenes Symbol (bleibt bei Breeze):', ' '.join(ausgelassen))
