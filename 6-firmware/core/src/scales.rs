//! What a voltage on each analogue pin means. The two boards differ only here and in the fan signal.

#[derive(Clone, Copy, Debug)]
pub struct Scales {
    /// Volts on the current pin for each amp through the module.
    pub sense_v_per_a: f32,
    /// Supply volts for each volt on the supply pin.
    pub supply_ratio: f32,
    /// The dial's top end, after the divider that keeps it inside the converter's range.
    pub dial_full_mv: f32,
    /// The board turns the fan signal over with a transistor, so a high pin stops the fans.
    pub fan_inverted: bool,
}

impl Scales {
    /// The circuit board: 2.0 k on IPROPI, 100 k over 10 k on the supply, 33 k over 100 k on the dial.
    pub const REV_A: Scales = Scales { sense_v_per_a: 2.0, supply_ratio: 11.0, dial_full_mv: 3300.0 * 100.0 / 133.0, fan_inverted: true };
    /// Bought modules on a bench: a Pololu 4036 driver carrier with 2.5 k on its current pin.
    pub const BENCH: Scales = Scales { sense_v_per_a: 2.5, fan_inverted: false, ..Scales::REV_A };

    /// Most current the converter can tell apart: it runs out of range at 2.5 V.
    pub fn full_scale_a(&self) -> f32 {
        2.5 / self.sense_v_per_a
    }
    pub fn amps(&self, millivolts: f32) -> f32 {
        millivolts / 1000.0 / self.sense_v_per_a
    }
    pub fn supply_v(&self, millivolts: f32) -> f32 {
        millivolts / 1000.0 * self.supply_ratio
    }
    /// How far round the dial is, 0.0 to 1.0.
    pub fn dial(&self, millivolts: f32) -> f32 {
        millivolts / self.dial_full_mv
    }
    /// Compare value for a fan speed out of `steps`.
    pub fn duty(&self, fan: f32, steps: u32) -> u32 {
        let f = fan.clamp(0.0, 1.0);
        let f = if self.fan_inverted { 1.0 - f } else { f };
        (f * steps as f32 + 0.5) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nine_volts_and_one_amp() {
        let s = Scales::REV_A;
        assert!((s.supply_v(818.2) - 9.0).abs() < 0.01);
        assert_eq!(s.amps(2000.0), 1.0);
        assert!(s.full_scale_a() > 1.2);
        // A charger gone wrong can give 20 V, and that has to be readable too.
        assert!(s.supply_v(2500.0) > 21.0);
        assert!((s.dial(2481.2) - 1.0).abs() < 1e-3);
        assert!(s.dial_full_mv < 2500.0);
    }

    #[test]
    fn a_dead_pin_means_full_blast_on_rev_a() {
        let s = Scales::REV_A;
        assert_eq!((s.duty(0.0, 2048), s.duty(1.0, 2048), s.duty(0.25, 2048)), (2048, 0, 1536));
        assert_eq!((Scales::BENCH.duty(0.0, 2048), Scales::BENCH.duty(1.0, 2048)), (0, 2048));
    }
}
