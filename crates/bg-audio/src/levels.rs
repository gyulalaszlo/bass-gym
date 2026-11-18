//! A session's input levels on the transport timeline: what the spectral waveform draws.

pub use bg_dsp::LevelBin;

/// A [`LevelBin`] at the transport time of its first sample (latency compensated, like
/// note times).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimedBin {
    pub time: f64,
    pub bin: LevelBin,
}

/// Every level bin of a session, in time order. At 5 ms bins half an hour is ~9 MB.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelTrack {
    bins: Vec<TimedBin>,
}

impl LevelTrack {
    pub fn bins(&self) -> &[TimedBin] {
        &self.bins
    }

    pub fn is_empty(&self) -> bool {
        self.bins.is_empty()
    }

    pub fn clear(&mut self) {
        self.bins.clear();
    }

    /// Adds a bin. A time before the last one (an offset snap) is moved up to it, so
    /// the track stays sorted.
    pub fn push(&mut self, mut b: TimedBin) {
        if let Some(last) = self.bins.last() {
            b.time = b.time.max(last.time);
        }
        self.bins.push(b);
    }

    /// The bins starting in `from..to`, plus the one before, which reaches into it.
    pub fn slice(&self, from: f64, to: f64) -> &[TimedBin] {
        slice(&self.bins, from, to)
    }
}

/// The bins of a time-sorted list starting in `from..to`, plus the one before.
pub fn slice(bins: &[TimedBin], from: f64, to: f64) -> &[TimedBin] {
    let a = bins.partition_point(|b| b.time < from).saturating_sub(1);
    let b = bins.partition_point(|b| b.time < to);
    &bins[a..b.max(a)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(times: &[f64]) -> LevelTrack {
        let mut t = LevelTrack::default();
        for &time in times {
            t.push(TimedBin {
                time,
                bin: LevelBin::default(),
            });
        }
        t
    }

    #[test]
    fn slices_include_the_bin_reaching_in() {
        let t = track(&[0.0, 0.005, 0.010, 0.015]);
        let s = t.slice(0.007, 0.012);
        assert_eq!(s.iter().map(|b| b.time).collect::<Vec<_>>(), [0.005, 0.010]);
        assert!(t.slice(1.0, 2.0).len() <= 1);
        assert!(LevelTrack::default().slice(0.0, 1.0).is_empty());
    }

    #[test]
    fn times_never_go_back() {
        let t = track(&[1.0, 0.9, 1.1]);
        assert_eq!(
            t.bins().iter().map(|b| b.time).collect::<Vec<_>>(),
            [1.0, 1.0, 1.1]
        );
    }
}
