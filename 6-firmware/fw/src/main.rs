//! Butter dish controller. This file reads pins and moves pins; what to do about it is decided in
//! `butter-core`, which runs unchanged in the simulator.
//!
//! One loop, a thousand turns a second, no interrupts but the fan's tacho. Each turn takes a
//! current reading. Every tenth turn sets the Peltier's current, every fortieth draws the lights,
//! and once a second it reads the sensors, thinks, and tells the watchdog it's still alive.
#![no_std]
#![no_main]

mod pixels;
mod store;
mod tacho;
mod wire;

use butter_core::{Bench, Brain, CurrentLoop, Drive, Mode, Orders, Readings, Scales, Tuning, lights, lights::Scene, onewire};
use esp_backtrace as _;
use esp_hal::{
    analog::adc::{Adc, AdcCalCurve, AdcConfig, Attenuation},
    clock::CpuClock,
    gpio::{DriveMode, Input, InputConfig, Io, Level, Output, OutputConfig, Pull},
    ledc::{
        LSGlobalClkSource, Ledc, LowSpeed,
        channel::{self, ChannelHW, ChannelIFace},
        timer::{self, TimerIFace},
    },
    main,
    peripherals::{ADC1, GPIO7},
    time::{Duration, Instant, Rate},
    timer::timg::{MwdtStage, TimerGroup},
    usb::usb_serial_jtag::UsbSerialJtag,
};
use esp_println::println;

esp_bootloader_esp_idf::esp_app_desc!();

#[cfg(all(feature = "rev-a", feature = "bench"))]
compile_error!("pick one board: rev-a, or bench with --no-default-features");
#[cfg(not(feature = "bench"))]
const BOARD: (Scales, &str) = (Scales::REV_A, "rev A board");
#[cfg(feature = "bench")]
const BOARD: (Scales, &str) = (Scales::BENCH, "bench modules");

/// 80 MHz over 1024 steps: fast enough for the coil, slow enough for the driver chip.
const PELTIER_HZ: u32 = 78_125;
const PELTIER_STEPS: u32 = 1024;
/// What fan makers ask for.
const FAN_HZ: u32 = 25_000;
const FAN_STEPS: u32 = 2048;

/// Any crash ends here: supply switch open, driver asleep, then wait for the watchdog to restart.
#[unsafe(no_mangle)]
fn custom_halt() -> ! {
    // SAFETY: nothing else runs from here on.
    let _off = Output::new(unsafe { GPIO7::steal() }, Level::Low, OutputConfig::default());
    loop {}
}

#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::_80MHz));
    let (scales, board) = BOARD;

    // Power stays off until the first order. R13 holds it off before this line runs.
    let mut power = Output::new(p.GPIO7, Level::Low, OutputConfig::default());
    let mut warm = Output::new(p.GPIO6, Level::Low, OutputConfig::default());
    let fault = Input::new(p.GPIO8, InputConfig::default().with_pull(Pull::Up));

    let mut dog = TimerGroup::new(p.TIMG0).wdt;
    dog.set_timeout(MwdtStage::Stage0, Duration::from_secs(4));
    dog.enable();

    let mut ledc = Ledc::new(p.LEDC);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    let mut peltier_clock = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    peltier_clock
        .configure(timer::config::Config { duty: timer::config::Duty::Duty10Bit, clock_source: timer::LSClockSource::APBClk, frequency: Rate::from_hz(PELTIER_HZ) })
        .expect("78 kHz at 10 bits");
    let mut fan_clock = ledc.timer::<LowSpeed>(timer::Number::Timer1);
    fan_clock
        .configure(timer::config::Config { duty: timer::config::Duty::Duty11Bit, clock_source: timer::LSClockSource::APBClk, frequency: Rate::from_hz(FAN_HZ) })
        .expect("25 kHz at 11 bits");
    let mut peltier = ledc.channel(channel::Number::Channel0, p.GPIO5);
    peltier.configure(channel::config::Config { timer: &peltier_clock, duty_pct: 0, drive_mode: DriveMode::PushPull }).expect("Peltier channel");
    let mut fans = ledc.channel(channel::Number::Channel1, p.GPIO21);
    fans.configure(channel::config::Config { timer: &fan_clock, duty_pct: if scales.fan_inverted { 100 } else { 0 }, drive_mode: DriveMode::PushPull }).expect("fan channel");

    let mut adc_config = AdcConfig::new();
    type Curve = AdcCalCurve<ADC1<'static>>;
    let mut dial_pin = adc_config.enable_pin_with_cal::<_, Curve>(p.GPIO0, Attenuation::_11dB);
    let mut supply_pin = adc_config.enable_pin_with_cal::<_, Curve>(p.GPIO1, Attenuation::_11dB);
    let mut sense_pin = adc_config.enable_pin_with_cal::<_, Curve>(p.GPIO4, Attenuation::_11dB);
    let mut adc = Adc::new(p.ADC1, adc_config);
    macro_rules! millivolts {
        ($pin:expr) => {
            f32::from(nb::block!(adc.read_oneshot(&mut $pin)).unwrap_or(0))
        };
    }

    tacho::start(Io::new(p.IO_MUX), p.GPIO20);
    let mut bus = wire::Bus::new(p.GPIO3);
    let mut bar = pixels::Bar::new(p.RMT, p.GPIO10);
    let mut usb = UsbSerialJtag::new(p.USB_DEVICE);
    let mut memory = store::Memory::new(p.FLASH);

    println!("\r\nButter dish, firmware {} for {board}. Press ? for help.", env!("CARGO_PKG_VERSION"));
    let mut roms = find_sensors(&mut bus);
    let mut brain = Brain::new(Tuning::REV_A, memory.recall(&roms));
    match brain.learnt() {
        Some(l) => println!("remembers its wiring: {l:?}"),
        None => println!("first run: seven minutes, lid on, nothing inside"),
    }
    let mut inner = CurrentLoop::new();
    let mut orders = Orders { amps: 0.0, fan: 0.0, scene: Scene::Hello };
    let mut drive = Drive::OFF;

    let started = Instant::now();
    let mut due = started;
    let mut turn = 0u32;
    let (mut recent_mv, mut second_mv) = (0.0f32, 0.0f32);
    let (mut amps_now, mut supply_v) = (0.0f32, 0.0f32);
    // How many hundredths of a second in a row the driver has been awake, and seen in trouble.
    let (mut awake, mut sick) = (0u32, 0u32);
    let mut last_tacho = tacho::pulses();
    let mut csv = true;
    let mut told: Option<butter_core::Fault> = None;

    loop {
        while Instant::now() < due {}
        due += Duration::from_millis(1);
        turn = turn.wrapping_add(1);
        recent_mv += millivolts!(sense_pin);

        if turn % 10 == 0 {
            amps_now = scales.amps(recent_mv / 10.0);
            second_mv += recent_mv / 10.0;
            recent_mv = 0.0;
            supply_v += 0.1 * (scales.supply_v(millivolts!(supply_pin)) - supply_v);
            drive = inner.step(orders.amps, amps_now, supply_v, 0.01);
            // Learnt on the first run: whether red and black are the other way round.
            let flipped = brain.learnt().is_some_and(|l| l.backwards);
            // High on this pin sends current out of red, which cools.
            if drive.warm != flipped { warm.set_low() } else { warm.set_high() }
            peltier.set_duty_hw((drive.duty * PELTIER_STEPS as f32) as u32);
            if drive.on { power.set_high() } else { power.set_low() }
            awake = if drive.on { awake.saturating_add(1) } else { 0 };
            // The chip also pulls this pin while its supply is still climbing.
            if awake > 10 && fault.is_low() { sick += 1 }
        }

        if turn % 40 == 0 {
            let weak = supply_v < Tuning::REV_A.nine_volts_above;
            bar.show(&lights::paint(orders.scene, started.elapsed().as_millis() as u32, weak));
        }

        if turn % 1000 == 0 {
            if roms.iter().any(|r| r[0] == 0) {
                roms = find_sensors(&mut bus);
                if roms.iter().all(|r| r[0] != 0) && brain.learnt().is_none() {
                    if let Some(l) = memory.recall(&roms) { brain = Brain::new(Tuning::REV_A, Some(l)); }
                }
            }
            // These were measured during the last second. Start the next lot straight away.
            let sensors = roms.map(|r| if r[0] == 0 { None } else { onewire::read(&mut bus, &r).ok() });
            let _ = onewire::start_all(&mut bus);
            let pulses = tacho::pulses();
            let turned = pulses.wrapping_sub(last_tacho);
            last_tacho = pulses;
            let readings = Readings {
                sensors,
                dial: scales.dial(millivolts!(dial_pin)),
                supply_v,
                amps: scales.amps(second_mv / 100.0),
                fan_rpm: turned as f32 * 30.0, // two pulses a turn
                driver_ok: sick < 20,
            };
            (second_mv, sick) = (0.0, 0);

            let knew = brain.learnt();
            orders = brain.tick(&readings);
            fans.set_duty_hw(scales.duty(orders.fan, FAN_STEPS));
            if brain.learnt() != knew {
                if let Some(l) = brain.learnt() {
                    println!("learnt its wiring: {l:?}");
                    memory.keep(&roms, l);
                }
            }
            if let Mode::Stopped { why, .. } = brain.mode() {
                if told != Some(why) {
                    println!("STOPPED {}: {}. Unplug it to start again.", why.code(), why.words());
                    told = Some(why);
                }
            }
            if csv && turn % 10_000 == 0 { row(&brain, &readings, &orders, turn / 1000); }
            // Only a loop that got all the way round feeds the dog.
            dog.feed();
        }

        if let Ok(key) = usb.read_byte() {
            match key {
                b'k' => brain.bench(Bench::Cool),
                b'w' => brain.bench(Bench::Warm),
                b'f' => brain.bench(Bench::Fans),
                b'c' => {
                    csv = !csv;
                    if csv { println!("{HEADINGS}"); }
                }
                b's' => {
                    println!("{:?}, driver {}", brain.mode(), if drive.on { "awake" } else { "asleep" });
                    println!("set {:.1} C, liner {:.2}, heatsink {:.2}", brain.set_c(), brain.liner_c(), brain.sink_c());
                    println!("asked {:.2} A, reading {:.2} A, supply {:.2} V, sensors {:02x?}", orders.amps, amps_now, supply_v, roms);
                }
                b'L' => {
                    memory.forget();
                    println!("forgotten. Unplug it, and it will learn its wiring again.");
                }
                b'?' | b'h' => println!("{HELP}"),
                _ => {}
            }
        }
        // Reading the sensors holds things up for 25 ms, which it soon catches up. Saving takes longer: skip that.
        if Instant::now() > due + Duration::from_millis(100) { due = Instant::now(); }
    }
}

const HELP: &str = "s  what it's doing now\r
c  readings every ten seconds, on or off\r
f  fans flat out for 20 seconds\r
k  cool at half an amp for 20 seconds\r
w  warm at half an amp for 20 seconds\r
L  forget which sensor is which (capital L)";
const HEADINGS: &str = "seconds,set_c,target_c,liner_c,heatsink_c,asked_a,measured_a,fan_pct,fan_rpm,supply_v,into_butter_w";

fn row(brain: &Brain, r: &Readings, o: &Orders, secs: u32) {
    println!(
        "{secs},{:.2},{:.2},{:.2},{:.2},{:.3},{:.3},{:.0},{:.0},{:.2},{:.2}",
        brain.set_c(), brain.target_c(), brain.liner_c(), brain.sink_c(), o.amps, r.amps, o.fan * 100.0, r.fan_rpm, r.supply_v, brain.soak_w()
    );
}

/// Both serial numbers, lowest first so the order never changes. A missing one is all zeros.
fn find_sensors(bus: &mut wire::Bus) -> [onewire::Rom; 2] {
    let (mut roms, n) = onewire::search::<2>(bus);
    if n == 2 && roms[0] > roms[1] { roms.swap(0, 1); }
    println!("{n} of 2 temperature sensors found");
    if n == 2 { let _ = onewire::start_all(bus); }
    roms
}
