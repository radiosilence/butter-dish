//! The slow loop: once a second it looks at the temperatures and decides on a current, a fan
//! speed and what the light bar says. It also decides when to give up.
use crate::{Dial, Float, Tuning, lights::Scene};

/// What came in during the last second.
#[derive(Clone, Copy, Debug)]
pub struct Readings {
    /// The two sensors, in whatever order the bus gave them. `None` if that one didn't answer.
    pub sensors: [Option<f32>; 2],
    /// Dial position, 0.0 cool to 1.0 warm.
    pub dial: f32,
    pub supply_v: f32,
    /// Average current through the module, no sign.
    pub amps: f32,
    /// Speed of fan A, rpm.
    pub fan_rpm: f32,
    /// False while the driver chip pulls its fault pin.
    pub driver_ok: bool,
}

/// What should happen during the next second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orders {
    /// Positive cools, negative warms, zero lets the module float.
    pub amps: f32,
    /// 0.0 to 1.0.
    pub fan: f32,
    pub scene: Scene,
}

/// Reasons to stop. Each stays until the plug is pulled, and lights its own number of red lights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A sensor stopped answering, or there aren't two.
    SensorLost,
    /// The first run couldn't tell the liner's sensor from the heatsink's.
    SensorsUnclear,
    /// The charger is giving well over the 9 V it was asked for.
    TooManyVolts,
    /// The heatsink got too hot.
    SinkHot,
    /// The liner got too hot while warming.
    LinerHot,
    /// Fan A was told to turn and didn't.
    FanStopped,
    /// The driver chip reports a short or overheating, or lets through more than it was asked for.
    Driver,
    /// No current: a thermal cutoff has opened, or a plug is out.
    NoCurrent,
    /// Heat isn't leaving: vents covered or heatsink loose.
    HeatStuck,
}

impl Fault {
    pub const ALL: [Fault; 9] = [
        Fault::SensorLost, Fault::SensorsUnclear, Fault::TooManyVolts, Fault::SinkHot, Fault::LinerHot,
        Fault::FanStopped, Fault::Driver, Fault::NoCurrent, Fault::HeatStuck,
    ];
    /// How many red lights.
    pub const fn code(self) -> u8 {
        match self {
            Fault::SensorLost | Fault::SensorsUnclear => 1,
            Fault::TooManyVolts => 2,
            Fault::SinkHot => 3,
            Fault::LinerHot => 4,
            Fault::FanStopped => 5,
            Fault::Driver => 6,
            Fault::NoCurrent => 7,
            Fault::HeatStuck => 8,
        }
    }
    pub const fn words(self) -> &'static str {
        match self {
            Fault::SensorLost => "a temperature sensor isn't answering",
            Fault::SensorsUnclear => "can't tell the sensors apart: is the Peltier plugged in, and the lid on?",
            Fault::TooManyVolts => "the charger is giving too many volts: use another",
            Fault::SinkHot => "the heatsink is too hot",
            Fault::LinerHot => "the liner is too hot",
            Fault::FanStopped => "fan A isn't turning",
            Fault::Driver => "the Peltier driver reports a fault",
            Fault::NoCurrent => "no current: thermal cutoff open or a plug out",
            Fault::HeatStuck => "heat isn't leaving: are the vents covered?",
        }
    }
}

/// Short tests for the workbench, asked for over USB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bench {
    Cool,
    Warm,
    Fans,
}

/// What the first run finds out. Worth keeping over a power cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Learnt {
    /// Which of the two sensors is on the liner.
    pub liner_is: usize,
    /// The Peltier's red and black are swapped, so its direction needs swapping back.
    pub backwards: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Waiting for two sensors and a steady supply.
    Hello { secs: u32 },
    /// First run only: three minutes of current, then four of nothing but fans. See [`Brain::learn`].
    Learning { secs: u32, start: [f32; 2], peak: [f32; 2] },
    /// Normal running. `thaw_s` counts down while a cold block warms through.
    Run { thaw_s: u32 },
    Bench { what: Bench, secs: u32 },
    Stopped { why: Fault, secs: u32 },
}

/// One value every ten seconds, newest first.
#[derive(Clone, Debug)]
struct History<const N: usize> {
    at: [f32; N],
    n: usize,
}
impl<const N: usize> History<N> {
    const fn new() -> Self {
        Self { at: [0.0; N], n: 0 }
    }
    fn push(&mut self, v: f32) {
        self.at.copy_within(..N - 1, 1);
        self.at[0] = v;
        self.n = (self.n + 1).min(N);
    }
    /// The value `secs` ago, once it has run that long.
    fn ago(&self, secs: usize) -> Option<f32> {
        self.at[..self.n].get(secs / 10).copied()
    }
    fn spread(&self) -> f32 {
        let (lo, hi) = self.at[..self.n].iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        hi - lo
    }
    fn full(&self) -> bool {
        self.n == N
    }
}

#[derive(Clone, Debug)]
pub struct Brain {
    t: Tuning,
    dial: Dial,
    mode: Mode,
    learnt: Option<Learnt>,
    /// Last believable value of each sensor and how many seconds old it is.
    seen: [(f32, u32); 2],
    integral: f32,
    amps: f32,
    driving: bool,
    /// Seconds since the module last carried current, and which way (true = warming).
    rested_s: u32,
    last_way: bool,
    fan: f32,
    liner_past: History<13>,
    sink_past: History<61>,
    amps_past: History<121>,
    clock: u32,
    /// Heat going into the butter, watts, smoothed over two minutes, and what that figure usually
    /// reads. No two dishes match the sums exactly, so only a jump above the usual means a block.
    soak_w: f32,
    usual_w: f32,
    /// Seconds the soak has been over the starting mark, or under the ending one.
    soak_s: (u32, u32),
    thaw_armed: bool,
    /// Seconds each kind of trouble has lasted, by its number of red lights.
    bad: [u32; 9],
    volts_high_s: u32,
    /// Share of full current this charger can manage, learnt when its voltage sags.
    charger: f32,
    holding_s: u32,
}

impl Brain {
    /// Pass what an earlier run learnt, or `None` for a dish that's never been switched on. That
    /// first run takes seven minutes and wants an empty dish with its lid on.
    pub fn new(t: Tuning, learnt: Option<Learnt>) -> Self {
        Self {
            dial: Dial::new(&t), t, mode: Mode::Hello { secs: 0 }, learnt,
            seen: [(0.0, u32::MAX); 2],
            integral: 0.0, amps: 0.0, driving: false, rested_s: u32::MAX, last_way: false, fan: 0.0,
            liner_past: History::new(), sink_past: History::new(), amps_past: History::new(), clock: 0,
            soak_w: 0.0, usual_w: 0.0, soak_s: (0, 0), thaw_armed: true,
            bad: [0; 9], volts_high_s: 0, charger: 1.0, holding_s: 0,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn learnt(&self) -> Option<Learnt> {
        self.learnt
    }
    fn liner_is(&self) -> usize {
        self.learnt.map_or(0, |l| l.liner_is)
    }
    /// Heat going into the butter just now, watts.
    pub fn soak_w(&self) -> f32 {
        self.soak_w - self.usual_w
    }
    pub fn set_c(&self) -> f32 {
        self.dial.set_c()
    }
    pub fn liner_c(&self) -> f32 {
        self.seen[self.liner_is()].0
    }
    pub fn sink_c(&self) -> f32 {
        self.seen[1 - self.liner_is()].0
    }
    /// What the liner is being steered to: the dial, or a little higher for a cold block.
    pub fn target_c(&self) -> f32 {
        match self.mode {
            Mode::Run { thaw_s: 1.. } => self.t.thaw_c.max(self.dial.set_c()),
            _ => self.dial.set_c(),
        }
    }

    /// Starts a bench test. Ignored unless it's running normally.
    pub fn bench(&mut self, what: Bench) {
        if matches!(self.mode, Mode::Run { .. } | Mode::Bench { .. }) {
            self.mode = Mode::Bench { what, secs: 0 };
        }
    }

    /// Call once a second.
    pub fn tick(&mut self, r: &Readings) -> Orders {
        self.clock = self.clock.wrapping_add(1);
        self.dial.update(r.dial);
        for (seen, new) in self.seen.iter_mut().zip(r.sensors) {
            match new {
                // Metal this heavy can't jump five degrees in a second, so a leap is a bad read.
                Some(v) if seen.1 > 5 || (v - seen.0).mag() < 5.0 => *seen = (v, 0),
                _ => seen.1 = seen.1.saturating_add(1),
            }
        }
        // Asking for 9 V and getting far more means a fault in the charger or the board. This comes
        // before anything else, and before the Peltier's supply is ever switched on.
        self.volts_high_s = if r.supply_v > self.t.volts_max { self.volts_high_s + 1 } else { 0 };
        let running = !matches!(self.mode, Mode::Hello { .. } | Mode::Stopped { .. });
        if self.volts_high_s >= 2 && !matches!(self.mode, Mode::Stopped { .. }) {
            self.mode = Mode::Stopped { why: Fault::TooManyVolts, secs: 0 };
        } else if running {
            if self.clock % 10 == 0 {
                self.liner_past.push(self.liner_c());
                self.sink_past.push(self.sink_c());
                self.amps_past.push(self.amps);
            }
            self.follow_the_heat(r);
            if let Some(why) = self.trouble(r) {
                self.mode = Mode::Stopped { why, secs: 0 };
            }
        }
        let nine_volts = r.supply_v > self.t.nine_volts_above;
        let scale = if nine_volts { 1.0 } else { 0.5 };

        match self.mode {
            Mode::Hello { secs } => {
                let both = self.seen.iter().all(|s| s.1 == 0);
                self.mode = if secs >= 3 && both && r.supply_v > 4.4 {
                    if self.learnt.is_some() {
                        Mode::Run { thaw_s: 0 }
                    } else {
                        let now = [self.seen[0].0, self.seen[1].0];
                        Mode::Learning { secs: 0, start: now, peak: now }
                    }
                } else if secs >= 3 + self.t.sensor_lost_s && !both {
                    Mode::Stopped { why: Fault::SensorLost, secs: 0 }
                } else {
                    Mode::Hello { secs: secs + 1 }
                };
                self.orders(0.0, 0.0, Scene::Hello)
            }
            Mode::Learning { secs, start, peak } => {
                let now = [self.seen[0].0, self.seen[1].0];
                let driving = secs < Self::LEARN_DRIVE_S;
                self.mode = if driving {
                    Mode::Learning { secs: secs + 1, start, peak: now }
                } else if secs < Self::LEARN_DRIVE_S + Self::LEARN_REST_S {
                    Mode::Learning { secs: secs + 1, start, peak }
                } else if let Some(found) = Self::learn(start, peak, now) {
                    self.learnt = Some(found);
                    self.integral = 0.0;
                    self.liner_past = History::new();
                    self.sink_past = History::new();
                    self.amps_past = History::new();
                    Mode::Run { thaw_s: 0 }
                } else {
                    Mode::Stopped { why: Fault::SensorsUnclear, secs: 0 }
                };
                // Even a 5 V plug is good for this much.
                self.drive(if driving { 0.6 } else { 0.0 });
                self.orders(self.amps, if driving { 0.5 } else { 1.0 }, Scene::Learning)
            }
            Mode::Run { thaw_s } => {
                let thaw_s = self.thaw(thaw_s);
                self.mode = Mode::Run { thaw_s };
                self.steer(r, scale);
                let fan = self.fan_for(self.amps);
                let gap = self.liner_c() - self.target_c();
                self.holding_s = if gap.mag() < 0.6 { self.holding_s.saturating_add(1) } else { 0 };
                let scene = if self.dial.just_turned() {
                    Scene::Dial(self.dial.level())
                } else if thaw_s > 0 {
                    Scene::Thawing
                } else if self.holding_s > 0 {
                    Scene::Holding { bright: self.holding_s < 20 }
                } else {
                    Scene::Working { closeness: 1.0 - gap.mag() / 8.0, warming: gap < 0.0 }
                };
                self.orders(self.amps, fan, scene)
            }
            Mode::Bench { what, secs } => {
                let (amps, fan) = match what {
                    Bench::Cool => (0.5 * scale, 0.5),
                    Bench::Warm => (-0.5 * scale, 0.5),
                    Bench::Fans => (0.0, 1.0),
                };
                self.mode = if secs < 20 { Mode::Bench { what, secs: secs + 1 } } else { Mode::Run { thaw_s: 0 } };
                self.integral = 0.0;
                self.drive(amps);
                self.orders(self.amps, fan, Scene::Bench)
            }
            Mode::Stopped { why, secs } => {
                self.mode = Mode::Stopped { why, secs: secs.saturating_add(1) };
                self.amps = 0.0;
                // Clear the heat out, then go quiet.
                let fan = if secs < 180 && self.sink_c() > 35.0 { 1.0 } else { 0.0 };
                self.orders(0.0, fan, Scene::Stopped(why))
            }
        }
    }

    const LEARN_DRIVE_S: u32 = 180;
    const LEARN_REST_S: u32 = 240;

    /// Both ends of the module move when it's driven, one up and one down. Then the current stops
    /// and the fans blow: the heatsink runs back to room temperature while the liner, wrapped in
    /// foam, hardly stirs. So the one that recovers most is the heatsink. If it's the liner that
    /// got warmer, the module's wires are swapped, and swapping the direction puts that right.
    fn learn(start: [f32; 2], peak: [f32; 2], now: [f32; 2]) -> Option<Learnt> {
        let rise = [peak[0] - start[0], peak[1] - start[1]];
        if rise[0] * rise[1] >= 0.0 || rise[0].mag().min(rise[1].mag()) < 0.7 {
            return None;
        }
        let back = [(peak[0] - now[0]) / rise[0], (peak[1] - now[1]) / rise[1]];
        let liner_is = if back[0] < back[1] { 0 } else { 1 };
        let (slow, quick) = (back[liner_is], back[1 - liner_is]);
        (quick > 0.3 && quick > 1.6 * slow.max(0.05)).then_some(Learnt { liner_is, backwards: rise[liner_is] > 0.0 })
    }

    fn orders(&mut self, amps: f32, fan: f32, scene: Scene) -> Orders {
        self.fan = fan;
        Orders { amps, fan, scene }
    }

    /// Moves the current towards `want`, no faster than the junctions like, with a rest between
    /// directions.
    fn drive(&mut self, want: f32) {
        let warm = want < 0.0;
        let resting = self.rested_s < self.t.rest_s && warm != self.last_way;
        let want = if resting { 0.0 } else { want };
        // Never cross zero in one go.
        let want = if self.amps * want < 0.0 { 0.0 } else { want };
        self.amps += (want - self.amps).clamp(-self.t.slew_a_per_s, self.t.slew_a_per_s);
        if self.amps.mag() > 1e-3 {
            self.rested_s = 0;
            self.last_way = self.amps < 0.0;
        } else {
            self.amps = 0.0;
            self.rested_s = self.rested_s.saturating_add(1);
        }
    }

    /// Proportional and integral control of the liner.
    fn steer(&mut self, r: &Readings, scale: f32) {
        // A tired charger sags before it trips, and on 5 V the driver chip gives up below 4.5.
        // Back off, and creep up again over ten minutes.
        let sagging = if scale == 1.0 { r.supply_v < 7.8 } else { r.supply_v < 4.65 };
        if self.driving && sagging {
            self.charger = (self.charger - 0.05).max(0.3);
        } else {
            self.charger = (self.charger + 0.001).min(1.0);
        }
        let (cool, warm) = (self.t.cool_max_a * scale * self.charger, self.t.warm_max_a * scale * self.charger);
        let e = self.liner_c() - self.target_c();
        let step = self.t.kp * e / self.t.ti_s;
        let u = self.t.kp * e + self.integral;
        if (u < cool || e < 0.0) && (u > -warm || e > 0.0) {
            self.integral = (self.integral + step).clamp(-warm, cool);
        }
        let u = (self.t.kp * e + self.integral).clamp(-warm, cool);
        self.driving = if self.driving { u.mag() > self.t.idle_a.0 } else { u.mag() > self.t.idle_a.1 };
        self.drive(if self.driving { u } else { 0.0 });
    }

    /// Fans off when there's next to nothing to carry away, which is most of the year indoors.
    fn fan_for(&self, amps: f32) -> f32 {
        let i = amps.mag();
        let on = if self.fan > 0.0 { i > 0.12 } else { i > 0.18 };
        let by_current = if on { 0.30 + 0.70 * ((i - 0.15) / 0.75).clamp(0.0, 1.0) } else { 0.0 };
        let by_heat = ((self.sink_c() - 45.0) / 10.0).clamp(0.0, 1.0);
        by_current.max(by_heat)
    }

    /// Works out how much heat the butter is taking: what the module gives the liner, plus what
    /// comes through the foam, less what went into warming the liner itself.
    fn follow_the_heat(&mut self, r: &Readings) {
        let d = &self.t.dish;
        let (tl, th) = (self.liner_c(), self.sink_c());
        let i = if self.last_way { -r.amps } else { r.amps };
        let joule = i * i * d.ohms;
        let pumped = d.seebeck * (tl + 273.15) * i - 0.5 * joule - d.leak_wk * (th - tl);
        let dumped = pumped + d.seebeck * (th - tl) * i + joule;
        let room = th - dumped * if self.fan > 0.0 { d.sink_blown_kw } else { d.sink_still_kw };
        let per_s = self.liner_past.ago(120).map_or(0.0, |then| (tl - then) / 120.0);
        let soak = d.loss_wk * (room - tl) - pumped - d.liner_jk * per_s;
        self.soak_w += (soak - self.soak_w) / 120.0;
    }

    /// A block from the fridge soaks up several watts for an hour or two. While it does, hold the
    /// liner warmer than the dial says, but still well short of melting anything.
    fn thaw(&mut self, thaw_s: u32) -> u32 {
        let (start, end) = self.t.thaw_w;
        let extra = self.soak_w();
        self.soak_s.0 = if extra > start { self.soak_s.0 + 1 } else { 0 };
        self.soak_s.1 = if extra < end { self.soak_s.1 + 1 } else { 0 };
        if self.soak_s.1 > 600 { self.thaw_armed = true }
        if thaw_s > 0 {
            if thaw_s == 1 { self.usual_w = self.soak_w }
            return if self.soak_s.1 > 300 { 0 } else { thaw_s - 1 };
        }
        if self.soak_s.0 == 0 { self.usual_w += extra / 3600.0 }
        if self.thaw_armed && self.soak_s.0 > 420 && self.dial.set_c() < self.t.thaw_c - 0.5 {
            self.thaw_armed = false;
            return self.t.thaw_s;
        }
        0
    }

    /// Anything that should stop it, after giving each a fair chance to be a blip.
    fn trouble(&mut self, r: &Readings) -> Option<Fault> {
        let i = self.amps.mag();
        let learning = matches!(self.mode, Mode::Learning { .. });
        let sink = if learning { self.seen[0].0.max(self.seen[1].0) } else { self.sink_c() };
        let fan_should_turn = self.fan >= 0.30;
        let climbed = self.sink_past.ago(600).map_or(0.0, |then| self.sink_c() - then);
        let steady = self.amps_past.full() && self.amps_past.spread() < 0.15;
        let checks: [(Fault, bool, u32); 7] = [
            (Fault::SensorLost, self.seen.iter().any(|s| s.1 > 0), self.t.sensor_lost_s),
            (Fault::SinkHot, sink > self.t.sink_max_c, 2),
            (Fault::LinerHot, !learning && self.last_way && self.rested_s < 300 && self.liner_c() > self.t.liner_max_c && self.liner_c() > self.target_c() + 2.0, 5),
            (Fault::FanStopped, fan_should_turn && r.fan_rpm < self.t.fan_min_rpm, 8),
            (Fault::Driver, !r.driver_ok || r.amps > i + 0.5, 3),
            (Fault::NoCurrent, i > 0.3 && r.amps < 0.1, 5),
            (Fault::HeatStuck, !learning && fan_should_turn && steady && self.amps > 0.1 && climbed > self.t.stuck_climb_k && self.sink_c() > 35.0, 5),
        ];
        let mut found = None;
        for (f, now, patience) in checks {
            let n = &mut self.bad[usize::from(f.code())];
            *n = if now { *n + 1 } else { 0 };
            if *n >= patience && found.is_none() { found = Some(f); }
        }
        found
    }
}
