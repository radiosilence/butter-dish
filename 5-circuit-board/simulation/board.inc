* USB-C butter dish controller, rev A: the power side, the sensing and the small signals.
* Element names and node names follow the schematic. check.py compares them with the KiCad board.
*   p9v = +9V   p9vs = +9V_SAFE   tecp = TEC+   v3 = +3V3   v5 = +5V
*
* Set these before including the file (run.py does):
*   vlow vhigh thigh   charger volts before and after it agrees to 9 V, and when
*   rcable             charger, cable and socket, both ways, ohms
*   ohms dt            the Peltier: resistance, and kelvin across it (cold butter side = positive)
*   duty tpwr tpwm     driver duty, when the supply switch is told to close, when PWM starts
*   tramp toffp tshort how long the duty takes to ramp up, when the switch opens, when the plug is shorted
*   pbuck ph           watts drawn by the 5 V side, and the direction pin's volts (3.3 cools)
*   kl kc              coil and capacitor values left after tolerance and DC bias, as a fraction
*   qvt qkp qrd        supply switch: threshold, gain, fixed resistance
*   rds                each of the driver's four switches, ohms
*   uvr uvf            driver supply lockout, rising and falling
*   r9 rfuse rcut      sense resistor, fuse, and the cutoffs with their wires

* ---- charger, cable, socket, fuse ----
Bchg  chg 0  V = time < {thigh} ? {vlow}*min(1,time/50u) : min({vhigh}, {vlow}+(time-{thigh})*800)
Vichg chg chgm 0
Rcab  chgm cab1 {rcable}
Lcab  cab1 vbus 0.7u
Rcabd cab1 vbus 20
RF1   vbus p9v {rfuse}
D1    0 p9v smf22a
.model smf22a D(IS=1e-12 RS=0.4 BV=25.5 IBV=1m)
C2    p9v 0 {10u*0.6}
C3    p9v 0 100n
* the 5 V converter and everything it feeds: lights, one fan's worth and the ESP32
Bbuck p9v 0 I = V(p9v) > 4 ? {pbuck}/V(p9v) : 0
R14   p9v vsense 100k
R15   vsense 0 10k
C21   vsense 0 100n

* ---- cutoffs and supply switch ----
Rcut  p9v p9vs {rcut}
Mq1   vm gate p9vs p9vs ao3401 W=1 L=1
.model ao3401 PMOS(LEVEL=1 VTO={-qvt} KP={qkp} RD={qrd} CGSO=600p CGDO=55p)
Dq1   vm p9vs dbody
R11   gate p9vs 100k
C25   gate p9vs 470n
C24   gate vm 22n
R12   gate gaten 100k
Mq2   gaten pwren 0 0 m2n7002 W=1 L=1
.model m2n7002 NMOS(LEVEL=1 VTO=1.7 KP=0.15 RD=1)
R13   pwren 0 100k
Bpwr  pwrsrc 0 V = time > {tpwr} && time < {toffp} ? 3.3 : 0
Rpwr  pwrsrc pwren 50

* ---- driver, filter and Peltier ----
C12   vm 0 100n
C13   vm 0 {10u*0.6}
Resr  vm c14p 25m
C14   c14p 0 100u
Vv3   v3 0 3.3
Vsaw  saw 0 PULSE(0 1 0 12.7u 0.1u 0 12.8u)
Ben   enr 0 V = 3.3*min(1,max(0,200*({duty}*min(1,max(0,(time-{tpwm})/{tramp}))-V(saw))))
Ren   enr en 100
Cen   en 0 200p
Vph   ph 0 {ph}
Xu5   en ph pwren v3 iprop out1 out2 vm 0 drv8876 rds={rds} uvr={uvr} uvf={uvf}
R9    iprop 0 {r9}
R10   iprop isense {r10}
C17   isense 0 100n
L2    out1 l2m {47u*kl}
Rl2   l2m tecp 0.16
C18   tecp cs1 {22u*kc}
C19   tecp cs1 {22u*kc}
Resc  cs1 out2 3m
* a screwdriver across the Peltier plug, from tshort on
Bshort tecp out2 I = V(tecp,out2)*min(1,max(0,(time-{tshort})*1meg))/0.1
Vitec tecp tec1 0
Rtec  tec1 tec2 {ohms}
Vseeb tec2 out2 {0.051*dt}

.model dbody D(IS=1e-9 N=1.2 RS=0.03)
.model dideal D(IS=1e-9 N=0.1)

* TI DRV8876, from its data sheet: PH/EN mode, IMODE floating, so fixed off time.
.subckt drv8876 en ph slp vref iprop out1 out2 vm gnd rds=0.35 uvr=4.45 uvf=4.35
* supply lockout with hysteresis
Suv   uvok one vm gnd swuv
Vone  one gnd 1
Ruv   uvok gnd 100k
.model swuv SW(VT={(uvr+uvf)/2} VH={(uvr-uvf)/2} RON=1 ROFF=1g)
* wakes 1 ms after the sleep pin goes high, sleeps at once
Bwk   wk gnd I = V(slp) > 1.5 && V(uvok) > 0.5 ? -1u*(V(wk)<1.2 ? 1 : 0) : 1m*V(wk)
Cwk   wk gnd 1n IC=0
Rwk   wk gnd 1g
Baw   aw gnd V = min(1,max(0,(V(wk)-1)*20))
* current limit: 1.1 us of blanking and deglitch, then 25 us off
Rdg   iprop dg 100k
Cdg   dg gnd 5p
Bset  gnd tof I = 5m*V(aw)*min(1,max(0,(V(dg)-V(vref))*200))*min(1,max(0,(1-V(tof))*20))
Bdis  tof gnd I = 20u*min(1,max(0,V(tof)*50))
Ctof  tof gnd 1n IC=0
Rtof  tof gnd 1g
* bridge: brake means both low sides on
Bh1   h1 gnd V = V(aw)*min(1,max(0,(V(en)-1.4)*5))*min(1,max(0,(0.5-V(tof))*40))*min(1,max(0,(V(ph)-1.5)*5))
Bh2   h2 gnd V = V(aw)*min(1,max(0,(V(en)-1.4)*5))*min(1,max(0,(0.5-V(tof))*40))*min(1,max(0,(1.5-V(ph))*5))
Rg1   h1 g1 1k
Cg1   g1 gnd 60p
Rg2   h2 g2 1k
Cg2   g2 gnd 60p
Bl1   l1 gnd V = V(aw)*min(1,max(0,(0.2-V(g1))*20))
Bl2   l2 gnd V = V(aw)*min(1,max(0,(0.2-V(g2))*20))
B1h   vm out1 I = V(vm,out1)*min(max((V(g1)-0.7)*5,0),1)/{rds}
B2h   vm out2 I = V(vm,out2)*min(max((V(g2)-0.7)*5,0),1)/{rds}
B1l   out1 s1 I = V(out1,s1)*V(l1s)*min(1,max(0,(0.3-V(g1))*20))/{rds}
B2l   out2 s2 I = V(out2,s2)*V(l2s)*min(1,max(0,(0.3-V(g2))*20))/{rds}
Rl1   l1 l1s 1k
Cl1   l1s gnd 30p
Rl2   l2 l2s 1k
Cl2   l2s gnd 30p
Vs1   s1 gnd 0
Vs2   s2 gnd 0
Co1   out1 gnd 200p
Co2   out2 gnd 200p
Ro1   out1 gnd 200k
Ro2   out2 gnd 200k
D1h   out1 vm dbody
D2h   out2 vm dbody
D1l   gnd out1 dbody
D2l   gnd out2 dbody
.model dbody D(IS=1e-9 N=1.2 RS=0.05)
* sense mirror: 1 mA an amp of forward current in each low side
Bsn   snr gnd V = max(I(Vs1),0)+max(I(Vs2),0)
Rsn   snr sn 1k
Csn   sn gnd 300p
Bip   gnd iprop I = 1m*V(sn)*min(1,max(0,(5-V(iprop))*4))
Cip   iprop gnd 20p
Biq   vm gnd I = V(aw) > 0.5 ? 3m : 1u
.ends
