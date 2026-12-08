use core::f32::consts::TAU;

use crate::{NoiseType, Waveform};

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-18 {
        0.0
    } else {
        x
    }
}

#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 || dt >= 0.5 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Band-limited PolyBLEP oscillator with leaky-integrated triangle support.
#[derive(Debug, Clone, Copy)]
pub struct PolyBlepOsc {
    phase: f32,
    tri_state: f32,
}

impl Default for PolyBlepOsc {
    fn default() -> Self {
        Self::new()
    }
}

impl PolyBlepOsc {
    pub const fn new() -> Self {
        Self {
            phase: 0.0,
            tri_state: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.reset_with_phase(0.0);
    }

    /// Reset oscillator to `phase` wrapped into `[0.0, 1.0)`, initializing
    /// `tri_state` to the ideal triangle value at that phase for zero DC transient.
    pub fn reset_with_phase(&mut self, phase: f32) {
        let p = if phase.is_finite() {
            let wrapped = phase.rem_euclid(1.0);
            if wrapped >= 1.0 { 0.0 } else { wrapped }
        } else {
            0.0
        };
        self.phase = p;
        self.tri_state = if p < 0.25 {
            4.0 * p
        } else if p < 0.75 {
            2.0 - 4.0 * p
        } else {
            4.0 * p - 4.0
        };
    }

    /// Generate one sample in `[-1.0, 1.0]` (approx) at `freq_hz`.
    #[inline]
    pub fn next_sample(
        &mut self,
        waveform: Waveform,
        freq_hz: f32,
        sample_rate: f32,
        pulse_width: f32,
    ) -> f32 {
        self.next_sample_with_wrap(waveform, freq_hz, sample_rate, pulse_width)
            .0
    }

    /// Generate one sample in `[-1.0, 1.0]` (approx) at `freq_hz`, plus `Some(wrap_frac)`
    /// in `[0.0, 1.0)` on the sample where phase wraps past `1.0`.
    #[inline]
    pub fn next_sample_with_wrap(
        &mut self,
        waveform: Waveform,
        freq_hz: f32,
        sample_rate: f32,
        pulse_width: f32,
    ) -> (f32, Option<f32>) {
        let dt = if freq_hz.is_finite() && sample_rate.is_finite() && sample_rate > 0.0 {
            (freq_hz / sample_rate).clamp(0.0, 0.49)
        } else {
            0.0
        };
        let t = self.phase;

        let out = match waveform {
            Waveform::Sine => (t * TAU).sin(),
            Waveform::Saw => {
                let naive = 2.0 * t - 1.0;
                naive - poly_blep(t, dt)
            }
            Waveform::Pulse => {
                let pw = if pulse_width.is_finite() {
                    pulse_width.clamp(0.05, 0.95)
                } else {
                    0.5
                };
                let mut val = if t < pw { 1.0 } else { -1.0 };
                val += poly_blep(t, dt);
                let mut t2 = t - pw;
                if t2 < 0.0 {
                    t2 += 1.0;
                }
                val -= poly_blep(t2, dt);
                val
            }
            Waveform::Triangle => {
                // Shift square phase by +0.25 so integrating from tri_state = 0.0
                // ramps smoothly 0 -> +1 -> -1 -> 0 with zero DC transient or clipping.
                let t_sq = if t >= 0.75 { t - 0.75 } else { t + 0.25 };
                let mut sq = if t_sq < 0.5 { 1.0 } else { -1.0 };
                sq += poly_blep(t_sq, dt);
                let t2 = if t_sq < 0.5 { t_sq + 0.5 } else { t_sq - 0.5 };
                sq -= poly_blep(t2, dt);

                let leak = 1.0 - (0.25 * dt).min(0.01);
                self.tri_state = flush_denormal(self.tri_state * leak + 4.0 * dt * sq);
                self.tri_state = self.tri_state.clamp(-1.25, 1.25);
                self.tri_state
            }
        };

        let next_phase = self.phase + dt;
        let wrap = if !next_phase.is_finite() {
            self.phase = 0.0;
            None
        } else if next_phase >= 1.0 {
            let new_phase = next_phase - 1.0;
            let wrap_frac = if dt > 0.0 && new_phase.is_finite() {
                (new_phase / dt).clamp(0.0, 0.999_999)
            } else {
                0.0
            };
            self.phase = if new_phase.is_finite() {
                new_phase.clamp(0.0, 0.999_999)
            } else {
                0.0
            };
            Some(wrap_frac)
        } else {
            self.phase = next_phase;
            None
        };

        (if out.is_finite() { out } else { 0.0 }, wrap)
    }

    /// Hard-sync this oscillator to a master wrap event at `wrap_frac` in `[0.0, 1.0)`.
    #[inline]
    pub fn sync_to_wrap(&mut self, wrap_frac: f32, slave_freq_hz: f32, sample_rate: f32) {
        let dt = if slave_freq_hz.is_finite() && sample_rate.is_finite() && sample_rate > 0.0 {
            (slave_freq_hz / sample_rate).clamp(0.0, 0.49)
        } else {
            0.0
        };
        let wf = if wrap_frac.is_finite() {
            wrap_frac.clamp(0.0, 0.999_999)
        } else {
            0.0
        };
        let synced_phase = wf * dt;
        self.phase = if synced_phase.is_finite() {
            synced_phase.clamp(0.0, 0.999_999)
        } else {
            0.0
        };
        self.tri_state = 0.0;
    }
}

/// Zero-allocation white and Paul Kellet 7-pole pink noise generator.
#[derive(Debug, Clone, Copy)]
pub struct NoiseGen {
    seed: u32,
    state: u32,
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
    b4: f32,
    b5: f32,
    b6: f32,
}

impl Default for NoiseGen {
    fn default() -> Self {
        Self::new(0x6D2B_79F5)
    }
}

impl NoiseGen {
    pub const fn new(seed: u32) -> Self {
        let s = if seed == 0 { 0x6D2B_79F5 } else { seed };
        Self {
            seed: s,
            state: s,
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            b4: 0.0,
            b5: 0.0,
            b6: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.state = self.seed;
        self.reset_filter();
    }

    /// Clear pink-noise filter state without rewinding the PRNG seed.
    pub fn reset_filter(&mut self) {
        self.b0 = 0.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.b3 = 0.0;
        self.b4 = 0.0;
        self.b5 = 0.0;
        self.b6 = 0.0;
    }

    #[inline]
    pub fn next_sample(&mut self, noise_type: NoiseType) -> f32 {
        let mut x = if self.state == 0 {
            self.seed
        } else {
            self.state
        };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;

        let white = ((x >> 8) as f32 / 8_388_607.5) - 1.0;

        match noise_type {
            NoiseType::White => white,
            NoiseType::Pink => {
                self.b0 = flush_denormal(0.99886 * self.b0 + white * 0.0555179);
                self.b1 = flush_denormal(0.99332 * self.b1 + white * 0.0750759);
                self.b2 = flush_denormal(0.96900 * self.b2 + white * 0.153_852);
                self.b3 = flush_denormal(0.86650 * self.b3 + white * 0.3104856);
                self.b4 = flush_denormal(0.55000 * self.b4 + white * 0.5329522);
                self.b5 = flush_denormal(-0.7616 * self.b5 - white * 0.0168980);
                let pink = self.b0
                    + self.b1
                    + self.b2
                    + self.b3
                    + self.b4
                    + self.b5
                    + self.b6
                    + white * 0.5362;
                self.b6 = white * 0.115926;
                (pink * 0.11).clamp(-1.0, 1.0)
            }
        }
    }
}
