# Usage: gh api repos/4lwayz/portwatch-vi/contents/data/tracker.json -H "Accept: application/vnd.github.raw" > pw.json; python -I scripts/rank.py pw.json ranks.json
# i95's own ranking: PortWatch VI's scoring formula (assets/js/scoring.js) over every runtime.
import json,sys,re,glob
d=json.load(open(sys.argv[1],encoding='utf-8'))
TICK={'loads':10,'boots':20,'menu':30,'world':40,'playable':50}
ST={'unknown':0,'often':.25,'sometimes':.55,'rarely':.8,'stable':1}
c=lambda v:min(1,max(0,float(v))) if isinstance(v,(int,float)) else 0
lv=lambda v:1 if v is True else 0 if v in (False,None) else c(v)
def score(g):
    s=prev=0; reached=None
    for k in TICK:
        v=lv(g.get(k))
        if v>=1: s=prev=TICK[k]; reached=k; continue
        if v>0: s=max(s,prev+v*(TICK[k]-prev))
        break
    st=g.get('stability'); st=c(st) if isinstance(st,(int,float)) else ST.get(st,0)
    q=.35*c(g.get('story'))+.25*c(g.get('render'))+.2*c((g.get('fps') or 0)/30)+.2*st
    return round(50+q*50 if reached=='playable' else s,1)
pw={e['repo'].lower():e for e in d['efforts'] if e.get('repo') and (e.get('gta') or {}).get('loads')}
P=lambda f,s=0,r=.25,t=0:dict(loads=1,boots=1,menu=1,world=1,playable=1,fps=f,story=s,render=r,stability=t)
W=lambda:dict(loads=1,boots=1,menu=1,world=1)
OURS=dict(cta=P(10),amdbetter=W(),altracing=P(5.9,0,.25,.55),nvhybrid=P(31.9),**{'rtx3070-8gb':P(22)},kport=P(22.3,.1),amdum=P(19),bettervictory=P(12,0,.25,.25),victyx=P(30),amd7000s=P(27),victory8gbnv=P(21),kaynvi=W(),vicetay=P(21.1,.1,.5,.8),anyxboxx=P(24,.1,.25),klbf=P(14,.1,.25,.8),victoryperf=P(10),
 flamingo=P(8.6,0,.25,.55),ka1qux=P(10.5,0,.25,.55),vilocity=P(30.7,0,.25,.55),
 unified=P(2.5,0,.25,.8),vinividivici=P(6,0,.25,.8),vibrport=P(22),rufflab=P(6.5,0,.25,.8),amdeikka=W(),neo=P(39),zexulz=P(20),rtx3050=P(5.7,0,.25,.8),linkoarts=P(24),tapin=P(14.7,.25,.25,.55),victorez=W(),nv8gbgonza=P(16,0,.25,.55),modestpc=P(20),soldier16=W(),
 rdna=P(21,0,.25,.8),mavis9070xt=P(18.9,0,.25,.55),cgbj=P(25),
 victory8gb=P(0,.25,.25,1),peppa=P(23.5,0,.25,.55),sleyfork=P(20.6),
 foxhound=P(18.5),sm86=P(28.5),slaktarn=P(22),
 kitty6=P(20.5,0,.25,.25),
 apexvi=P(7,0,.25,.55),nvidiart=P(21.9),pilotebox=P(21),victorious=P(30,0,.25,.55),danzi=P(11,.1,.25,.55),hydra=P(19),el1xr=P(24.4,0,.25,.55),
 victoryrtx=P(16,0,.25,.55),mergedamd=P(23,.25,.25,.55),megafork=P(21,0,.25,.55),victorylite=P(6.9,0,.25,0),sandbar=P(23.5,0,.25,0),clancy=P(29,0,.25,0),victoryx=P(38.4,0,.25,0),afkvi=P(20,0,.25,.55),mandy=P(17,.25,.25,.25),mandybeta=P(17,0,.25,.25),neutrino=P(17,0,.25,.25),cnflarp=P(0,0,.25,0),
 gellhorn=P(30.8,.1,.5,.55),longroad=P(21,0,.5,.55),turing=P(14,0,.25,.55),lowend=P(9,0,.25,.55),bogdy=P(24,0,.25,.55),sixmoon=P(22,0,.25,.25),nvlite=P(32,0,.25,.25),gimzzylarp=P(0,0,.25,0),larpgtx=P(17,0,.25,.25),minixs=P(0,0,.25,0),revictoryrdna3=P(41,0,.25,.55),deviant=P(10.5,0,.25,.55),rx580=P(11.5,0,.25,.25),intelarc=P(13,.1,.25,.55),justcity=P(22.5,0,.25,0),larp=P(23.4,0,.25,0),larpamd=P(0,0,.25,0),darner=P(28,0,.25,.55),larparc=P(10,0,.25,.55),
 jaxe=P(57,.1,.25,.25),revictory=P(45,0,.25,.55),razda4a=P(15.8,0,.25,.25))
rows=[]
for f in glob.glob('vendor/*/I95.toml'):
    n=f.replace('\\','/').split('/')[-2]; t=open(f,encoding='utf-8').read()
    if re.search(r'^pin = true',t,re.M) and n not in OURS: continue   # pinned local runtimes rank only with i95's own data (cta)
    u=re.search(r'^upstream = "https://(?:github\.com/)?([^"]+)"',t,re.M).group(1)   # a Gitea upstream keeps its host
    e=pw.get(u.lower()); g=dict(e['gta']) if e else OURS.get(n)
    # Same inputs for every runtime: story and picture are PortWatch's own judgment, which
    # i95-assessed runtimes lack (story 0, render .25), so a tracked 3 fps runtime outranked
    # a 29 fps one. Both are held at i95's defaults; stage, fps and stability decide.
    if e and g: g['story']=0; g['render']=.25
    if g is None: print('NO DATA',n,file=sys.stderr); continue
    rows.append((score(g),'PortWatch' if e else 'i95',n,u))
rows.sort(key=lambda r:(-r[0],r[2]))
json.dump([[i+1,*r] for i,r in enumerate(rows)],open(sys.argv[2],'w'))
for i,r in enumerate(rows): print(i+1,*r)
