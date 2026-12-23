//! `butter-sim day LOW HIGH SET` prints a simulated day as CSV: plugged in at 06:00, a block from
//! the fridge at 07:00, the lid off for a few minutes at breakfast, lunch and dinner.
//! `butter-sim hold ROOM SET` prints where it settles in a steady room.
//! `butter-sim rough COUNT` runs that many roughly made dishes for a day each, one line apiece.
use butter_sim::{Butter, Dish, weather};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, d: f64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    match args.first().map(String::as_str) {
        Some("day") => {
            let (lo, hi, set) = (num(1, 17.0), num(2, 36.0), num(3, 18.0));
            let mut d = Dish::settled_in(weather(6.0, lo, hi));
            d.dial = 0.03 + 0.94 * (set - 15.0) / 6.0;
            println!("hour,room_c,liner_c,butter_min_c,butter_mean_c,butter_max_c,sink_c,module_a,fan,usb_w,soak_w,lit");
            let mut fan_h = 0.0;
            for s in 0..26 * 3600u64 {
                let h = 6.0 + s as f64 / 3600.0;
                d.room = weather(h, lo, hi);
                if s == 3600 { d.butter = Some(Butter::at(5.0)); }
                d.lid_off = [(9.0, 9.1), (13.0, 13.1), (19.0, 19.15)].iter().any(|&(a, b)| h >= a && h < b);
                d.second();
                fan_h += f64::from(d.orders.fan > 0.0) / 3600.0;
                if s % 300 == 0 {
                    let (n, m, x) = d.butter.as_ref().map_or((f64::NAN, f64::NAN, f64::NAN), |b| (b.min(), b.mean(), b.max()));
                    println!("{h:.3},{:.2},{:.2},{n:.2},{m:.2},{x:.2},{:.2},{:.3},{:.2},{:.2},{:.2},{:?}", d.room, d.liner, d.sink, d.amps, d.orders.fan, d.usb_w, d.brain.soak_w(), d.orders.scene);
                }
            }
            eprintln!("{:.1} Wh in 26 h, fans on for {fan_h:.1} h, stopped: {:?}", d.joules / 3600.0, d.stopped());
        }
        Some("hold") => {
            let (room, set) = (num(1, 25.0), num(2, 18.0));
            let mut d = Dish::settled_in(room);
            d.dial = 0.03 + 0.94 * (set - 15.0) / 6.0;
            d.butter = Some(Butter::at(set));
            d.run(6 * 3600);
            let (j, n) = (d.joules, 3600);
            d.run(n);
            let b = d.butter.as_ref().unwrap();
            println!("room {room:5.1}  liner {:5.2}  butter {:5.2} to {:5.2}  sink {:5.1}  {:5.2} A  fan {:3.0} %  {:5.2} W from USB  stopped {:?}",
                d.liner, b.min(), b.max(), d.sink, d.amps, d.orders.fan * 100.0, (d.joules - j) / n as f64, d.stopped());
        }
        Some("rough") => {
            println!("dish,room_low_c,room_high_c,set_c,soft_after_h,thaws,coolest_c,warmest_c,wh_a_day,hottest_sink_c,stopped");
            for n in 0..num(1, 20.0) as u64 {
                let (mut d, lo, hi, set) = Dish::rough(n);
                d.run(2300);
                d.butter = Some(Butter::coarse(5.0));
                let (mut soft, mut thaws, mut was, mut cool, mut warm, mut sink) = (None, 0, false, f64::MAX, f64::MIN, 0.0f64);
                let from = d.joules;
                for s in 0..24 * 3600 {
                    d.room = weather(18.6 + s as f64 / 3600.0, lo, hi);
                    d.second();
                    let b = d.butter.as_ref().unwrap();
                    if soft.is_none() && b.mean() > 15.0 { soft = Some(s as f64 / 3600.0) }
                    let now = matches!(d.brain.mode(), butter_core::Mode::Run { thaw_s: 1.. });
                    if now && !was { thaws += 1 }
                    was = now;
                    if s > 5 * 3600 { cool = cool.min(b.min() - set); warm = warm.max(b.max() - set) }
                    sink = sink.max(d.sink);
                }
                println!("{n},{lo:.1},{hi:.1},{set:.1},{:.2},{thaws},{cool:.2},{warm:.2},{:.1},{sink:.1},{:?}", soft.unwrap_or(f64::NAN), (d.joules - from) / 3600.0, d.stopped());
            }
        }
        _ => eprintln!("usage: butter-sim day LOW HIGH SET | butter-sim hold ROOM SET | butter-sim rough COUNT"),
    }
}
