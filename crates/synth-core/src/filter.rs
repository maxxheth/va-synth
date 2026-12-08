use core::f32::consts::PI;

use crate::FilterMode;

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-18 {
        0.0
    } else {
        x
    }
}

/// Cytomic (Andrew Simper) TPT Zero-Delay Feedback State Variable Filter.
#[derive(Debug, Clone, Copy, Default)]
pub struct ZdfSvf {
    ic1eq: f32,
    ic2eq: f32,
}

impl ZdfSvf {
    pub const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    pub fn process(
        &mut self,
        input: f32,
        mode: FilterMode,
        cutoff_hz: f32,
        resonance: f32,
        drive: f32,
        sample_rate: f32,
    ) -> f32 {
        let sr = if sample_rate.is_finite() && sample_rate >= 1000.0 {
            sample_rate
        } else {
            44_100.0
        };
        let max_cutoff = (0.45 * sr).max(20.0);
        let fc = if cutoff_hz.is_finite() {
            cutoff_hz.clamp(20.0, max_cutoff)
        } else {
            2400.0_f32.clamp(20.0, max_cutoff)
        };

        let res = if resonance.is_finite() {
            resonance.clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Keep k >= 0.04 so the filter stays unconditionally stable even at res = 1.0.
        let k = (2.0 - 2.0 * res * 0.98).max(0.04);

        let drv = if drive.is_finite() {
            drive.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut v0 = if input.is_finite() { input } else { 0.0 };
        let k_drv = drv * 5.0;
        if k_drv > 1.0e-4 {
            v0 = (v0 * k_drv).tanh() / k_drv.tanh();
        }

        let g = (PI * fc / sr).tan();
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);

        let out = match mode {
            FilterMode::LowPass => v2,
            FilterMode::BandPass => v1,
            FilterMode::HighPass => v0 - k * v1 - v2,
        };

        if out.is_finite() { out } else { 0.0 }
    }
}
