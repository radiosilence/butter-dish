"""Compare board.inc with the KiCad board: every resistor, capacitor and coil must join the same nets with the same value.
python3 check.py ../kicad/butter-controller.kicad_pcb"""
import re,sys,os
here=os.path.dirname(os.path.abspath(__file__)); t=open(sys.argv[1]).read()
MAP={'+9V':'p9v','+9V_SAFE':'p9vs','VM':'vm','GND':'0','TEC+':'tecp','+3V3':'v3','+5V':'v5','GATE_N':'gaten','PWR_EN':'pwren'}
n=lambda s:{'ipropi':'iprop'}.get(MAP.get(s,s.lower()),MAP.get(s,s.lower()))
pcb={}
for m in re.finditer(r'\n\s*\(footprint "',t):
    d=0; i=t.index('(',m.start())
    for j in range(i,len(t)):
        d+=(t[j]=='(')-(t[j]==')')
        if d==0: break
    b=t[i:j]; ref=re.search(r'(?:"Reference" |reference )"([^"]+)"',b); val=re.search(r'(?:"Value" |value )"([^"]+)"',b)
    if ref: pcb[ref[1]]=(val[1],{n(x) for x in re.findall(r'\(net \d+ "([^"]+)"\)',b)} or {n(x) for x in re.findall(r'\(net "([^"]+)"\)',b)})
def num(v):
    v=v.replace('2k0','2k').replace('4k7','4.7k').replace('4u7','4.7u'); m=re.match(r'\{?([\d.]+)\s*([numkM]?)',v); return float(m[1])*{'':1,'n':1e-9,'u':1e-6,'m':1e-3,'k':1e3,'M':1e6}[m[2]]
bad=0; seen=[]
for l in open(here+'/board.inc'):
    if l.startswith('.subckt'): break
    p=l.split()
    if not p or p[0] not in pcb or p[0][0] not in 'RCL': continue
    ref,a,b,v=p[:4]; pv,pn=pcb[ref]; v={'{r9}':'2k','{r10}':'1k'}.get(v,v); nets={a,b}; nets={{'l2m':'tecp','cs1':'out2','c14p':'vm'}.get(x,x) for x in nets}
    ok=nets==pn and abs(num(v)/num(pv)-1)<1e-6; seen.append(ref); bad+=not ok
    if not ok: print('DIFFERENT',ref,nets,v,'board:',pn,pv)
for q,pins in (('Q1',{'gate','p9vs','vm'}),('Q2',{'pwren','0','gaten'}),('U5',{'drv_en','drv_ph','pwren','iprop','out1','out2','vm','v3'})):
    got={'iprop' if x=='ipropi' else x for x in pcb[q][1]}; ok=pins<=got; bad+=not ok; print(q,'ok' if ok else f'DIFFERENT {got}')
print(f'{len(seen)} parts checked against the board, {bad} different:',' '.join(seen)); sys.exit(bad>0)
