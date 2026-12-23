//! Counts fan A's tacho pulses on IO20.
use core::{cell::RefCell, sync::atomic::{AtomicU32, Ordering}};
use critical_section::Mutex;
use esp_hal::{
    gpio::{Event, Input, InputConfig, Io, Pull},
    handler,
    peripherals::GPIO20,
    time::{Duration, Instant},
};

static PIN: Mutex<RefCell<Option<(Input<'static>, Instant)>>> = Mutex::new(RefCell::new(None));
static PULSES: AtomicU32 = AtomicU32::new(0);

pub fn start(mut io: Io<'static>, pin: GPIO20<'static>) {
    io.set_interrupt_handler(edge);
    let mut pin = Input::new(pin, InputConfig::default().with_pull(Pull::Up));
    critical_section::with(|cs| {
        pin.listen(Event::FallingEdge);
        PIN.borrow_ref_mut(cs).replace((pin, Instant::now()));
    });
    // The boot loader usually leaves these on, but nothing promises it.
    // SAFETY: the only handler there is has just been set up.
    unsafe { esp_hal::riscv::interrupt::enable() };
}

/// Pulses since power-up, wrapping round.
pub fn pulses() -> u32 {
    PULSES.load(Ordering::Relaxed)
}

#[handler]
fn edge() {
    critical_section::with(|cs| {
        let mut slot = PIN.borrow_ref_mut(cs);
        let Some((pin, last)) = slot.as_mut() else { return };
        if !pin.is_interrupt_set() { return; }
        pin.clear_interrupt();
        // Flat out it pulses every 6 ms, so anything quicker than 2 ms is the switching noise.
        let now = Instant::now();
        if now - *last > Duration::from_millis(2) {
            *last = now;
            // This handler is the only writer, and the chip has no atomic add.
            PULSES.store(PULSES.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
        }
    });
}
