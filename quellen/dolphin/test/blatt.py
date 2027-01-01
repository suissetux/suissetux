# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
import sys,subprocess,glob,os
from PIL import Image,ImageDraw
o,aus=sys.argv[1:3]; b=[]
for f in sorted(glob.glob(o+'/*.pdf')):
    r=subprocess.run(['pdfinfo',f],capture_output=True,text=True).stdout; info=[z.split(':',1)[1].strip() for z in r.splitlines() if z.startswith(('Pages','Page size'))]
    subprocess.run(['pdftoppm','-r','70','-png',f,f+'-s'])
    for p in sorted(glob.glob(glob.escape(f)+'-s*.png')): b.append((os.path.basename(f)[-28:]+' '+'/'.join(info),Image.open(p).convert('RGB')))
B=max(i.width for _,i in b)+10; H=max(i.height for _,i in b)+26; n=int(sys.argv[3]) if len(sys.argv)>3 else 6
G=Image.new('RGB',(B*n,H*((len(b)+n-1)//n)),'#888'); d=ImageDraw.Draw(G)
for k,(t,i) in enumerate(b): x,y=k%n*B,k//n*H; d.text((x+4,y+4),t[:62],fill='white'); G.paste(i,(x+4,y+20))
G.save(aus); print(G.size,len(b))
