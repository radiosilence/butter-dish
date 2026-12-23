//! A heat model of the dish with the real firmware logic bolted to it.
//!
//! The butter is a stack of 4 mm cubes that conduct to each other; the liner, the block under it
//! and the metal lid are one lump; the heatsink is another. The Peltier module follows the usual
//! three-term equation. Material figures come from data sheets and tables, and nothing here has
//! been checked against a dish on a table yet.
use butter_core::{Brain, CurrentLoop, Learnt, Mode, Orders, Readings, Tuning};

/// Figures that differ from one dish to the next. [`Build::NOMINAL`] is the design.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    /// Module voltage per kelvin across it.
    pub seebeck: f64,
    /// Heat straight through the module, W/K.
    pub leak_wk: f64,
    /// Module resistance at 27 and 50 C.
    pub ohms: (f64, f64),
    /// Everything on the cold side: block, two pans, tray. J/K
    pub liner_jk: f64,
    pub sink_jk: f64,
    /// Driver switches and coil, ohms.
    pub path_ohms: f64,
    /// Insulation, W/K: 0.085 from the field solution, 0.11 with an allowance for poor fit.
    pub loss_wk: f64,
    /// How well the fans clear the heat: 1 is the calculated figure.
    pub airflow: f64,
    /// Thermal paste and glue, K/W, cold side and hot side.
    pub joints_kw: (f64, f64),
}

impl Build {
    pub const NOMINAL: Build = Build {
        seebeck: 0.051, leak_wk: 0.251, ohms: (4.2, 4.5), liner_jk: 370.0, sink_jk: 245.0, path_ohms: 0.9,
        loss_wk: 0.11, airflow: 1.0, joints_kw: (0.35, 0.16),
    };
}

/// Butter soaks up extra heat as its fats melt, in two humps.
fn butter_jkgk(t: f64) -> f64 {
    2700.0 + 1700.0 * (-((t - 15.5) / 4.0).powi(2)).exp() + 600.0 * (-((t - 8.0) / 4.0).powi(2)).exp()
}

/// A 250 g block in cubes.
pub struct Butter {
    t: Vec<f64>,
    cube: f64,
    n: [usize; 3],
}

impl Butter {
    pub fn at(c: f64) -> Self {
        Self { t: vec![c; 24 * 17 * 12], cube: 0.004, n: [24, 17, 12] }
    }
    /// Eight times quicker and a little rougher, for running hundreds of dishes.
    pub fn coarse(c: f64) -> Self {
        Self { t: vec![c; 12 * 8 * 6], cube: 0.0081, n: [12, 8, 6] }
    }
    pub fn mean(&self) -> f64 {
        self.t.iter().sum::<f64>() / self.t.len() as f64
    }
    pub fn min(&self) -> f64 {
        self.t.iter().copied().fold(f64::MAX, f64::min)
    }
    pub fn max(&self) -> f64 {
        self.t.iter().copied().fold(f64::MIN, f64::max)
    }
    /// One step. Returns watts taken from the metal round it.
    fn step(&mut self, liner: f64, lid: f64, dt: f64) -> f64 {
        const K: f64 = 0.20;
        const RHO: f64 = 920.0;
        let (cube, [nx, ny, nz]) = (self.cube, self.n);
        let side = cube * cube / (1.0 / 7.0 + cube / 2.0 / K); // across a thin air gap
        let floor = cube * cube / (1.0 / 150.0 + cube / 2.0 / K); // sitting on the tray
        let g = K * cube;
        let at = |i: usize, j: usize, k: usize| (i * ny + j) * nz + k;
        let old = self.t.clone();
        let mut taken = 0.0;
        for i in 0..nx { for j in 0..ny { for k in 0..nz {
            let c = old[at(i, j, k)];
            let mut w = 0.0;
            if i > 0 { w += g * (old[at(i - 1, j, k)] - c) }
            if i < nx - 1 { w += g * (old[at(i + 1, j, k)] - c) }
            if j > 0 { w += g * (old[at(i, j - 1, k)] - c) }
            if j < ny - 1 { w += g * (old[at(i, j + 1, k)] - c) }
            if k > 0 { w += g * (old[at(i, j, k - 1)] - c) }
            if k < nz - 1 { w += g * (old[at(i, j, k + 1)] - c) }
            let walls = [i == 0, i == nx - 1, j == 0, j == ny - 1].iter().filter(|&&b| b).count() as f64;
            let beside = if (k as f64) * cube < 0.027 { liner } else { lid };
            let mut e = walls * side * (beside - c);
            if k == nz - 1 { e += side * (lid - c) }
            if k == 0 { e += floor * (liner - c) }
            taken += e;
            self.t[at(i, j, k)] = c + (w + e) * dt / (RHO * cube.powi(3) * butter_jkgk(c));
        }}}
        taken
    }
}

/// Things a test can break.
#[derive(Clone, Copy, Debug, Default)]
pub struct Broken {
    pub fan_a_seized: bool,
    pub fan_b_seized: bool,
    /// Ohms in a worn cable or tired charger: its voltage sags with load.
    pub cable_ohms: f64,
    pub vents_covered: bool,
    /// Module's red and black swapped.
    pub wired_backwards: bool,
    /// A sensor that has stopped answering.
    pub sensor_out: Option<usize>,
    /// Chance of any one reading being garbled.
    pub noise: f64,
    pub module_unplugged: bool,
    /// Driver lets full current through whatever it's told, while its supply is switched on.
    pub driver_stuck: bool,
    /// The program has hung: the watchdog would reset it, so nothing is driven.
    pub hung: bool,
}

pub struct Dish {
    pub room: f64,
    pub liner: f64,
    pub sink: f64,
    pub butter: Option<Butter>,
    pub lid_off: bool,
    pub supply_v: f64,
    /// What reaches the board once the cable has taken its share.
    pub volts: f64,
    pub dial: f64,
    pub build: Build,
    pub broken: Broken,
    /// Position on the bus of the liner's sensor.
    pub liner_sensor: usize,
    /// Fixed errors of the liner and heatsink sensors, within their half-degree rating.
    pub offsets: (f64, f64),

    pub brain: Brain,
    inner: CurrentLoop,
    pub orders: Orders,
    lag: [f64; 2],
    cutoff: [bool; 2],
    rng: u64,
    /// Module current with its sign, amps.
    pub amps: f64,
    pub module_w: f64,
    pub usb_w: f64,
    pub joules: f64,
    pub secs: u64,
    fan_now: f64,
}

impl Dish {
    /// Everything at room temperature, nothing in it, just plugged in.
    pub fn new(room: f64) -> Self {
        Dish {
            room, liner: room, sink: room, butter: None, lid_off: false, supply_v: 9.0, volts: 9.0, dial: 0.5, build: Build::NOMINAL,
            broken: Broken::default(), liner_sensor: 0, offsets: (0.0, 0.0), brain: Brain::new(Tuning::REV_A, None), inner: CurrentLoop::new(),
            orders: Orders { amps: 0.0, fan: 0.0, scene: butter_core::lights::Scene::Hello },
            lag: [room; 2], cutoff: [false; 2], rng: 0x9E37_79B9_7F4A_7C15, amps: 0.0, module_w: 0.0, usb_w: 0.0, joules: 0.0, secs: 0, fan_now: 0.0,
        }
    }

    /// A dish that has already been through its first run and knows its sensors apart.
    pub fn settled_in(room: f64) -> Self {
        let mut d = Self::new(room);
        d.brain = Brain::new(Tuning::REV_A, Some(Learnt { liner_is: d.liner_sensor, backwards: false }));
        d
    }

    /// Made-up dish number `n` on its first evening, built by someone with a craft knife: every
    /// figure is off by its own amount, always the same for the same `n`. Also returns the coolest
    /// and hottest the room gets, and the dial's setting.
    pub fn rough(n: u64) -> (Self, f64, f64, f64) {
        let mut state = 0x1234_5678_9ABC_DEF1 ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut about = |middle: f64, give: f64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            middle + give * (2.0 * (state >> 11) as f64 / (1u64 << 53) as f64 - 1.0)
        };
        for _ in 0..5 { about(0.0, 0.0); }
        let ohm = about(1.0, 0.12);
        let build = Build {
            seebeck: about(0.051, 0.004), leak_wk: about(0.251, 0.038), ohms: (4.2 * ohm, 4.5 * ohm),
            liner_jk: about(370.0, 75.0), sink_jk: about(245.0, 60.0), path_ohms: about(0.9, 0.22),
            loss_wk: about(0.13, 0.045), airflow: about(0.9, 0.27), joints_kw: (about(0.45, 0.18), about(0.22, 0.09)),
        };
        let (lo, hi, set) = (about(15.0, 7.5), about(33.0, 8.0), about(18.0, 2.0));
        let mut d = Self::new(weather(18.0, lo, hi));
        d.build = build;
        d.dial = 0.03 + 0.94 * (set - 15.0) / 6.0;
        d.liner_sensor = (n % 4 / 2) as usize;
        d.broken.wired_backwards = n % 7 == 0;
        d.broken.noise = 0.02;
        d.offsets = (about(0.0, 0.5), about(0.0, 0.5));
        (d, lo, hi, set)
    }

    /// Pull the plug and push it back in.
    pub fn power_cycle(&mut self) {
        // The firmware keeps this in flash.
        self.brain = Brain::new(Tuning::REV_A, self.brain.learnt());
        self.inner = CurrentLoop::new();
        self.amps = 0.0;
    }

    fn random(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Heatsink to room, K/W: 0.71 with both fans flat out, 4.5 with none.
    pub fn sink_kw(&self) -> f64 {
        if self.broken.vents_covered { return 6.0; }
        let turning = [self.broken.fan_a_seized, self.broken.fan_b_seized].iter().filter(|&&b| !b).count() as f64 / 2.0;
        1.0 / (0.22 + 1.19 * self.build.airflow * self.fan_now.powf(0.8) * turning)
    }

    /// Current through the plug for what the bridge is doing right now. Positive leaves by red.
    pub fn current(&self, on: bool, duty: f64, reversed: bool) -> f64 {
        let (b, x) = (self.broken, self.build);
        if !on || self.cutoff[0] || self.cutoff[1] || b.module_unplugged { return 0.0; }
        let duty = if b.driver_stuck { 1.0 } else { duty };
        let sign = if reversed { -1.0 } else { 1.0 };
        let back = x.seebeck * (self.sink - self.liner) * if b.wired_backwards { -sign } else { sign };
        sign * ((duty * self.volts - back) / (self.ohms() + x.path_ohms)).max(0.0)
    }
    fn ohms(&self) -> f64 {
        let (a, b) = self.build.ohms;
        a + (b - a) * ((self.liner + self.sink) / 2.0 - 27.0) / 23.0
    }

    /// Moves the heat for one second, with this average current at the plug and fans at this speed.
    pub fn heat(&mut self, plug_a: f64, fan: f64) {
        let (b, x, r) = (self.broken, self.build, self.ohms());
        let i = if b.wired_backwards { -plug_a } else { plug_a };
        self.amps = i;
        self.fan_now += (fan - self.fan_now) * 0.3;

        // Junction temperatures sit a little beyond the metal they touch, so settle them first.
        let (mut tc, mut th, mut qc, mut p) = (self.liner, self.sink, 0.0, 0.0);
        for _ in 0..25 {
            qc = x.seebeck * (tc + 273.15) * i - 0.5 * i * i * r - x.leak_wk * (th - tc);
            p = x.seebeck * (th - tc) * i + i * i * r;
            tc += 0.5 * (self.liner - qc * x.joints_kw.0 - tc);
            th += 0.5 * (self.sink + (qc + p) * x.joints_kw.1 - th);
        }
        let loss = if self.lid_off { 0.9 } else { x.loss_wk };
        let lid = self.liner + if self.lid_off { 0.8 } else { 0.05 } * (self.room - self.liner);
        let into_butter = match self.butter.as_mut() { Some(butter) => butter.step(self.liner, lid, 1.0), None => 0.0 };
        self.sink += ((qc + p) - (self.sink - self.room) / self.sink_kw()) / x.sink_jk;
        self.liner += (loss * (self.room - self.liner) - qc - into_butter) / x.liner_jk;

        // Snap-action cutoffs: open at their mark, close again 15 K lower.
        for (n, (t, mark)) in [(self.sink, 70.0), (self.liner, 55.0)].into_iter().enumerate() {
            if t > mark { self.cutoff[n] = true } else if t < mark - 15.0 { self.cutoff[n] = false }
        }

        self.module_w = p;
        let fans = 0.84 * self.fan_now.powi(2);
        self.usb_w = p * 1.05 + x.path_ohms * i * i + fans * 1.1 + 0.24;
        self.volts = self.supply_v - b.cable_ohms * self.usb_w / self.supply_v;
        self.joules += self.usb_w;
        self.secs += 1;

        let (li, si) = (self.liner_sensor, 1 - self.liner_sensor);
        self.lag[li] += (self.liner + self.offsets.0 - self.lag[li]) / 15.0;
        self.lag[si] += (self.sink + self.offsets.1 - self.lag[si]) / 15.0;
    }
    /// What sensor `n` on the bus feels, degrees C: it trails the metal by a quarter of a minute.
    pub fn feels(&self, n: usize) -> f64 {
        self.lag[n]
    }
    /// Speed of fan A, rpm.
    pub fn fan_rpm(&self) -> f64 {
        if self.broken.fan_a_seized { 0.0 } else { 5000.0 * self.fan_now }
    }

    /// One second with the control code in charge: a hundred turns of the inner loop, then the heat
    /// moves, then the brain thinks.
    pub fn second(&mut self) {
        let b = self.broken;
        let flipped = self.brain.learnt().is_some_and(|l| l.backwards);
        let range = butter_core::Scales::REV_A.full_scale_a();
        let (mut sum, mut seen) = (0.0, 0.0f32);
        for _ in 0..100 {
            let want = if b.hung { 0.0 } else { self.orders.amps };
            let d = self.inner.step(want, seen, self.volts as f32, 0.01);
            let i = self.current(d.on, f64::from(d.duty), d.warm != flipped);
            seen = (i.abs() as f32).min(range);
            sum += i;
        }
        self.heat(sum / 100.0, if b.hung { 1.0 } else { f64::from(self.orders.fan) });
        let mut sensors = [None; 2];
        for n in 0..2 {
            let ok = b.sensor_out != Some(n) && self.random() >= b.noise;
            sensors[n] = ok.then(|| ((self.lag[n] * 16.0).floor() / 16.0) as f32);
        }
        if b.hung { return; }
        let readings = Readings {
            sensors, dial: self.dial as f32, supply_v: self.volts as f32, amps: ((sum / 100.0).abs() as f32).min(range),
            fan_rpm: self.fan_rpm() as f32, driver_ok: true,
        };
        self.orders = self.brain.tick(&readings);
    }

    pub fn run(&mut self, secs: u64) {
        for _ in 0..secs { self.second() }
    }
    pub fn stopped(&self) -> Option<butter_core::Fault> {
        match self.brain.mode() { Mode::Stopped { why, .. } => Some(why), _ => None }
    }
}

/// Room temperature through a day: coolest at 05:00, hottest at 15:30.
pub fn weather(hour: f64, lo: f64, hi: f64) -> f64 {
    use std::f64::consts::PI;
    let h = hour.rem_euclid(24.0);
    let x = if h < 5.0 { 0.5 + 0.5 * (PI * (h + 8.5) / 13.5).cos() }
        else if h < 15.5 { 0.5 - 0.5 * (PI * (h - 5.0) / 10.5).cos() }
        else { 0.5 + 0.5 * (PI * (h - 15.5) / 13.5).cos() };
    lo + (hi - lo) * x
}
