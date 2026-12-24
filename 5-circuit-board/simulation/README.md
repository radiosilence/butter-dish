# Simulating the board

`board.inc` is the board's power side and current sensing as a circuit for [ngspice](https://ngspice.sourceforge.io), the free simulator inside KiCad. `check.py` compares it with the KiCad board: 19 resistors, capacitors and the coil, plus the connections of Q1, Q2 and U5.

There's a version you can play with in [the blueprint](https://radiosilence.github.io/butter-dish/blueprint/#live).

```sh
ngspice peltier-drive.cir      # one case, with a plot
ngspice switch-on.cir
python3 cases.py               # every case
python3 random_boards.py       # 150 boards with random tolerances, about ten minutes
python3 dial_and_fan.py
python3 check.py ../kicad/butter-controller.kicad_pcb
```

The scripts need Python with numpy. These files run in ngspice itself. They aren't KiCad schematics, so KiCad's own simulator window won't open them.

## What came out

| Test | Result |
|---|---|
| Asked for 1.2 A | Coil peaks at 1.42 A, Peltier ripple under 0.01 A |
| 150 random boards at 1.2 A | None tripped by mistake. Worst peak 1.49 A, and the trip point is 1.65 A |
| Switching on at 9 V | 7 ms. The charger supplies 0.44 A at most |
| Peltier shorted while running | Jumps to 2.6 A, then averages 1.5 A |
| Peltier unplugged | No voltage spike |
| Charger stuck at 20 V | Nothing goes over 20 V. The program stops above 10.5 V |
| R9 missing | The driver cuts off within a few pulses |
| R9 shorted | The current limit is lost, but the Peltier's own resistance holds it to 1.5 A |
| R9 shorted and the Peltier shorted | 6.5 A. Only the chip's overcurrent cutoff (3.5 to 5.5 A, not modelled) and the fuse are left |
| Plain 5 V charger | Works at half current if 4.65 V or more reaches the board |
| Dial | Set-point is at most 0.07 °C from the ideal |

## Worth knowing

- **The 1.65 A limit is slow.** R10 and C17 smooth the reading and also load the driver's sense pin, so quick surges get past it. Changing R10 to 33 k cuts the shorted peak from 2.6 to 1.9 A, at the cost of a slower reading.
- **A shorted Peltier isn't noticed.** The program regulates the current whatever it flows through, so it would carry on at the asked current, not cooling and not lighting a red light.
- **Weak 5 V chargers are close to the edge.** The driver chip drops out between 4.2 and 4.5 V. The program backs off when the board sees under 4.65 V, which left 0.1 V to spare in the worst case tried.

## What it leaves out

The USB power chip, the 5 V converter and the ESP32 are simple stand-ins. The driver and transistors are written from data sheet figures, not the makers' models. It knows nothing about the board's layout, heat, radio noise, soldering, or the coil losing strength at high current. No real board has been measured.
