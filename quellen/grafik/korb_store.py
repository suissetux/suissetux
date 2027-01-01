#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – zeichnet den Papierkorb (leer/voll) in den Farben des Ordner-Symbols. Selbst entworfen. Alle anderen: schale_symbole.py
# SPDX-License-Identifier: GPL-3.0-or-later
# Aufruf: python3 -I korb_store.py ../symbole/bilder/klassisch/schale     (macht werkzeug/symbole-erzeugen)
import sys; Z=sys.argv[1]
def lg(i,st,x1=0,y1=0,x2=0,y2=1): return f'<linearGradient id="{i}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}">'+''.join(f'<stop offset="{o}" stop-color="{c}"'+(f' stop-opacity="{a}"' if a<1 else '')+'/>' for o,c,a in st)+'</linearGradient>'
def s(n,d,b,v=48): open(f'{Z}/{n}.svg','w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {v} {v}" width="{v}" height="{v}"><defs>{d}</defs>{b}</svg>\n')
k=lambda i,a,b:lg(i,[(0,a,1),(1,b,1)],0,0,1,1)
# Papierkorb: runder Becher
kd=lg('k',[(0,'#2E84D8',1),(.25,'#5BB3F2',1),(.6,'#3389DC',1),(1,'#1A5AB0',1)],0,0,1,0)+lg('u',[(0,'#FFFFFF',.22),(.45,'#FFFFFF',0),(1,'#0E2F66',.34)])+lg('i',[(0,'#123F7C',1),(1,'#2A6DBE',1)])+lg('r',[(0,'#FFFFFF',1),(.5,'#CFE8FF',1),(1,'#86BDF2',1)],0,0,1,.4)
becher='M7.800 13.500L11.300 38.500C11.800 42 17.200 44.300 24 44.300C30.800 44.300 36.200 42 36.700 38.500L40.200 13.500C38 16.800 31.500 18.800 24 18.800C16.500 18.800 10 16.800 7.800 13.500Z'
def ring(cy): return f'<path fill-rule="evenodd" d="M6 {cy}A18 6.400 0 0 1 42 {cy}A18 6.400 0 0 1 6 {cy}ZM9 {cy-.2}A15 4.500 0 0 0 39 {cy-.2}A15 4.500 0 0 0 9 {cy-.2}Z" fill="url(#r)"/>'
def vorn(cy): return f'<path d="M6 {cy}A18 6.400 0 0 0 42 {cy}L39 {cy-.2}A15 4.500 0 0 1 9 {cy-.2}Z" fill="url(#r)"/>'
import math
def kreis(cx,cy,r,sw,o=1):
    t=''
    for a in (0,120,240):
        a0,a1=math.radians(a-90+16),math.radians(a-90+92); P=lambda w,q=r:(cx+q*math.cos(w),cy+q*.94*math.sin(w))
        (x0,y0),(x1,y1)=P(a0),P(a1); t+=f'<path d="M{x0:.2f} {y0:.2f}A{r} {r*.94:.2f} 0 0 1 {x1:.2f} {y1:.2f}" fill="none" stroke="#FFFFFF" stroke-width="{sw}" stroke-linecap="round" stroke-opacity="{o}"/>'
        tx,ty=-math.sin(a1),math.cos(a1); nx,ny=math.cos(a1),math.sin(a1); h=sw*1.25
        p=[(x1+tx*h*1.3,y1+ty*h*1.3),(x1+nx*h-tx*.4,y1+ny*h-ty*.4),(x1-nx*h-tx*.4,y1-ny*h-ty*.4)]
        t+='<path d="M'+'L'.join(f'{x:.2f} {y:.2f}' for x,y in p)+f'Z" fill="#FFFFFF" stroke="#FFFFFF" stroke-width="{sw*.35:.2f}" stroke-linejoin="round" fill-opacity="{o}"/>'
    return t
koerper=f'<path d="{becher}" fill="url(#k)"/><path d="{becher}" fill="url(#u)"/>'
innen='<ellipse cx="24" cy="12.300" rx="15.600" ry="5" fill="url(#i)"/>'
s('korb-leer',kd,innen+koerper+kreis(24,30.8,6.6,2.3)+ring(12.3))

# voll: ein Blatt und zwei geknüllte Kugeln (so gewählt am 28.12.2026)
pap=lg('w',[(0,'#FFFFFF',1),(1,'#D3DEEC',1)])+k('o','#F9A14A','#DB5F1C')+k('v','#A680EC','#6638BD')
ball=lambda x,y,r,f:f'<circle cx="{x}" cy="{y}" r="{r}" fill="url(#{f})"/>'
falte=lambda t:f'<path d="{t}" fill="none" stroke="#FFFFFF" stroke-width="1" stroke-linecap="round" stroke-linejoin="round" stroke-opacity=".7"/>'
inh='<g transform="rotate(-9 15 10)"><rect x="11" y="2.500" width="13" height="16" rx="2.800" fill="url(#w)"/><path d="M14 6.500H21M14 9.500H21" stroke="#5AA2F0" stroke-width="1.500" stroke-linecap="round"/></g>'+ball(32.3,9.3,6.3,'o')+falte('M28.800 7.600C30.500 8.400 31 6.300 33 5.600M31 11.200C32.800 9.600 34.500 10.800 36.200 8.800')+ball(23.6,11.6,5.6,'v')+falte('M20.500 10.300C22 11 22.600 8.900 24.600 8.700M23 12.600C24.300 11.400 25.600 12.300 27 10.900')
s('korb-voll',kd+pap,innen+ring(12.3)+inh+koerper+kreis(24,30.8,6.6,2.3)+vorn(12.3))
