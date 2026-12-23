//! The 1-Wire bus on IO3, one bit at a time. An open-drain pin with a 4.7 k pull-up on the board.
use butter_core::onewire::Wire;
use esp_hal::{
    delay::Delay,
    gpio::{DriveMode, Flex, OutputConfig, Pull},
    peripherals::GPIO3,
};

pub struct Bus {
    pin: Flex<'static>,
    delay: Delay,
}

impl Bus {
    pub fn new(pin: GPIO3<'static>) -> Self {
        let mut pin = Flex::new(pin);
        pin.set_high();
        pin.apply_output_config(&OutputConfig::default().with_drive_mode(DriveMode::OpenDrain).with_pull(Pull::Up));
        pin.set_output_enable(true);
        pin.set_input_enable(true);
        Self { pin, delay: Delay::new() }
    }
}

// The short pulses are timed with interrupts off: a fan pulse in the middle would spoil the bit.
impl Wire for Bus {
    fn reset(&mut self) -> bool {
        self.pin.set_low();
        self.delay.delay_micros(500);
        let answered = critical_section::with(|_| {
            self.pin.set_high();
            self.delay.delay_micros(70);
            self.pin.is_low()
        });
        self.delay.delay_micros(430);
        // A line that never comes back up is shorted, not answering.
        answered && self.pin.is_high()
    }

    fn write_bit(&mut self, bit: bool) {
        let (low, rest) = if bit { (6, 64) } else { (60, 10) };
        critical_section::with(|_| {
            self.pin.set_low();
            self.delay.delay_micros(low);
            self.pin.set_high();
        });
        self.delay.delay_micros(rest);
    }

    fn read_bit(&mut self) -> bool {
        let bit = critical_section::with(|_| {
            self.pin.set_low();
            self.delay.delay_micros(2);
            self.pin.set_high();
            self.delay.delay_micros(6);
            self.pin.is_high()
        });
        self.delay.delay_micros(56);
        bit
    }
}
