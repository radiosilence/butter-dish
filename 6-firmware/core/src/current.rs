//! The inner loop: asks for a current, gets a duty cycle.
//!
//! A Peltier module is a resistor in series with a small battery whose voltage follows the
//! temperature across it, so a feed-forward guess gets close and a slow integrator does the rest.
use crate::Float;

/// What the driver chip should do for the next hundredth of a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    /// Supply switch closed and driver awake.
    pub on: bool,
    /// Direction pin: `false` cools the butter, `true` warms it.
    pub warm: bool,
    /// 0.0 to 1.0.
    pub duty: f32,
}

impl Drive {
    pub const OFF: Drive = Drive { on: false, warm: false, duty: 0.0 };
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Off { ticks: u32 },
    Waking { ticks: u32, warm: bool },
    Driving { warm: bool },
}

/// Runs at 100 Hz.
#[derive(Clone, Debug)]
pub struct CurrentLoop {
    phase: Phase,
    trim_v: f32,
}

impl Default for CurrentLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl CurrentLoop {
    /// Module, coil and the driver's own switches, ohms.
    const LOOP_OHMS: f32 = 5.5;
    /// Volts of correction per amp of error, per second.
    const KI: f32 = 6.0;
    const MAX_DUTY: f32 = 0.95;
    /// The supply switch closes gently to spare the charger, so give it 30 ms.
    const WAKE_TICKS: u32 = 3;
    /// Let the coil and capacitors empty before the direction pin moves.
    const REST_TICKS: u32 = 10;

    pub const fn new() -> Self {
        Self { phase: Phase::Off { ticks: Self::REST_TICKS }, trim_v: 0.0 }
    }

    /// `want_a` is positive to cool and negative to warm. `measured_a` has no sign: the sense pin
    /// can't tell which way round the bridge is.
    pub fn step(&mut self, want_a: f32, measured_a: f32, supply_v: f32, dt_s: f32) -> Drive {
        let warm = want_a < 0.0;
        let want = want_a.mag();
        self.phase = match self.phase {
            _ if want < 1e-3 => match self.phase {
                Phase::Off { ticks } => Phase::Off { ticks: ticks.saturating_add(1) },
                _ => Phase::Off { ticks: 0 },
            },
            Phase::Off { ticks } if ticks < Self::REST_TICKS => Phase::Off { ticks: ticks + 1 },
            Phase::Off { .. } => Phase::Waking { ticks: 0, warm },
            Phase::Waking { warm: w, .. } | Phase::Driving { warm: w } if w != warm => Phase::Off { ticks: 0 },
            Phase::Waking { ticks, warm } if ticks + 1 < Self::WAKE_TICKS => Phase::Waking { ticks: ticks + 1, warm },
            Phase::Waking { warm, .. } | Phase::Driving { warm } => Phase::Driving { warm },
        };
        match self.phase {
            Phase::Off { .. } => {
                self.trim_v = 0.0;
                Drive::OFF
            }
            Phase::Waking { warm, .. } => Drive { on: true, warm, duty: 0.0 },
            Phase::Driving { warm } => {
                let supply = supply_v.max(4.0);
                let error = want - measured_a;
                let duty = (want * Self::LOOP_OHMS + self.trim_v) / supply;
                // Only wind the integrator when the output can still follow it.
                if (duty < Self::MAX_DUTY || error < 0.0) && (duty > 0.0 || error > 0.0) {
                    self.trim_v = (self.trim_v + Self::KI * error * dt_s).clamp(-5.0, 5.0);
                }
                Drive { on: true, warm, duty: duty.clamp(0.0, Self::MAX_DUTY) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Module with 5 ohms and a back voltage, behind the coil: settles within a few milliseconds.
    fn load(d: Drive, supply: f32, back_v: f32) -> f32 {
        if d.on { ((d.duty * supply - back_v) / 5.0).max(0.0) } else { 0.0 }
    }

    #[test]
    fn settles_on_the_asked_current() {
        for (want, back) in [(0.7, 1.4), (1.2, 0.0), (0.1, 0.5), (-0.7, -0.6)] {
            let mut c = CurrentLoop::new();
            let mut i = 0.0;
            for _ in 0..400 { i = load(c.step(want, i, 9.0, 0.01), 9.0, back); }
            assert!((i - f32::abs(want)).abs() < 0.02, "{want} A gave {i} A");
        }
    }

    #[test]
    fn never_reverses_under_load() {
        let mut c = CurrentLoop::new();
        let mut i = 0.0;
        for _ in 0..100 { i = load(c.step(1.0, i, 9.0, 0.01), 9.0, 0.0); }
        assert!(i > 0.9);
        let mut quiet = 0;
        for _ in 0..100 {
            let d = c.step(-0.5, i, 9.0, 0.01);
            if d.warm && d.duty > 0.0 { break; }
            assert!(!d.warm || d.duty == 0.0);
            quiet += 1;
            i = load(d, 9.0, 0.0);
        }
        assert!(quiet >= 10, "only {quiet} ticks of rest");
    }

    #[test]
    fn zero_means_off() {
        let mut c = CurrentLoop::new();
        for _ in 0..50 { c.step(1.0, 1.0, 9.0, 0.01); }
        assert_eq!(c.step(0.0, 1.0, 9.0, 0.01), Drive::OFF);
    }
}
