//! Move, capture and checkmate sounds, generated in code so no audio files are needed.

use std::num::NonZero;

use rodio::{DeviceSinkBuilder, MixerDeviceSink, buffer::SamplesBuffer};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Move,
    Capture,
    Checkmate,
}

const RATE: u32 = 44_100;

/// Silent if the computer has no usable audio output.
pub struct Sounds(Option<MixerDeviceSink>);

impl Sounds {
    pub fn new() -> Self {
        let mut device = DeviceSinkBuilder::open_default_sink().ok();
        if let Some(d) = &mut device {
            d.log_on_drop(false);
        }
        Sounds(device)
    }

    pub fn play(&self, cue: Cue) {
        let Some(device) = &self.0 else { return };
        let (Some(channels), Some(rate)) = (NonZero::new(1), NonZero::new(RATE)) else { return };
        device.mixer().add(SamplesBuffer::new(channels, rate, samples(cue)));
    }
}

/// Adds a fading tone, mixed with some noise, starting at `at` seconds.
fn tone(out: &mut Vec<f32>, at: f32, length: f32, hz: f32, volume: f32, noise: f32, decay: f32) {
    let start = (at * RATE as f32) as usize;
    let count = (length * RATE as f32) as usize;
    out.resize(out.len().max(start + count), 0.0);
    let mut seed: u32 = 0x1234_5678;
    for i in 0..count {
        let t = i as f32 / RATE as f32;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let hiss = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let wave = (std::f32::consts::TAU * hz * t).sin() * (1.0 - noise) + hiss * noise;
        // Short fades at both ends avoid clicks.
        let edge = (t / 0.002).min((length - t) / 0.005).clamp(0.0, 1.0);
        out[start + i] += wave * volume * edge * (-t * decay).exp();
    }
}

fn samples(cue: Cue) -> Vec<f32> {
    let mut out = Vec::new();
    match cue {
        Cue::Move => tone(&mut out, 0.0, 0.09, 190.0, 0.5, 0.25, 55.0),
        Cue::Capture => {
            tone(&mut out, 0.0, 0.08, 320.0, 0.55, 0.7, 60.0);
            tone(&mut out, 0.035, 0.13, 140.0, 0.6, 0.3, 35.0);
        }
        Cue::Checkmate => {
            tone(&mut out, 0.0, 0.25, 523.25, 0.3, 0.0, 6.0);
            tone(&mut out, 0.14, 0.25, 659.25, 0.3, 0.0, 6.0);
            tone(&mut out, 0.28, 0.7, 783.99, 0.3, 0.0, 4.0);
            tone(&mut out, 0.28, 0.7, 392.0, 0.25, 0.0, 4.0);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_audible_and_do_not_clip() {
        for cue in [Cue::Move, Cue::Capture, Cue::Checkmate] {
            let peak = samples(cue).iter().fold(0.0f32, |a, s| a.max(s.abs()));
            assert!(peak > 0.1 && peak <= 1.0, "{cue:?}: {peak}");
        }
    }
}
