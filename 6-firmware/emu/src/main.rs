//! `butter-emu PROGRAM [secs=600] [room=21] [dial=0.5] [supply=9] [liner=0] [backwards] [butter=18]
//!  [flash=FILE] [quiet] [AT:EVENT]...` runs the compiled program, instruction by instruction, on a
//! pretend ESP32-C3 whose pins are wired to the heat model.
//!
//! Events, at so many seconds: `key-s` types a letter, `fan` seizes fan A, `sensor0` pulls a sensor,
//! `unplug` pulls the Peltier's plug, `stuck` jams the driver on, `fault` pulls its fault pin,
//! `room30`, `dial0.9`, `volts20`, `replug` cuts the power for a moment, `butter5` puts a block in.
mod chip;
mod cpu;

use butter_sim::{Butter, Dish};
use chip::{Chip, US};
use cpu::Cpu;
use object::{Object, ObjectSegment, ObjectSymbol};
use std::collections::BTreeMap;

const SECOND: u64 = 1_000_000 * US;

struct Rig {
    chip: Chip,
    cpu: Cpu,
    dish: Dish,
    image: Vec<(u32, Vec<u8>)>,
    entry: u32,
    names: BTreeMap<u32, String>,
    called: BTreeMap<String, u32>,
    boots: u32,
}

impl Rig {
    fn boot(&mut self) {
        self.boots += 1;
        self.chip.power_up();
        for (a, bytes) in &self.image {
            if a >> 24 == 0x42 || a >> 24 == 0x3C { continue; }
            if let Some(m) = self.chip.slice(*a, bytes.len()) { m.copy_from_slice(bytes); }
        }
        let cycles = self.cpu.cycles + 300_000 * US; // the boot loader's share
        self.cpu = Cpu { pc: self.entry, cycles, ..Cpu::default() };
        self.cpu.x[2] = 0x3FCD_F000;
        self.chip.now = cycles;
        self.chip.fed = cycles;
    }
    fn name(&self, a: u32) -> String {
        self.names.range(..=a).next_back().map_or(format!("{a:08x}"), |(b, n)| format!("{n}+{:x}", a - b))
    }
    /// Routines in the chip's own ROM, done here.
    fn rom(&mut self) {
        let a = self.cpu.pc;
        let name = self.names.get(&a).cloned().unwrap_or(format!("rom {a:08x}"));
        let [a0, a1, a2] = [self.cpu.x[10], self.cpu.x[11], self.cpu.x[12]];
        let mut out = 0;
        match name.as_str() {
            "ets_delay_us" | "esp_rom_delay_us" => self.cpu.cycles += u64::from(a0) * US,
            "memcpy" | "memmove" => {
                let b = self.chip.slice(a1, a2 as usize).map(|s| s.to_vec());
                if let (Some(b), Some(d)) = (b, self.chip.slice(a0, a2 as usize)) { d.copy_from_slice(&b); }
                out = a0;
            }
            "memcmp" | "bcmp" => {
                let a = self.chip.slice(a0, a2 as usize).map(|s| s.to_vec());
                let b = self.chip.slice(a1, a2 as usize).map(|s| s.to_vec());
                out = match a.cmp(&b) { std::cmp::Ordering::Less => u32::MAX, std::cmp::Ordering::Equal => 0, std::cmp::Ordering::Greater => 1 };
            }
            "memset" => { if let Some(d) = self.chip.slice(a0, a2 as usize) { d.fill(a1 as u8); } out = a0; }
            "esp_rom_spiflash_read" => {
                let b = self.chip.flash[a0 as usize..(a0 + a2) as usize].to_vec();
                if let Some(d) = self.chip.slice(a1, a2 as usize) { d.copy_from_slice(&b); }
                self.cpu.cycles += u64::from(a2) * 4;
            }
            "esp_rom_spiflash_write" => {
                let b = self.chip.slice(a1, a2 as usize).map(|s| s.to_vec()).unwrap_or_default();
                for (k, v) in b.into_iter().enumerate() { self.chip.flash[a0 as usize + k] &= v; }
                self.cpu.cycles += 2_000 * US;
            }
            "esp_rom_spiflash_erase_sector" => {
                self.chip.flash[a0 as usize * 4096..(a0 as usize + 1) * 4096].fill(0xFF);
                self.cpu.cycles += 45_000 * US;
            }
            "rtc_get_reset_reason" | "esp_rom_get_reset_reason" => out = 1,
            "software_reset" | "software_reset_cpu" | "esp_rom_software_reset_system" => { println!("  [program asked for a reset]"); return self.boot(); }
            "ets_update_cpu_frequency" | "ets_update_cpu_frequency_rom" => {}
            "rom_i2c_writeReg" | "esp_rom_regi2c_write" => { self.chip.analog.insert((a0, a2), self.cpu.x[13]); }
            "rom_i2c_readReg" | "esp_rom_regi2c_read" => out = self.chip.analog.get(&(a0, a2)).copied().unwrap_or(0),
            "esp_rom_regi2c_write_mask" | "rom_i2c_writeReg_Mask" => {
                let (hi, lo, v) = (self.cpu.x[13], self.cpu.x[14], self.cpu.x[15]);
                let m = ((1u32 << (hi - lo + 1)) - 1) << lo;
                let old = self.chip.analog.get(&(a0, a2)).copied().unwrap_or(0);
                self.chip.analog.insert((a0, a2), old & !m | v << lo & m);
            }
            "esp_rom_spiflash_unlock" => {}
            n => match self.arithmetic(n) {
                Some((lo, hi)) => { out = lo; if let Some(h) = hi { self.cpu.x[11] = h; } self.cpu.cycles += 40; }
                None => if !self.called.contains_key(n) { println!("  [ROM routine {n} isn't pretended, returning 0]"); },
            },
        }
        *self.called.entry(name).or_insert(0) += 1;
        self.cpu.x[10] = out;
        self.cpu.pc = self.cpu.x[1];
    }
    /// Sums the compiler leaves to the ROM: 64-bit division, and floating point in general.
    fn arithmetic(&self, name: &str) -> Option<(u32, Option<u32>)> {
        let x = &self.cpu.x;
        let (a, b) = (u64::from(x[10]) | u64::from(x[11]) << 32, u64::from(x[12]) | u64::from(x[13]) << 32);
        let (fa, fb) = (f32::from_bits(x[10]), f32::from_bits(x[11]));
        let (da, db) = (f64::from_bits(a), f64::from_bits(b));
        let wide = |v: u64| Some((v as u32, Some((v >> 32) as u32)));
        let f = |v: f32| Some((v.to_bits(), None));
        let d = |v: f64| { let v = v.to_bits(); Some((v as u32, Some((v >> 32) as u32))) };
        let n = |v: i32| Some((v as u32, None));
        // The compiler's comparison routines answer less, equal or more than nought.
        let order = |o: Option<std::cmp::Ordering>, odd: i32| n(o.map_or(odd, |o| o as i32));
        match name {
            "__udivdi3" => wide(a.checked_div(b).unwrap_or(u64::MAX)),
            "__umoddi3" => wide(a.checked_rem(b).unwrap_or(a)),
            "__divdi3" => wide((a as i64).checked_div(b as i64).unwrap_or(-1) as u64),
            "__moddi3" => wide((a as i64).checked_rem(b as i64).unwrap_or(0) as u64),
            "__muldi3" => wide(a.wrapping_mul(b)),
            "__ashldi3" => wide(a.checked_shl(x[12]).unwrap_or(0)),
            "__lshrdi3" => wide(a.checked_shr(x[12]).unwrap_or(0)),
            "__ashrdi3" => wide((a as i64 >> x[12].min(63)) as u64),
            "__addsf3" => f(fa + fb), "__subsf3" => f(fa - fb), "__mulsf3" => f(fa * fb), "__divsf3" => f(fa / fb), "__negsf2" => f(-fa),
            "__adddf3" => d(da + db), "__subdf3" => d(da - db), "__muldf3" => d(da * db), "__divdf3" => d(da / db),
            "__eqsf2" | "__nesf2" | "__ltsf2" | "__lesf2" => order(fa.partial_cmp(&fb), 1),
            "__gtsf2" | "__gesf2" => order(fa.partial_cmp(&fb), -1),
            "__unordsf2" => n((fa.is_nan() || fb.is_nan()) as i32),
            "__eqdf2" | "__nedf2" | "__ltdf2" | "__ledf2" => order(da.partial_cmp(&db), 1),
            "__gtdf2" | "__gedf2" => order(da.partial_cmp(&db), -1),
            "__unorddf2" => n((da.is_nan() || db.is_nan()) as i32),
            "__fixsfsi" => n(fa as i32), "__fixunssfsi" => Some((fa as u32, None)), "__fixdfsi" => n(da as i32), "__fixunsdfsi" => Some((da as u32, None)),
            "__fixunssfdi" => wide(fa as u64), "__fixsfdi" => wide(fa as i64 as u64), "__fixdfdi" => wide(da as i64 as u64), "__fixunsdfdi" => wide(da as u64),
            "__floatsisf" => f(x[10] as i32 as f32), "__floatunsisf" => f(x[10] as f32), "__floatsidf" => d(f64::from(x[10] as i32)), "__floatunsidf" => d(f64::from(x[10])),
            "__floatundisf" => f(a as f32), "__floatdisf" => f(a as i64 as f32), "__floatundidf" => d(a as f64), "__floatdidf" => d(a as i64 as f64),
            "__extendsfdf2" => d(f64::from(fa)), "__truncdfsf2" => f(da as f32),
            "__clzsi2" => n(x[10].leading_zeros() as i32), "__ctzsi2" => n(x[10].trailing_zeros() as i32),
            _ => None,
        }
    }
}

fn colour(frame: &[u32]) -> String {
    let bits: Vec<bool> = frame.iter().map(|v| v & 0x7FFF > 45).collect();
    let mut s = String::new();
    for px in bits.chunks(24) {
        let v = px.iter().fold(0u32, |v, &b| v << 1 | u32::from(b));
        let (g, r, b) = (v >> 16 & 255, v >> 8 & 255, v & 255);
        s.push(match (r, g, b) {
            (0, 0, 0) => '.',
            _ if g == 0 && b == 0 => 'R',
            _ if b > r => 'B',
            _ if g > 0 && b * 3 > r * 2 => 'W',
            _ if g * 2 > r => 'Y',
            _ => 'O',
        });
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| args.iter().find_map(|a| a.strip_prefix(&format!("{k}=")).map(str::to_string));
    let num = |k: &str, d: f64| opt(k).and_then(|v| v.parse().ok()).unwrap_or(d);
    let quiet = args.iter().any(|a| a == "quiet");
    let file = std::fs::read(&args[0]).expect("program file");
    let elf = object::File::parse(&*file).expect("an ELF program");
    let mut names = BTreeMap::new();
    for s in elf.symbols() {
        if let Ok(n) = s.name() { if !n.is_empty() && !n.starts_with('$') && !n.starts_with(".L") { names.entry(s.address() as u32).or_insert(n.to_string()); } }
    }
    let image: Vec<(u32, Vec<u8>)> = elf.segments().filter_map(|s| s.data().ok().filter(|d| !d.is_empty()).map(|d| (s.address() as u32, d.to_vec()))).collect();
    let (mut code, mut data) = (vec![0; 0x40_0000], vec![0; 0x40_0000]);
    for (a, b) in &image {
        let (m, o) = match a >> 24 { 0x42 => (&mut code, a - 0x4200_0000), 0x3C => (&mut data, a - 0x3C00_0000), _ => continue };
        m[o as usize..o as usize + b.len()].copy_from_slice(b);
    }
    let mut dish = Dish::new(num("room", 21.0));
    dish.dial = num("dial", 0.5);
    dish.supply_v = num("supply", 9.0);
    dish.volts = dish.supply_v;
    dish.liner_sensor = num("liner", 0.0) as usize;
    dish.broken.wired_backwards = args.iter().any(|a| a == "backwards");
    if let Some(c) = opt("butter") { dish.butter = Some(Butter::at(c.parse().unwrap())); }
    let mut events: Vec<(u64, String)> = args.iter().filter_map(|a| a.split_once(':').and_then(|(t, e)| Some((t.parse().ok()?, e.to_string())))).collect();
    events.sort();

    // The program sorts serial numbers, so the lower one comes first on the bus.
    let mut rig = Rig { chip: Chip::new(code, data, [0x10, 0xA7]), cpu: Cpu::default(), dish, image, entry: elf.entry() as u32, names, called: BTreeMap::new(), boots: 0 };
    if let Some(f) = opt("flash") { if let Ok(b) = std::fs::read(&f) { rig.chip.flash[..b.len()].copy_from_slice(&b); } }
    rig.boot();
    let end = (num("secs", 600.0) * SECOND as f64) as u64;
    let start = rig.cpu.cycles;
    let (mut next_ms, mut next_s, mut tacho_at) = (rig.cpu.cycles, rig.cpu.cycles + SECOND, 0u64);
    let (mut sum, mut n, mut duty_seen) = (0.0, 0u32, (0.0, 0.0));
    let mut lamp_at = -100.0;
    let (mut line, mut lamp, mut dogs, mut frames, mut bad_frames) = (String::new(), String::new(), 0, 0u64, 0u64);
    let mut secs = 0u64;
    let (mut idle, mut worst_gap, mut last_conv, mut seen_conv) = (0u64, 0u64, start, 0u64);
    while rig.cpu.cycles - start < end {
        rig.chip.now = rig.cpu.cycles;
        if rig.chip.irq && rig.cpu.interrupts_on() { if let Some(l) = rig.chip.line() { rig.cpu.interrupt(l); } }
        if (0x4000_0000..0x4006_0000).contains(&rig.cpu.pc) { rig.rom(); }
        rig.cpu.step(&mut rig.chip);
        if rig.chip.skip > 0 { rig.cpu.cycles += rig.chip.skip; idle += rig.chip.skip; rig.chip.skip = 0; }
        if let Some(why) = rig.cpu.stuck.take() { println!("STUCK at {}: {why}", rig.name(rig.cpu.pc)); break; }
        if rig.chip.conversions != seen_conv { seen_conv = rig.chip.conversions; worst_gap = worst_gap.max(rig.cpu.cycles - last_conv); last_conv = rig.cpu.cycles; }

        let now = rig.cpu.cycles;
        if now < next_ms { continue; }
        next_ms += 100 * US;
        let t = (now - start) as f64 / SECOND as f64;
        rig.chip.catch_up();
        for b in std::mem::take(&mut rig.chip.said) {
            if b == b'\n' { if !quiet || !line.starts_with(|c: char| c.is_ascii_digit()) { println!("{t:8.2} | {}", line.trim_end()); } line.clear(); } else { line.push(b as char); }
        }
        // What the bridge and fans are being told, and what comes of it.
        let on = rig.chip.pin_out(7);
        let (duty, hz) = rig.chip.pwm(0, 5).unwrap_or((0.0, 0.0));
        let (fan_low, fan_hz) = rig.chip.pwm(1, 21).unwrap_or((0.0, 0.0));
        duty_seen = (hz, fan_hz);
        let fan = 1.0 - fan_low;
        let i = rig.dish.current(on, duty, !rig.chip.pin_out(6));
        sum += i;
        n += 1;
        rig.chip.mv = [3300.0 * rig.dish.dial * 100.0 / 133.0, rig.dish.volts * 1000.0 / 11.0, 0.0, 0.0, i.abs() * 2000.0];
        let rpm = rig.dish.fan_rpm();
        if rpm > 100.0 && now >= tacho_at {
            tacho_at = now + (15.0 * SECOND as f64 / rpm) as u64; // half of one of two pulses a turn
            let up = !rig.chip.tacho;
            rig.chip.tacho_edge(up);
        }
        for f in std::mem::take(&mut rig.chip.frames) {
            frames += 1;
            let ok = f.len() == 192 && f.iter().all(|v| { let (a, b) = (v & 0x7FFF, v >> 16 & 0x7FFF); v >> 15 & 1 == 1 && v >> 31 == 0 && (95..=106).contains(&(a + b)) && (a < 38 || (55..=70).contains(&a)) });
            if !ok { bad_frames += 1; }
            let c = colour(&f);
            // Say so when the picture changes for good, not at every flicker.
            let kind: String = { let mut k: Vec<char> = c.chars().filter(|c| *c != '.').collect(); k.sort(); k.dedup(); k.into_iter().collect::<String>() + &if c.contains('R') { c.matches('R').count().to_string() } else { String::new() } };
            if kind != lamp && !kind.is_empty() && (t - lamp_at > 9.0 || kind.contains('R')) { println!("{t:8.2} * lights {c}"); lamp = kind; lamp_at = t; }
        }
        if now - rig.chip.fed > 4 * SECOND + SECOND / 20 && rig.chip.reg(0x6001_F048) >> 31 == 1 {
            println!("{t:8.2} ! watchdog, at {}", rig.name(rig.cpu.pc));
            dogs += 1;
            if dogs > 3 { break; }
            rig.boot();
        }
        while let Some((when, what)) = events.first().cloned() {
            if t < when as f64 { break; }
            events.remove(0);
            println!("{t:8.2} > {what}");
            let val = |p: &str| what.strip_prefix(p).and_then(|v| v.parse::<f64>().ok());
            match what.as_str() {
                "fan" => rig.dish.broken.fan_a_seized = true,
                "sensor0" => rig.chip.bus.probes[0].here = false,
                "sensor1" => rig.chip.bus.probes[1].here = false,
                "unplug" => rig.dish.broken.module_unplugged = true,
                "stuck" => rig.dish.broken.driver_stuck = true,
                "fault" => rig.chip.driver_fault = true,
                "replug" => { rig.dish.broken = Default::default(); rig.boot(); }
                k if k.starts_with("key-") => rig.chip.keys.extend(k[4..].bytes()),
                _ => {
                    if let Some(v) = val("volts") { rig.dish.supply_v = v; rig.dish.volts = v }
                    if let Some(v) = val("room") { rig.dish.room = v }
                    if let Some(v) = val("dial") { rig.dish.dial = v }
                    if let Some(v) = val("butter") { rig.dish.butter = Some(Butter::at(v)) }
                }
            }
        }
        if now >= next_s {
            next_s += SECOND;
            secs += 1;
            rig.dish.heat(sum / f64::from(n.max(1)), fan);
            (sum, n) = (0.0, 0);
            rig.chip.bus.feels = [rig.dish.feels(0), rig.dish.feels(1)];
        }
    }
    let d = &rig.dish;
    let b = &rig.chip.bus;
    println!("---\n{secs} s run, {} boot(s), {dogs} watchdog resets", rig.boots);
    println!("Peltier PWM {:.0} Hz, fan PWM {:.0} Hz, supply switch {}", duty_seen.0, duty_seen.1, if rig.chip.pin_out(7) { "closed" } else { "open" });
    println!("sensor bus: {} resets, {} reads, bits read {:.1} us into the slot at the latest, {} slots out of limits {:?}", b.resets, b.reads, b.latest_look, b.bad.len(), b.bad.iter().take(3).collect::<Vec<_>>());
    println!("lights: {frames} frames, {bad_frames} spoilt, showing {lamp}");
    println!("processor idle {:.0} % of the time, longest gap between current readings {:.1} ms", 100.0 * idle as f64 / (rig.cpu.cycles - start) as f64, worst_gap as f64 / US as f64 / 1000.0);
    println!("liner {:.2}, heatsink {:.2}, room {:.1}, module {:.2} A{}", d.liner, d.sink, d.room, d.amps, d.butter.as_ref().map_or(String::new(), |b| format!(", butter {:.1} to {:.1}", b.min(), b.max())));
    println!("ROM routines used: {:?}", rig.called);
    if args.iter().any(|a| a == "debug") {
        let c = &rig.chip;
        println!("pin20 {:08x} status {:08x} map {} enable {:08x} thresh {} mstatus {:x} mtvec {:x} tacho {} rpm {:.0} fan pwm {:?} out sel 21 {:x}", c.reg(0x6000_40C4), c.reg(0x6000_4044), c.reg(0x600C_2040), c.reg(0x600C_2104), c.reg(0x600C_2194), rig.cpu.mstatus, rig.cpu.mtvec, c.tacho, rig.dish.fan_rpm(), c.pwm(1, 21), c.reg(0x6000_4554 + 84));
        for n in 0..32 { let p = c.reg(0x600C_2114 + 4 * n); if p != 0 { print!("pri{n}={p} "); } }
        println!();
    }
    if !rig.chip.strange.is_empty() { println!("strange: {:?}", rig.chip.strange); }
    if let Some(f) = opt("flash") { let _ = std::fs::write(f, &rig.chip.flash); }
}
