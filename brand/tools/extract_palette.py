#!/usr/bin/env python3
"""Extract the Dhammadāna palette from the logo and check WCAG AA contrast.
Usage: python3 tools/extract_palette.py <brand-dir>. Needs numpy, pillow, scikit-learn.
Exits 1 if any text pair falls below its contrast target."""
import numpy as np, json
def s2l(c): c=c/255; return np.where(c<=0.04045,c/12.92,((c+0.055)/1.055)**2.4)
def l2s(c): c=np.clip(c,0,1); return np.where(c<=0.0031308,12.92*c,1.055*c**(1/2.4)-0.055)
def hex2(h): return np.array([int(h[i:i+2],16) for i in (1,3,5)],float)
def tohex(r): return '#%02X%02X%02X'%tuple(int(round(v)) for v in np.clip(r,0,255))
M1=np.array([[0.4122214708,0.5363325363,0.0514459929],[0.2119034982,0.6806995451,0.1073969566],[0.0883024619,0.2817188376,0.6299787005]])
M2=np.array([[0.2104542553,0.7936177850,-0.0040720468],[1.9779984951,-2.4285922050,0.4505937099],[0.0259040371,0.7827717662,-0.8086757660]])
def to_oklch(h):
    lab=M2@np.cbrt(M1@s2l(hex2(h))); L,a,b=lab; return L,np.hypot(a,b),np.degrees(np.arctan2(b,a))
def from_oklch(L,C,H):
    a=C*np.cos(np.radians(H)); b=C*np.sin(np.radians(H))
    for _ in range(40):
        lms=np.linalg.inv(M2)@np.array([L,a,b]); rgb=np.linalg.inv(M1)@(lms**3)
        if (rgb>=-1e-4).all() and (rgb<=1+1e-4).all(): break
        a*=0.95;b*=0.95
    return tohex(l2s(rgb)*255)
def lum(h): r=s2l(hex2(h)); return 0.2126*r[0]+0.7152*r[1]+0.0722*r[2]
def cr(a,b): x,y=sorted([lum(a),lum(b)]); return (y+0.05)/(x+0.05)
import sys, pathlib
from PIL import Image
from sklearn.cluster import KMeans
OUT=pathlib.Path(sys.argv[1] if len(sys.argv)>1 else 'brand')
px=np.asarray(Image.open(OUT/'source'/'dhammadana_logo.jpg').convert('RGB')).reshape(-1,3).astype(float)
# 1. All pixels, k=3: paper, navy, gold (reported for the record).
km=KMeans(3,n_init=10,random_state=0).fit(px); cnt=np.bincount(km.labels_)
print('k-means k=3:',[(tohex(c),f'{n/len(px):.1%}') for c,n in sorted(zip(km.cluster_centers_,cnt),key=lambda t:-t[1])])
# 2. Brand colours = the solid ink, not the anti-aliased edges: paper is the
#    median of all pixels; ink is anything >60 RGB units from paper, split in two
#    by k-means, and each colour is the median of the half of its pixels
#    furthest from paper.
bg=np.median(px,axis=0); d=np.linalg.norm(px-bg,axis=1); ink=px[d>60]
km=KMeans(2,n_init=10,random_state=0).fit(ink); cores=[]
for i in range(2):
    q=ink[km.labels_==i]; dd=np.linalg.norm(q-bg,axis=1); cores.append(np.median(q[dd>=np.median(dd)],axis=0))
cores.sort(key=lambda c:c.sum())
NAVY,GOLD,PAPER=tohex(cores[0]),tohex(cores[1]),tohex(bg)
print('extracted navy',NAVY,'gold',GOLD,'paper',PAPER)
for n,h in [('navy',NAVY),('gold',GOLD),('paper',PAPER)]: print(n,h,[round(v,3) for v in to_oklch(h)])
nL,nC,nH=to_oklch(NAVY); gL,gC,gH=to_oklch(GOLD); pL,pC,pH=to_oklch(PAPER)
light={
 'bg':PAPER,'surface':from_oklch(0.995,pC*0.6,pH),'surface-2':from_oklch(0.93,pC*1.4,pH),'border':from_oklch(0.84,0.02,gH),
 'text':from_oklch(0.22,nC*0.55,nH),'text-muted':from_oklch(0.45,nC*0.35,nH),
 'primary':NAVY,'on-primary':PAPER,'primary-soft':from_oklch(0.90,0.035,nH),
 'accent':GOLD,'on-accent':from_oklch(0.22,nC*0.55,nH),'accent-text':from_oklch(0.50,gC*1.0,gH),'accent-soft':from_oklch(0.92,0.04,gH),
 'good':'#3F6130','good-bg':'#E3ECD8','bad':'#9A3F27','bad-bg':'#F6E2DA',
}
dark={
 'bg':from_oklch(0.19,nC*0.45,nH),'surface':from_oklch(0.235,nC*0.5,nH),'surface-2':from_oklch(0.29,nC*0.5,nH),'border':from_oklch(0.37,nC*0.4,nH),
 'text':PAPER,'text-muted':from_oklch(0.76,0.02,nH),
 'primary':from_oklch(0.78,0.075,nH),'on-primary':from_oklch(0.19,nC*0.45,nH),'primary-soft':from_oklch(0.32,nC*0.7,nH),
 'accent':GOLD,'on-accent':from_oklch(0.19,nC*0.45,nH),'accent-text':from_oklch(0.76,gC*0.95,gH),'accent-soft':from_oklch(0.30,0.04,gH),
 'good':'#9CCC83','good-bg':'#1C3322','bad':'#F0A08C','bad-bg':'#40221C',
}
pairs=[('text','bg',4.5),('text','surface',4.5),('text','surface-2',4.5),('text-muted','bg',4.5),('text-muted','surface',4.5),('text-muted','surface-2',4.5),('primary','bg',4.5),('primary','surface',4.5),('on-primary','primary',4.5),('accent-text','bg',4.5),('accent-text','surface',4.5),('on-accent','accent',4.5),('border','bg',1.0),('text','primary-soft',4.5),('text','accent-soft',4.5),('good','good-bg',4.5),('bad','bad-bg',4.5),('good','surface',4.5),('bad','surface',4.5)]
ok=True
for name,p in [('light',light),('dark',dark)]:
    print(name)
    for k,v in p.items(): print(f'  {k:13s}{v}')
    for a,b,t in pairs:
        r=cr(p[a],p[b]); flag='' if r>=t else '  FAIL'; ok&=r>=t
        print(f'    {a} on {b}: {r:.2f} (need {t}){flag}')
print('raw: gold on paper',round(cr(GOLD,PAPER),2),'navy on paper',round(cr(NAVY,PAPER),2),'gold on navy',round(cr(GOLD,NAVY),2))
json.dump({'brand':{'navy':NAVY,'gold':GOLD,'paper':PAPER},'light':light,'dark':dark,
  'contrast':{n:{f'{a} on {b}':round(cr(pp[a],pp[b]),2) for a,b,t in pairs} for n,pp in (('light',light),('dark',dark))}},open(OUT/'palette.json','w'),indent=1)
def block(pp): return '\n'.join(f'  --dd-{k}: {v};' for k,v in pp.items())
css=f'''/* Dhammadāna brand tokens. Generated by tools/extract_palette.py from the logo; do not edit by hand. */
:root {{
  --dd-navy: {NAVY};
  --dd-gold: {GOLD};
  --dd-paper: {PAPER};
{block(light)}
}}
@media (prefers-color-scheme: dark) {{
  :root {{
{chr(10).join('  '+l for l in block(dark).splitlines())}
  }}
}}
'''
(OUT/'tokens.css').write_text(css)
print('ALL OK' if ok else 'SOME FAIL')
import sys; sys.exit(0 if ok else 1)
