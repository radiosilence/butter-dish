//! The ESP32-C3's processor: 32-bit RISC-V with multiply and compressed instructions.

pub trait Bus {
    fn load(&mut self, addr: u32, bytes: u32) -> u32;
    fn store(&mut self, addr: u32, bytes: u32, value: u32);
    /// Two bytes of program.
    fn fetch(&mut self, addr: u32) -> u32;
}

#[derive(Default)]
pub struct Cpu {
    pub pc: u32,
    pub x: [u32; 32],
    pub mstatus: u32,
    pub mtvec: u32,
    pub mepc: u32,
    pub mcause: u32,
    pub mtval: u32,
    pub mscratch: u32,
    pub odd: std::collections::HashMap<u32, u32>,
    pub cycles: u64,
    /// Set when an instruction can't be carried out.
    pub stuck: Option<String>,
}

const MIE: u32 = 1 << 3;
const MPIE: u32 = 1 << 7;

fn sx(v: u32, bits: u32) -> u32 {
    ((v << (32 - bits)) as i32 >> (32 - bits)) as u32
}

impl Cpu {
    pub fn interrupts_on(&self) -> bool {
        self.mstatus & MIE != 0
    }
    fn trap(&mut self, cause: u32, value: u32) {
        self.mepc = self.pc;
        self.mcause = cause;
        self.mtval = value;
        self.mstatus = (self.mstatus & !(MIE | MPIE)) | if self.mstatus & MIE != 0 { MPIE } else { 0 } | 3 << 11;
        self.pc = (self.mtvec & !0xFF) + if cause >> 31 == 1 && self.mtvec & 1 == 1 { 4 * (cause & 31) } else { 0 };
    }
    pub fn interrupt(&mut self, line: u32) {
        self.trap(0x8000_0000 | line, 0);
        self.cycles += 4;
    }
    fn csr(&mut self, n: u32, new: Option<u32>) -> u32 {
        let slot = match n {
            0x300 => &mut self.mstatus,
            0x305 => &mut self.mtvec,
            0x340 => &mut self.mscratch,
            0x341 => &mut self.mepc,
            0x342 => &mut self.mcause,
            0x343 => &mut self.mtval,
            0x301 => return 0x4010_1104,
            0xF14 | 0xF11..=0xF13 => return 0,
            0x7E2 => return self.cycles as u32,
            _ => self.odd.entry(n).or_insert(0),
        };
        let old = *slot;
        if let Some(v) = new { *slot = v; }
        old
    }

    #[inline]
    fn set(&mut self, r: u32, v: u32) {
        if r != 0 { self.x[r as usize] = v; }
    }

    pub fn step(&mut self, bus: &mut impl Bus) {
        let at = self.pc;
        let low = bus.fetch(at);
        self.cycles += 1;
        if low & 3 != 3 { return self.short(bus, low); }
        let i = low | bus.fetch(at.wrapping_add(2)) << 16;
        let (rd, f3, rs1, rs2) = (i >> 7 & 31, i >> 12 & 7, self.x[(i >> 15 & 31) as usize], self.x[(i >> 20 & 31) as usize]);
        let next = at.wrapping_add(4);
        let imm_i = (i as i32 >> 20) as u32;
        match i & 0x7F {
            0x37 => { self.set(rd, i & 0xFFFF_F000); self.pc = next; }
            0x17 => { self.set(rd, at.wrapping_add(i & 0xFFFF_F000)); self.pc = next; }
            0x6F => {
                let imm = sx((i >> 31) << 20 | (i >> 12 & 0xFF) << 12 | (i >> 20 & 1) << 11 | (i >> 21 & 0x3FF) << 1, 21);
                self.set(rd, next);
                self.pc = at.wrapping_add(imm);
                self.cycles += 1;
            }
            0x67 => {
                let to = rs1.wrapping_add(imm_i) & !1;
                self.set(rd, next);
                self.pc = to;
                self.cycles += 2;
            }
            0x63 => {
                let imm = sx((i >> 31) << 12 | (i >> 7 & 1) << 11 | (i >> 25 & 0x3F) << 5 | (i >> 8 & 0xF) << 1, 13);
                let yes = match f3 {
                    0 => rs1 == rs2,
                    1 => rs1 != rs2,
                    4 => (rs1 as i32) < rs2 as i32,
                    5 => rs1 as i32 >= rs2 as i32,
                    6 => rs1 < rs2,
                    _ => rs1 >= rs2,
                };
                self.pc = if yes { self.cycles += 2; at.wrapping_add(imm) } else { next };
            }
            0x03 => {
                let a = rs1.wrapping_add(imm_i);
                self.pc = next;
                self.cycles += 1;
                let v = match f3 { 0 => sx(bus.load(a, 1), 8), 1 => sx(bus.load(a, 2), 16), 2 => bus.load(a, 4), 4 => bus.load(a, 1), _ => bus.load(a, 2) };
                self.set(rd, v);
            }
            0x23 => {
                let a = rs1.wrapping_add(sx((i >> 25) << 5 | rd, 12));
                self.pc = next;
                bus.store(a, 1 << f3, rs2);
            }
            0x13 => {
                let sh = i >> 20 & 31;
                let v = match f3 {
                    0 => rs1.wrapping_add(imm_i),
                    1 => rs1 << sh,
                    2 => ((rs1 as i32) < imm_i as i32) as u32,
                    3 => (rs1 < imm_i) as u32,
                    4 => rs1 ^ imm_i,
                    5 => if i >> 30 & 1 == 1 { (rs1 as i32 >> sh) as u32 } else { rs1 >> sh },
                    6 => rs1 | imm_i,
                    _ => rs1 & imm_i,
                };
                self.set(rd, v);
                self.pc = next;
            }
            0x33 => {
                let v = if i >> 25 == 1 {
                    self.cycles += if f3 >= 4 { 16 } else { 0 };
                    let (a, b) = (rs1 as i32, rs2 as i32);
                    match f3 {
                        0 => rs1.wrapping_mul(rs2),
                        1 => (i64::from(a) * i64::from(b) >> 32) as u32,
                        2 => (i64::from(a) * i64::from(rs2) >> 32) as u32,
                        3 => (u64::from(rs1) * u64::from(rs2) >> 32) as u32,
                        4 => if b == 0 { u32::MAX } else { a.wrapping_div(b) as u32 },
                        5 => rs1.checked_div(rs2).unwrap_or(u32::MAX),
                        6 => if b == 0 { rs1 } else { a.wrapping_rem(b) as u32 },
                        _ => if rs2 == 0 { rs1 } else { rs1 % rs2 },
                    }
                } else {
                    let sh = rs2 & 31;
                    match f3 {
                        0 => if i >> 30 & 1 == 1 { rs1.wrapping_sub(rs2) } else { rs1.wrapping_add(rs2) },
                        1 => rs1 << sh,
                        2 => ((rs1 as i32) < rs2 as i32) as u32,
                        3 => (rs1 < rs2) as u32,
                        4 => rs1 ^ rs2,
                        5 => if i >> 30 & 1 == 1 { (rs1 as i32 >> sh) as u32 } else { rs1 >> sh },
                        6 => rs1 | rs2,
                        _ => rs1 & rs2,
                    }
                };
                self.set(rd, v);
                self.pc = next;
            }
            0x0F => self.pc = next,
            0x73 => match (f3, i >> 20) {
                (0, 0x302) => {
                    self.mstatus = (self.mstatus & !MIE) | if self.mstatus & MPIE != 0 { MIE } else { 0 } | MPIE;
                    self.pc = self.mepc;
                    self.cycles += 2;
                }
                (0, 0x105) => self.pc = next,
                (0, 0) => self.trap(11, 0),
                (0, 1) => self.trap(3, at),
                (0, _) => self.stuck = Some(format!("system instruction {i:08x}")),
                _ => {
                    let n = i >> 20;
                    let z = i >> 15 & 31;
                    let v = if f3 & 4 != 0 { z } else { rs1 };
                    let old = self.csr(n, None);
                    let new = match f3 & 3 { 1 => Some(v), 2 if z != 0 => Some(old | v), 3 if z != 0 => Some(old & !v), _ => None };
                    if new.is_some() { self.csr(n, new); }
                    self.set(rd, old);
                    self.pc = next;
                }
            },
            _ => self.trap(2, i),
        }
    }

    /// Sixteen-bit forms.
    fn short(&mut self, bus: &mut impl Bus, i: u32) {
        let at = self.pc;
        let next = at.wrapping_add(2);
        let (rd, r2) = (i >> 7 & 31, i >> 2 & 31);
        let (a, b) = (8 + (i >> 7 & 7), 8 + (i >> 2 & 7));
        let imm6 = sx((i >> 12 & 1) << 5 | r2, 6);
        self.pc = next;
        match (i & 3, i >> 13) {
            (0, 0) => {
                let n = (i >> 11 & 3) << 4 | (i >> 7 & 15) << 6 | (i >> 6 & 1) << 2 | (i >> 5 & 1) << 3;
                if n == 0 { self.pc = at; return self.trap(2, i); }
                self.set(b, self.x[2].wrapping_add(n));
            }
            (0, 2) | (0, 6) => {
                let n = (i >> 10 & 7) << 3 | (i >> 6 & 1) << 2 | (i >> 5 & 1) << 6;
                let m = self.x[a as usize].wrapping_add(n);
                if i >> 13 == 2 { self.cycles += 1; let v = bus.load(m, 4); self.set(b, v); } else { bus.store(m, 4, self.x[b as usize]); }
            }
            (1, 0) => self.set(rd, self.x[rd as usize].wrapping_add(imm6)),
            (1, 1) | (1, 5) => {
                let n = sx((i >> 12 & 1) << 11 | (i >> 11 & 1) << 4 | (i >> 9 & 3) << 8 | (i >> 8 & 1) << 10 | (i >> 7 & 1) << 6 | (i >> 6 & 1) << 7 | (i >> 3 & 7) << 1 | (i >> 2 & 1) << 5, 12);
                if i >> 13 == 1 { self.set(1, next); }
                self.pc = at.wrapping_add(n);
                self.cycles += 1;
            }
            (1, 2) => self.set(rd, imm6),
            (1, 3) if rd == 2 => {
                let n = sx((i >> 12 & 1) << 9 | (i >> 6 & 1) << 4 | (i >> 5 & 1) << 6 | (i >> 3 & 3) << 7 | (i >> 2 & 1) << 5, 10);
                self.set(2, self.x[2].wrapping_add(n));
            }
            (1, 3) => self.set(rd, imm6 << 12),
            (1, 4) => {
                let (v, w, sh) = (self.x[a as usize], self.x[b as usize], (i >> 12 & 1) << 5 | r2);
                let r = match i >> 10 & 3 {
                    0 => v >> (sh & 31),
                    1 => (v as i32 >> (sh & 31)) as u32,
                    2 => v & imm6,
                    _ => match i >> 5 & 3 { 0 => v.wrapping_sub(w), 1 => v ^ w, 2 => v | w, _ => v & w },
                };
                self.set(a, r);
            }
            (1, k) => {
                let n = sx((i >> 12 & 1) << 8 | (i >> 10 & 3) << 3 | (i >> 5 & 3) << 6 | (i >> 3 & 3) << 1 | (i >> 2 & 1) << 5, 9);
                if (self.x[a as usize] == 0) == (k == 6) { self.pc = at.wrapping_add(n); self.cycles += 2; }
            }
            (2, 0) => self.set(rd, self.x[rd as usize] << (r2 & 31)),
            (2, 2) => {
                let n = (i >> 12 & 1) << 5 | (i >> 4 & 7) << 2 | (i >> 2 & 3) << 6;
                self.cycles += 1;
                let v = bus.load(self.x[2].wrapping_add(n), 4);
                self.set(rd, v);
            }
            (2, 4) => match (i >> 12 & 1, rd, r2) {
                (0, _, 0) => { self.pc = self.x[rd as usize] & !1; self.cycles += 2; }
                (0, _, _) => self.set(rd, self.x[r2 as usize]),
                (_, 0, 0) => { self.pc = at; self.trap(3, at) }
                (_, _, 0) => { let to = self.x[rd as usize] & !1; self.set(1, next); self.pc = to; self.cycles += 2; }
                _ => self.set(rd, self.x[rd as usize].wrapping_add(self.x[r2 as usize])),
            },
            (2, 6) => {
                let n = (i >> 9 & 15) << 2 | (i >> 7 & 3) << 6;
                bus.store(self.x[2].wrapping_add(n), 4, self.x[r2 as usize]);
            }
            _ => { self.pc = at; self.trap(2, i) }
        }
    }
}
