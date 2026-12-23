//! The brass dial: a 10 k potentiometer read as a fraction of its supply.
use crate::{Float, Tuning};

/// Turns a noisy fraction into a steady set-point.
#[derive(Clone, Debug)]
pub struct Dial {
    range: (f32, f32),
    smooth: Option<f32>,
    set_c: f32,
    /// Seconds since the set-point last moved.
    still_s: u32,
}

impl Dial {
    /// Steps smaller than this are noise, not a hand.
    const DEADBAND_C: f32 = 0.12;

    pub fn new(t: &Tuning) -> Self {
        Self { range: t.dial_c, smooth: None, set_c: 0.5 * (t.dial_c.0 + t.dial_c.1), still_s: u32::MAX }
    }

    /// Feed one reading a second, 0.0 at the cool end and 1.0 at the warm end.
    pub fn update(&mut self, fraction: f32) -> f32 {
        let f = fraction.clamp(0.0, 1.0);
        // The last few percent of a cheap pot's track do nothing, so stretch the middle.
        let f = ((f - 0.03) / 0.94).clamp(0.0, 1.0);
        let raw = self.range.0 + f * (self.range.1 - self.range.0);
        let first = self.smooth.is_none();
        let s = self.smooth.map_or(raw, |s| s + 0.5 * (raw - s));
        self.smooth = Some(s);
        if first || (s - self.set_c).mag() > Self::DEADBAND_C {
            self.set_c = s;
            self.still_s = if first { u32::MAX } else { 0 };
        } else {
            self.still_s = self.still_s.saturating_add(1);
        }
        self.set_c
    }

    pub fn set_c(&self) -> f32 {
        self.set_c
    }

    /// Set-point as 0.0 to 1.0 of the range, for showing on the light bar.
    pub fn level(&self) -> f32 {
        (self.set_c - self.range.0) / (self.range.1 - self.range.0)
    }

    /// True for a few seconds after someone turns it.
    pub fn just_turned(&self) -> bool {
        self.still_s < 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_and_middle() {
        let mut d = Dial::new(&Tuning::REV_A);
        assert_eq!(d.update(0.0), 15.0);
        for _ in 0..20 { d.update(1.0); }
        assert!((d.set_c() - 21.0).abs() < 0.13);
        for _ in 0..20 { d.update(0.5); }
        assert!((d.set_c() - 18.0).abs() < 0.13);
    }

    #[test]
    fn noise_does_not_move_it() {
        let mut d = Dial::new(&Tuning::REV_A);
        d.update(0.5);
        let set = d.set_c();
        for i in 0..1000 { d.update(0.5 + if i % 2 == 0 { 0.008 } else { -0.008 }); }
        assert_eq!(d.set_c(), set);
        assert!(!d.just_turned());
        for _ in 0..3 { d.update(0.7); }
        assert!(d.just_turned());
    }
}
