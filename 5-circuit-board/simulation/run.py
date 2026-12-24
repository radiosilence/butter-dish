"""Runs board.inc in ngspice with whatever settings you give it. See cases.py."""
import subprocess, tempfile, os, re
import numpy as np
HERE=os.path.dirname(os.path.abspath(__file__))
BASE=dict(vlow=5,vhigh=9,thigh='5m',rcable=.2,ohms=4.3,dt=0,duty=.5,tpwr='10m',tpwm='40m',toffp=9,kl=1,kc=.8,qvt=.9,qkp=22,qrd=.03,rds=.35,uvr=4.45,uvf=4.35,r9='2k',r10='1k',tshort=9,tramp='3m',rfuse=.05,rcut=.1,ph=3.3,pbuck=1.0)
SAVE='v(vbus) v(p9v) v(vm) v(gate) v(p9vs) v(iprop) v(isense) i(vichg) i(l2) i(vitec) v(out1) v(out2) v(tecp) v(vsense)'.split()
def deck(tstop,step='0.2u',tstart=0,extra='',**kw):
    p={**BASE,**kw}; assert set(p)==set(BASE),set(p)-set(BASE)
    return f"* butter dish\n.param "+' '.join(f'{k}={v}' for k,v in p.items())+f"\n.include {HERE}/board.inc\n{extra}\n.options method=trap reltol=0.005 abstol=1u vntol=200u gmin=1e-9 itl4=200 chgtol=1e-12 trtol=7\n.tran {step} {tstop} {tstart} {step} uic\n"
def sim(tstop,step='0.2u',tstart=0,extra='',**kw):
    with tempfile.TemporaryDirectory() as d:
        open(d+'/a.cir','w').write(deck(tstop,step,tstart,extra,**kw)+f".control\nsave {' '.join(SAVE)}\nset wr_singlescale\nrun\nwrdata {d}/o {' '.join(SAVE)}\nquit\n.endc\n.end\n")
        r=subprocess.run(['ngspice','-b',d+'/a.cir'],capture_output=True,text=True,timeout=25); sim.log=(r.stdout+r.stderr)[-900:]
        if not os.path.exists(d+'/o.data') and os.path.exists(d+'/o'): os.rename(d+'/o',d+'/o.data')
        if not os.path.exists(d+'/o.data'): raise RuntimeError((r.stdout+r.stderr)[-1500:])
        a=np.loadtxt(d+'/o.data')
    return dict(zip(['t']+[re.sub(r'\W+','_',s).strip('_') for s in SAVE],a.T))
def sims(*a,**k):
    "retry with a different step if the solver gives up early"
    end=float(a[0].rstrip('mu'))*{'m':1e-3,'u':1e-6}[a[0][-1]]
    for i,st in enumerate((a[1],'0.15u','0.1u','0.25u','0.12u','0.05u')):
        try: r=sim(a[0],st,*a[2:],**{**k,'tpwm':f"{float(str(k.get('tpwm','40m')).rstrip('m'))+i*.0031:.4f}m"})
        except subprocess.TimeoutExpired: continue
        if r['t'][-1]>end*.999: return r
    raise RuntimeError('solver gave up '+str(k))
def mean(r,k,a,b): m=(r['t']>=a)&(r['t']<=b); return np.trapezoid(r[k][m],r['t'][m])/(r['t'][m][-1]-r['t'][m][0])
def cut(r,k,a,b): m=(r['t']>=a)&(r['t']<=b); return r[k][m]
