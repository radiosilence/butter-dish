//! Everything the butter dish decides, with nothing about how a pin gets wiggled.
//!
//! The firmware calls [`Brain::tick`] once a second and [`CurrentLoop::step`] a hundred times a
//! second. The simulator calls exactly the same code against a model of the dish, which is how the
//! behaviour in the blueprint was worked out.
#![no_std]
#![forbid(unsafe_code)]

pub mod brain;
pub mod current;
pub mod dial;
pub mod lights;
pub mod onewire;
pub mod scales;
pub mod tuning;

pub use brain::{Bench, Brain, Fault, Learnt, Mode, Orders, Readings};
pub use current::{CurrentLoop, Drive};
pub use dial::Dial;
pub use scales::Scales;
pub use tuning::Tuning;

/// `f32` helpers that `core` doesn't have.
pub(crate) trait Float {
    fn mag(self) -> f32;
}
impl Float for f32 {
    fn mag(self) -> f32 {
        if self < 0.0 { -self } else { self }
    }
}
