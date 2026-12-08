use core::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoShape {
    #[default]
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoSyncDiv {
    Whole,
    Half,
    #[default]
    Quarter,
    Eighth,
    EighthDotted,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
}

impl LfoSyncDiv {
    #[inline]
    pub const fn beats_per_cycle(self) -> f32 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::EighthDotted => 0.75,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthTriplet => 1.0 / 6.0,
        }
    }
}

#[inline]
const fn xorshift32(mut x: u32) -> u32 {
    if x == 0 {
        x = 0x6D2B_79F5;
    }
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x
}

#[inline]
const fn u32_to_bipolar(x: u32) -> f32 {
    ((x >> 8) as f32) / 8_388_608.0 - 1.0
}

#[inline]
const fn initial_sh_state(seed: u32) -> (u32, f32) {
    let mut state = xorshift32(seed);
    let mut val = u32_to_bipolar(state);
    if val == 0.0 {
        state = xorshift32(state);
        val = u32_to_bipolar(state);
    }
    (state, val)
}

#[derive(Debug, Clone, Copy)]
pub struct Lfo {
    phase: f32,
    seed: u32,
    rng_state: u32,
    sh_value: f32,
}

impl Default for Lfo {
    fn default() -> Self {
        Self::new(0x6D2B_79F5)
    }
}

impl Lfo {
    pub const fn new(seed: u32) -> Self {
        let non_zero_seed = if seed == 0 { 0x6D2B_79F5 } else { seed };
        let (rng_state, sh_value) = initial_sh_state(non_zero_seed);
        Self {
            phase: 0.0,
            seed: non_zero_seed,
            rng_state,
            sh_value,
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        let (rng_state, sh_value) = initial_sh_state(self.seed);
        self.rng_state = rng_state;
        self.sh_value = sh_value;
    }

    #[inline]
    pub fn next_sample(
        &mut self,
        shape: LfoShape,
        rate_hz: f32,
        tempo_sync: bool,
        sync_div: LfoSyncDiv,
        host_bpm: f32,
        sample_rate: f32,
    ) -> f32 {
        let sr = if sample_rate.is_finite() && sample_rate >= 1000.0 {
            sample_rate.clamp(1000.0, 768_000.0)
        } else {
            44_100.0
        };

        let freq_hz = if tempo_sync {
            let bpm = if host_bpm.is_finite() {
                host_bpm.clamp(20.0, 400.0)
            } else {
                120.0
            };
            (bpm / 60.0) / sync_div.beats_per_cycle()
        } else if rate_hz.is_finite() {
            rate_hz.clamp(0.0, 100.0)
        } else {
            1.0
        };

        let p = self.phase;
        let raw = match shape {
            LfoShape::Sine => (p * TAU).sin(),
            LfoShape::Triangle => {
                if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    4.0 * p - 4.0
                }
            }
            LfoShape::SawUp => 2.0 * p - 1.0,
            LfoShape::SawDown => 1.0 - 2.0 * p,
            LfoShape::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoShape::SampleAndHold => self.sh_value,
        };

        let dt = (freq_hz / sr).clamp(0.0, 0.49);
        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            if self.phase >= 1.0 {
                self.phase = 0.0;
            }
            self.rng_state = xorshift32(self.rng_state);
            self.sh_value = u32_to_bipolar(self.rng_state).clamp(-1.0, 1.0);
        }

        if raw.is_finite() {
            raw.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}
