//! Eight WS2812B pixels on IO10, timed by the chip's remote-control unit.
use butter_core::lights::{PIXELS, Rgb};
use esp_hal::{
    Blocking,
    gpio::Level,
    peripherals::{GPIO10, RMT},
    rmt::{Channel, PulseCode, Rmt, Tx, TxChannelConfig, TxChannelCreator},
    time::Rate,
};

/// 12.5 ns a tick.
const CLOCK: Rate = Rate::from_mhz(80);
const BITS: usize = PIXELS * 24;

pub struct Bar {
    channel: Option<Channel<'static, Blocking, Tx>>,
}

impl Bar {
    pub fn new(rmt: RMT<'static>, pin: GPIO10<'static>) -> Self {
        let channel = Rmt::new(rmt, CLOCK)
            .and_then(|r| r.channel0.configure_tx(&TxChannelConfig::default().with_clk_divider(1)).map(|c| c.with_pin(pin)))
            .ok();
        Self { channel }
    }

    /// Sends one frame and waits the quarter of a millisecond it takes. The lights are the least
    /// important job here, so if it goes wrong the dish carries on in the dark.
    pub fn show(&mut self, frame: &[Rgb; PIXELS]) {
        let Some(channel) = self.channel.take() else { return };
        // 0.35 us high for a nought, 0.8 us for a one, 1.25 us in all.
        let (nought, one) = (PulseCode::new(Level::High, 28, Level::Low, 72), PulseCode::new(Level::High, 64, Level::Low, 36));
        let mut codes = [PulseCode::end_marker(); BITS + 1];
        for (n, &[r, g, b]) in frame.iter().enumerate() {
            let word = u32::from_be_bytes([0, g, r, b]);
            for bit in 0..24 { codes[n * 24 + bit] = if word >> (23 - bit) & 1 == 1 { one } else { nought }; }
        }
        self.channel = match channel.transmit(&codes) {
            Ok(sending) => match sending.wait() { Ok(c) => Some(c), Err((_, c)) => Some(c) },
            Err((_, c)) => Some(c),
        };
    }
}
