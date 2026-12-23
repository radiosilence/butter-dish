#!/bin/sh
# Runs the compiled program on the pretend chip through good days and bad ones.
# usage: check.sh [program]
cd "$(dirname "$0")"
P=${1:-../fw/target/riscv32imc-unknown-none-elf/release/butter-fw}
cargo build --release -q || exit 1
E=target/release/butter-emu
T=$(mktemp -d); bad=0
# name, what the log must say, what it must not say, then the run
try() {
    n=$1; want=$2; not=$3; shift 3
    $E "$P" quiet "$@" > "$T/$n.log" 2>&1
    if grep -qE "$want" "$T/$n.log" && ! { [ -n "$not" ] && grep -qE "$not" "$T/$n.log"; }; then echo "ok    $n"; else echo "FAIL  $n: wanted '$want'${not:+ and never '$not'}"; tail -15 "$T/$n.log"; bad=1; fi
}
try first_run        'learnt its wiring: Learnt \{ liner_is: 0, backwards: false \}' 'STOPPED|watchdog, at|PANIC|spilt' secs=440 room=25 flash=$T/a.bin
try first_run_swapped 'learnt its wiring: Learnt \{ liner_is: 1, backwards: true \}' 'STOPPED|watchdog, at|PANIC' secs=440 room=25 liner=1 backwards flash=$T/b.bin
try remembers        'remembers its wiring: Learnt \{ liner_is: 0, backwards: false \}' 'STOPPED|first run' secs=10 room=25 flash=$T/a.bin
try holds_swapped    'liner 1[78]\.' 'STOPPED|watchdog, at' secs=1500 room=25 liner=1 backwards flash=$T/b.bin
try holds_with_butter 'liner 1[78]\..*butter 1[78]\.[0-9]+ to 1[789]' 'STOPPED|watchdog, at' secs=1500 room=33 butter=18 flash=$T/a.bin
try warms_when_cold  'liner 1[78]\.' 'STOPPED|watchdog, at' secs=1800 room=6 flash=$T/a.bin
try dial_low         'set 15\.[01] C' 'STOPPED' secs=12 dial=0.02 9:key-s flash=$T/a.bin
try dial_high        'set (20\.9|21\.0) C' 'STOPPED' secs=12 dial=0.98 9:key-s flash=$T/a.bin
try fan_seized       'STOPPED 5' 'STOPPED [^5]|watchdog, at' secs=80 room=35 60:fan flash=$T/a.bin
try sensor_pulled    'STOPPED 1' 'STOPPED [^1]|watchdog, at' secs=80 room=35 60:sensor1 flash=$T/a.bin
try plug_out         'STOPPED 7' 'STOPPED [^7]|watchdog, at' secs=80 room=35 60:unplug flash=$T/a.bin
try driver_fault_pin 'STOPPED 6' 'STOPPED [^6]|watchdog, at' secs=80 room=35 60:fault flash=$T/a.bin
try stop_lasts       'module 0\.00 A' 'watchdog, at' secs=400 room=35 60:fault flash=$T/a.bin
try starts_again     'remembers its wiring(.|\n)*' 'watchdog, at' secs=120 room=35 60:fan 90:replug flash=$T/a.bin
try five_volts       'supply 4\.[89]' 'STOPPED|watchdog, at' secs=900 room=28 supply=4.9 890:key-s flash=$T/a.bin
try twenty_volts     'STOPPED 2(.|\n)*' 'STOPPED [^2]|supply switch closed|watchdog, at' secs=30 supply=20 flash=$T/a.bin
try volts_jump       'STOPPED 2' 'STOPPED [^2]|supply switch closed|watchdog, at' secs=80 room=35 60:volts20 flash=$T/a.bin
try bench_keys       'fans flat out for 20 seconds' 'STOPPED|watchdog, at' secs=130 room=21 5:key-? 8:key-k 40:key-w 75:key-f flash=$T/a.bin
try nothing_plugged  'STOPPED 1' 'watchdog, at|PANIC' secs=30 0:sensor0 0:sensor1 0:unplug 0:fan
echo "logs in $T"; exit $bad
