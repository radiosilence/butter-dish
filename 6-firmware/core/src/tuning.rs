//! Every number worth arguing about, in one place.

/// Limits and gains. [`Tuning::REV_A`] is what ships.
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    /// Dial range, degrees C.
    pub dial_c: (f32, f32),
    /// Proportional gain, amps per kelvin of error.
    pub kp: f32,
    /// Integral time, seconds.
    pub ti_s: f32,
    /// Most current when cooling, amps.
    pub cool_max_a: f32,
    /// Most current when warming, amps.
    pub warm_max_a: f32,
    /// Fastest change of current, amps a second. Peltier junctions crack if they're shocked.
    pub slew_a_per_s: f32,
    /// The driver wakes above the second figure and sleeps below the first. Asleep, its outputs
    /// float: holding them low would short the module and let it leak more heat.
    pub idle_a: (f32, f32),
    /// Shortest rest between cooling and warming, seconds.
    pub rest_s: u32,
    /// Below this the charger never agreed to 9 V, so everything runs at half current.
    pub nine_volts_above: f32,
    /// More than this isn't the 9 V that was asked for, so stop.
    pub volts_max: f32,

    /// Liner target while a cold block warms through, degrees C, and for how long at most.
    pub thaw_c: f32,
    pub thaw_s: u32,
    /// It starts once the butter has soaked up more than the first figure for seven minutes, which
    /// is longer than most people leave the lid off, and ends when it takes less than the second.
    /// Watts above what's usual for this dish.
    pub thaw_w: (f32, f32),
    /// How the dish itself behaves, for working out where the heat goes.
    pub dish: DishFigures,

    /// Stop above this heatsink temperature, degrees C.
    pub sink_max_c: f32,
    /// Stop above this liner temperature while warming, degrees C.
    pub liner_max_c: f32,
    /// Stop if a sensor says nothing sensible for this long, seconds.
    pub sensor_lost_s: u32,
    /// Stop if the heatsink climbs this many kelvin in ten minutes although the current has been
    /// steady for twenty: the vents are covered or it has come loose. With air moving it
    /// settles in five.
    pub stuck_climb_k: f32,
    /// Slowest a fan may turn once it's asked for 30 % or more, rpm.
    pub fan_min_rpm: f32,
}

impl Tuning {
    pub const REV_A: Tuning = Tuning {
        dial_c: (15.0, 21.0),
        kp: 0.4,
        ti_s: 400.0,
        cool_max_a: 1.2,
        warm_max_a: 0.7,
        slew_a_per_s: 0.1,
        idle_a: (0.04, 0.08),
        rest_s: 60,
        nine_volts_above: 7.5,
        volts_max: 10.5,
        thaw_c: 22.0,
        thaw_s: 105 * 60,
        thaw_w: (3.0, 1.2),
        dish: DishFigures { seebeck: 0.051, ohms: 4.3, leak_wk: 0.251, liner_jk: 370.0, loss_wk: 0.10, sink_still_kw: 4.5, sink_blown_kw: 0.9 },
        sink_max_c: 65.0,
        liner_max_c: 26.0,
        sensor_lost_s: 10,
        stuck_climb_k: 3.0,
        fan_min_rpm: 400.0,
    };
}

/// Calculated or from the TEC1-12703 data sheet. Ten percent either way does no harm.
#[derive(Clone, Copy, Debug)]
pub struct DishFigures {
    /// Module voltage per kelvin across it.
    pub seebeck: f32,
    pub ohms: f32,
    /// Heat that leaks straight back through the module, W/K.
    pub leak_wk: f32,
    /// Heat capacity of the pans, tray and block, J/K.
    pub liner_jk: f32,
    /// Heat through the insulation, W/K.
    pub loss_wk: f32,
    /// Heatsink to room without and with the fans, K/W.
    pub sink_still_kw: f32,
    pub sink_blown_kw: f32,
}
