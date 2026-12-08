//! Values that move like a real plant, from the time alone: the same second gives the same value on
//! every run. Shared by the simulators through `#[path = "motion/mod.rs"]`.

use std::f32::consts::TAU;

const SECONDS_PER_DAY: f32 = 86_400.0;

/// A fixed pseudo-random number between -1 and 1 for a seed and a step (integer hash, no crate).
pub fn noise(seed: u32, step: u32) -> f32 {
    let mut hash = step.wrapping_mul(0x9E37_79B1) ^ seed.wrapping_mul(0x85EB_CA6B);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2C1B_3C6D);
    hash ^= hash >> 12;
    hash = hash.wrapping_mul(0x297A_2D39);
    hash ^= hash >> 15;
    hash as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// A slow day curve (lowest at 05:00, highest at 17:00 of the clock `seconds` after midnight)
/// plus a little noise, rounded to a tenth. `seconds` may start anywhere, so a run of a minute
/// shows the noise and a run of hours the curve.
pub fn temperature(middle: f32, swing: f32, seed: u32, seconds: f32) -> f32 {
    let day = ((seconds / SECONDS_PER_DAY - 11.0 / 24.0) * TAU).sin();
    let value = middle + swing * day + 0.15 * noise(seed, seconds as u32 / 5);
    (value * 10.0).round() / 10.0
}

/// One step of a first-order lag: `current` moves a share of the way to `target`.
pub fn follow(current: f32, target: f32, share: f32) -> f32 {
    current + (target - current) * share
}

/// A pump or fan that runs for `on` seconds of every `period` seconds, shifted by `shift`.
pub fn scheduled(seconds: u32, period: u32, on: u32, shift: u32) -> bool {
    (seconds + shift) % period < on
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_fixed_and_bounded() {
        assert_eq!(noise(3, 7), noise(3, 7));
        assert_ne!(noise(3, 7), noise(3, 8));
        assert!((0..1000).all(|step| noise(1, step).abs() <= 1.0));
    }

    #[test]
    fn a_minute_of_temperature_is_not_flat() {
        let values: Vec<f32> = (0..12)
            .map(|step| temperature(21.0, 2.0, 1, step as f32 * 5.0))
            .collect();
        assert!(values.iter().any(|value| *value != values[0]));
    }

    #[test]
    fn the_schedule_switches() {
        assert!(scheduled(0, 60, 20, 0));
        assert!(!scheduled(30, 60, 20, 0));
    }
}
