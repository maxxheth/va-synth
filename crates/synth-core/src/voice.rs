use core::f32::consts::{FRAC_PI_4, SQRT_2};

use crate::env::AdsrEnv;
use crate::filter::ZdfSvf;
use crate::mod_matrix::{ModInputs, evaluate_mod_matrix};
use crate::osc::{NoiseGen, PolyBlepOsc};
use crate::{MAX_UNISON_VOICES, PolyModOffsets, SubOctave, SynthParams, TerminatedVoice, Waveform};

#[derive(Debug, Clone, Copy, Default)]
pub struct GlobalModState {
    pub lfo1: f32,
    pub lfo2: f32,
    pub channel_aftertouch: f32,
    pub mod_wheel: f32,
}

#[inline]
fn compute_osc_freq(
    total_note: f32,
    octave: i8,
    semitones: i8,
    detune_cents: f32,
    extra_detune_cents: f32,
) -> f32 {
    let oct = octave.clamp(-2, 2) as f32;
    let semi = semitones.clamp(-12, 12) as f32;
    let cents = if detune_cents.is_finite() {
        detune_cents.clamp(-100.0, 100.0)
    } else {
        0.0
    } + if extra_detune_cents.is_finite() {
        extra_detune_cents
    } else {
        0.0
    };
    let note = (total_note + oct * 12.0 + semi + cents / 100.0).clamp(-24.0, 150.0);
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}

#[inline]
fn sanitize_pw(pw: f32) -> f32 {
    if pw.is_finite() {
        pw.clamp(0.05, 0.95)
    } else {
        0.5
    }
}

#[inline]
fn sanitize_level(level: f32) -> f32 {
    if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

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

    osc1: [PolyBlepOsc; MAX_UNISON_VOICES],
    osc2: [PolyBlepOsc; MAX_UNISON_VOICES],
    sub_osc: PolyBlepOsc,
    noise: NoiseGen,
    filter_l: ZdfSvf,
    filter_r: ZdfSvf,
    phase_rng_seed: u32,
    phase_rng_state: u32,
    pub amp_env: AdsrEnv,
    pub filter_env: AdsrEnv,
    pub aux_env: AdsrEnv,

    pub poly_mod: PolyModOffsets,
    pub poly_tuning_semitones: f32,
    pub poly_gain: f32,
    pub poly_pan: f32,
    pub poly_pressure: f32,
    pub poly_timbre: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self::new()
    }
}

impl Voice {
    pub const fn new() -> Self {
        Self::with_noise_seed(0x6D2B_79F5)
    }

    pub const fn with_noise_seed(seed: u32) -> Self {
        let phase_seed = {
            let mixed = seed ^ 0x517C_C1B7;
            if mixed == 0 { 0x517C_C1B7 } else { mixed }
        };
        Self {
            voice_id: None,
            channel: 0,
            note: 0,
            velocity: 0.0,
            held: false,
            age: 0,
            current_pitch: 60.0,
            target_pitch: 60.0,
            osc1: [PolyBlepOsc::new(); MAX_UNISON_VOICES],
            osc2: [PolyBlepOsc::new(); MAX_UNISON_VOICES],
            sub_osc: PolyBlepOsc::new(),
            noise: NoiseGen::new(seed),
            filter_l: ZdfSvf::new(),
            filter_r: ZdfSvf::new(),
            phase_rng_seed: phase_seed,
            phase_rng_state: phase_seed,
            amp_env: AdsrEnv::new(),
            filter_env: AdsrEnv::new(),
            aux_env: AdsrEnv::new(),
            poly_mod: PolyModOffsets {
                pitch_semitones: 0.0,
                cutoff_octaves: 0.0,
                gain_db: 0.0,
                pan: 0.0,
            },
            poly_tuning_semitones: 0.0,
            poly_gain: 1.0,
            poly_pan: 0.0,
            poly_pressure: 0.0,
            poly_timbre: 0.0,
        }
    }

    #[inline]
    fn next_phase_rng_unit(&mut self) -> f32 {
        let mut x = if self.phase_rng_state == 0 {
            self.phase_rng_seed
        } else {
            self.phase_rng_state
        };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.phase_rng_state = x;
        (x >> 8) as f32 / 16_777_216.0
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
        for k in 0..MAX_UNISON_VOICES {
            self.osc1[k].reset();
            self.osc2[k].reset();
        }
        self.sub_osc.reset();
        self.noise.reset();
        self.filter_l.reset();
        self.filter_r.reset();
        self.phase_rng_state = self.phase_rng_seed;
        self.amp_env.reset();
        self.filter_env.reset();
        self.aux_env.reset();
        self.reset_poly_mod();
    }

    fn reset_poly_mod(&mut self) {
        self.poly_mod = PolyModOffsets::default();
        self.poly_tuning_semitones = 0.0;
        self.poly_gain = 1.0;
        self.poly_pan = 0.0;
        self.poly_pressure = 0.0;
        self.poly_timbre = 0.0;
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
        unison_phase_spread: f32,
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
                let phase_spread = if unison_phase_spread.is_finite() {
                    unison_phase_spread.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if phase_spread <= 0.0 {
                    for k in 0..MAX_UNISON_VOICES {
                        self.osc1[k].reset_with_phase(0.0);
                        self.osc2[k].reset_with_phase(0.0);
                    }
                } else {
                    for k in 0..MAX_UNISON_VOICES {
                        let p1 = self.next_phase_rng_unit() * phase_spread;
                        let p2 = self.next_phase_rng_unit() * phase_spread;
                        self.osc1[k].reset_with_phase(p1);
                        self.osc2[k].reset_with_phase(p2);
                    }
                }
                self.sub_osc.reset();
                self.noise.reset_filter();
                self.filter_l.reset();
                self.filter_r.reset();
            }
            self.amp_env.trigger(was_idle);
            self.filter_env.trigger(was_idle);
            self.aux_env.trigger(was_idle);
        } else {
            // Legato glide: preserve oscillator/filter state and smoothly re-enter attack if needed.
            if self.amp_env.is_idle() {
                self.amp_env.trigger(true);
                self.filter_env.trigger(true);
                self.aux_env.trigger(true);
            }
        }
        self.reset_poly_mod();
    }

    pub fn release(&mut self) {
        self.held = false;
        self.amp_env.release();
        self.filter_env.release();
        self.aux_env.release();
    }

    pub fn choke(&mut self) {
        self.held = false;
        self.amp_env.force_idle();
        self.filter_env.force_idle();
        self.aux_env.force_idle();
    }

    /// Render one stereo sample.
    /// Sets `just_finished` to true on the sample where the voice transitions to idle.
    #[inline]
    pub fn next_frame(
        &mut self,
        params: &SynthParams,
        sample_rate: f32,
        global_mod: GlobalModState,
        just_finished: &mut bool,
    ) -> (f32, f32) {
        *just_finished = false;
        if self.amp_env.is_idle() {
            return (0.0, 0.0);
        }

        // Step filter and aux envelopes first so both are available in the mod matrix on this sample.
        let f_env = self.filter_env.next_sample(
            params.filter_attack_s,
            params.filter_decay_s,
            params.filter_sustain,
            params.filter_release_s,
            sample_rate,
        );
        let aux_env = self.aux_env.next_sample(
            params.aux_attack_s,
            params.aux_decay_s,
            params.aux_sustain,
            params.aux_release_s,
            sample_rate,
        );
        let mod_out = evaluate_mod_matrix(
            &params.mod_slots,
            &ModInputs {
                lfo1: global_mod.lfo1,
                lfo2: global_mod.lfo2,
                aux_env,
                filter_env: f_env,
                velocity: self.velocity,
                poly_aftertouch: self.poly_pressure,
                channel_aftertouch: global_mod.channel_aftertouch,
                mod_wheel: global_mod.mod_wheel,
                poly_timbre: self.poly_timbre,
            },
        );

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

        let total_note =
            (self.current_pitch + pitch_offset + mod_out.pitch_semitones).clamp(-24.0, 150.0);
        let osc1_note = (total_note + mod_out.osc1_pitch_semitones).clamp(-24.0, 150.0);
        let osc2_note = (total_note + mod_out.osc2_pitch_semitones).clamp(-24.0, 150.0);
        let base_freq = 440.0 * 2.0_f32.powf((total_note - 69.0) / 12.0);

        let osc1_pw =
            (sanitize_pw(params.osc1_pulse_width) + mod_out.pulse_width).clamp(0.05, 0.95);
        let osc2_pw =
            (sanitize_pw(params.osc2_pulse_width) + mod_out.pulse_width).clamp(0.05, 0.95);

        let osc1_level = (sanitize_level(params.osc1_level) - mod_out.osc_mix).clamp(0.0, 1.0);
        let osc2_level = (sanitize_level(params.osc2_level) + mod_out.osc_mix).clamp(0.0, 1.0);
        let sub_level = sanitize_level(params.sub_level);
        let noise_level = sanitize_level(params.noise_level);

        let count = (params.unison_voices as usize).clamp(1, MAX_UNISON_VOICES);
        let uni_detune = if params.unison_detune_cents.is_finite() {
            params.unison_detune_cents.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let uni_spread = if params.unison_stereo_spread.is_finite() {
            params.unison_stereo_spread.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let norm = 1.0 / (count as f32).sqrt();

        let mut osc_mix_l = 0.0_f32;
        let mut osc_mix_r = 0.0_f32;

        for k in 0..count {
            let pos = if count == 1 {
                0.0
            } else {
                -1.0 + 2.0 * (k as f32) / ((count - 1) as f32)
            };
            let detune_k = pos * uni_detune;
            let osc1_freq = compute_osc_freq(
                osc1_note,
                params.osc1_octave,
                params.osc1_semitones,
                params.osc1_detune_cents,
                detune_k,
            );
            let osc2_freq = compute_osc_freq(
                osc2_note,
                params.osc2_octave,
                params.osc2_semitones,
                params.osc2_detune_cents,
                detune_k,
            );

            let (s1, wrap1) = self.osc1[k].next_sample_with_wrap(
                params.osc1_waveform,
                osc1_freq,
                sample_rate,
                osc1_pw,
            );
            let s2 =
                self.osc2[k].next_sample(params.osc2_waveform, osc2_freq, sample_rate, osc2_pw);
            if params.osc2_hard_sync
                && let Some(wrap_frac) = wrap1
            {
                self.osc2[k].sync_to_wrap(wrap_frac, osc2_freq, sample_rate);
            }

            let u_sig = (0.45 * osc1_level * s1 + 0.45 * osc2_level * s2) * norm;
            let u_pan = (pos * uni_spread).clamp(-1.0, 1.0);
            let u_angle = (u_pan + 1.0) * FRAC_PI_4;
            osc_mix_l += u_sig * (u_angle.cos() * SQRT_2);
            osc_mix_r += u_sig * (u_angle.sin() * SQRT_2);
        }

        let s_sub = if sub_level > 0.0 {
            let sub_wave = match params.osc1_waveform {
                Waveform::Sine => Waveform::Sine,
                _ => Waveform::Pulse,
            };
            let sub_mult = match params.sub_octave {
                SubOctave::MinusOne => 0.5,
                SubOctave::MinusTwo => 0.25,
            };
            self.sub_osc
                .next_sample(sub_wave, base_freq * sub_mult, sample_rate, 0.5)
        } else {
            0.0
        };

        let s_noise = if noise_level > 0.0 {
            self.noise.next_sample(params.noise_type)
        } else {
            0.0
        };

        let center_extra = 0.40 * sub_level * s_sub + 0.35 * noise_level * s_noise;
        osc_mix_l += center_extra;
        osc_mix_r += center_extra;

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
        let total_octaves =
            (env_amt * 4.0 * f_env + cutoff_oct + mod_out.cutoff_octaves).clamp(-12.0, 12.0);
        let base_cutoff = if params.filter_cutoff_hz.is_finite() {
            params.filter_cutoff_hz.clamp(20.0, 20_000.0)
        } else {
            2400.0
        };
        let mod_cutoff = base_cutoff * 2.0_f32.powf(total_octaves);
        let base_res = if params.filter_resonance.is_finite() {
            params.filter_resonance.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mod_res = (base_res + mod_out.resonance).clamp(0.0, 1.0);

        let filtered_l = self.filter_l.process(
            osc_mix_l,
            params.filter_mode,
            mod_cutoff,
            mod_res,
            params.filter_drive,
            sample_rate,
        );
        let filtered_r = self.filter_r.process(
            osc_mix_r,
            params.filter_mode,
            mod_cutoff,
            mod_res,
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
        let mod_amp = (1.0 + mod_out.amp).clamp(0.0, 2.0);

        let amp_gain = a_env * self.velocity * poly_gain * poly_db_lin * mod_amp;

        let pan = (if self.poly_pan.is_finite() {
            self.poly_pan
        } else {
            0.0
        } + if self.poly_mod.pan.is_finite() {
            self.poly_mod.pan
        } else {
            0.0
        } + mod_out.pan)
            .clamp(-1.0, 1.0);

        let angle = (pan + 1.0) * FRAC_PI_4;
        let left = filtered_l * amp_gain * angle.cos();
        let right = filtered_r * amp_gain * angle.sin();

        (
            if left.is_finite() { left } else { 0.0 },
            if right.is_finite() { right } else { 0.0 },
        )
    }
}
