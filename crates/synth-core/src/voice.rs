use core::f32::consts::FRAC_PI_4;

use crate::env::AdsrEnv;
use crate::filter::ZdfSvf;
use crate::osc::PolyBlepOsc;
use crate::{PolyModOffsets, SynthParams, TerminatedVoice, Waveform};

#[derive(Debug, Clone, Copy)]
pub struct Voice {
    pub voice_id: Option<i32>,
    pub channel: u8,
    pub note: u8,
    pub velocity: f32,
    pub held: bool,
    pub age: u64,

    current_pitch: f32,
    target_pitch: f32,

    osc1: PolyBlepOsc,
    osc2: PolyBlepOsc,
    sub_osc: PolyBlepOsc,
    filter: ZdfSvf,
    pub amp_env: AdsrEnv,
    pub filter_env: AdsrEnv,

    pub poly_mod: PolyModOffsets,
    pub poly_tuning_semitones: f32,
    pub poly_gain: f32,
    pub poly_pan: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self::new()
    }
}

impl Voice {
    pub const fn new() -> Self {
        Self {
            voice_id: None,
            channel: 0,
            note: 0,
            velocity: 0.0,
            held: false,
            age: 0,
            current_pitch: 60.0,
            target_pitch: 60.0,
            osc1: PolyBlepOsc::new(),
            osc2: PolyBlepOsc::new(),
            sub_osc: PolyBlepOsc::new(),
            filter: ZdfSvf::new(),
            amp_env: AdsrEnv::new(),
            filter_env: AdsrEnv::new(),
            poly_mod: PolyModOffsets {
                pitch_semitones: 0.0,
                cutoff_octaves: 0.0,
                gain_db: 0.0,
                pan: 0.0,
            },
            poly_tuning_semitones: 0.0,
            poly_gain: 1.0,
            poly_pan: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.voice_id = None;
        self.channel = 0;
        self.note = 0;
        self.velocity = 0.0;
        self.held = false;
        self.age = 0;
        self.current_pitch = 60.0;
        self.target_pitch = 60.0;
        self.osc1.reset();
        self.osc2.reset();
        self.sub_osc.reset();
        self.filter.reset();
        self.amp_env.reset();
        self.filter_env.reset();
        self.reset_poly_mod();
    }

    fn reset_poly_mod(&mut self) {
        self.poly_mod = PolyModOffsets::default();
        self.poly_tuning_semitones = 0.0;
        self.poly_gain = 1.0;
        self.poly_pan = 0.0;
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        !self.amp_env.is_idle()
    }

    #[inline]
    pub fn current_level(&self) -> f32 {
        self.amp_env.level()
    }

    #[inline]
    pub fn current_pitch(&self) -> f32 {
        self.current_pitch
    }

    #[inline]
    pub fn descriptor(&self) -> TerminatedVoice {
        TerminatedVoice {
            voice_id: self.voice_id,
            channel: self.channel,
            note: self.note,
        }
    }

    pub fn matches_opt(
        &self,
        voice_id: Option<i32>,
        channel: Option<u8>,
        note: Option<u8>,
    ) -> bool {
        if !self.is_active() {
            return false;
        }
        match voice_id {
            Some(id) => self.voice_id == Some(id),
            None => {
                channel.is_none_or(|c| self.channel == c) && note.is_none_or(|n| self.note == n)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        voice_id: Option<i32>,
        channel: u8,
        note: u8,
        velocity: f32,
        age: u64,
        glide_from_pitch: Option<f32>,
        legato: bool,
    ) {
        self.voice_id = voice_id;
        self.channel = channel;
        self.note = note;
        self.velocity = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.held = true;
        self.age = age;
        self.target_pitch = note as f32;

        if let Some(prev) = glide_from_pitch {
            self.current_pitch = if prev.is_finite() { prev } else { note as f32 };
        } else {
            self.current_pitch = note as f32;
        }

        if !legato {
            let was_idle = self.amp_env.is_idle();
            if was_idle {
                self.osc1.reset();
                self.osc2.reset();
                self.sub_osc.reset();
                self.filter.reset();
            }
            self.amp_env.trigger(was_idle);
            self.filter_env.trigger(was_idle);
        } else {
            // Legato glide: preserve oscillator/filter state and smoothly re-enter attack if needed.
            if self.amp_env.is_idle() {
                self.amp_env.trigger(true);
                self.filter_env.trigger(true);
            }
        }
        self.reset_poly_mod();
    }

    pub fn release(&mut self) {
        self.held = false;
        self.amp_env.release();
        self.filter_env.release();
    }

    pub fn choke(&mut self) {
        self.held = false;
        self.amp_env.force_idle();
        self.filter_env.force_idle();
    }

    /// Render one stereo sample. Returns `Some((l, r))` if active, or `None` if idle.
    /// Sets `just_finished` to true on the sample where the voice transitions to idle.
    #[inline]
    pub fn next_frame(
        &mut self,
        params: &SynthParams,
        sample_rate: f32,
        just_finished: &mut bool,
    ) -> (f32, f32) {
        *just_finished = false;
        if self.amp_env.is_idle() {
            return (0.0, 0.0);
        }

        // Smooth glide / portamento in pitch space
        let glide_s = if params.glide_s.is_finite() {
            params.glide_s.max(0.0)
        } else {
            0.0
        };
        if glide_s > 0.0005 && (self.current_pitch - self.target_pitch).abs() > 1.0e-5 {
            let coeff = (-3.0 / (glide_s * sample_rate)).exp();
            self.current_pitch =
                self.target_pitch + (self.current_pitch - self.target_pitch) * coeff;
        } else {
            self.current_pitch = self.target_pitch;
        }

        let pitch_offset = if self.poly_tuning_semitones.is_finite() {
            self.poly_tuning_semitones
        } else {
            0.0
        } + if self.poly_mod.pitch_semitones.is_finite() {
            self.poly_mod.pitch_semitones
        } else {
            0.0
        };

        let total_note = (self.current_pitch + pitch_offset).clamp(-24.0, 150.0);
        let base_freq = 440.0 * 2.0_f32.powf((total_note - 69.0) / 12.0);

        let detune_cents = if params.detune_cents.is_finite() {
            params.detune_cents.clamp(-100.0, 100.0)
        } else {
            0.0
        };
        let detune_ratio = 2.0_f32.powf(detune_cents / 1200.0);

        let pw = if params.pulse_width.is_finite() {
            params.pulse_width.clamp(0.05, 0.95)
        } else {
            0.5
        };

        let s1 = self
            .osc1
            .next_sample(params.waveform, base_freq, sample_rate, pw);
        let s2 = self
            .osc2
            .next_sample(params.waveform, base_freq * detune_ratio, sample_rate, pw);

        let sub_level = if params.sub_level.is_finite() {
            params.sub_level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let s_sub = if sub_level > 0.0 {
            let sub_wave = match params.waveform {
                Waveform::Sine => Waveform::Sine,
                _ => Waveform::Pulse,
            };
            self.sub_osc
                .next_sample(sub_wave, base_freq * 0.5, sample_rate, 0.5)
        } else {
            0.0
        };

        let osc_mix = 0.45 * s1 + 0.45 * s2 + 0.40 * sub_level * s_sub;

        let f_env = self.filter_env.next_sample(
            params.filter_attack_s,
            params.filter_decay_s,
            params.filter_sustain,
            params.filter_release_s,
            sample_rate,
        );
        let env_amt = if params.filter_env_amount.is_finite() {
            params.filter_env_amount.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let cutoff_oct = if self.poly_mod.cutoff_octaves.is_finite() {
            self.poly_mod.cutoff_octaves
        } else {
            0.0
        };
        let total_octaves = (env_amt * 4.0 * f_env + cutoff_oct).clamp(-12.0, 12.0);
        let base_cutoff = if params.filter_cutoff_hz.is_finite() {
            params.filter_cutoff_hz.clamp(20.0, 20_000.0)
        } else {
            2400.0
        };
        let mod_cutoff = base_cutoff * 2.0_f32.powf(total_octaves);

        let filtered = self.filter.process(
            osc_mix,
            params.filter_mode,
            mod_cutoff,
            params.filter_resonance,
            params.filter_drive,
            sample_rate,
        );

        let a_env = self.amp_env.next_sample(
            params.amp_attack_s,
            params.amp_decay_s,
            params.amp_sustain,
            params.amp_release_s,
            sample_rate,
        );

        if self.amp_env.is_idle() {
            *just_finished = true;
            return (0.0, 0.0);
        }

        let gain_db = if self.poly_mod.gain_db.is_finite() {
            self.poly_mod.gain_db.clamp(-96.0, 48.0)
        } else {
            0.0
        };
        let poly_db_lin = if gain_db <= -95.0 {
            0.0
        } else {
            10.0_f32.powf(gain_db / 20.0)
        };
        let poly_gain = if self.poly_gain.is_finite() {
            self.poly_gain.clamp(0.0, 4.0)
        } else {
            1.0
        };

        let amp_out = filtered * a_env * self.velocity * poly_gain * poly_db_lin;

        let pan = (if self.poly_pan.is_finite() {
            self.poly_pan
        } else {
            0.0
        } + if self.poly_mod.pan.is_finite() {
            self.poly_mod.pan
        } else {
            0.0
        })
        .clamp(-1.0, 1.0);

        let angle = (pan + 1.0) * FRAC_PI_4;
        let left = amp_out * angle.cos();
        let right = amp_out * angle.sin();

        (
            if left.is_finite() { left } else { 0.0 },
            if right.is_finite() { right } else { 0.0 },
        )
    }
}
