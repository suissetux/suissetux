#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# uebersicht.py <symbolordner> <ziel.html> [thema]: Musterbogen eines Symbolthemas zum Ansehen, ohne Angabe „suissetux“ (Kiesel)
import sys,os
b,z=sys.argv[1:3]; T=sys.argv[3] if len(sys.argv)>3 else 'suissetux'; o=[]
def reihe(titel,liste,g=72):
    o.append(f'<h3>{titel}</h3>')
    for p in liste:
        f=f'{b}/{p}.svg'; o.append(f'<div class=k><img src="file://{f}" width={g}><br>{os.path.basename(p).split(".")[-1][-16:]}</div>' if os.path.exists(f) else f'<div class=k>FEHLT<br>{p}</div>')
pl='folder folder-open user-home user-desktop folder-documents folder-downloads folder-music folder-pictures folder-videos folder-games folder-network folder-publicshare folder-templates folder-favorites folder-cloud user-trash user-trash-full folder-red folder-green'.split()
import glob
def alle(d):
    s=set(); L=[]
    for f in sorted(glob.glob(f'{b}/{d}/*.svg')):
        if not os.path.islink(f): L.append(d+'/'+os.path.basename(f)[:-4])
    return L
gr=lambda d: f'{T}/{d}/48' if os.path.isdir(f'{b}/{T}/{d}/48') else f'{T}/{d}'
for d,g in ((gr('places'),56),(f'{T}/places/16',22),*((f'{t}/places/48',56) for t in sorted(os.listdir(b)) if t.startswith(T+'-') and not t.startswith('suissetux-klassisch')),*((gr(d),56) for d in ('apps','preferences','categories','devices','status','emotes','wetter'))): reihe(d,alle(d),g)
oo='application-vnd.openxmlformats-officedocument.'; od='application-vnd.oasis.opendocument.'
m=[oo+'wordprocessingml.document','application-msword',od+'text',oo+'spreadsheetml.sheet','application-vnd.ms-excel',od+'spreadsheet',oo+'presentationml.presentation','application-vnd.ms-powerpoint',od+'presentation','application-pdf','text-plain','application-rtf','text-csv','text-markdown','application-epub+zip',
 'image-jpeg','image-png','image-svg+xml','image-webp','audio-mpeg','audio-flac','video-mp4','video-x-matroska','application-zip','application-x-7z-compressed','application-vnd.rar','application-x-compressed-tar','application-vnd.efi.iso','text-html','text-css','application-javascript','application-json','application-xml','text-x-python','text-x-c++src','text-rust','text-x-java','application-x-shellscript',
 'application-x-ms-dos-executable','application-vnd.appimage','application-vnd.debian.binary-package','font-ttf','text-calendar','text-vcard','message-rfc822','application-x-bittorrent','application-pgp-keys','application-vnd.sqlite3','application-x-subrip','unknown']
reihe('Dokumente',[f'{T}/mimetypes/48/{x}' for x in m]); reihe('Dokumente klein (16)',[f'{T}/mimetypes/16/{x}' for x in m[:30:2]],16)
open(z,'w').write('<meta charset=utf-8><style>body{margin:10px;font:11px sans-serif;background:#f3f3f3;width:1600px}h3{margin:6px 0}.k{display:inline-block;width:82px;text-align:center;vertical-align:top;margin-bottom:6px}</style>'+''.join(o))
