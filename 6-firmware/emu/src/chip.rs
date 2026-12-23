//! Memory, and just enough of each peripheral for the program to believe in it. What the pins do is
//! passed on to the dish; what the dish does comes back as voltages, fan pulses and sensor bits.
use crate::cpu::Bus;
use butter_core::onewire::crc8;
use std::collections::HashMap;

/// Processor cycles in a microsecond at 80 MHz.
pub const US: u64 = 80;
const IO: u32 = 0x6000_0000;

/// One DS18B20, bit by bit.
pub struct Probe {
    rom: [u8; 8],
    /// Finished measurement, sixteenths of a degree. 85 C until the first one.
    raw: i16,
    converting: Option<u64>,
    pub here: bool,
    state: St,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum St {
    Idle,
    /// Bits so far, and how many.
    Command(u8, u8),
    /// Bit of the serial number, and which of the three slots.
    Search(u8, u8),
    Match(u8),
    Function(u8, u8),
    Pad(u8),
}

pub struct OneWire {
    pub probes: Vec<Probe>,
    pub feels: [f64; 2],
    master_low: bool,
    fell: u64,
    rose: u64,
    presence: bool,
    /// Someone holds this slot low.
    pull: bool,
    /// Latest look the program took at a bit, us from the start of its slot.
    pub latest_look: f64,
    pub resets: u64,
    pub reads: u64,
    /// Slots that broke the data sheet's timing.
    pub bad: Vec<String>,
}

impl OneWire {
    fn new(serials: [u8; 2]) -> Self {
        let probes = serials.map(|s| {
            let mut rom = [0x28, s, 0x11, 0x22, 0x33, 0x44, 0x01, 0];
            rom[7] = crc8(&rom[..7]);
            Probe { rom, raw: 0x0550, converting: None, here: true, state: St::Idle }
        });
        Self { probes: probes.into(), feels: [20.0; 2], master_low: false, fell: 0, rose: 0, presence: false, pull: false, latest_look: 0.0, resets: 0, reads: 0, bad: vec![] }
    }
    fn pad(p: &Probe) -> [u8; 9] {
        let t = p.raw.to_le_bytes();
        let mut b = [t[0], t[1], 0x4B, 0x46, 0x7F, 0xFF, 0x0C, 0x10, 0];
        b[8] = crc8(&b[..8]);
        b
    }
    /// The bit this probe wants to send in the current slot, if it's sending.
    fn sends(p: &Probe) -> Option<bool> {
        let bit = |b: &[u8], n: u8| b[usize::from(n / 8)] >> (n % 8) & 1 == 1;
        match p.state {
            St::Search(n, 0) => Some(bit(&p.rom, n)),
            St::Search(n, 1) => Some(!bit(&p.rom, n)),
            St::Pad(n) => Some(bit(&Self::pad(p), n)),
            _ => None,
        }
    }
    pub fn level(&self, now: u64) -> bool {
        if self.master_low { return false; }
        if self.presence && now > self.rose + 30 * US && now < self.rose + 150 * US { return false; }
        // The data sheet only promises a nought for 15 us from the start of the slot. Most hold it for 30.
        !(self.pull && now < self.fell + 30 * US)
    }
    fn looked(&mut self, now: u64) {
        let after = (now - self.fell) as f64 / US as f64;
        if after < 40.0 { self.latest_look = self.latest_look.max(after); }
    }
    fn drive(&mut self, low: bool, now: u64) {
        if low == self.master_low { return; }
        self.master_low = low;
        if low {
            self.presence = false;
            self.fell = now;
            self.pull = self.probes.iter().any(|p| p.here && Self::sends(p) == Some(false));
            return;
        }
        let held = (now - self.fell) / US;
        self.rose = now;

        if held >= 480 {
            self.resets += 1;
            self.presence = self.probes.iter().any(|p| p.here);
            for p in &mut self.probes { p.state = St::Command(0, 0); }
            return;
        }
        if held > 120 { self.bad.push(format!("low for {held} us")); }
        let wrote = held < 15;
        for (n, p) in self.probes.iter_mut().enumerate() {
            if let Some(t) = p.converting {
                if now > t { p.raw = (self.feels[n] * 16.0).floor() as i16; p.converting = None; }
            }
            let sent = Self::sends(p);
            if sent.is_none() && p.state != St::Idle && p.here && (15..=59).contains(&held) { self.bad.push(format!("unclear write, low for {held} us")); }
            p.state = match p.state {
                St::Idle => St::Idle,
                St::Command(v, n) => {
                    let v = v | u8::from(wrote) << n;
                    match (n, v) {
                        (0..=6, _) => St::Command(v, n + 1),
                        (_, 0xF0) => St::Search(0, 0),
                        (_, 0x55) => St::Match(0),
                        (_, 0xCC) => St::Function(0, 0),
                        _ => St::Idle,
                    }
                }
                St::Search(n, 2) => {
                    let mine = p.rom[usize::from(n / 8)] >> (n % 8) & 1 == 1;
                    if mine != wrote || n == 63 { St::Idle } else { St::Search(n + 1, 0) }
                }
                St::Search(n, k) => St::Search(n, k + 1),
                St::Match(n) => {
                    let mine = p.rom[usize::from(n / 8)] >> (n % 8) & 1 == 1;
                    if mine != wrote { St::Idle } else if n == 63 { St::Function(0, 0) } else { St::Match(n + 1) }
                }
                St::Function(v, n) => {
                    let v = v | u8::from(wrote) << n;
                    match (n, v) {
                        (0..=6, _) => St::Function(v, n + 1),
                        (_, 0x44) => { p.converting = Some(now + 700_000 * US); St::Idle }
                        (_, 0xBE) => { self.reads += 1; St::Pad(0) }
                        _ => St::Idle,
                    }
                }
                St::Pad(n) => if n == 71 { St::Idle } else { St::Pad(n + 1) },
            };
        }
    }
}

pub struct Chip {
    ram: Vec<u8>,
    cache: Vec<u8>,
    rtc: Vec<u8>,
    pub code: Vec<u8>,
    pub data: Vec<u8>,
    regs: Vec<u32>,
    pub flash: Vec<u8>,
    pub now: u64,
    /// Cycles to jump over, when the program is only waiting.
    pub skip: u64,
    streak: (u32, u64, u64),
    others: u64,
    systimer: u64,
    slow_i2c: HashMap<u32, u32>,
    /// The analogue corner's own registers, by block and number.
    pub analog: HashMap<(u32, u32), u32>,

    pub bus: OneWire,
    /// Millivolts on each analogue channel.
    pub mv: [f64; 5],
    adc: Option<(u64, u32)>,
    pub conversions: u64,
    pub driver_fault: bool,
    pub tacho: bool,
    pub said: Vec<u8>,
    pub keys: Vec<u8>,

    rmt: Option<(u64, usize, Vec<u32>)>,
    pub frames: Vec<Vec<u32>>,
    pub fed: u64,
    pub irq: bool,
    pub strange: Vec<String>,
}

/// What the converter reads for a voltage, bent the way Espressif's correction says a real one is.
/// It runs out of numbers at about 2.65 V.
fn reading(mv: f64) -> u32 {
    let bend = |x: f64| -1.491_226_277_285 + x * (-0.022_854_997_556_41 + x * (0.000_035_639_193_571_7 + x * (-0.000_000_017_996_458_2 + x * 0.000_000_000_004_204_6)));
    let mut line = mv;
    for _ in 0..20 { line = mv + bend(line); }
    ((line * 2100.0 / 1370.0 + 0.5).max(0.0) as u32).min(4095)
}

fn at(a: u32) -> usize { ((a - IO) / 4) as usize }
/// Efuse fields count bits from the start of their block.
const EFUSE_BLOCK2: u32 = 0x6000_885C;

impl Chip {
    pub fn new(code: Vec<u8>, data: Vec<u8>, serials: [u8; 2]) -> Self {
        let mut c = Self {
            ram: vec![0; 0x60000], cache: vec![0; 0x4000], rtc: vec![0; 0x2000], code, data, regs: vec![0; 0xE0000 / 4], flash: vec![0xFF; 4 << 20], now: 0, skip: 0,
            streak: (0, 0, 0), others: 0, systimer: 0, slow_i2c: HashMap::new(), analog: HashMap::new(), bus: OneWire::new(serials), mv: [0.0; 5], adc: None, conversions: 0, driver_fault: false, tacho: true,
            said: vec![], keys: vec![], rmt: None, frames: vec![], fed: 0, irq: false, strange: vec![],
        };
        c.power_up();
        c
    }
    /// Registers and memory as they are after a reset. Flash and the outside world carry on.
    pub fn power_up(&mut self) {
        self.regs.fill(0);
        self.ram.fill(0xA5);
        for (a, v) in [(0x6000_8038, 1), (0x6000_2058, 0x0016_4020), (0x6000_4038, 0b1111)] { self.regs[at(a)] = v; }
        // A chip with its converter measured at the factory: 1370 mV reads 2100.
        for (bit, len, v) in [(128u32, 2u32, 1u32), (178, 10, 400), (218, 10, 100)] {
            for k in 0..len {
                let b = bit + k;
                self.regs[at(EFUSE_BLOCK2) + (b / 32) as usize] |= (v >> k & 1) << (b % 32);
            }
        }
        (self.adc, self.rmt, self.irq, self.fed) = (None, None, false, self.now);
        self.keys.clear();
    }
    pub fn reg(&self, a: u32) -> u32 { self.regs[at(a)] }
    pub fn pin_out(&self, n: u32) -> bool { self.reg(0x6000_4004) >> n & 1 == 1 && self.reg(0x6000_4020) >> n & 1 == 1 }

    /// Duty, 0 to 1, and frequency of a PWM channel, or `None` if it isn't reaching that pin.
    pub fn pwm(&self, channel: u32, pin: u32) -> Option<(f64, f64)> {
        let base = 0x6001_9000 + 0x14 * channel;
        if self.reg(0x6000_4554 + 4 * pin) & 0xFF != 45 + channel || self.reg(base) >> 2 & 1 == 0 { return None; }
        let t = self.reg(0x6001_90A0 + 8 * (self.reg(base) & 3));
        let (bits, div) = (t & 15, f64::from(t >> 4 & 0x3_FFFF) / 256.0);
        if bits == 0 || div < 1.0 { return None; }
        let steps = f64::from(1u32 << bits);
        Some(((f64::from(self.reg(base + 8)) / 16.0 / steps).min(1.0), 80e6 / div / steps))
    }

    /// Lets time catch up: light pulses go out, conversions finish.
    pub fn catch_up(&mut self) {
        if let Some((start, sent, seen)) = &mut self.rmt {
            let limit = (self.regs[at(0x6001_6058)] & 0x1FF).max(1) as usize;
            while *start <= self.now {
                let v = self.regs[at(0x6001_6400) + *sent % 48];
                let (a, b) = (v & 0x7FFF, v >> 16 & 0x7FFF);
                if a == 0 || b == 0 {
                    self.regs[at(0x6001_6038)] |= 1;
                    self.frames.push(std::mem::take(seen));
                    self.rmt = None;
                    break;
                }
                seen.push(v);
                *sent += 1;
                if *sent % limit == 0 { self.regs[at(0x6001_6038)] |= 1 << 8; }
                *start += u64::from(a + b); // both run at 80 MHz
                if seen.len() > 400 { self.strange.push("lights never ended".into()); self.rmt = None; break; }
            }
        }
    }
    pub fn tacho_edge(&mut self, high: bool) {
        self.tacho = high;
        let c = self.reg(0x6000_4074 + 80);
        let kind = c >> 7 & 7;
        if (!high && kind == 2) || (high && kind == 1) || kind == 3 { self.regs[at(0x6000_4044)] |= 1 << 20; }
        self.look_for_interrupts();
    }
    fn look_for_interrupts(&mut self) {
        let status = self.reg(0x6000_4044);
        self.irq = (0..22).any(|n| status >> n & 1 == 1 && self.reg(0x6000_4074 + 4 * n) >> 13 & 1 == 1);
    }
    /// The processor line to interrupt, if the pins want attention and are allowed it.
    pub fn line(&self) -> Option<u32> {
        let m = 0x600C_2000;
        let n = self.reg(m + 4 * 16) & 31;
        (self.irq && n != 0 && self.reg(m + 0x104) >> n & 1 == 1 && self.reg(m + 0x114 + 4 * n) & 15 >= self.reg(m + 0x194) & 15).then_some(n)
    }

    fn io_load(&mut self, a: u32) -> u32 {
        if a & !0xFFF != 0x6002_3000 { self.others += 1; }
        match a {
            0x6002_3004 | 0x6002_3008 => 1 << 29,
            0x6002_3040 | 0x6002_3048 => (self.systimer >> 32) as u32 & 0xF_FFFF,
            0x6002_3044 | 0x6002_304C => self.systimer as u32,
            0x6001_F068 => self.reg(a) | 1 << 15,
            0x6001_F06C => ((f64::from(self.reg(0x6001_F068) >> 16 & 0x7FFF) * 40e6 / 136e3) as u32) << 7 | 1,
            0x6000_8010 => (self.now as f64 * 136e3 / 80e6) as u32,
            0x6000_8014 => 0,
            0x6000_803C => 1 << 30 | self.reg(a),
            0x6000_E000..=0x6000_E03C => {
                let v = self.reg(a) & !(1 << 25);
                if v >> 24 & 1 == 0 { v & !0x00FF_0000 | self.slow_i2c.get(&(v & 0xFFFF)).copied().unwrap_or(0) << 16 } else { v }
            }
            0x6004_002C => self.adc.map_or(self.reg(a), |x| x.1),
            0x6004_0044 => self.reg(a) | self.adc.filter(|x| self.now >= x.0).map_or(0, |_| 1 << 31),
            0x6004_3000 => if self.keys.is_empty() { 0 } else { u32::from(self.keys.remove(0)) },
            0x6004_3004 => 0b10 | u32::from(!self.keys.is_empty()) << 2,
            0x6000_403C => {
                self.bus.looked(self.now);
                let out = self.reg(0x6000_4004) & self.reg(0x6000_4020) & !(1 << 3 | 1 << 8 | 1 << 9 | 1 << 20);
                out | u32::from(self.bus.level(self.now)) << 3 | u32::from(!self.driver_fault) << 8 | 1 << 9 | u32::from(self.tacho) << 20
            }
            0x6000_405C => self.reg(0x6000_4044),
            // Which peripherals are asking, and on which processor lines.
            0x600C_20F8 => u32::from(self.irq) << 16,
            0x600C_2110 => self.line().map_or(0, |n| 1 << n),
            0x6001_6038..=0x6001_603C => { self.catch_up(); self.reg(0x6001_6038) & if a & 4 == 4 { self.reg(0x6001_6040) } else { !0 } }
            0x6000_2000 => 0,
            0x600C_4000..=0x600C_4FFF => self.reg(a) | if matches!(a & 0xFFF, 0x28 | 0x2C | 0x4C | 0x50 | 0xE4) { 2 } else { 0 },
            _ => self.reg(a),
        }
    }
    fn io_store(&mut self, a: u32, v: u32) {
        if a & !0xFFF != 0x6002_3000 { self.others += 1; }
        let old = self.reg(a);
        self.regs[at(a)] = v;
        match a {
            0x6002_3004 | 0x6002_3008 => {
                // Reading the clock over and over with nothing in between is waiting, so hurry it along.
                let (n, seen, since) = self.streak;
                self.streak = if seen == self.others { (n + 1, seen, since) } else { (0, self.others, self.now) };
                if self.streak.0 > 3 { self.skip = ((self.now - self.streak.2) / 4).min(20 * US); }
                self.systimer = (self.now + self.skip) / 5;
            }
            0x6001_F060 => self.fed = self.now,
            0x6000_E000..=0x6000_E03C if v >> 24 & 1 == 1 => { self.slow_i2c.insert(v & 0xFFFF, v >> 16 & 0xFF); }
            0x6004_0020 => {
                if v >> 29 & 1 == 1 && old >> 29 & 1 == 0 {
                    let ch = (v >> 25 & 15) as usize;
                    let mv = self.mv.get(ch).copied().unwrap_or(0.0);
                    self.adc = Some((self.now + 12 * US, reading(mv)));
                    self.conversions += 1;
                } else if v >> 29 & 1 == 0 { self.adc = None; }
            }
            0x6004_004C if v >> 31 == 1 => self.adc = None,
            0x6004_3000 => self.said.push(v as u8),
            0x6000_4008 => { self.regs[at(0x6000_4004)] |= v; self.wire(); }
            0x6000_400C => { self.regs[at(0x6000_4004)] &= !v; self.wire(); }
            0x6000_4024 => { self.regs[at(0x6000_4020)] |= v; self.wire(); }
            0x6000_4028 => { self.regs[at(0x6000_4020)] &= !v; self.wire(); }
            0x6000_4004 | 0x6000_4020 => self.wire(),
            0x6000_4048 => { self.regs[at(0x6000_4044)] |= v; self.look_for_interrupts(); }
            0x6000_404C => { self.regs[at(0x6000_4044)] &= !v; self.look_for_interrupts(); }
            0x6000_4074..=0x6000_40CC => self.look_for_interrupts(),
            0x6001_6010 => {
                if v & 1 == 1 {
                    if self.rmt.is_some() { self.strange.push("lights started twice".into()); }
                    self.rmt = Some((self.now, 0, vec![]));
                }
                self.regs[at(a)] = v & !(1 | 1 << 24);
            }
            0x6001_6044 => { self.catch_up(); self.regs[at(0x6001_6038)] &= !v; }
            _ => {}
        }
    }
    fn wire(&mut self) {
        let low = self.reg(0x6000_4020) >> 3 & 1 == 1 && self.reg(0x6000_4004) >> 3 & 1 == 0;
        self.bus.drive(low, self.now);
    }
    pub fn slice(&mut self, a: u32, len: usize) -> Option<&mut [u8]> {
        let (m, o) = match a {
            0x3FC8_0000..=0x3FCD_FFFF => (&mut self.ram, a - 0x3FC8_0000),
            0x4038_0000..=0x403D_FFFF => (&mut self.ram, a - 0x4038_0000),
            0x4037_C000..=0x4037_FFFF => (&mut self.cache, a - 0x4037_C000),
            0x4200_0000..=0x427F_FFFF => (&mut self.code, a - 0x4200_0000),
            0x3C00_0000..=0x3C7F_FFFF => (&mut self.data, a - 0x3C00_0000),
            0x5000_0000..=0x5000_1FFF => (&mut self.rtc, a - 0x5000_0000),
            _ => return None,
        };
        m.get_mut(o as usize..o as usize + len)
    }
}

impl Bus for Chip {
    #[inline]
    fn fetch(&mut self, a: u32) -> u32 {
        let (m, o) = if a >> 24 == 0x42 { (&self.code, a - 0x4200_0000) } else if a >> 20 == 0x403 && a >= 0x4038_0000 { (&self.ram, a - 0x4038_0000) } else { return 0; };
        let o = o as usize;
        if o + 1 < m.len() { u32::from(m[o]) | u32::from(m[o + 1]) << 8 } else { 0 }
    }
    fn load(&mut self, a: u32, n: u32) -> u32 {
        if a >> 20 == 0x3FC {
            let o = (a - 0x3FC8_0000) as usize;
            if let Some(b) = self.ram.get(o..o + n as usize) { return b.iter().rev().fold(0, |v, &x| v << 8 | u32::from(x)); }
        }
        if (0x6000_0000..0x600E_0000).contains(&a) {
            let v = self.io_load(a & !3);
            return if n == 4 { v } else { v >> (8 * (a & 3)) & ((1 << (8 * n)) - 1) };
        }
        match self.slice(a, n as usize) {
            Some(b) => b.iter().rev().fold(0, |v, &x| v << 8 | u32::from(x)),
            None => { if self.strange.len() < 20 { self.strange.push(format!("read of {a:08x}")); } 0 }
        }
    }
    fn store(&mut self, a: u32, n: u32, v: u32) {
        if (0x6000_0000..0x600E_0000).contains(&a) {
            let w = a & !3;
            let v = if n == 4 { v } else { let m = ((1u32 << (8 * n)) - 1) << (8 * (a & 3)); self.reg(w) & !m | v << (8 * (a & 3)) & m };
            return self.io_store(w, v);
        }
        if a >> 24 == 0x42 || a >> 24 == 0x3C { self.strange.push(format!("write into flash at {a:08x}")); return; }
        match self.slice(a, n as usize) {
            Some(b) => b.copy_from_slice(&v.to_le_bytes()[..n as usize]),
            None => if self.strange.len() < 20 { self.strange.push(format!("write of {v:x} to {a:08x}")) },
        }
    }
}
