"""150 boards with every part somewhere inside its tolerance, all asked for 1.2 A."""
import random,csv; from cases import *
random.seed(7); u=random.uniform; rows=[]
def one(n,p,a,dt):
    try: d=drive(a,dt,'1k',end='45m',w=(.044,.045),tramp='1.5m',**p)
    except Exception as e: return dict(n=n,err=str(e)[:40])
    return dict(n=n,**p,**d)
P=[]
for n in range(150):
    p=dict(kl=u(.8,1.2),kc=u(.6,1),rds=u(.3,.55),ohms=u(3.9,4.7),r9=2000*u(.94,1.06),vhigh=u(8.55,9.45),rcable=u(.1,.35),rcut=u(.05,.15),qvt=u(.5,1.3),qkp=u(15,25),qrd=u(.025,.045)); P.append((n,p,1.2,u(0,30)))
rows=[]
for r in ex.map(lambda q: one(*q),P):
    rows.append(r)
    print(len(rows),'err' if 'err' in r else '',flush=True)
ok=[r for r in rows if 'err' not in r]
k=list(ok[0]); w=csv.DictWriter(open('random-boards.csv','w'),k); w.writeheader(); w.writerows(ok)
f=lambda c:(min(r[c] for r in ok),max(r[c] for r in ok))
bad=[r for r in ok if r['duty']<.95 and abs(r['got']-1.2)>.12]
print(len(ok),'ran;',{c:tuple(round(x,3) for x in f(c)) for c in('got','pk','pp','tecpp','vm','duty')},'off target',len(bad),[(r['n'],round(r['got'],2),round(r['pk'],2),r['duty']) for r in bad][:9],'maxed',sum(r['duty']>=.95 for r in ok))
print('sense error',min(r['sense']*2000/r['r9']*r['r9']/2000-r['got'] for r in ok),max(r['sense']-r['got'] for r in ok))
