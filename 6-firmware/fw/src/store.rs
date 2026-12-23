//! Remembers what the first run learnt, in the flash set aside for settings.
use butter_core::{Learnt, onewire::{Rom, crc8}};
use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;

/// First sector of the `nvs` partition in the standard partition table.
const PLACE: u32 = 0x9000;
const MARK: [u8; 4] = *b"BTR1";
/// Mark, two serial numbers, which one is the liner's, wires swapped, spare, checksum.
const SIZE: usize = 24;

pub struct Memory(FlashStorage<'static>);

impl Memory {
    pub fn new(flash: FLASH<'static>) -> Self {
        Self(FlashStorage::new(flash))
    }

    /// `None` unless it was written whole, for these same two sensors.
    pub fn recall(&mut self, roms: &[Rom; 2]) -> Option<Learnt> {
        let mut b = [0u8; SIZE];
        self.0.read(PLACE, &mut b).ok()?;
        let good = b[..4] == MARK && crc8(&b[..SIZE - 1]) == b[SIZE - 1] && b[4..12] == roms[0] && b[12..20] == roms[1] && b[20] < 2 && b[21] < 2;
        good.then(|| Learnt { liner_is: usize::from(b[20]), backwards: b[21] == 1 })
    }

    pub fn keep(&mut self, roms: &[Rom; 2], l: Learnt) {
        let mut b = [0u8; SIZE];
        b[..4].copy_from_slice(&MARK);
        b[4..12].copy_from_slice(&roms[0]);
        b[12..20].copy_from_slice(&roms[1]);
        b[20] = l.liner_is as u8;
        b[21] = l.backwards.into();
        b[SIZE - 1] = crc8(&b[..SIZE - 1]);
        if self.0.write(PLACE, &b).is_err() { esp_println::println!("couldn't save that: it will learn again next time"); }
    }

    pub fn forget(&mut self) {
        let _ = self.0.write(PLACE, &[0; SIZE]);
    }
}
