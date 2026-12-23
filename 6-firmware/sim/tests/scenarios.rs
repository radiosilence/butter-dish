//! What the dish should do on good days and bad ones. Same code as the firmware runs.
use butter_core::{Bench, Fault, Learnt, Mode};
use butter_sim::{Butter, Dish, weather};

const HOUR: u64 = 3600;

fn dial(c: f64) -> f64 {
    0.03 + 0.94 * (c - 15.0) / 6.0
}

/// First run, empty: it has to work out which sensor is which and which way round the module is
/// wired, in any room, on a good charger or a poor one, with sensors half a degree out.
#[test]
fn works_out_its_own_wiring() {
    for order in [0, 1] {
        for backwards in [false, true] {
            for (room, supply) in [(-5.0, 9.0), (5.0, 9.0), (21.0, 9.0), (21.0, 4.9), (40.0, 9.0)] {
                let mut d = Dish::new(room);
                d.liner_sensor = order;
                d.broken.wired_backwards = backwards;
                d.supply_v = supply;
                d.offsets = (0.5, -0.5);
                d.run(460);
                assert_eq!(d.brain.learnt(), Some(Learnt { liner_is: order, backwards }), "room {room}, supply {supply}");
                d.run(3 * HOUR);
                assert_eq!(d.stopped(), None);
                assert!((d.liner - 17.5).abs() < 1.5, "room {room}, supply {supply}, backwards {backwards}: liner {:.1}", d.liner);
            }
        }
    }
}

/// With nothing plugged in there's nothing to learn from, so it says so.
#[test]
fn does_not_guess() {
    let mut d = Dish::new(21.0);
    d.broken.module_unplugged = true;
    let (why, _, _) = until_stopped(&mut d, 900);
    assert!(matches!(why, Some(Fault::NoCurrent | Fault::SensorsUnclear)), "{why:?}");
}

/// Holds the butter close to the dial everywhere people live, without stopping.
#[test]
fn holds_in_any_room_from_minus_five_to_fifty() {
    for (room, set) in [(-5.0, 18.0), (5.0, 21.0), (18.0, 18.0), (25.0, 15.0), (30.0, 18.0), (40.0, 18.0), (45.0, 16.0), (50.0, 18.0)] {
        let mut d = Dish::settled_in(room);
        d.dial = dial(set);
        d.butter = Some(Butter::at(set));
        d.run(8 * HOUR);
        let b = d.butter.as_ref().unwrap();
        assert_eq!(d.stopped(), None, "room {room}");
        assert!(b.min() > set - 1.2 && b.max() < set + 1.8, "room {room}, set {set}: butter {:.1} to {:.1}", b.min(), b.max());
    }
}

/// A sensor that reads half a degree out shifts the butter by half a degree, and no more.
#[test]
fn sensor_error_passes_straight_through() {
    let settle = |off: f64| {
        let mut d = Dish::settled_in(30.0);
        d.offsets = (off, 0.0);
        d.butter = Some(Butter::at(18.0));
        d.run(12 * HOUR);
        d.butter.unwrap().mean()
    };
    let spread = settle(-0.5) - settle(0.5);
    assert!((0.8..1.2).contains(&spread), "{spread:.2}");
}

/// A hot day with a cold block at breakfast: soft in a bit over an hour, never near melting. With
/// the lid off at lunch the top of the block warms a few degrees, and has to come back down.
#[test]
fn a_whole_hot_day() {
    let mut d = Dish::settled_in(weather(6.0, 17.0, 36.0));
    d.dial = dial(18.0);
    let mut soft_after = None;
    let mut since_lid = 0u32;
    for s in 0..26 * HOUR {
        let h = 6.0 + s as f64 / 3600.0;
        d.room = weather(h, 17.0, 36.0);
        if s == HOUR { d.butter = Some(Butter::at(5.0)); }
        d.lid_off = [(9.0, 9.1), (13.0, 13.1), (19.0, 19.15)].iter().any(|&(a, b)| h >= a && h < b);
        since_lid = if d.lid_off { 0 } else { since_lid + 1 };
        d.second();
        if let Some(b) = &d.butter {
            assert!(b.max() < 24.0, "{:.1} C at {h:.2}", b.max());
            if soft_after.is_none() && b.mean() > 15.0 { soft_after = Some(h - 7.0); }
            if h > 11.0 && since_lid > 1200 { assert!(b.min() > 16.5 && b.max() < 19.7, "{:.1} to {:.1} at {h:.2}", b.min(), b.max()); }
        }
    }
    assert_eq!(d.stopped(), None);
    let soft = soft_after.unwrap();
    assert!(soft < 1.3, "took {soft:.2} h to soften");
    assert!(d.joules / 3600.0 < 45.0);
}

/// Lifting the lid in a chilly kitchen mustn't pass for a block out of the fridge.
#[test]
fn a_few_minutes_without_the_lid_change_nothing_much() {
    for room in [12.0, 30.0] {
        let mut d = Dish::settled_in(room);
        d.butter = Some(Butter::at(18.0));
        d.run(3 * HOUR);
        d.lid_off = true;
        d.run(360);
        d.lid_off = false;
        for _ in 0..HOUR { d.second(); assert!(d.brain.target_c() < 18.5, "room {room}"); }
        let b = d.butter.unwrap();
        assert!(b.mean() > 17.0 && b.max() < 19.7);
    }
}

/// Turning the dial right round doesn't send the liner far past the new mark.
#[test]
fn turning_the_dial_does_not_overshoot() {
    let mut d = Dish::settled_in(25.0);
    d.dial = dial(21.0);
    d.butter = Some(Butter::at(21.0));
    d.run(3 * HOUR);
    d.dial = dial(15.0);
    let mut lowest = 99.0f64;
    for _ in 0..4 * HOUR { d.second(); lowest = lowest.min(d.liner); }
    assert!(lowest > 13.8, "{lowest:.2}");
    assert_eq!(d.stopped(), None);
}

/// On an old 5 V plug it runs at half current and still copes with a warm room.
#[test]
fn five_volts_is_enough_for_a_warm_room() {
    let mut d = Dish::settled_in(30.0);
    d.supply_v = 4.9;
    d.butter = Some(Butter::at(18.0));
    let mut most = 0.0f64;
    for _ in 0..8 * HOUR { d.second(); most = most.max(d.amps.abs()); }
    assert_eq!(d.stopped(), None);
    assert!(d.butter.unwrap().max() < 19.5);
    assert!(most < 0.65);
}

/// Something upstream goes wrong and 20 V arrives, at power-up or later on. The Peltier's supply
/// must never close on it, or must open within seconds.
#[test]
fn twenty_volts_is_refused() {
    let mut d = Dish::settled_in(30.0);
    d.supply_v = 20.0;
    d.volts = 20.0;
    for _ in 0..60 { d.second(); assert_eq!(d.amps, 0.0); }
    assert_eq!(d.stopped(), Some(Fault::TooManyVolts));

    let mut d = running(30.0);
    d.supply_v = 20.0;
    let (why, secs, _) = until_stopped(&mut d, 60);
    assert_eq!(why, Some(Fault::TooManyVolts));
    assert!(secs <= 4, "{secs} s");
    stays_dead(&mut d);
}

/// A long thin cable drops a volt or more. It should ease off rather than trip the charger, and
/// settle down instead of hunting.
#[test]
fn eases_off_on_a_poor_cable() {
    for (volts, ohms, room, floor) in [(9.0, 1.6, 45.0, 7.5), (5.0, 1.0, 34.0, 4.5)] {
        let mut d = Dish::settled_in(room);
        d.supply_v = volts;
        d.broken.cable_ohms = ohms;
        d.butter = Some(Butter::at(18.0));
        d.run(4 * HOUR);
        let (mut lo, mut hi, mut least) = (f64::MAX, f64::MIN, f64::MAX);
        for _ in 0..4 * HOUR { d.second(); lo = lo.min(d.amps); hi = hi.max(d.amps); least = least.min(d.volts); }
        assert_eq!(d.stopped(), None, "{volts} V");
        assert!(least > floor && hi - lo < 0.25, "{volts} V: down to {least:.2} V, {lo:.2} to {hi:.2} A");
        let b = d.butter.unwrap().max();
        assert!(b < 22.5, "{volts} V: butter {b:.1}");
    }
}

/// One garbled reading in ten is a nuisance, not an emergency.
#[test]
fn a_noisy_sensor_wire_does_not_stop_it() {
    let mut d = Dish::settled_in(35.0);
    d.broken.noise = 0.1;
    d.butter = Some(Butter::at(18.0));
    d.run(24 * HOUR);
    assert_eq!(d.stopped(), None);
    assert!(d.butter.unwrap().max() < 19.5);
}

/// Bench tests end by themselves and hand back to normal running.
#[test]
fn bench_tests_end() {
    for what in [Bench::Cool, Bench::Warm, Bench::Fans] {
        let mut d = Dish::settled_in(21.0);
        d.run(60);
        d.brain.bench(what);
        d.run(5);
        assert!(matches!(d.brain.mode(), Mode::Bench { .. }));
        d.run(60);
        assert!(matches!(d.brain.mode(), Mode::Run { .. }), "{what:?}");
    }
}

/// Runs until it stops. Returns the reason, how long it took and the hottest butter or liner seen.
fn until_stopped(d: &mut Dish, limit: u64) -> (Option<Fault>, u64, f64) {
    let mut hot = f64::MIN;
    for s in 0..limit {
        d.second();
        hot = hot.max(d.butter.as_ref().map_or(d.liner, Butter::max));
        if let Some(f) = d.stopped() { return (Some(f), s, hot); }
    }
    (None, limit, hot)
}

fn running(room: f64) -> Dish {
    let mut d = Dish::settled_in(room);
    d.butter = Some(Butter::at(18.0));
    d.run(3 * HOUR);
    assert_eq!(d.stopped(), None);
    d
}

/// After any stop: no current ever again until the plug is pulled.
fn stays_dead(d: &mut Dish) {
    for _ in 0..2 * HOUR { d.second(); assert_eq!(d.amps, 0.0); }
    assert!(d.stopped().is_some());
}

#[test]
fn a_dead_sensor_stops_it_in_seconds() {
    for n in [0, 1] {
        let mut d = running(35.0);
        d.broken.sensor_out = Some(n);
        let (why, secs, _) = until_stopped(&mut d, 60);
        assert_eq!(why, Some(Fault::SensorLost));
        assert!(secs <= 12, "{secs} s");
        stays_dead(&mut d);
    }
}

#[test]
fn a_seized_fan_stops_it() {
    let mut d = running(35.0);
    d.broken.fan_a_seized = true;
    let (why, secs, _) = until_stopped(&mut d, 120);
    assert_eq!(why, Some(Fault::FanStopped));
    assert!(secs <= 12);
    stays_dead(&mut d);
}

/// Nothing watches fan B. The dish should cope on one fan in a hot kitchen all the same.
#[test]
fn one_good_fan_is_enough_at_thirty_five() {
    let mut d = running(35.0);
    d.broken.fan_b_seized = true;
    d.run(12 * HOUR);
    assert_eq!(d.stopped(), None);
    assert!(d.sink < 55.0, "sink {:.0}", d.sink);
    assert!(d.butter.unwrap().max() < 19.5);
}

/// A tea towel over the vents in a hot kitchen. It has to notice before anything gets hot enough
/// to hurt, whichever check gets there first.
#[test]
fn covered_vents_stop_it() {
    let mut d = running(38.0);
    d.broken.vents_covered = true;
    let mut hottest = 0.0f64;
    for _ in 0..6 * HOUR { d.second(); hottest = hottest.max(d.sink); if d.stopped().is_some() { break; } }
    assert!(matches!(d.stopped(), Some(Fault::HeatStuck | Fault::SinkHot)), "{:?} at {:.0} C", d.stopped(), d.sink);
    assert!(hottest < 68.0, "{hottest:.0}");
}

/// The driver letting everything through is caught by the current reading, and the second switch
/// cuts its supply.
#[test]
fn a_stuck_driver_is_cut_off() {
    for room in [30.0, 5.0] {
        let mut d = running(room);
        d.broken.driver_stuck = true;
        let (why, secs, hot) = until_stopped(&mut d, 60);
        assert_eq!(why, Some(Fault::Driver), "room {room}");
        assert!(secs <= 6 && hot < 21.0);
        stays_dead(&mut d);
    }
}

#[test]
fn a_loose_plug_is_noticed() {
    let mut d = running(35.0);
    d.broken.module_unplugged = true;
    let (why, secs, _) = until_stopped(&mut d, 60);
    assert_eq!(why, Some(Fault::NoCurrent));
    assert!(secs <= 10);
}

/// If the program hangs, nothing is driven, so the butter just drifts to room temperature.
#[test]
fn a_hang_is_harmless() {
    let mut d = running(38.0);
    d.broken.hung = true;
    d.run(12 * HOUR);
    assert!(d.liner < 38.5 && d.sink < 40.0);
}

/// Power cuts are routine: it carries on without having to learn anything again.
#[test]
fn a_power_cut_costs_nothing() {
    let mut d = running(35.0);
    d.power_cycle();
    d.run(30);
    assert!(matches!(d.brain.mode(), Mode::Run { .. }));
    d.run(HOUR);
    assert_eq!(d.stopped(), None);
    assert!(d.butter.unwrap().max() < 19.5);
}

/// No two builds come out the same: modules vary by a tenth, home-cut foam and hand-spread paste by
/// a lot more. A hundred and twenty made-up ones each learn their wiring, bring round a cold block,
/// hold it through a night and a hot day, and none may stop or let the butter out of range.
#[test]
fn a_hundred_and_twenty_rough_builds() {
    let halves: Vec<_> = (0..2).map(|half| std::thread::spawn(move || {
        for n in (half..120).step_by(2) {
            let (mut d, lo, hi, set) = Dish::rough(n);
            let what = format!("dish {n}, room {lo:.0} to {hi:.0}, set {set:.1}, {:?}", d.build);
            d.run(500);
            assert_eq!(d.brain.learnt(), Some(Learnt { liner_is: d.liner_sensor, backwards: d.broken.wired_backwards }), "{what}");
            d.run(1800);
            d.butter = Some(Butter::coarse(5.0));
            for s in 0..24 * HOUR {
                d.room = weather(18.6 + s as f64 / 3600.0, lo, hi);
                d.second();
                assert_eq!(d.stopped(), None, "after {s} s: {what}");
                let b = d.butter.as_ref().unwrap();
                assert!(b.max() < 23.6, "{:.1} C after {s} s: {what}", b.max());
                if s > 5 * HOUR { assert!(b.min() > set - 1.6 && b.max() < set + 2.0, "{:.1} to {:.1} after {s} s: {what}", b.min(), b.max()); }
            }
        }
    })).collect();
    for h in halves { h.join().unwrap(); }
}
