"""Every case that was run on rev A. Takes a few minutes: python3 cases.py"""
from run import *
from concurrent.futures import ThreadPoolExecutor
ex=ThreadPoolExecutor(2)
def drive(a,dt,r10,vhigh=9,end='50m',w=(.047,.049),**kw):
    "steady: duty that gives a amps, straight into the running board"
    R=kw.get('ohms',4.3)+.16+2*kw.get('rds',.35); d=min(.95,(a*R+.051*dt)/(vhigh-.45*a))
    r=sims(end,'0.25u','39.9m',duty=d,dt=dt,r10=r10,vhigh=vhigh,**kw)
    c=cut(r,'i_l2',*w); return dict(want=a,dt=dt,duty=round(d,2),got=mean(r,'i_vitec',*w),pk=c.max(),pp=c.max()-c.min(),tecpp=np.ptp(cut(r,'i_vitec',*w)),sense=mean(r,'v_isense',*w)/2,sensepp=np.ptp(cut(r,'v_isense',*w))*500,vmpp=np.ptp(cut(r,'v_vm',*w))*1e3,start=cut(r,'i_l2',.04,.0465).max(),chg=mean(r,'i_vichg',*w),vm=mean(r,'v_vm',*w))
def show(n,d): print(n,{k:(round(float(v),3)) for k,v in d.items()},flush=True)
def fault(name,r10,**kw):
    r=sims('50m','0.2u','39.9m',r10=r10,**kw); c=cut(r,'i_l2',.04,.05); show(f'{name} r10={r10}',dict(pk=c.max(),after=cut(r,'i_l2',.045,.0453).max(),late=cut(r,'i_l2',.0485,.05).max(),avg=mean(r,'i_l2',.0485,.05),sense=mean(r,'v_isense',.0485,.05)/2,vmmax=cut(r,'v_vm',.04,.05).max(),vmmin=cut(r,'v_vm',.04,.05).min(),tecmax=cut(r,'v_tecp',.04,.05).max(),chg=mean(r,'i_vichg',.0485,.05)))
def driving():
    L=[]
    for r10 in('1k','33k'):
        for a,dt in((.1,10),(.72,27),(1.2,0),(1.2,30),(.7,-10)): L.append(ex.submit(lambda a=a,dt=dt,r=r10: show('drive r10='+r,drive(a,dt,r))))
        L+= [ex.submit(fault,'short while running at 1.2 A',r10,tshort='45m',duty=.73),ex.submit(fault,'plug shorted, full duty',r10,tshort=0,duty=.95),ex.submit(fault,'unplugged',r10,ohms='1meg',duty=.5),ex.submit(fault,'20V',r10,vhigh=20,duty=.5),ex.submit(fault,'R9 shorted',r10,r9='1m',duty=.95),ex.submit(fault,'R9 shorted and plug shorted',r10,r9='1m',duty=.95,tshort=0),ex.submit(fault,'R9 open',r10,r9='1meg',duty=.5)]
    [f.result() for f in L]

def on(name,**kw):
    r=sims('45m','0.5u',0,**kw); t0=.010; t,vm,g=r['t'],r['v_vm'],r['v_gate']-r['v_p9vs']; f=cut(r,'v_vm',.039,.0399).mean()
    k=np.argmax(vm>.9*f); show(name,dict(plugA=cut(r,'i_vichg',0,.0045).max(),stepA=cut(r,'i_vichg',.0045,.0099).max(),inrush=cut(r,'i_vichg',t0,.0395).max(),vbusmax=r['v_vbus'].max(),on_ms=(t[k]-t0)*1e3,vgs30=g[np.searchsorted(t,.0399)],vgsmin=g.min(),Vsense=mean(r,'v_vsense',.038,.0395),supply_read=mean(r,'v_vsense',.038,.0395)*11,vm=f))
def five(name,**kw):
    a=.6; d=min(.95,(a*5.5+.051*kw.get('dt',0))/4.7)
    r=sims('48m','0.2u','39.9m',vhigh=kw['vlow'],duty=d,**kw); w=(.0465,.048)
    show(name,dict(duty=d,got=mean(r,'i_vitec',*w),vm=mean(r,'v_vm',*w),vmmin=cut(r,'v_vm',.0435,.048).min(),p9v=mean(r,'v_p9v',*w),driving=mean(r,'v_out1',*w)))
def off():
    r=sims('200m','20u',0,toffp='50m',duty=0,extra='Bload vm 0 I = V(vm)/9'); t=r['t']; vm=r['v_vm']; k=np.argmax((t>.05)&(vm<1)); show('switch opens under a stuck 1 A load',dict(ms_to_off=(t[k]-.05)*1e3))
def chargers():
    L=[]
    for n,v,rc,ex2 in(('5.0 V good cable',5,.15,{}),('5.0 V poor cable',5,.35,{}),('4.75 V',4.75,.2,{}),('4.75 V poor cable',4.75,.35,{}),('4.75 poor, bad chip',4.75,.35,dict(uvr=4.6,uvf=4.5,qvt=1.3,qkp=15,qrd=.045,rds=.5)),('5.0 good, bad chip',5,.15,dict(uvr=4.6,uvf=4.5))):
        for dt in(0,30): L.append(ex.submit(five,f'5V charger: {n} dT={dt}',vlow=v,rcable=rc,dt=dt,**ex2))
    [f.result() for f in L]

if __name__=='__main__':
    print('--- switching on, and off'); on('9 V'); on('5 V',vhigh=5); on('5 V, weak switch',vhigh=5,qvt=1.3,qkp=15,qrd=.045); on('20 V',vhigh=20); off()
    print('--- driving the Peltier, normal and broken'); driving()
    print('--- plain 5 V chargers'); chargers()
