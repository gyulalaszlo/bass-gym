//! Loudness for judging dynamics: short bins of the input's peak and its energy in three
//! bands (for a spectrally coloured waveform), and the attack loudness of each note.
//!
//! Sample indices are absolute, counted from the first sample passed in, like
//! [`crate::NoteEvent`]'s.

use crate::db;
use crate::filter::Biquad;

/// Length of one level bin, in ms.
pub const BIN_MS: f32 = 5.0;
/// Low band below this, high band above [`HIGH_HZ`], mid in between.
pub const LOW_HZ: f32 = 250.0;
pub const HIGH_HZ: f32 = 1500.0;
/// A note's loudness is measured over this much of it after the onset, in ms.
pub const ATTACK_MS: f32 = 60.0;
/// Window of the RMS whose highest value is the note's loudness, in ms: a period of low E,
/// so the RMS of a low note doesn't swing with its waveform.
pub const ATTACK_WINDOW_MS: f32 = 25.0;

/// The input over one bin: its largest absolute sample and the RMS of each band.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LevelBin {
    /// Index of the bin's first sample.
    pub start: u64,
    pub peak: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

/// Cuts input into [`LevelBin`]s.
#[derive(Clone, Debug)]
pub struct LevelBinner {
    len: usize,
    low: Biquad,
    mid_hp: Biquad,
    mid_lp: Biquad,
    high: Biquad,
    next: u64,
    n: usize,
    peak: f32,
    energy: [f32; 3],
}

impl LevelBinner {
    pub fn new(sr: f32) -> Self {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let sr = sr.max(1.0);
        // Keep the cutoffs below Nyquist, for odd test rates.
        let high_hz = HIGH_HZ.min(sr * 0.45);
        Self {
            len: ((BIN_MS / 1000.0 * sr) as usize).max(1),
            low: Biquad::lowpass(sr, LOW_HZ.min(sr * 0.45), q),
            mid_hp: Biquad::highpass(sr, LOW_HZ.min(sr * 0.45), q),
            mid_lp: Biquad::lowpass(sr, high_hz, q),
            high: Biquad::highpass(sr, high_hz, q),
            next: 0,
            n: 0,
            peak: 0.0,
            energy: [0.0; 3],
        }
    }

    /// Samples in one bin.
    pub fn bin_len(&self) -> usize {
        self.len
    }

    /// Adds samples, pushing each bin they complete to `out`.
    pub fn process(&mut self, samples: &[f32], out: &mut Vec<LevelBin>) {
        for &s in samples {
            let low = self.low.process(s);
            let mid = self.mid_lp.process(self.mid_hp.process(s));
            let high = self.high.process(s);
            self.peak = self.peak.max(s.abs());
            self.energy[0] += low * low;
            self.energy[1] += mid * mid;
            self.energy[2] += high * high;
            self.n += 1;
            if self.n == self.len {
                let rms = |e: f32| (e / self.len as f32).sqrt();
                out.push(LevelBin {
                    start: self.next,
                    peak: self.peak,
                    low: rms(self.energy[0]),
                    mid: rms(self.energy[1]),
                    high: rms(self.energy[2]),
                });
                self.next += self.len as u64;
                self.n = 0;
                self.peak = 0.0;
                self.energy = [0.0; 3];
            }
        }
    }
}

/// How loud a note sounds: the highest RMS over [`ATTACK_WINDOW_MS`] in `samples`, which
/// should be the first [`ATTACK_MS`] after its onset. In dBFS.
pub fn attack_level_db(samples: &[f32], sr: f32) -> f32 {
    let w = ((ATTACK_WINDOW_MS / 1000.0 * sr) as usize).clamp(1, samples.len().max(1));
    if samples.is_empty() {
        return db(0.0);
    }
    let mut sum: f64 = samples[..w].iter().map(|&s| (s * s) as f64).sum();
    let mut best = sum;
    for i in w..samples.len() {
        sum += (samples[i] * samples[i]) as f64 - (samples[i - w] * samples[i - w]) as f64;
        best = best.max(sum);
    }
    db((best.max(0.0) / w as f64).sqrt() as f32)
}

/// Measures each note's attack loudness once enough of it has been heard. A note cut
/// short by the next onset is measured over what it had.
#[derive(Clone, Debug)]
pub struct NoteLevels {
    sr: f32,
    pending: Option<u64>,
}

/// Reads input samples `from..to` (absolute indices), if they're still held.
pub type ReadSamples<'a> = &'a dyn Fn(u64, u64) -> Option<Vec<f32>>;

impl NoteLevels {
    pub fn new(sr: f32) -> Self {
        Self { sr, pending: None }
    }

    fn attack_len(&self) -> u64 {
        (ATTACK_MS / 1000.0 * self.sr) as u64
    }

    fn measure(&self, from: u64, to: u64, read: ReadSamples) -> (u64, f32) {
        let level = read(from, to).map_or(db(0.0), |x| attack_level_db(&x, self.sr));
        (from, level)
    }

    /// A note starts at `sample`. Returns the level of the note before it, if that was
    /// still waiting for its attack to finish.
    pub fn on_onset(&mut self, sample: u64, read: ReadSamples) -> Option<(u64, f32)> {
        self.pending
            .replace(sample)
            .map(|p| self.measure(p, sample.max(p + 1), read))
    }

    /// The pending note's (onset sample, level in dB), once `consumed` samples cover
    /// its attack.
    pub fn ready(&mut self, consumed: u64, read: ReadSamples) -> Option<(u64, f32)> {
        let start = self.pending?;
        let end = start + self.attack_len();
        if consumed < end {
            return None;
        }
        self.pending = None;
        Some(self.measure(start, end, read))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const SR: f32 = 48_000.0;

    fn sine(freq: f32, amp: f32, secs: f32) -> Vec<f32> {
        (0..(secs * SR) as usize)
            .map(|i| amp * (TAU * freq * i as f32 / SR).sin())
            .collect()
    }

    fn bins(signal: &[f32]) -> Vec<LevelBin> {
        let mut b = LevelBinner::new(SR);
        let mut out = Vec::new();
        b.process(signal, &mut out);
        out
    }

    #[test]
    fn bins_are_five_ms_and_count_on() {
        let out = bins(&sine(100.0, 0.5, 0.1));
        assert_eq!(out.len(), 20);
        assert_eq!(out[1].start, 240);
        assert!((out[10].peak - 0.5).abs() < 0.01);
    }

    #[test]
    fn a_low_note_is_mostly_low_band_and_a_high_tone_high_band() {
        let low = bins(&sine(80.0, 0.5, 0.2));
        let b = low[30];
        assert!(b.low > 4.0 * b.mid && b.low > 10.0 * b.high, "{b:?}");
        let high = bins(&sine(3000.0, 0.5, 0.2));
        let b = high[30];
        assert!(b.high > 4.0 * b.mid && b.high > 10.0 * b.low, "{b:?}");
    }

    #[test]
    fn louder_attacks_measure_louder() {
        let soft = attack_level_db(&sine(80.0, 0.1, 0.06), SR);
        let hard = attack_level_db(&sine(80.0, 0.4, 0.06), SR);
        assert!((hard - soft - 12.04).abs() < 0.3, "{soft} {hard}");
        // A sine's RMS is 3 dB under its peak.
        assert!((hard - (db(0.4) - 3.01)).abs() < 0.3);
    }

    #[test]
    fn the_loudest_part_of_the_attack_counts() {
        let mut x = sine(80.0, 0.1, 0.06);
        for s in &mut x[1000..2200] {
            *s *= 4.0;
        }
        assert!((attack_level_db(&x, SR) - (db(0.4) - 3.01)).abs() < 0.5);
        assert!(attack_level_db(&[], SR) < -100.0);
    }

    #[test]
    fn levels_wait_for_the_attack_and_a_cut_note_gets_one_too() {
        let signal = sine(80.0, 0.4, 1.0);
        let read = |from: u64, to: u64| Some(signal[from as usize..to as usize].to_vec());
        let mut nl = NoteLevels::new(SR);
        assert_eq!(nl.on_onset(1000, &read), None);
        assert_eq!(nl.ready(1000 + 2000, &read), None);
        let (at, level) = nl.ready(1000 + 2880, &read).unwrap();
        assert_eq!(at, 1000);
        assert!((level - (db(0.4) - 3.01)).abs() < 0.3);
        assert_eq!(nl.ready(10_000, &read), None);
        // A note cut short after 20 ms.
        nl.on_onset(20_000, &read);
        let (at, level) = nl.on_onset(20_960, &read).unwrap();
        assert_eq!(at, 20_000);
        assert!((level - (db(0.4) - 3.01)).abs() < 0.5);
    }
}
