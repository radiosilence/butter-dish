# Butter dish firmware

The program for the butter dish controller, in Rust. It runs on the ESP32-C3 on the control board, or on bought modules on a bench.

**It has never run on real hardware.** It passes 14 unit tests, 21 simulated scenarios and 19 runs of the compiled program on an emulated ESP32-C3. Watch the first run, and keep a hand near the plug.

## Load it

You need a USB-C cable that carries data, and nothing plugged into the board except USB.

1. Hold down **BOOT** on the board while you plug it into the computer, then let go.
2. Load `butter-firmware.bin` at address `0x0`, with whichever of these you like:
   - `cargo install espflash`, then `espflash write-bin 0x0 butter-firmware.bin`
   - `pip install esptool`, then `esptool --chip esp32c3 write_flash 0x0 butter-firmware.bin`
   - in Chrome or Edge, https://espressif.github.io/esptool-js/ with the address set to `0x0`
3. Unplug it.

The light bar should then fade up yellow whenever you plug it in. With nothing else connected it goes to one red light after about 15 seconds, which is right.

## The first run

Put the lid on, leave the dish empty, and plug in a 9 V charger. For seven minutes a white light runs to and fro while it works out which sensor is on the liner, which is on the heatsink, and whether the Peltier is wired backwards. It remembers the answer. If you swap a sensor, it notices and learns again. To make it learn again yourself, send it `L` over USB.

## What the lights say

| Lights | Meaning |
|---|---|
| Yellow, fading up | Hello |
| One white light, to and fro | Learning its wiring, about seven minutes |
| Blue bar | Cooling. It fills up as it gets close |
| Orange bar | Warming |
| Orange, breathing | Thawing a cold block, up to an hour and three quarters |
| Yellow, dimming after 20 s | Holding |
| Yellow bar that follows the dial | The new setting |
| Last light winks amber | The charger can't give 9 V, so it's on half power |

**Red lights mean it has stopped.** Count them. It stays stopped until you unplug it.

| Red lights | What it found |
|---|---|
| 1 | A temperature sensor is lost, or it can't tell the two apart |
| 2 | The charger is giving more than 10.5 V. Unplug it, and check the board before you try again |
| 3 | The heatsink is over 65 °C |
| 4 | The liner went over 26 °C while warming |
| 5 | Fan A isn't turning |
| 6 | The driver reported a fault, or too much current |
| 7 | No current: a cutoff has opened, or the Peltier or cutoff plug is out |
| 8 | The heat isn't leaving. The vents are covered, or the heatsink is loose |

## Talk to it over USB

`espflash monitor`, or any serial terminal. Keys, with no Enter needed:

| Key | Does |
|---|---|
| `?` or `h` | Lists these |
| `s` | One line of everything it knows |
| `c` | Turns the running figures off, and on again. It sends a line of CSV every ten seconds unless you do |
| `f` | Both fans flat out for 20 s |
| `k` | Cools for 20 s |
| `w` | Warms for 20 s |
| `L` | Forgets its wiring and learns it again |

The CSV columns are `seconds,set_c,target_c,liner_c,heatsink_c,asked_a,measured_a,fan_pct,fan_rpm,supply_v,into_butter_w`.

## Pins

| Pin | Does |
|---|---|
| IO0 | Dial, through 33 kΩ over 100 kΩ |
| IO1 | Charger volts, through 100 kΩ over 10 kΩ |
| IO3 | Both DS18B20 sensors, 4.7 kΩ pull-up |
| IO4 | Peltier current, 2 V per amp on the board |
| IO5 | Driver EN, PWM at 78 kHz |
| IO6 | Driver PH: high cools |
| IO7 | Driver nSLEEP and the supply switch |
| IO8 | Driver nFAULT |
| IO9 | BOOT button |
| IO10 | Light bar data, eight WS2812 |
| IO18, IO19 | USB |
| IO20 | Fan A's speed signal |
| IO21 | Fan speed, inverted by Q3 on the board: high stops them |

## Try it on a bench first

You can run the same program on an ESP32-C3 SuperMini and a Pololu DRV8876 carrier (item 4036), with the pins above. Build it with `--no-default-features --features bench`. Three things differ: the carrier's current signal is 2.5 V per amp, the fan signal isn't inverted (put 1 kΩ in series with it), and you need a 47 µH coil rated for 2 A in the Peltier's red wire. Check that the carrier's PMODE pin selects PH/EN before you connect the Peltier. I haven't confirmed how it's set as sold.

## Build it

Install the Rust toolchain for the chip with `espup install`, and `cargo install espflash`. Then:

```sh
./build.sh          # compiles fw/ and writes butter-firmware.bin
```

With plain nightly or `RUSTC_BOOTSTRAP=1`, `cargo build --release -Z build-std=core,alloc` in `fw/` does the first half.

## What's in here

| Folder | What it is |
|---|---|
| `core/` | All the decisions, with no hardware in it. `tuning.rs` holds every number you might change |
| `fw/` | The part that touches the chip |
| `sim/` | A model of the dish, its butter and its weather. `cargo run --release -- day 17 36 18` prints a day as CSV |
| `emu/` | A small ESP32-C3 emulator wired to that model. `./check.sh` runs the real program through 19 good and bad days |

```sh
cd core && cargo test
cd sim && cargo test --release
cd emu && ./check.sh
```

MIT licence. The libraries inside `butter-firmware.bin` are listed in `THIRD-PARTY-LICENSES.txt`.
