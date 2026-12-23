//! DS18B20 sensors on a 1-Wire bus: finding them, starting a conversion, reading it back.
//!
//! Both sensors share one pin, so each is addressed by the serial number burnt into it. Swapping
//! their wires changes nothing.

/// One line, three timings. The firmware bit-bangs these; tests fake them.
pub trait Wire {
    /// Long low pulse. True if anything answered.
    fn reset(&mut self) -> bool;
    fn write_bit(&mut self, bit: bool);
    fn read_bit(&mut self) -> bool;

    fn write_byte(&mut self, byte: u8) {
        for i in 0..8 { self.write_bit(byte >> i & 1 == 1); }
    }
    fn read_byte(&mut self) -> u8 {
        (0..8).fold(0, |b, i| b | (self.read_bit() as u8) << i)
    }
}

/// Serial number, least significant byte first as it comes off the wire.
pub type Rom = [u8; 8];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    /// Nothing pulled the line low after a reset.
    Silent,
    /// The checksum didn't match, or the bus was stuck.
    Garbled,
    /// The sensor reset itself and hasn't measured anything yet.
    NotReady,
}

const DS18B20: u8 = 0x28;

/// Dallas CRC-8, polynomial x^8 + x^5 + x^4 + 1.
pub fn crc8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |crc, &b| {
        (0..8).fold(crc ^ b, |c, _| if c & 1 == 1 { c >> 1 ^ 0x8C } else { c >> 1 })
    })
}

/// Finds up to `N` DS18B20s with the standard binary search. Anything else on the bus is skipped.
pub fn search<const N: usize>(w: &mut impl Wire) -> ([Rom; N], usize) {
    let mut found = [[0; 8]; N];
    let mut n = 0;
    let mut rom: Rom = [0; 8];
    let mut last_fork = 0u8; // bit position, counted from 1, where the previous pass took the 0 branch
    loop {
        if !w.reset() { break; }
        w.write_byte(0xF0);
        let mut fork = 0u8;
        let mut lost = false;
        for bit in 1..=64u8 {
            let (at, mask) = (usize::from((bit - 1) / 8), 1u8 << ((bit - 1) % 8));
            let (id, complement) = (w.read_bit(), w.read_bit());
            let take = match (id, complement) {
                (true, true) => { lost = true; break; } // everyone left
                (false, false) => {
                    let t = if bit == last_fork { true } else if bit > last_fork { false } else { rom[at] & mask != 0 };
                    if !t { fork = bit; }
                    t
                }
                (id, _) => id,
            };
            if take { rom[at] |= mask } else { rom[at] &= !mask }
            w.write_bit(take);
        }
        if lost { break; }
        if rom[0] == DS18B20 && crc8(&rom[..7]) == rom[7] && n < N { found[n] = rom; n += 1; }
        last_fork = fork;
        if last_fork == 0 || n == N { break; }
    }
    (found, n)
}

/// Tells every sensor to measure. A 12-bit reading takes three quarters of a second.
pub fn start_all(w: &mut impl Wire) -> Result<(), WireError> {
    if !w.reset() { return Err(WireError::Silent); }
    w.write_byte(0xCC);
    w.write_byte(0x44);
    Ok(())
}

/// Reads one sensor's last measurement, degrees C.
pub fn read(w: &mut impl Wire, rom: &Rom) -> Result<f32, WireError> {
    if !w.reset() { return Err(WireError::Silent); }
    w.write_byte(0x55);
    for &b in rom { w.write_byte(b); }
    w.write_byte(0xBE);
    let mut pad = [0u8; 9];
    for b in &mut pad { *b = w.read_byte(); }
    if crc8(&pad[..8]) != pad[8] || pad == [0; 9] { return Err(WireError::Garbled); }
    let raw = i16::from_le_bytes([pad[0], pad[1]]);
    // 85 C exactly is what a sensor says when it has just had a power cut.
    if raw == 0x0550 { return Err(WireError::NotReady); }
    Ok(f32::from(raw) / 16.0)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    /// A pretend bus that behaves like real parts, bit by bit.
    struct Bus { roms: Vec<Rom>, temps: Vec<i16>, awake: Vec<bool>, state: St, flip: Option<usize>, bits: usize }
    enum St { Idle, Command(u8, u8), Search(u8, u8, bool), Match(u8), Function(u8, u8), Read(usize) }

    impl Bus {
        fn new(list: &[(u64, i16)]) -> Self {
            let roms: Vec<Rom> = list.iter().map(|&(s, _)| {
                let b = s.to_le_bytes();
                let mut r = [0x28, b[0], b[1], b[2], b[3], b[4], b[5], 0];
                r[7] = crc8(&r[..7]);
                r
            }).collect();
            Bus { awake: roms.iter().map(|_| true).collect(), temps: list.iter().map(|l| l.1).collect(), roms, state: St::Idle, flip: None, bits: 0 }
        }
        fn rom_bit(&self, i: usize, bit: u8) -> bool { self.roms[i][usize::from(bit / 8)] >> (bit % 8) & 1 == 1 }
        fn pad(&self, i: usize) -> [u8; 9] {
            let t = self.temps[i].to_le_bytes();
            let mut p = [t[0], t[1], 0x4B, 0x46, 0x7F, 0xFF, 0x0C, 0x10, 0];
            p[8] = crc8(&p[..8]);
            p
        }
    }
    impl Wire for Bus {
        fn reset(&mut self) -> bool {
            self.awake.iter_mut().for_each(|a| *a = true);
            self.state = St::Command(0, 0);
            !self.roms.is_empty()
        }
        fn write_bit(&mut self, b: bool) {
            self.state = match self.state {
                St::Command(n, v) => {
                    let v = v | (b as u8) << n;
                    if n < 7 { St::Command(n + 1, v) } else {
                        match v { 0xF0 => St::Search(0, 0, false), 0x55 => St::Match(0), 0xCC => St::Function(0, 0), _ => St::Idle }
                    }
                }
                St::Search(bit, 2, _) => {
                    for i in 0..self.roms.len() { if self.rom_bit(i, bit) != b { self.awake[i] = false; } }
                    if bit < 63 { St::Search(bit + 1, 0, false) } else { St::Idle }
                }
                St::Match(bit) => {
                    for i in 0..self.roms.len() { if self.rom_bit(i, bit) != b { self.awake[i] = false; } }
                    if bit < 63 { St::Match(bit + 1) } else { St::Function(0, 0) }
                }
                St::Function(n, v) => {
                    let v = v | (b as u8) << n;
                    if n < 7 { St::Function(n + 1, v) } else if v == 0xBE { St::Read(0) } else { St::Idle }
                }
                _ => St::Idle,
            };
        }
        fn read_bit(&mut self) -> bool {
            self.bits += 1;
            let awake: Vec<usize> = (0..self.roms.len()).filter(|&i| self.awake[i]).collect();
            let (v, next) = match self.state {
                St::Search(bit, 0, _) => (awake.iter().all(|&i| self.rom_bit(i, bit)), St::Search(bit, 1, false)),
                St::Search(bit, 1, _) => (awake.iter().all(|&i| !self.rom_bit(i, bit)), St::Search(bit, 2, false)),
                St::Read(n) => (awake.iter().all(|&i| self.pad(i)[n / 8] >> (n % 8) & 1 == 1), St::Read(n + 1)),
                _ => (true, St::Idle),
            };
            self.state = next;
            if self.flip == Some(self.bits) { !v } else { v }
        }
    }

    #[test]
    fn crc_matches_the_data_sheet() {
        assert_eq!(crc8(&[0x02, 0x1C, 0xB8, 0x01, 0, 0, 0]), 0xA2);
    }

    #[test]
    fn finds_both_and_reads_each() {
        let mut b = Bus::new(&[(0x0000_A1B2_C3D4, 18 * 16), (0x0000_0F0F_1234, -(5 * 16) - 8)]);
        let (roms, n) = search::<4>(&mut b);
        assert_eq!(n, 2);
        let mut got: Vec<f32> = roms[..n].iter().map(|r| read(&mut b, r).unwrap()).collect();
        got.sort_by(f32::total_cmp);
        assert_eq!(got, [-5.5, 18.0]);
        assert_eq!(start_all(&mut b), Ok(()));
    }

    #[test]
    fn finds_every_one_of_many_lookalikes() {
        let list: Vec<(u64, i16)> = (0..4).map(|i| (0x55AA_0000 | 1 << (i * 9), 320)).collect();
        assert_eq!(search::<4>(&mut Bus::new(&list)).1, 4);
        assert_eq!(search::<2>(&mut Bus::new(&list)).1, 2);
    }

    #[test]
    fn bad_news_is_reported() {
        assert_eq!(start_all(&mut Bus::new(&[])), Err(WireError::Silent));
        assert_eq!(search::<2>(&mut Bus::new(&[])).1, 0);
        let mut b = Bus::new(&[(7, 0x0550)]);
        let r = b.roms[0];
        assert_eq!(read(&mut b, &r), Err(WireError::NotReady));
        b.temps[0] = 300;
        for bit in 1..=72 { // one flipped bit anywhere must never pass for a temperature
            b.bits = 0; b.flip = Some(bit);
            assert_eq!(read(&mut b, &r), Err(WireError::Garbled), "bit {bit}");
        }
    }
}
