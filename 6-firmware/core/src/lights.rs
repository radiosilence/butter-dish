//! Eight pixels behind a frosted bar.
use crate::Fault;

/// Red, green, blue.
pub type Rgb = [u8; 3];
pub const PIXELS: usize = 8;

/// What the bar is trying to say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    /// Just been plugged in.
    Hello,
    /// Working out which sensor is which.
    Learning,
    /// On its way: how close it is, 0.0 to 1.0, and whether it's warming.
    Working { closeness: f32, warming: bool },
    /// There. Butter yellow, then a night-light glow.
    Holding { bright: bool },
    /// Someone's turning the dial: 0.0 is 15 C and 1.0 is 21 C.
    Dial(f32),
    /// A cold block went in, and it's bringing it round.
    Thawing,
    /// Stopped for good. Count the red lights.
    Stopped(Fault),
    /// A bench test is running.
    Bench,
}

const BUTTER: [f32; 3] = [1.0, 0.62, 0.10];
const COOL: [f32; 3] = [0.10, 0.45, 1.0];
const WARM: [f32; 3] = [1.0, 0.30, 0.02];
const WHITE: [f32; 3] = [0.8, 0.8, 0.7];
const RED: [f32; 3] = [1.0, 0.0, 0.0];

/// Smooth hill between 0 and 1 once every `period_ms`, without needing a sine.
fn breathe(t_ms: u32, period_ms: u32) -> f32 {
    let x = (t_ms % period_ms) as f32 / period_ms as f32;
    let tri = if x < 0.5 { 2.0 * x } else { 2.0 - 2.0 * x };
    tri * tri * (3.0 - 2.0 * tri)
}

/// How much of pixel `i` a bar filled to `level` covers.
fn fill(level: f32, i: usize) -> f32 {
    (level.clamp(0.0, 1.0) * PIXELS as f32 - i as f32).clamp(0.0, 1.0)
}

/// Draws one frame. `weak` adds a slow amber wink at the end for a charger that can't give 9 V.
pub fn paint(scene: Scene, t_ms: u32, weak: bool) -> [Rgb; PIXELS] {
    let mut out = [[0u8; 3]; PIXELS];
    for (i, px) in out.iter_mut().enumerate() {
        let x = i as f32;
        let (colour, level) = match scene {
            Scene::Hello => {
                let head = (t_ms % 1600) as f32 / 1600.0 * 12.0;
                (BUTTER, (1.0 - (head - x) * 0.25).clamp(0.0, 1.0) * if head >= x { 0.5 } else { 0.0 })
            }
            Scene::Learning => {
                let p = breathe(t_ms, 2400) * (PIXELS as f32 - 1.0);
                (WHITE, (1.0 - crate::Float::mag(p - x)).max(0.0) * 0.35)
            }
            Scene::Working { closeness, warming } => {
                let base = 0.10 + 0.25 * fill(closeness, i);
                (if warming { WARM } else { COOL }, base * (0.8 + 0.2 * breathe(t_ms, 4000)))
            }
            Scene::Holding { bright } => (BUTTER, if bright { 0.35 } else { 0.03 }),
            Scene::Dial(level) => (BUTTER, 0.02 + 0.6 * fill((1.0 + 7.0 * level) / PIXELS as f32, i)),
            Scene::Thawing => (WARM, 0.05 + 0.25 * breathe(t_ms, 5000)),
            Scene::Stopped(f) => (RED, if i < f.code() as usize { 0.4 } else { 0.0 }),
            Scene::Bench => (WHITE, if (t_ms / 250) as usize % PIXELS == i { 0.4 } else { 0.0 }),
        };
        *px = colour.map(|c| (c * level * 255.0) as u8);
    }
    if weak && !matches!(scene, Scene::Stopped(_) | Scene::Hello) {
        let g = 0.05 + 0.3 * breathe(t_ms, 3000);
        out[PIXELS - 1] = WARM.map(|c| (c * g * 255.0) as u8);
    }
    out
}

/// Rough supply current for a frame, amps: a WS2812 draws about 12 mA a colour at full.
pub fn amps(frame: &[Rgb; PIXELS]) -> f32 {
    frame.iter().flatten().map(|&c| f32::from(c)).sum::<f32>() / 255.0 * 0.012 + 0.0006 * PIXELS as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_lights_count_the_fault() {
        for f in Fault::ALL {
            let frame = paint(Scene::Stopped(f), 1234, true);
            let lit = frame.iter().filter(|p| p[0] > 0).count();
            assert_eq!(lit, f.code() as usize);
            assert!(frame.iter().all(|p| p[1] == 0 && p[2] == 0));
        }
    }

    #[test]
    fn never_pulls_much_current() {
        for s in [Scene::Hello, Scene::Learning, Scene::Bench, Scene::Thawing, Scene::Dial(1.0), Scene::Holding { bright: true }, Scene::Working { closeness: 1.0, warming: true }] {
            for t in (0..10_000).step_by(37) { assert!(amps(&paint(s, t, true)) < 0.12, "{s:?}"); }
        }
    }

    #[test]
    fn dial_lights_one_to_eight() {
        let lit = |l| paint(Scene::Dial(l), 0, false).iter().filter(|p| p[0] > 100).count();
        assert_eq!((lit(0.0), lit(0.5), lit(1.0)), (1, 4, 8));
    }
}
