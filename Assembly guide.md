# Assembly guide

USB-C butter dish. Read it all before you order anything.

- Nobody has built one of these. Every figure comes from calculation, simulation or an emulated chip.
- Have someone qualified check the electronics and the heating before you use it.
- The two cutoffs are meant to cut the power if the program goes wrong. Test both before you glue them in, and don’t leave them out.
- Don’t leave a new one running on its own.
- Wear safety glasses for every cut, drill and tap, and clamp the work. Fresh-cut sheet is sharp.
- Butter still goes off when it’s soft. Put in what you’ll eat in a day or two, and never put the dish under a tap.

## Before you start

### Order the circuit board early

Send a board house the files in folder 5. It has 4 layers and is 1.6 mm thick.  
Ask them to fit the parts too, since most are tiny. Allow two or three weeks.

### Buy the bought parts first

Everything is built round the heatsink, the Peltier module, the fans and the butter.  
Measure them when they arrive. If one is more than 0.5 mm off the size listed, change the design to suit before you print or cut.

### Measure a block of your butter

The tray takes a block up to 110 mm long, 70 mm wide and 46 mm tall.  
For a longer block, make the butter space longer in the model first.

## Make the parts

### Base

**Print the base.** Flat on its bottom, with no supports.

### Blue rings

**Print the two blue rings.** No supports. The lid rim prints upside down.

### Lid

**Print the lid.** Open side down, with supports inside only. The foam hides the marks they leave.

**Paint the lettering blue.** Flood the letters with enamel, wipe the face with a barely damp cloth, and let it dry.

### Light bar

**Print the light bar.** In clear PETG, lying on its flat flange.

### Pans, two

**Have both pans cut.** An online laser-cut-and-fold service can make both from `Pan flat pattern.dxf`.  
By hand, wear safety glasses, stick the flat template on the sheet and use a jigsaw with a metal blade.

**Fold the rims, then the walls.** Fold the four narrow rims first, over a hardwood edge in a vice.  
Then fold the walls up round a hardwood block, 117 mm by 77 mm.  
File every edge smooth: cut sheet is sharp.

**Have the corners welded shut.** Ask the shop to weld all four folded corners shut, and to smooth the welds. They are meant to hold melted butter back from the electronics.  
Only if no shop can, fill them with silicone when you put it together.

### Butter tray

**Have the butter tray cut.** A job for a sheet-metal shop, in 1 mm 304 stainless. Send them `Butter tray flat pattern.dxf` and the drawing.  
Ask them to deburr and round every edge, about 0.3 mm, grip holes included. You'll handle it every day, and cut sheet is sharp.  
It is the only part that the butter touches.

**Fold up its sides.** Bend all four sides up 90°, along the dashed lines on the drawing.

**Weld the corners.** The end tabs are part of the same sheet, so only the four corners need it. Ask for smooth, polished welds, with no gaps for butter to hide in.

### Cold block

**Rub both wide faces flat.** Tape 240 grit paper to a sheet of glass and rub until the scratches cover the whole face. Repeat with 400 grit.  
All the heat crosses these faces, so take your time.

**Drill it and the heatsink together.** Wear safety glasses. Clamp the block to the heatsink's flat side, 14 mm from one short end and 15 mm from one long side, and clamp both to the bench.  
Drill 2.5 mm through both, on the block's centre line, 4.5 mm in from each end.  
Pencil an arrow on each, so they go back the same way round.

**Tap the block M3.** Wear safety glasses, and clamp the block.  
On the side that faced the heatsink, open the first 6 mm to 3.5 mm. Tap the rest, with a drop of oil.

### Heatsink

**Open up the heatsink's holes.** Wear safety glasses. Clamp the heatsink to the bench, fins up, with card wedged between the fins.  
Drill both holes to 4.5 mm. Then go down with 10.5 mm, just as far as the base, so that a screwdriver fits.  
Go slowly: thin fins grab the bit.

### Foam floor

**Shape the foam floor.** Cut off the corners, then the window for the block, the square hole and the front notch.  
Turn it over. Carve the slope that makes room for the fans, and the groove for the Peltier's wires.

### Front foam strip

**Shape the front strip.** Cut both ends at 45°, then slice out the shallow recess for the LEDs.

### Back foam strip

**Shape the back strip.** Cut both ends at 45°.  
Carve the pockets for the cutoff and the sensor, and the groove that leads their wires to one end.

### Plain foam strips

**Trim the plain strips.** The two long ones have both ends at 45°. The four short ones lose a small nick from two corners.

### Lid foam

**Shape the lid foam.** Cut off the corners, then slice the bevel all round the top, so that it sits up into the lid.

### Knob

**Turn the knob.** From 32 mm bar of lead-free brass, CW510L. Ordinary brass has some lead in it. Wear safety glasses.  
No lathe? Send a shop the STEP file, or print `Knob if not brass.stl`.

**Tap it M4.** 10 mm deep, in the foot. Wear safety glasses.

### Dial

**Turn the dial.** From 36 mm bar of the same lead-free brass. Wear safety glasses.  
If you have no lathe, have it made or print `Dial if not brass.stl`.

**Mill the grip and the line.** Wear safety glasses.

**Tap the grub screw hole M3.** Wear safety glasses. Then fill the line on the face with blue enamel.

## Put it together

### 1. Seal any corner that isn't welded

If the shop welded the corners shut, go on to the next step.  
If not, fill each one with food-safe silicone from both sides, smooth it with a wet finger, and leave it a day.  
It is meant to hold melted butter back from the electronics.

### 2. Bond one pan into the deck

Lay a thin bead of silicone on the deck's step and press the pan in.  
Its rim should stand about 0.5 mm above the blue ring all round, so that the two pans touch before the rings do.  
Weigh it down overnight.

### 3. Check both cutoffs

Buy the kind with an insulated case, since they get glued to bare metal. Check with a meter that neither leg connects to the case.  
Then put the meter across each and warm it with a hair dryer. It should go open circuit, then close as it cools.  
These are meant to stop the heating if the program goes wrong, so bin one that fails either check.

### 4. Glue a cutoff and sensor on

Solder 300 mm of wire to each leg first, with heat-shrink on every joint.  
Sensor, flat face toward you, legs down: black, yellow, red. The wrong way round, it burns out.  
Glue both with thermal epoxy, the sensor's flat face on the metal. This cutoff is the one marked 55.

### 5. Fit the foam round the pan

Work upside down.  
Lay the wires in the back strip's groove, so that they come out at one end.  
Hold each strip with two dabs of silicone.

### 6. Lay the foam floor on

Feed the wires through the square hole as it goes on.  
Then run silicone along every joint in the foam, smooth it flush, and plug the square hole round the wires.  
It is meant to keep damp air off the cold metal, where it would turn to water and drip on the electronics.

### 7. Bond the block in the window

Spread thermal epoxy thinly on the side without the wide holes, and press that side onto the pan. The window centres it.  
Fill any gap round the block with silicone.  
Leave a weight on it overnight.

### 8. Find the Peltier's cold side

Touch its wires to two AA batteries in a row for two seconds, red to plus.  
Mark the side that goes cold.

### 9. Paste the Peltier to the block

Cold side against the block, with a thin film of thermal paste on both faces.  
Lead its wires out along the groove.

### 10. Set the heatsink on top

First run a thin bead of silicone on the foam, all round the window, and fill the groove round the wires. This too is meant to keep damp air out.  
Match the arrows, so that its holes line up with the block's.

### 11. Clamp it with two screws

Do this before the silicone sets.  
The nylon washers go in first, necks down.  
Give each screw a quarter turn at a time, side to side. Stop when both are snug: too tight cracks the Peltier.

### 12. Glue the other cutoff and sensor

Give them 300 mm wires in the same colours, then glue them to the back edge of the heatsink's base. This cutoff is the one marked 70.  
The cold box is now one piece.

### 13. Check the circuit board

If the upright plug sockets came loose, solder them in, each on its white outline.  
Lay the board on a ceramic plate, not wood or paper, and plug in only the charger. Measure across D1, the little part beside the CUTOFFS socket.  
About 9 V is right. 5 V means the charger can't do 9 V. Over 10 V, unplug it and don't use it.  
The green light only says that the charger has agreed a voltage. Unplug it again.

### 14. Find out which plug wire is which

Push each plug lead into its socket, with the USB-C socket facing away from you, and tag its wires.  
PELTIER, left to right: red, black.  
CUTOFFS: red, spare, red. Snip off the spare.  
SENSORS, left to right: red, yellow, black.  
LIGHTS, near to far: orange, green, black.  
DIAL, near to far: red, white, black.

### 15. Put plugs on the cold box

Solder colour to colour, with heat-shrink on every joint.  
Peltier: its own two wires to their plug.  
Cutoffs, all in one line: plug wire, the 70, the 55, the other plug wire. Cut the piece between the two down to about 200 mm.  
Sensors: both onto the same plug.

### 16. Melt in the threaded inserts

Push each one straight down with a soldering iron at about 230 °C, until it is flush.

### 17. Stick on the feet

Small dimples show where they go.

### 18. Glue in the light bar

Solder 300 mm wires to the LED stick first: orange to 5V, green to DIN, black to GND. Join on the plug tagged LIGHTS.  
Hold the stick behind the bar with a dab of silicone at each end, LEDs facing forward.

### 19. Bolt in the potentiometer

Solder 300 mm wires to it first. Shaft toward you, legs down: black, white, red. Join on the plug tagged DIAL.  
If it has a small locating peg, put your safety glasses on and snip it off.  
Turn the shaft to the middle of its travel. Turn the body until the shaft's flat faces straight down, then tighten the nut.

### 20. Drop in both fans

The side with the label faces the middle of the base, so that air blows left to right.  
Lay both cables down into the notch in the wall behind them, so that they come out at the back.

### 21. Screw the circuit board in

Lower it flat, USB-C socket to the back. Ease it forward until it drops onto the four posts, and don't force it.  
Slide it back, so that the socket goes into its hole in the wall. Then put the screws in.

### 22. Load the program

Plug the board into a computer with the USB-C cable, and send it the program in folder 6. The README there says how.  
If the computer doesn't see the board, hold its BOOT button while you plug it in.  
The board is meant to keep the Peltier switched off until it has a program.

### 23. Plug in the dial, lights and fans

Lay the front wires along the floor, through the gaps at the right-hand end.  
The back fan goes in FAN A, the front fan in FAN B.

### 24. Plug in the cold box

Stand the cold box beside the base, with its heatsink clear of the board.  
Plug in PELTIER, CUTOFFS and SENSORS. Read the names on the board: SENSORS, LIGHTS and DIAL all take the same plug.

### 25. Test it before you close it

Plug in the charger. A white light should run to and fro.  
Within two minutes, the pan should turn cool and the heatsink warm. The other way round is all right, as the program is meant to allow for it.  
In the first three minutes, pull out the CUTOFFS plug. Seven red lights should come on. Any other number is a fault, listed at the end of this guide.  
Unplug the charger, then push that plug back in.

### 26. Lower the cold box in

The slope in the foam goes over the fans.  
Fold the spare wire behind the heatsink, clear of the fan blades and the fins.

### 27. Fix it with four screws

If the deck won't sit flat, a wire is trapped. Lift it and look.

### 28. Fix the knob to the lid

Do this before the foam covers the screw.

### 29. Fill the lid with foam

The bevelled side goes in first.  
A few dabs of silicone hold it. Solvent glues melt this foam.

### 30. Glue on the lid rim

Run epoxy round the groove and press it onto the edge of the lid.

### 31. Bond in the second pan

Silicone on the rim's step, as before. Again, the metal should stand about 0.5 mm proud.  
Weigh it down overnight.

### 32. Press in the seal

Cut the cord about 473 mm long. Start at the back and join the ends with a dab of silicone.

### 33. Push on the dial

With the shaft at the middle of its travel, set the line upright.  
Tighten the grub screw onto the shaft's flat, from below.

### 34. Give it a first run, empty

Put the lid on with nothing inside, and plug it in. For seven minutes a white light runs to and fro while it learns its own wiring, so leave it alone.  
Then stay with it for a few hours. Air should come out of the right-hand slots, and nothing should smell or get hot to touch.  
Have someone who knows electronics look it over before you leave it running.

### 35. Learn what the light bar says

Blue means cooling, orange means warming, and yellow means it's there. Then it dims. Turn the dial, and the bar fills to show the setting.  
Red means it has stopped until you unplug it. One red light is a temperature sensor, and two mean that the charger gives more than 10.5 V. The rest are at the end of this guide.  
A slow amber wink at one end means the charger can't give 9 V.

### 36. Put the butter in

Only as much as you'll eat in a day or two, since soft butter goes off.  
Wash just the tray. Wipe the rest, and never put it under a tap.

## Bench checks

The limits are what the design predicts, so treat a miss as a question, not a failure.

| Do this | You should see |
|---|---|
| Board alone, on a ceramic plate, charger only | 8.6 to 9.4 V across D1. If it’s about 5 V, the charger can’t do 9 V. Over 10 V, unplug it and don’t use it |
| The LIGHTS socket, nearest pin to farthest | 4.85 to 5.15 V. It has 5 V, data, ground |
| The SENSORS socket, left pin to right | 3.2 to 3.4 V. It has 3.3 V, data, ground |
| Program loaded, everything plugged in, send it `s` | Two believable temperatures, and a setting that runs from 15 to 21 as you turn the dial |
| Send `f` | Both fans at full speed, blowing left to right |
| Send `k` | About 0.5 A, and the pan cools |
| Pull out CUTOFFS while it’s running | Seven red lights, and the current goes to nothing |
| Pull out SENSORS | One red light within about 15 seconds |
| Pull out FAN A | Five red lights |
| An hour after the first run, in a room of about 21 °C, lid on | Within half a degree of the dial, taking less than 0.6 W on a USB meter |
| The same at 30 °C or more | Under 3 W, with the heatsink below 45 °C |

## What the lights say

| Lights | Meaning |
|---|---|
| Yellow, fading up | Hello |
| One white light, to and fro | Learning its wiring, about seven minutes |
| Blue bar | Cooling |
| Orange bar | Warming |
| Orange, breathing | Thawing a cold block, up to an hour and three quarters |
| Yellow, then dim | Holding |
| Bar that follows the dial | The new setting |
| Last light winks amber | The charger can’t give 9 V, so it’s on half power |

**Red means it has stopped, until you unplug it.** Count the lights.

| Red lights | What it found |
|---|---|
| 1 | A temperature sensor is lost, or it can’t tell the two apart |
| 2 | The charger gives more than 10.5 V. Unplug it, and check the board before you try again |
| 3 | The heatsink is over 65 °C |
| 4 | The liner went over 26 °C while warming |
| 5 | Fan A isn’t turning |
| 6 | The driver reported a fault, or too much current |
| 7 | No current: a cutoff has opened, or the PELTIER or CUTOFFS plug is out |
| 8 | The heat isn’t leaving: the vents are covered, or the heatsink is loose |
