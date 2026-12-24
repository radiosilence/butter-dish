![A cream and cobalt butter dish with a brass dial and knob](img/card.jpg)

# USB-C butter dish

A butter dish that plugs into USB-C. It warms or cools itself to hold a 250 g block at 18 °C, in a cold kitchen or a heatwave.

**[See it in 3D](https://radiosilence.github.io/butter-dish/)** · **[Read the blueprint](https://radiosilence.github.io/butter-dish/blueprint/)** · **[Assembly guide](Assembly%20guide.md)**

> [!WARNING]
> **Nobody has built one yet.** The figures come from calculation, simulation and an emulated chip. Have someone qualified check the electronics and the heating before you use one, and don't leave a new one running on its own.

| ![Closed, on a worktop](img/kitchen.jpg) | ![Lid off, with butter in it](img/open.jpg) | ![Cut open, with its parts named](img/cutaway.webp) |
|---|---|---|

The kitchen pictures are renders, not photos.

## What it should do

| | |
|---|---|
| Size | 172 × 146 × 152 mm, dial and knob included |
| Butter | One block up to 110 × 70 × 46 mm |
| Setting | 15 to 21 °C |
| Power | USB-C at 9 V, up to 12 W. It works from 5 V at half strength |
| In a 21 °C room | 0.34 W, fans off |
| In a 40 °C room | 4.7 W, fans at 82 %, butter at 18.0 to 18.9 °C |
| A block from the fridge | Soft in about an hour |
| Noise | About 18 dB(A) with both fans flat out, from their maker's figures |

## What's here

| Where | What's in it |
|---|---|
| [Assembly guide](Assembly%20guide.md) ([PDF](Assembly%20guide.pdf)) | Making the parts, putting them together, bench checks, and what the lights mean. Start here |
| [Parts list](Parts%20list.csv) | Everything to buy, with rough prices. About £544 with the board, metalwork and brass bought in |
| [1-drawings](1-drawings) | The dish from every side, sliced and taken apart. Metalwork drawings, and foam templates to print at full size |
| [2-printed-parts](2-printed-parts) | STL for each plastic part, and 3MF with walls, infill and supports set |
| [3-sheet-metal-and-foam](3-sheet-metal-and-foam) | Flat patterns as DXF, for a laser cutter |
| [4-3d-model](4-3d-model) | The whole assembly as STEP |
| [5-circuit-board](5-circuit-board) | Gerbers, parts list and placement for a board house, the KiCad project, the schematic, and a page to solder by. [simulation](5-circuit-board/simulation) tests it in ngspice |
| [6-firmware](6-firmware) | The Rust source, the compiled file to load, a simulator and a chip emulator |

The website is on the `gh-pages` branch.

## Ordering the board

Send a board house the Gerbers, `bom.csv` and `placement.csv`: 4 layers, 1.6 mm, blue. Three part numbers are checked against LCSC (F1, L2 and U2). Match the rest yourself, and choose C14, a 100 µF 25 V polymer capacitor in a 6.3 mm can, no taller than about 8 mm. KiCad's rule check finds no errors. Its warnings are about lettering, footprint libraries that weren't installed when it ran, and one harmless stub of track.

## Sheet metal

The DXF files have a CUT layer and a BEND layer. The flat sizes assume K = 0.42 at the walls and 0.40 at the pan's lips. If your shop uses other figures, the folded sizes in `Metalwork drawings.pdf` rule. The butter tray's lifting tabs are part of the same sheet as its ends, so only the four corners need welding.

## Plastic

The base needs a flame-retardant grade, V-0, because the electronics sit in it. Plain PETG will do for the rest.

## Watch for these on the first one

- Damp air must not reach the cold metal, or water will drip on the electronics. Seal every foam joint.
- Some power banks switch themselves off when so little current is drawn.
- The strength checks are estimates. Nobody has tested a drop.

## Licence

The firmware is [MIT](LICENSE-MIT). Everything else is [CC BY 4.0](LICENSE-CC-BY-4.0): make one, change it or sell it, as long as you credit James Cleveland.

The board files use footprints and part models from KiCad's libraries, under [their exception for designs](https://www.kicad.org/libraries/license/). The page to solder by was made with [InteractiveHtmlBom](https://github.com/openscopeproject/InteractiveHtmlBom), which is MIT.
