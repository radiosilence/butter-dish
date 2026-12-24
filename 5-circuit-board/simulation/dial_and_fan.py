"""Dial, sensing and fan signal: small enough to solve at DC, plus one fan sweep in ngspice."""
import subprocess,re,os
d='* dial\n.param f=0.5\nV3 v3 0 3.3\nRa v3 dial {10k*(1-f)+1}\nRb dial 0 {10k*f+1}\nR16 dial dialio 33k\nR22 dialio 0 100k\nC20 dialio 0 100n\n'
out=[]
for f in [i/10 for i in range(11)]:
    open('/tmp/d.cir','w').write(d.replace('f=0.5',f'f={f}')+'.op\n.control\nop\nprint v(dialio)\n.endc\n.end\n')
    v=float(re.search(r'v\(dialio\) = (\S+)',subprocess.run(['ngspice','-b','/tmp/d.cir'],capture_output=True,text=True).stdout)[1])
    g=min(1,max(0,(v/(3.3*100/133)-.03)/.94)); out.append((f,round(v,3),round(15+6*g,2),round(15+6*min(1,max(0,(f-.03)/.94)),2)))
for o in out: print(o)
fan='''* fan speed wire: the fan pulls up to 5 V through about 10 k, two fans on one wire, 30 cm of cable each
V5 v5 0 5
RpA v5 fan 10k
RpB v5 fan 10k
Cw fan 0 100p
Vio io 0 PULSE(0 3.3 0 10n 10n 20u 40u)
Rio io g 50
Mq3 fan g 0 0 m W=1 L=1
R23 g 0 100k
.model m NMOS(LEVEL=1 VTO=VT KP=0.12 RD=1.5 CGSO=40p CGDO=5p)
.tran 20n 200u
.control
run
meas tran vlow MIN v(fan) from=80u to=200u
meas tran vhigh MAX v(fan) from=80u to=200u
meas tran rise TRIG v(fan) VAL=0.5 RISE=3 TARG v(fan) VAL=4 RISE=3
.endc
.end'''
for vt in('1.0','2.5'):
    open('/tmp/f.cir','w').write(fan.replace('VT ',vt+' ').replace('VTO=VT','VTO='+vt)); print('fan Vth',vt,re.findall(r'(vlow|vhigh|rise)\s+=\s+(\S+)',subprocess.run(['ngspice','-b','/tmp/f.cir'],capture_output=True,text=True).stdout))
