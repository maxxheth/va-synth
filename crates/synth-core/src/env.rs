#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EnvStage {
    #[default]
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AdsrEnv {
    stage: EnvStage,
    level: f32,
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-18 {
        0.0
    } else {
        x
    }
}

#[inline]
fn exp_coeff(time_s: f32, sample_rate: f32) -> f32 {
    let t = if time_s.is_finite() {
        time_s.clamp(0.0005, 30.0) as f64
    } else {
        0.01
    };
    let sr = if sample_rate.is_finite() && sample_rate >= 1000.0 {
        sample_rate as f64
    } else {
        44_100.0
    };
    // ~3 time constants reach ~95% in `time_s`, giving a snappy analog curve.
    ((-3.0 / (t * sr)).exp() as f32).min(1.0 - 1.0e-6)
}

impl AdsrEnv {
    pub const fn new() -> Self {
        Self {
            stage: EnvStage::Idle,
            level: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.stage = EnvStage::Idle;
        self.level = 0.0;
    }

    pub fn trigger(&mut self, reset_level: bool) {
        if reset_level {
            self.level = 0.0;
        }
        self.stage = EnvStage::Attack;
    }

    pub fn release(&mut self) {
        if self.stage != EnvStage::Idle {
            self.stage = EnvStage::Release;
        }
    }

    pub fn force_idle(&mut self) {
        self.stage = EnvStage::Idle;
        self.level = 0.0;
    }

    #[inline]
    pub fn is_idle(&self) -> bool {
        self.stage == EnvStage::Idle
    }

    #[inline]
    pub fn stage(&self) -> EnvStage {
        self.stage
    }

    #[inline]
    pub fn level(&self) -> f32 {
        self.level
    }

    #[inline]
    pub fn next_sample(
        &mut self,
        attack_s: f32,
        decay_s: f32,
        sustain: f32,
        release_s: f32,
        sample_rate: f32,
    ) -> f32 {
        let sus = if sustain.is_finite() {
            sustain.clamp(0.0, 1.0)
        } else {
            0.0
        };

        match self.stage {
            EnvStage::Idle => {
                self.level = 0.0;
            }
            EnvStage::Attack => {
                // Slightly faster attack coeff targeting 1.2 so 1.0 is reached cleanly.
                let coeff = exp_coeff(attack_s, sample_rate);
                self.level = 1.2 + (self.level - 1.2) * coeff;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = EnvStage::Decay;
                }
            }
            EnvStage::Decay => {
                let coeff = exp_coeff(decay_s, sample_rate);
                self.level = sus + (self.level - sus) * coeff;
                if (self.level - sus).abs() <= 1.0e-5 {
                    self.level = sus;
                    self.stage = EnvStage::Sustain;
                }
            }
            EnvStage::Sustain => {
                self.level = sus;
            }
            EnvStage::Release => {
                let coeff = exp_coeff(release_s, sample_rate);
                self.level *= coeff;
                if self.level <= 1.0e-5 {
                    self.level = 0.0;
                    self.stage = EnvStage::Idle;
                }
            }
        }

        self.level = flush_denormal(self.level);
        self.level
    }
}
