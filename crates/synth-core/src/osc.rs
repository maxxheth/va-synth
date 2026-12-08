use core::f32::consts::TAU;

use crate::Waveform;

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
        self.phase = 0.0;
        self.tri_state = 0.0;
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
                let pw = pulse_width.clamp(0.05, 0.95);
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

        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        if !self.phase.is_finite() {
            self.phase = 0.0;
        }

        out
    }
}
