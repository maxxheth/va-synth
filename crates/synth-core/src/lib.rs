//! Pure Rust, zero-allocation, lock-free Virtual Analog DSP engine.

pub mod env;
pub mod filter;
pub mod lfo;
pub mod mod_matrix;
pub mod osc;
pub mod voice;

pub use lfo::{Lfo, LfoShape, LfoSyncDiv};
pub use mod_matrix::{
    MOD_MATRIX_SLOTS, ModDest, ModInputs, ModOutputs, ModSlot, ModSource, evaluate_mod_matrix,
};
use voice::{GlobalModState, Voice};

pub const MAX_VOICES: usize = 16;
pub const MAX_UNISON_VOICES: usize = 7;
const MAX_TERMINATED: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Waveform {
    #[default]
    Saw,
    Pulse,
    Triangle,
    Sine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterMode {
    #[default]
    LowPass,
    BandPass,
    HighPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoiseType {
    #[default]
    White,
    Pink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubOctave {
    #[default]
    MinusOne,
    MinusTwo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthParams {
    pub osc1_waveform: Waveform,
    pub osc1_octave: i8,
    pub osc1_semitones: i8,
    pub osc1_detune_cents: f32,
    pub osc1_pulse_width: f32,
    pub osc1_level: f32,
    pub osc2_waveform: Waveform,
    pub osc2_octave: i8,
    pub osc2_semitones: i8,
    pub osc2_detune_cents: f32,
    pub osc2_pulse_width: f32,
    pub osc2_level: f32,
    pub osc2_hard_sync: bool,
    pub sub_level: f32,
    pub sub_octave: SubOctave,
    pub noise_type: NoiseType,
    pub noise_level: f32,
    pub filter_mode: FilterMode,
    pub filter_cutoff_hz: f32,
    pub filter_resonance: f32,
    pub filter_env_amount: f32,
    pub filter_drive: f32,
    pub amp_attack_s: f32,
    pub amp_decay_s: f32,
    pub amp_sustain: f32,
    pub amp_release_s: f32,
    pub filter_attack_s: f32,
    pub filter_decay_s: f32,
    pub filter_sustain: f32,
    pub filter_release_s: f32,
    pub master_gain: f32,
    pub glide_s: f32,
    pub mono_mode: bool,
    pub unison_voices: u8,
    pub unison_detune_cents: f32,
    pub unison_stereo_spread: f32,
    pub unison_phase_spread: f32,
    pub lfo1_shape: LfoShape,
    pub lfo1_rate_hz: f32,
    pub lfo1_tempo_sync: bool,
    pub lfo1_sync_div: LfoSyncDiv,
    pub lfo2_shape: LfoShape,
    pub lfo2_rate_hz: f32,
    pub lfo2_tempo_sync: bool,
    pub lfo2_sync_div: LfoSyncDiv,
    pub aux_attack_s: f32,
    pub aux_decay_s: f32,
    pub aux_sustain: f32,
    pub aux_release_s: f32,
    pub mod_slots: [ModSlot; MOD_MATRIX_SLOTS],
}

impl Default for SynthParams {
    fn default() -> Self {
        Self {
            osc1_waveform: Waveform::Saw,
            osc1_octave: 0,
            osc1_semitones: 0,
            osc1_detune_cents: 0.0,
            osc1_pulse_width: 0.5,
            osc1_level: 0.8,
            osc2_waveform: Waveform::Saw,
            osc2_octave: 0,
            osc2_semitones: 0,
            osc2_detune_cents: 8.0,
            osc2_pulse_width: 0.5,
            osc2_level: 0.8,
            osc2_hard_sync: false,
            sub_level: 0.25,
            sub_octave: SubOctave::MinusOne,
            noise_type: NoiseType::White,
            noise_level: 0.0,
            filter_mode: FilterMode::LowPass,
            filter_cutoff_hz: 2400.0,
            filter_resonance: 0.2,
            filter_env_amount: 0.35,
            filter_drive: 0.1,
            amp_attack_s: 0.008,
            amp_decay_s: 0.22,
            amp_sustain: 0.7,
            amp_release_s: 0.28,
            filter_attack_s: 0.006,
            filter_decay_s: 0.30,
            filter_sustain: 0.25,
            filter_release_s: 0.25,
            master_gain: 0.5,
            glide_s: 0.0,
            mono_mode: false,
            unison_voices: 1,
            unison_detune_cents: 15.0,
            unison_stereo_spread: 0.5,
            unison_phase_spread: 0.0,
            lfo1_shape: LfoShape::Sine,
            lfo1_rate_hz: 2.0,
            lfo1_tempo_sync: false,
            lfo1_sync_div: LfoSyncDiv::Quarter,
            lfo2_shape: LfoShape::Triangle,
            lfo2_rate_hz: 0.5,
            lfo2_tempo_sync: false,
            lfo2_sync_div: LfoSyncDiv::Half,
            aux_attack_s: 0.02,
            aux_decay_s: 0.35,
            aux_sustain: 0.0,
            aux_release_s: 0.25,
            mod_slots: [ModSlot::default(); MOD_MATRIX_SLOTS],
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PolyModOffsets {
    pub pitch_semitones: f32,
    pub cutoff_octaves: f32,
    pub gain_db: f32,
    pub pan: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminatedVoice {
    pub voice_id: Option<i32>,
    pub channel: u8,
    pub note: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MonoHeldNote {
    voice_id: Option<i32>,
    channel: u8,
    note: u8,
    velocity: f32,
}

impl MonoHeldNote {
    const EMPTY: Self = Self {
        voice_id: None,
        channel: 0,
        note: 0,
        velocity: 0.0,
    };

    fn matches(&self, voice_id: Option<i32>, channel: Option<u8>, note: Option<u8>) -> bool {
        match voice_id {
            Some(id) => self.voice_id == Some(id),
            None => {
                channel.is_none_or(|c| self.channel == c) && note.is_none_or(|n| self.note == n)
            }
        }
    }

    fn descriptor(&self) -> TerminatedVoice {
        TerminatedVoice {
            voice_id: self.voice_id,
            channel: self.channel,
            note: self.note,
        }
    }
}

pub struct SynthEngine {
    sample_rate: f32,
    params: SynthParams,
    voices: [Voice; MAX_VOICES],
    lfo1: Lfo,
    lfo2: Lfo,
    host_bpm: f32,
    channel_aftertouch: f32,
    mod_wheel: f32,
    age_counter: u64,
    last_pitch: Option<f32>,
    mono_stack: [MonoHeldNote; MAX_VOICES],
    mono_stack_len: usize,
    terminated: [TerminatedVoice; MAX_TERMINATED],
    terminated_count: usize,
}

#[inline]
fn sanitize_sample_rate(sr: f32) -> f32 {
    if sr.is_finite() && sr >= 1000.0 {
        sr.clamp(1000.0, 768_000.0)
    } else {
        44_100.0
    }
}

#[inline]
fn is_better_steal_candidate(cand: &Voice, best: &Voice) -> bool {
    match (cand.held, best.held) {
        (false, true) => true,
        (true, false) => false,
        (false, false) => {
            let diff = cand.current_level() - best.current_level();
            if diff.abs() <= 1.0e-5 {
                cand.age < best.age
            } else {
                diff < 0.0
            }
        }
        (true, true) => cand.age < best.age,
    }
}

impl SynthEngine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            params: SynthParams::default(),
            voices: core::array::from_fn(|i| {
                Voice::with_noise_seed(0x9E37_79B9_u32.wrapping_mul(i as u32 + 1) ^ 0xA5A5_5A5A)
            }),
            lfo1: Lfo::new(0x1357_9BDF),
            lfo2: Lfo::new(0x2468_ACE1),
            host_bpm: 120.0,
            channel_aftertouch: 0.0,
            mod_wheel: 0.0,
            age_counter: 0,
            last_pitch: None,
            mono_stack: [MonoHeldNote::EMPTY; MAX_VOICES],
            mono_stack_len: 0,
            terminated: [TerminatedVoice {
                voice_id: None,
                channel: 0,
                note: 0,
            }; MAX_TERMINATED],
            terminated_count: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.lfo1.reset();
        self.lfo2.reset();
        self.channel_aftertouch = 0.0;
        self.mod_wheel = 0.0;
        self.age_counter = 0;
        self.last_pitch = None;
        self.mono_stack_len = 0;
        self.terminated_count = 0;
    }

    pub fn set_params(&mut self, params: SynthParams) {
        if self.params.mono_mode && !params.mono_mode && self.mono_stack_len > 0 {
            // Flush non-sounding stacked notes so they are not leaked when leaving mono mode.
            let non_sounding = self.mono_stack_len.saturating_sub(1);
            for i in 0..non_sounding {
                let tv = self.mono_stack[i].descriptor();
                self.push_terminated(tv);
            }
            self.mono_stack_len = 0;
        }
        self.params = params;
    }

    fn push_terminated(&mut self, tv: TerminatedVoice) {
        if self.terminated_count < MAX_TERMINATED {
            self.terminated[self.terminated_count] = tv;
            self.terminated_count += 1;
        }
    }

    pub fn note_on(&mut self, voice_id: Option<i32>, channel: u8, note: u8, velocity: f32) {
        self.age_counter = self.age_counter.wrapping_add(1);
        let age = self.age_counter;
        let glide_active = self.params.glide_s.is_finite() && self.params.glide_s > 0.0005;

        if self.params.mono_mode {
            // Release/choke any extra poly voices if switching from poly to mono.
            for i in 1..MAX_VOICES {
                if self.voices[i].is_active() {
                    let desc = self.voices[i].descriptor();
                    self.voices[i].choke();
                    self.push_terminated(desc);
                }
            }

            let was_active = self.voices[0].is_active();
            let legato = self.mono_stack_len > 0;
            let prev_pitch = if was_active {
                Some(self.voices[0].current_pitch())
            } else if glide_active {
                self.last_pitch
            } else {
                None
            };

            if !legato && was_active {
                // Replacing a releasing (non-held) mono voice: terminate the old descriptor.
                let desc = self.voices[0].descriptor();
                if desc.voice_id != voice_id || desc.channel != channel || desc.note != note {
                    self.push_terminated(desc);
                }
            }

            if self.mono_stack_len == MAX_VOICES {
                // Evict oldest held note at bottom of stack.
                let evicted = self.mono_stack[0].descriptor();
                self.push_terminated(evicted);
                for i in 1..MAX_VOICES {
                    self.mono_stack[i - 1] = self.mono_stack[i];
                }
                self.mono_stack_len -= 1;
            }

            self.mono_stack[self.mono_stack_len] = MonoHeldNote {
                voice_id,
                channel,
                note,
                velocity,
            };
            self.mono_stack_len += 1;

            self.voices[0].start(
                voice_id,
                channel,
                note,
                velocity,
                age,
                prev_pitch,
                legato,
                self.params.unison_phase_spread,
            );
            self.last_pitch = Some(note as f32);
            return;
        }

        let poly_glide_from = if glide_active { self.last_pitch } else { None };
        self.last_pitch = Some(note as f32);

        // Polyphonic allocation:
        // 1. Reuse slot if exact voice_id is already active.
        if let Some(id) = voice_id
            && let Some(idx) = self
                .voices
                .iter()
                .position(|v| v.is_active() && v.voice_id == Some(id))
        {
            self.voices[idx].start(
                voice_id,
                channel,
                note,
                velocity,
                age,
                poly_glide_from,
                false,
                self.params.unison_phase_spread,
            );
            return;
        }

        // 2. Find first idle voice.
        if let Some(idx) = self.voices.iter().position(|v| !v.is_active()) {
            self.voices[idx].start(
                voice_id,
                channel,
                note,
                velocity,
                age,
                poly_glide_from,
                false,
                self.params.unison_phase_spread,
            );
            return;
        }

        // 3. Steal: prefer releasing (!held) with lowest level (tie-broken by oldest age),
        //    otherwise oldest held voice.
        let mut steal_idx = 0;
        for i in 1..MAX_VOICES {
            if is_better_steal_candidate(&self.voices[i], &self.voices[steal_idx]) {
                steal_idx = i;
            }
        }

        let stolen_desc = self.voices[steal_idx].descriptor();
        self.push_terminated(stolen_desc);
        self.voices[steal_idx].start(
            voice_id,
            channel,
            note,
            velocity,
            age,
            poly_glide_from,
            false,
            self.params.unison_phase_spread,
        );
    }

    pub fn note_off(&mut self, voice_id: Option<i32>, channel: u8, note: u8) {
        self.note_off_matching(voice_id, Some(channel), Some(note));
    }

    pub fn note_off_matching(
        &mut self,
        voice_id: Option<i32>,
        channel: Option<u8>,
        note: Option<u8>,
    ) {
        if self.mono_stack_len > 0 {
            let old_top_idx = self.mono_stack_len - 1;
            let top_matched = self.mono_stack[old_top_idx].matches(voice_id, channel, note);
            let old_top_desc = self.mono_stack[old_top_idx].descriptor();

            // Remove all matching entries, terminating any non-sounding ones immediately.
            let mut write_idx = 0;
            for read_idx in 0..self.mono_stack_len {
                let entry = self.mono_stack[read_idx];
                if entry.matches(voice_id, channel, note) {
                    if read_idx != old_top_idx {
                        self.push_terminated(entry.descriptor());
                    }
                } else {
                    self.mono_stack[write_idx] = entry;
                    write_idx += 1;
                }
            }
            self.mono_stack_len = write_idx;

            if top_matched {
                if self.mono_stack_len > 0 {
                    // Sounding note was replaced by returning to a still-held note beneath it.
                    self.push_terminated(old_top_desc);
                    let next = self.mono_stack[self.mono_stack_len - 1];
                    self.age_counter = self.age_counter.wrapping_add(1);
                    let prev_pitch = Some(self.voices[0].current_pitch());
                    self.voices[0].start(
                        next.voice_id,
                        next.channel,
                        next.note,
                        next.velocity,
                        self.age_counter,
                        prev_pitch,
                        true,
                        self.params.unison_phase_spread,
                    );
                } else if self.voices[0].is_active() {
                    self.voices[0].release();
                }
            }
            return;
        }

        for v in &mut self.voices {
            if v.matches_opt(voice_id, channel, note) {
                v.release();
            }
        }
    }

    pub fn choke(&mut self, voice_id: Option<i32>, channel: u8, note: u8) {
        self.choke_matching(voice_id, Some(channel), Some(note));
    }

    pub fn choke_matching(&mut self, voice_id: Option<i32>, channel: Option<u8>, note: Option<u8>) {
        let mut top_matched = false;
        if self.mono_stack_len > 0 {
            let old_top_idx = self.mono_stack_len - 1;
            top_matched = self.mono_stack[old_top_idx].matches(voice_id, channel, note);
            let mut write_idx = 0;
            for read_idx in 0..self.mono_stack_len {
                let entry = self.mono_stack[read_idx];
                if entry.matches(voice_id, channel, note) {
                    if read_idx != old_top_idx {
                        self.push_terminated(entry.descriptor());
                    }
                } else {
                    self.mono_stack[write_idx] = entry;
                    write_idx += 1;
                }
            }
            self.mono_stack_len = write_idx;
        }

        for i in 0..MAX_VOICES {
            if self.voices[i].matches_opt(voice_id, channel, note) {
                let desc = self.voices[i].descriptor();
                self.voices[i].choke();
                self.push_terminated(desc);
            }
        }

        if top_matched && self.mono_stack_len > 0 {
            let next = self.mono_stack[self.mono_stack_len - 1];
            self.age_counter = self.age_counter.wrapping_add(1);
            let glide_active = self.params.glide_s.is_finite() && self.params.glide_s > 0.0005;
            let prev_pitch = if glide_active { self.last_pitch } else { None };
            self.voices[0].start(
                next.voice_id,
                next.channel,
                next.note,
                next.velocity,
                self.age_counter,
                prev_pitch,
                false,
                self.params.unison_phase_spread,
            );
        }
    }

    pub fn set_poly_mod(&mut self, voice_id: i32, offsets: PolyModOffsets) {
        for v in &mut self.voices {
            if v.is_active() && v.voice_id == Some(voice_id) {
                v.poly_mod = offsets;
            }
        }
    }

    pub fn set_poly_tuning(&mut self, voice_id: i32, semitones: f32) {
        for v in &mut self.voices {
            if v.is_active() && v.voice_id == Some(voice_id) {
                v.poly_tuning_semitones = semitones;
            }
        }
    }

    pub fn set_poly_gain(&mut self, voice_id: i32, gain: f32) {
        for v in &mut self.voices {
            if v.is_active() && v.voice_id == Some(voice_id) {
                v.poly_gain = gain;
            }
        }
    }

    pub fn set_poly_pan(&mut self, voice_id: i32, pan: f32) {
        for v in &mut self.voices {
            if v.is_active() && v.voice_id == Some(voice_id) {
                v.poly_pan = pan;
            }
        }
    }

    pub fn set_host_bpm(&mut self, bpm: f32) {
        self.host_bpm = if bpm.is_finite() {
            bpm.clamp(20.0, 400.0)
        } else {
            120.0
        };
    }

    pub fn set_channel_aftertouch(&mut self, value: f32) {
        self.channel_aftertouch = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn set_mod_wheel(&mut self, value: f32) {
        self.mod_wheel = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn set_poly_pressure(
        &mut self,
        voice_id: Option<i32>,
        channel: Option<u8>,
        note: Option<u8>,
        pressure: f32,
    ) {
        let clamped = if pressure.is_finite() {
            pressure.clamp(0.0, 1.0)
        } else {
            0.0
        };
        for v in &mut self.voices {
            if v.matches_opt(voice_id, channel, note) {
                v.poly_pressure = clamped;
            }
        }
    }

    pub fn set_poly_timbre(
        &mut self,
        voice_id: Option<i32>,
        channel: Option<u8>,
        note: Option<u8>,
        timbre: f32,
    ) {
        let clamped = if timbre.is_finite() {
            timbre.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        for v in &mut self.voices {
            if v.matches_opt(voice_id, channel, note) {
                v.poly_timbre = clamped;
            }
        }
    }

    pub fn next_frame(&mut self) -> (f32, f32) {
        let lfo1 = self.lfo1.next_sample(
            self.params.lfo1_shape,
            self.params.lfo1_rate_hz,
            self.params.lfo1_tempo_sync,
            self.params.lfo1_sync_div,
            self.host_bpm,
            self.sample_rate,
        );
        let lfo2 = self.lfo2.next_sample(
            self.params.lfo2_shape,
            self.params.lfo2_rate_hz,
            self.params.lfo2_tempo_sync,
            self.params.lfo2_sync_div,
            self.host_bpm,
            self.sample_rate,
        );
        let global_mod = GlobalModState {
            lfo1,
            lfo2,
            channel_aftertouch: self.channel_aftertouch,
            mod_wheel: self.mod_wheel,
        };

        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;

        for i in 0..MAX_VOICES {
            if self.voices[i].is_active() {
                let mut just_finished = false;
                let (l, r) = self.voices[i].next_frame(
                    &self.params,
                    self.sample_rate,
                    global_mod,
                    &mut just_finished,
                );
                sum_l += l;
                sum_r += r;
                if just_finished {
                    let desc = self.voices[i].descriptor();
                    self.push_terminated(desc);
                }
            }
        }

        let gain = if self.params.master_gain.is_finite() {
            self.params.master_gain.clamp(0.0, 2.0)
        } else {
            0.5
        };

        // Gentle soft-clip safety ceiling to prevent hard digital clipping on dense chords.
        let out_l = (sum_l * gain).tanh();
        let out_r = (sum_r * gain).tanh();

        (
            if out_l.is_finite() { out_l } else { 0.0 },
            if out_r.is_finite() { out_r } else { 0.0 },
        )
    }

    pub fn drain_terminated_voices<F: FnMut(TerminatedVoice)>(&mut self, mut f: F) {
        for &tv in self.terminated.iter().take(self.terminated_count) {
            f(tv);
        }
        self.terminated_count = 0;
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.is_active()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::AdsrEnv;
    use crate::filter::ZdfSvf;
    use crate::osc::PolyBlepOsc;

    fn assert_send<T: Send>() {}

    #[test]
    fn engine_is_send() {
        assert_send::<SynthEngine>();
    }

    #[test]
    fn oscillators_finite_and_bounded() {
        let sr = 48_000.0;
        let waveforms = [
            Waveform::Saw,
            Waveform::Pulse,
            Waveform::Triangle,
            Waveform::Sine,
        ];
        for wf in waveforms {
            for &freq in &[32.7, 440.0, 4186.0] {
                let mut osc = PolyBlepOsc::new();
                for _ in 0..4096 {
                    let s = osc.next_sample(wf, freq, sr, 0.25);
                    assert!(s.is_finite(), "non-finite sample for {wf:?} at {freq}");
                    assert!(
                        s.abs() <= 1.3,
                        "sample out of bounds ({s}) for {wf:?} at {freq}"
                    );
                }
            }
        }
    }

    #[test]
    fn filter_stable_across_extremes() {
        let sr = 44_100.0;
        let modes = [
            FilterMode::LowPass,
            FilterMode::BandPass,
            FilterMode::HighPass,
        ];
        for mode in modes {
            for &cutoff in &[20.0, 200.0, 2400.0, 20_000.0] {
                for &res in &[0.0, 0.5, 1.0] {
                    let mut filter = ZdfSvf::new();
                    for i in 0..2000 {
                        let input = if i % 64 < 32 { 0.8 } else { -0.8 };
                        let out = filter.process(input, mode, cutoff, res, 1.0, sr);
                        assert!(
                            out.is_finite(),
                            "filter NaN/Inf at {mode:?}, fc={cutoff}, res={res}"
                        );
                        assert!(
                            out.abs() < 25.0,
                            "filter blew up ({out}) at {mode:?}, fc={cutoff}, res={res}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn adsr_lifecycle_and_termination() {
        let sr = 48_000.0;
        let mut env = AdsrEnv::new();
        assert!(env.is_idle());
        env.trigger(true);

        let mut peak = 0.0_f32;
        for _ in 0..4800 {
            let v = env.next_sample(0.01, 0.05, 0.5, 0.05, sr);
            assert!(v.is_finite());
            peak = peak.max(v);
        }
        assert!(peak >= 0.99, "expected ADSR to reach ~1.0, got {peak}");
        assert!((env.level() - 0.5).abs() < 0.02, "expected sustain ~0.5");

        env.release();
        for _ in 0..24_000 {
            env.next_sample(0.01, 0.05, 0.5, 0.05, sr);
        }
        assert!(env.is_idle(), "expected ADSR to return to Idle");
        assert_eq!(env.level(), 0.0);
    }

    #[test]
    fn voice_stealing_caps_at_max_voices() {
        let mut engine = SynthEngine::new(48_000.0);
        for i in 0..24 {
            engine.note_on(Some(i), 0, 48 + (i as u8), 0.8);
            let _ = engine.next_frame();
        }
        assert_eq!(engine.active_voice_count(), MAX_VOICES);

        let mut terminated = 0usize;
        engine.drain_terminated_voices(|_| terminated += 1);
        assert_eq!(terminated, 24 - MAX_VOICES);
    }

    #[test]
    fn poly_mod_isolation() {
        let mut engine_a = SynthEngine::new(48_000.0);
        let mut engine_b = SynthEngine::new(48_000.0);

        engine_a.note_on(Some(1), 0, 60, 0.8);
        engine_a.note_on(Some(2), 0, 67, 0.8);
        engine_a.set_poly_pan(1, -1.0);
        engine_a.set_poly_gain(2, 0.0); // mute voice 2

        engine_b.note_on(Some(1), 0, 60, 0.8);
        engine_b.set_poly_pan(1, -1.0);

        // Voice 2 is muted in engine_a, so left/right output must match engine_b closely
        // and right channel should be ~0 because voice 1 is panned hard left.
        for _ in 0..512 {
            let (la, ra) = engine_a.next_frame();
            let (lb, rb) = engine_b.next_frame();
            assert!((la - lb).abs() < 1.0e-5);
            assert!((ra - rb).abs() < 1.0e-5);
            assert!(ra.abs() < 1.0e-5);
        }
    }

    #[test]
    fn mono_glide_transitions_smoothly() {
        let mut engine = SynthEngine::new(48_000.0);
        let params = SynthParams {
            mono_mode: true,
            glide_s: 0.1,
            ..SynthParams::default()
        };
        engine.set_params(params);

        engine.note_on(Some(1), 0, 48, 0.9);
        for _ in 0..1000 {
            let (l, r) = engine.next_frame();
            assert!(l.is_finite() && r.is_finite());
        }
        assert_eq!(engine.active_voice_count(), 1);

        engine.note_on(Some(2), 0, 72, 0.9);
        assert_eq!(engine.active_voice_count(), 1);
        for _ in 0..4800 {
            let (l, r) = engine.next_frame();
            assert!(l.is_finite() && r.is_finite());
        }
    }

    #[test]
    fn triangle_first_cycle_no_dc_clip() {
        let sr = 48_000.0;
        let freq = 200.0;
        let cycle_len = (sr / freq) as usize;
        let mut osc = PolyBlepOsc::new();
        let mut sum = 0.0_f32;
        let mut max_abs = 0.0_f32;
        for _ in 0..cycle_len {
            let s = osc.next_sample(Waveform::Triangle, freq, sr, 0.5);
            sum += s;
            max_abs = max_abs.max(s.abs());
        }
        let dc = sum / cycle_len as f32;
        assert!(max_abs <= 1.05, "triangle first cycle clipped: {max_abs}");
        assert!(
            dc.abs() < 0.05,
            "triangle first cycle DC offset too high: {dc}"
        );
    }

    #[test]
    fn filter_drive_continuous_at_zero() {
        let sr = 48_000.0;
        let mut f0 = ZdfSvf::new();
        let mut f1 = ZdfSvf::new();
        let y0 = f0.process(0.5, FilterMode::LowPass, 2400.0, 0.2, 0.0, sr);
        let y1 = f1.process(0.5, FilterMode::LowPass, 2400.0, 0.2, 0.001, sr);
        assert!(
            (y1 - y0).abs() < 0.005,
            "filter drive discontinuity at 0.0: y0={y0}, y1={y1}"
        );
    }

    #[test]
    fn voice_stealing_prefers_oldest_held_over_fresh_attack() {
        let mut engine = SynthEngine::new(48_000.0);
        for i in 0..MAX_VOICES {
            engine.note_on(Some(i as i32), 0, 48 + i as u8, 0.8);
            // Advance enough that older voices are higher level while newest is in early attack.
            for _ in 0..4 {
                let _ = engine.next_frame();
            }
        }
        // Trigger 17th note; oldest held voice (voice_id = 0) must be stolen.
        engine.note_on(Some(100), 0, 72, 0.8);
        let mut stolen = Vec::new();
        engine.drain_terminated_voices(|tv| stolen.push(tv));
        assert_eq!(stolen.len(), 1);
        assert_eq!(stolen[0].voice_id, Some(0));
    }

    #[test]
    fn mono_legato_trill_return_and_exact_termination_and_polymod_reset() {
        let mut engine = SynthEngine::new(48_000.0);
        engine.set_params(SynthParams {
            mono_mode: true,
            glide_s: 0.05,
            amp_release_s: 0.02,
            ..SynthParams::default()
        });

        engine.note_on(Some(1), 0, 60, 0.9);
        engine.set_poly_pan(1, -1.0);
        for _ in 0..200 {
            let _ = engine.next_frame();
        }

        // Legato note 2 should reset poly_pan to center (0.0) so right channel is non-zero.
        engine.note_on(Some(2), 0, 67, 0.9);
        let mut r_energy = 0.0_f32;
        for _ in 0..200 {
            let (_l, r) = engine.next_frame();
            r_energy += r.abs();
        }
        assert!(
            r_energy > 0.01,
            "poly_pan leaked across mono legato note_on"
        );

        // Release note 2: should return to note 1, still 1 active voice.
        engine.note_off(Some(2), 0, 67);
        assert_eq!(engine.active_voice_count(), 1);

        // Release note 1: should finish releasing cleanly.
        engine.note_off(Some(1), 0, 60);
        for _ in 0..24_000 {
            let _ = engine.next_frame();
        }
        assert_eq!(engine.active_voice_count(), 0);

        let mut terminated = Vec::new();
        engine.drain_terminated_voices(|tv| terminated.push(tv));
        assert_eq!(
            terminated.len(),
            2,
            "expected exact 2 TerminatedVoice events: {terminated:?}"
        );
    }

    #[test]
    fn wildcard_choke_and_note_off_matching() {
        let mut engine = SynthEngine::new(48_000.0);
        engine.note_on(Some(1), 0, 60, 0.8);
        engine.note_on(Some(2), 1, 64, 0.8);
        assert_eq!(engine.active_voice_count(), 2);

        engine.choke_matching(None, None, None);
        assert_eq!(engine.active_voice_count(), 0);

        let mut terminated = Vec::new();
        engine.drain_terminated_voices(|tv| terminated.push(tv));
        assert_eq!(terminated.len(), 2);
    }

    #[test]
    fn poly_glide_and_adsr_768khz_termination() {
        let mut engine = SynthEngine::new(768_000.0);
        engine.set_params(SynthParams {
            mono_mode: false,
            glide_s: 0.05,
            amp_release_s: 0.01,
            ..SynthParams::default()
        });
        engine.note_on(Some(1), 0, 48, 0.8);
        for _ in 0..1000 {
            let _ = engine.next_frame();
        }
        engine.note_on(Some(2), 0, 72, 0.8);
        assert_eq!(engine.active_voice_count(), 2);

        // At 768 kHz with 30s release, AdsrEnv must still terminate cleanly when released.
        let mut env = AdsrEnv::new();
        env.trigger(true);
        for _ in 0..100 {
            env.next_sample(0.0005, 0.01, 1.0, 0.01, 768_000.0);
        }
        env.release();
        for _ in 0..200_000 {
            env.next_sample(0.0005, 0.01, 1.0, 0.01, 768_000.0);
        }
        assert!(env.is_idle(), "ADSR failed to reach Idle at 768 kHz");
    }

    #[test]
    fn mono_targeted_top_choke_returns_to_held_note_with_exact_termination() {
        let mut engine = SynthEngine::new(48_000.0);
        engine.set_params(SynthParams {
            mono_mode: true,
            amp_release_s: 0.01,
            ..SynthParams::default()
        });

        engine.note_on(Some(1), 0, 60, 0.8);
        engine.note_on(Some(2), 0, 67, 0.8);
        assert_eq!(engine.active_voice_count(), 1);

        // Choke only the top note (voice_id 2); note 1 must resume on voices[0].
        engine.choke_matching(Some(2), None, None);
        assert_eq!(engine.active_voice_count(), 1);

        let mut terminated = Vec::new();
        engine.drain_terminated_voices(|tv| terminated.push(tv));
        assert_eq!(terminated.len(), 1);
        assert_eq!(terminated[0].voice_id, Some(2));

        // Now release note 1 and render until idle.
        engine.note_off(Some(1), 0, 60);
        for _ in 0..24_000 {
            let _ = engine.next_frame();
        }
        assert_eq!(engine.active_voice_count(), 0);

        engine.drain_terminated_voices(|tv| terminated.push(tv));
        assert_eq!(terminated.len(), 2);
        assert_eq!(terminated[1].voice_id, Some(1));
    }

    #[test]
    fn dual_osc_independent_pitch_waveform_and_levels() {
        let mut engine_a = SynthEngine::new(48_000.0);
        let mut engine_b = SynthEngine::new(48_000.0);

        engine_a.set_params(SynthParams {
            osc1_waveform: Waveform::Sine,
            osc1_octave: -1,
            osc1_level: 1.0,
            osc2_level: 0.0,
            sub_level: 0.0,
            noise_level: 0.0,
            ..SynthParams::default()
        });
        engine_b.set_params(SynthParams {
            osc1_level: 0.0,
            osc2_waveform: Waveform::Pulse,
            osc2_semitones: 7,
            osc2_pulse_width: 0.25,
            osc2_level: 1.0,
            sub_level: 0.0,
            noise_level: 0.0,
            ..SynthParams::default()
        });

        engine_a.note_on(Some(1), 0, 60, 0.8);
        engine_b.note_on(Some(1), 0, 60, 0.8);

        let mut energy_a = 0.0_f32;
        let mut energy_b = 0.0_f32;
        let mut diff_energy = 0.0_f32;
        for _ in 0..1024 {
            let (la, ra) = engine_a.next_frame();
            let (lb, rb) = engine_b.next_frame();
            assert!(la.is_finite() && ra.is_finite() && lb.is_finite() && rb.is_finite());
            energy_a += la * la;
            energy_b += lb * lb;
            diff_energy += (la - lb).abs();
        }
        assert!(energy_a > 0.1, "osc1-only output was silent");
        assert!(energy_b > 0.1, "osc2-only output was silent");
        assert!(diff_energy > 1.0, "osc1 and osc2 outputs were identical");
    }

    #[test]
    fn osc2_hard_sync_changes_timbre_and_stays_finite() {
        let mut free_engine = SynthEngine::new(48_000.0);
        let mut sync_engine = SynthEngine::new(48_000.0);

        let base = SynthParams {
            osc1_waveform: Waveform::Saw,
            osc1_level: 0.0, // isolate Osc 2 to observe sync reset directly
            osc2_waveform: Waveform::Triangle,
            osc2_octave: 1,
            osc2_semitones: 5,
            osc2_level: 1.0,
            sub_level: 0.0,
            noise_level: 0.0,
            filter_cutoff_hz: 12_000.0,
            ..SynthParams::default()
        };
        free_engine.set_params(SynthParams {
            osc2_hard_sync: false,
            ..base
        });
        sync_engine.set_params(SynthParams {
            osc2_hard_sync: true,
            ..base
        });

        free_engine.note_on(Some(1), 0, 48, 0.9);
        sync_engine.note_on(Some(1), 0, 48, 0.9);

        let mut diff = 0.0_f32;
        for _ in 0..2048 {
            let (lf, rf) = free_engine.next_frame();
            let (ls, rs) = sync_engine.next_frame();
            assert!(lf.is_finite() && rf.is_finite() && ls.is_finite() && rs.is_finite());
            assert!(ls.abs() <= 1.0 && rs.abs() <= 1.0);
            diff += (lf - ls).abs();
        }
        assert!(diff > 1.0, "hard sync did not alter Osc 2 output");
    }

    #[test]
    fn white_and_pink_noise_bounded_and_pink_has_low_freq_tilt() {
        use crate::osc::NoiseGen;

        let mut white_gen = NoiseGen::new(12345);
        let mut pink_gen = NoiseGen::new(12345);

        let n = 16_384;
        let mut w_prev = 0.0_f32;
        let mut p_prev = 0.0_f32;
        let mut w_energy = 0.0_f32;
        let mut p_energy = 0.0_f32;
        let mut w_diff_energy = 0.0_f32;
        let mut p_diff_energy = 0.0_f32;

        for i in 0..n {
            let w = white_gen.next_sample(NoiseType::White);
            let p = pink_gen.next_sample(NoiseType::Pink);
            assert!(w.is_finite() && w.abs() <= 1.0, "white out of bounds: {w}");
            assert!(p.is_finite() && p.abs() <= 1.0, "pink out of bounds: {p}");
            w_energy += w * w;
            p_energy += p * p;
            if i > 0 {
                w_diff_energy += (w - w_prev) * (w - w_prev);
                p_diff_energy += (p - p_prev) * (p - p_prev);
            }
            w_prev = w;
            p_prev = p;
        }

        assert!(w_energy / n as f32 > 0.1, "white noise energy too low");
        assert!(p_energy / n as f32 > 0.01, "pink noise energy too low");

        // First-difference energy ratio measures high-frequency vs low-frequency content.
        // Pink noise (-3dB/oct) has much lower diff-to-signal ratio than white noise (~2.0).
        let w_ratio = w_diff_energy / w_energy;
        let p_ratio = p_diff_energy / p_energy;
        assert!(
            p_ratio < w_ratio * 0.5,
            "expected pink noise to have stronger low-freq tilt: p_ratio={p_ratio}, w_ratio={w_ratio}"
        );
    }

    #[test]
    fn sub_octave_minus_one_vs_minus_two() {
        let mut eng1 = SynthEngine::new(48_000.0);
        let mut eng2 = SynthEngine::new(48_000.0);

        let base = SynthParams {
            osc1_level: 0.0,
            osc2_level: 0.0,
            sub_level: 1.0,
            noise_level: 0.0,
            filter_cutoff_hz: 12_000.0,
            ..SynthParams::default()
        };
        eng1.set_params(SynthParams {
            sub_octave: SubOctave::MinusOne,
            ..base
        });
        eng2.set_params(SynthParams {
            sub_octave: SubOctave::MinusTwo,
            ..base
        });

        eng1.note_on(Some(1), 0, 60, 0.9);
        eng2.note_on(Some(1), 0, 60, 0.9);

        let mut zc1 = 0usize;
        let mut zc2 = 0usize;
        let mut prev1 = 0.0_f32;
        let mut prev2 = 0.0_f32;
        for _ in 0..4800 {
            let (l1, _) = eng1.next_frame();
            let (l2, _) = eng2.next_frame();
            assert!(l1.is_finite() && l2.is_finite());
            if (prev1 <= 0.0 && l1 > 0.0) || (prev1 >= 0.0 && l1 < 0.0) {
                zc1 += 1;
            }
            if (prev2 <= 0.0 && l2 > 0.0) || (prev2 >= 0.0 && l2 < 0.0) {
                zc2 += 1;
            }
            prev1 = l1;
            prev2 = l2;
        }
        assert!(zc1 > 20 && zc2 > 10);
        assert!(
            zc1 > zc2 + 10,
            "expected MinusOne ({zc1} zc) to be ~2x frequency of MinusTwo ({zc2} zc)"
        );
    }

    #[test]
    fn nan_and_inf_params_resilience() {
        let mut engine = SynthEngine::new(f32::NAN);
        engine.set_params(SynthParams {
            osc1_detune_cents: f32::NAN,
            osc1_pulse_width: f32::INFINITY,
            osc1_level: f32::NEG_INFINITY,
            osc2_detune_cents: f32::INFINITY,
            osc2_pulse_width: f32::NAN,
            osc2_level: f32::NAN,
            osc2_hard_sync: true,
            sub_level: f32::NAN,
            noise_level: f32::INFINITY,
            filter_cutoff_hz: f32::NAN,
            filter_resonance: f32::INFINITY,
            filter_drive: f32::NAN,
            master_gain: f32::INFINITY,
            glide_s: f32::NAN,
            ..SynthParams::default()
        });
        engine.note_on(Some(1), 0, 60, f32::NAN);
        for _ in 0..512 {
            let (l, r) = engine.next_frame();
            assert!(l.is_finite() && r.is_finite());
        }

        let mut osc = PolyBlepOsc::new();
        osc.sync_to_wrap(f32::NAN, f32::INFINITY, f32::NAN);
        let (s, w) = osc.next_sample_with_wrap(Waveform::Saw, f32::NAN, f32::NAN, f32::NAN);
        assert!(s.is_finite() && w.is_none());
    }

    #[test]
    fn consecutive_idle_notes_produce_distinct_noise_and_reset_is_deterministic() {
        let mut engine = SynthEngine::new(48_000.0);
        engine.set_params(SynthParams {
            osc1_level: 0.0,
            osc2_level: 0.0,
            sub_level: 0.0,
            noise_type: NoiseType::Pink,
            noise_level: 1.0,
            amp_attack_s: 0.001,
            amp_release_s: 0.002,
            filter_cutoff_hz: 16_000.0,
            ..SynthParams::default()
        });

        let render_note = |eng: &mut SynthEngine| -> Vec<f32> {
            eng.note_on(Some(1), 0, 60, 1.0);
            let mut buf = Vec::with_capacity(256);
            for _ in 0..256 {
                buf.push(eng.next_frame().0);
            }
            eng.note_off(Some(1), 0, 60);
            for _ in 0..4800 {
                let _ = eng.next_frame();
            }
            assert_eq!(eng.active_voice_count(), 0);
            buf
        };

        let first = render_note(&mut engine);
        let second = render_note(&mut engine);

        let diff: f32 = first.iter().zip(&second).map(|(a, b)| (a - b).abs()).sum();
        assert!(
            diff > 0.1,
            "consecutive idle-restarted notes produced identical noise (diff={diff})"
        );

        engine.reset();
        let after_reset = render_note(&mut engine);
        let reset_diff: f32 = first
            .iter()
            .zip(&after_reset)
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(
            reset_diff < 1.0e-6,
            "expected deterministic noise after SynthEngine::reset(), got diff={reset_diff}"
        );
    }

    #[test]
    fn unison_single_voice_with_full_spread_remains_centered() {
        let mut engine = SynthEngine::new(48_000.0);
        engine.set_params(SynthParams {
            unison_voices: 1,
            unison_detune_cents: 45.0,
            unison_stereo_spread: 1.0,
            unison_phase_spread: 0.0,
            noise_level: 0.0,
            ..SynthParams::default()
        });
        engine.note_on(Some(1), 0, 60, 0.9);
        for _ in 0..1024 {
            let (l, r) = engine.next_frame();
            assert!(l.is_finite() && r.is_finite());
            assert!(
                (l - r).abs() < 1.0e-6,
                "single-voice unison should stay centered: l={l}, r={r}"
            );
        }
    }

    #[test]
    fn unison_multi_voice_stereo_width_and_mono_collapse() {
        let mut wide = SynthEngine::new(48_000.0);
        wide.set_params(SynthParams {
            unison_voices: 7,
            unison_detune_cents: 25.0,
            unison_stereo_spread: 0.85,
            unison_phase_spread: 0.0,
            noise_level: 0.0,
            filter_cutoff_hz: 12_000.0,
            ..SynthParams::default()
        });
        wide.note_on(Some(1), 0, 57, 0.9);

        let mut stereo_diff_energy = 0.0_f32;
        for _ in 0..4096 {
            let (l, r) = wide.next_frame();
            assert!(l.is_finite() && r.is_finite());
            assert!(l.abs() <= 1.0 && r.abs() <= 1.0);
            let d = l - r;
            stereo_diff_energy += d * d;
        }
        assert!(
            stereo_diff_energy > 0.5,
            "expected substantial stereo difference energy, got {stereo_diff_energy}"
        );

        let mut mono = SynthEngine::new(48_000.0);
        mono.set_params(SynthParams {
            unison_voices: 7,
            unison_detune_cents: 25.0,
            unison_stereo_spread: 0.0,
            unison_phase_spread: 0.0,
            noise_level: 0.0,
            filter_cutoff_hz: 12_000.0,
            ..SynthParams::default()
        });
        mono.note_on(Some(1), 0, 57, 0.9);

        for _ in 0..2048 {
            let (l, r) = mono.next_frame();
            assert!(
                (l - r).abs() < 1.0e-6,
                "unison_stereo_spread == 0.0 should collapse to mono: l={l}, r={r}"
            );
        }
    }

    #[test]
    fn unison_phase_spread_randomizes_attacks_and_resets_deterministically() {
        let render_attack = |eng: &mut SynthEngine| -> Vec<(f32, f32)> {
            eng.note_on(Some(1), 0, 60, 1.0);
            let mut buf = Vec::with_capacity(128);
            for _ in 0..128 {
                buf.push(eng.next_frame());
            }
            eng.note_off(Some(1), 0, 60);
            for _ in 0..4800 {
                let _ = eng.next_frame();
            }
            assert_eq!(eng.active_voice_count(), 0);
            buf
        };

        // phase_spread == 0.0 -> identical phase-locked attacks
        let mut locked = SynthEngine::new(48_000.0);
        locked.set_params(SynthParams {
            unison_voices: 5,
            unison_detune_cents: 20.0,
            unison_stereo_spread: 0.5,
            unison_phase_spread: 0.0,
            amp_attack_s: 0.001,
            amp_release_s: 0.002,
            noise_level: 0.0,
            ..SynthParams::default()
        });
        let a1 = render_attack(&mut locked);
        let a2 = render_attack(&mut locked);
        let locked_diff: f32 = a1
            .iter()
            .zip(&a2)
            .map(|((l1, r1), (l2, r2))| (l1 - l2).abs() + (r1 - r2).abs())
            .sum();
        assert!(
            locked_diff < 1.0e-5,
            "expected identical phase-locked attacks, got diff={locked_diff}"
        );

        // phase_spread > 0.0 -> distinct consecutive attacks, deterministic after reset()
        let mut spread = SynthEngine::new(48_000.0);
        spread.set_params(SynthParams {
            unison_voices: 5,
            unison_detune_cents: 20.0,
            unison_stereo_spread: 0.5,
            unison_phase_spread: 1.0,
            amp_attack_s: 0.001,
            amp_release_s: 0.002,
            noise_level: 0.0,
            ..SynthParams::default()
        });
        let s1 = render_attack(&mut spread);
        let s2 = render_attack(&mut spread);
        let spread_diff: f32 = s1
            .iter()
            .zip(&s2)
            .map(|((l1, r1), (l2, r2))| (l1 - l2).abs() + (r1 - r2).abs())
            .sum();
        assert!(
            spread_diff > 0.1,
            "expected distinct attacks with phase spread, got diff={spread_diff}"
        );

        spread.reset();
        let s_reset = render_attack(&mut spread);
        let reset_diff: f32 = s1
            .iter()
            .zip(&s_reset)
            .map(|((l1, r1), (l2, r2))| (l1 - l2).abs() + (r1 - r2).abs())
            .sum();
        assert!(
            reset_diff < 1.0e-5,
            "expected deterministic attack after SynthEngine::reset(), got diff={reset_diff}"
        );
    }

    #[test]
    fn unison_out_of_range_and_non_finite_params_are_safe() {
        let mut engine = SynthEngine::new(48_000.0);
        for voices in [0_u8, 99_u8] {
            engine.set_params(SynthParams {
                unison_voices: voices,
                unison_detune_cents: f32::NAN,
                unison_stereo_spread: f32::INFINITY,
                unison_phase_spread: f32::NEG_INFINITY,
                ..SynthParams::default()
            });
            engine.note_on(Some(1), 0, 60, 0.8);
            for _ in 0..256 {
                let (l, r) = engine.next_frame();
                assert!(l.is_finite() && r.is_finite());
            }
            engine.choke(Some(1), 0, 60);
        }
    }

    #[test]
    fn triangle_osc_reset_with_phase_stays_bounded_and_finite() {
        let phases = [
            0.0,
            0.125,
            0.25,
            0.5,
            0.75,
            0.999,
            -0.37,
            2.65,
            -1.0e-10,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for &p in &phases {
            let mut osc = PolyBlepOsc::new();
            osc.reset_with_phase(p);
            for _ in 0..2048 {
                let s = osc.next_sample(Waveform::Triangle, 440.0, 48_000.0, 0.5);
                assert!(s.is_finite(), "non-finite triangle sample for phase={p}");
                assert!(
                    s.abs() <= 1.25,
                    "triangle sample out of bounds for phase={p}: {s}"
                );
            }
        }
    }

    #[test]
    fn lfo_all_shapes_finite_bounded_and_sh_deterministic() {
        let sr = 48_000.0;
        let shapes = [
            LfoShape::Sine,
            LfoShape::Triangle,
            LfoShape::SawUp,
            LfoShape::SawDown,
            LfoShape::Square,
            LfoShape::SampleAndHold,
        ];
        for shape in shapes {
            let mut lfo = Lfo::new(0x1234_5678);
            let mut min_v = f32::INFINITY;
            let mut max_v = f32::NEG_INFINITY;
            for _ in 0..48_000 {
                let s = lfo.next_sample(shape, 20.0, false, LfoSyncDiv::Quarter, 120.0, sr);
                assert!(s.is_finite(), "non-finite LFO sample for {shape:?}");
                assert!(
                    (-1.0..=1.0).contains(&s),
                    "LFO sample out of [-1, 1] for {shape:?}: {s}"
                );
                min_v = min_v.min(s);
                max_v = max_v.max(s);
            }
            assert!(
                min_v < -0.5 && max_v > 0.5,
                "LFO {shape:?} did not span bipolar range: [{min_v}, {max_v}]"
            );
        }

        // SampleAndHold: non-zero initial value, steps on wrap, deterministic reset
        let mut sh = Lfo::new(0xDEAD_BEEF);
        let first = sh.next_sample(
            LfoShape::SampleAndHold,
            10.0,
            false,
            LfoSyncDiv::Quarter,
            120.0,
            sr,
        );
        assert!(first != 0.0 && (-1.0..=1.0).contains(&first));
        let mut seq1 = [0.0_f32; 10_000];
        seq1[0] = first;
        for slot in seq1.iter_mut().skip(1) {
            *slot = sh.next_sample(
                LfoShape::SampleAndHold,
                10.0,
                false,
                LfoSyncDiv::Quarter,
                120.0,
                sr,
            );
        }
        // Should have multiple distinct stepped values over ~2 cycles
        let changes = seq1
            .windows(2)
            .filter(|w| (w[0] - w[1]).abs() > 1.0e-6)
            .count();
        assert!(changes >= 2, "expected S&H steps on wrap, got {changes}");

        sh.reset();
        for (i, &expected) in seq1.iter().enumerate() {
            let got = sh.next_sample(
                LfoShape::SampleAndHold,
                10.0,
                false,
                LfoSyncDiv::Quarter,
                120.0,
                sr,
            );
            assert_eq!(got, expected, "S&H mismatch after reset at sample {i}");
        }
    }

    #[test]
    fn lfo_tempo_sync_accuracy() {
        let sr = 48_000.0;
        // 120 BPM Quarter = 2.0 Hz (2 cycles in 1s, with tiny f32 phase tolerance).
        let mut lfo_q = Lfo::new(1);
        let mut wraps_q = 0_usize;
        let mut prev =
            lfo_q.next_sample(LfoShape::SawUp, 99.0, true, LfoSyncDiv::Quarter, 120.0, sr);
        for _ in 1..=48_010 {
            let cur =
                lfo_q.next_sample(LfoShape::SawUp, 99.0, true, LfoSyncDiv::Quarter, 120.0, sr);
            if cur < prev {
                wraps_q += 1;
            }
            prev = cur;
        }
        assert_eq!(wraps_q, 2, "expected 2 cycles/sec at 120 BPM Quarter");

        // 120 BPM Eighth = 4.0 Hz (4 cycles in 1s, with tiny f32 phase tolerance).
        let mut lfo_e = Lfo::new(1);
        let mut wraps_e = 0_usize;
        let mut prev_e =
            lfo_e.next_sample(LfoShape::SawUp, 99.0, true, LfoSyncDiv::Eighth, 120.0, sr);
        for _ in 1..=48_010 {
            let cur = lfo_e.next_sample(LfoShape::SawUp, 99.0, true, LfoSyncDiv::Eighth, 120.0, sr);
            if cur < prev_e {
                wraps_e += 1;
            }
            prev_e = cur;
        }
        assert_eq!(wraps_e, 4, "expected 4 cycles/sec at 120 BPM Eighth");
    }

    #[test]
    fn mod_matrix_scaling_and_nan_resilience() {
        let mut slots = [ModSlot::default(); MOD_MATRIX_SLOTS];
        slots[0] = ModSlot {
            source: ModSource::Lfo1,
            dest: ModDest::FilterCutoff,
            amount: 0.5,
        };
        slots[1] = ModSlot {
            source: ModSource::AuxEnv,
            dest: ModDest::Pitch,
            amount: 2.0, // clamped to 1.0
        };
        slots[2] = ModSlot {
            source: ModSource::ModWheel,
            dest: ModDest::FilterResonance,
            amount: f32::NAN, // sanitized to 0.0
        };
        slots[3] = ModSlot {
            source: ModSource::PolyTimbre,
            dest: ModDest::PulseWidth,
            amount: 1.0,
        };
        let inputs = ModInputs {
            lfo1: 1.0,
            aux_env: 0.5,
            mod_wheel: 1.0,
            poly_timbre: -1.0,
            ..ModInputs::default()
        };
        let out = evaluate_mod_matrix(&slots, &inputs);
        assert!((out.cutoff_octaves - 2.0).abs() < 1.0e-6);
        assert!((out.pitch_semitones - 6.0).abs() < 1.0e-6);
        assert_eq!(out.resonance, 0.0);
        assert!((out.pulse_width + 0.45).abs() < 1.0e-6);
    }

    #[test]
    fn mod_matrix_engine_routings_and_zero_parity() {
        let sr = 48_000.0;
        let base_params = SynthParams {
            osc1_waveform: Waveform::Pulse,
            osc2_waveform: Waveform::Saw,
            filter_cutoff_hz: 1200.0,
            filter_resonance: 0.3,
            amp_attack_s: 0.002,
            amp_sustain: 0.8,
            ..SynthParams::default()
        };

        let render_n = |params: SynthParams, setup: &dyn Fn(&mut SynthEngine)| -> Vec<(f32, f32)> {
            let mut engine = SynthEngine::new(sr);
            engine.set_params(params);
            engine.note_on(Some(1), 0, 60, 0.85);
            setup(&mut engine);
            (0..2048).map(|_| engine.next_frame()).collect()
        };

        // Zero-mod-matrix parity: None/None/0.0 must match default
        let baseline = render_n(base_params, &|_| {});
        let mut inactive_params = base_params;
        inactive_params.mod_slots[0] = ModSlot {
            source: ModSource::Lfo1,
            dest: ModDest::FilterCutoff,
            amount: 0.0,
        };
        inactive_params.mod_slots[1] = ModSlot {
            source: ModSource::None,
            dest: ModDest::Pan,
            amount: 1.0,
        };
        inactive_params.mod_slots[2] = ModSlot {
            source: ModSource::AuxEnv,
            dest: ModDest::None,
            amount: 1.0,
        };
        let inactive = render_n(inactive_params, &|e| {
            e.set_channel_aftertouch(0.7);
            e.set_mod_wheel(0.9);
            e.set_poly_pressure(Some(1), None, None, 0.8);
            e.set_poly_timbre(Some(1), None, None, -0.5);
        });
        assert_eq!(baseline, inactive, "inactive mod matrix altered audio");

        // Test each routing category produces a clear, finite difference from baseline
        type SetupFn = dyn Fn(&mut SynthEngine);
        let cases: &[(&str, ModSlot, &SetupFn)] = &[
            (
                "Lfo1->FilterCutoff",
                ModSlot {
                    source: ModSource::Lfo1,
                    dest: ModDest::FilterCutoff,
                    amount: 0.8,
                },
                &|_| {},
            ),
            (
                "Lfo2->Pan",
                ModSlot {
                    source: ModSource::Lfo2,
                    dest: ModDest::Pan,
                    amount: 1.0,
                },
                &|_| {},
            ),
            (
                "AuxEnv->Osc2Pitch",
                ModSlot {
                    source: ModSource::AuxEnv,
                    dest: ModDest::Osc2Pitch,
                    amount: 0.5,
                },
                &|_| {},
            ),
            (
                "AuxEnv->PulseWidth",
                ModSlot {
                    source: ModSource::AuxEnv,
                    dest: ModDest::PulseWidth,
                    amount: 0.8,
                },
                &|_| {},
            ),
            (
                "Velocity->Amp",
                ModSlot {
                    source: ModSource::Velocity,
                    dest: ModDest::Amp,
                    amount: 0.9,
                },
                &|_| {},
            ),
            (
                "PolyAftertouch->FilterCutoff",
                ModSlot {
                    source: ModSource::PolyAftertouch,
                    dest: ModDest::FilterCutoff,
                    amount: 0.9,
                },
                &|e| e.set_poly_pressure(Some(1), None, None, 0.9),
            ),
            (
                "ChannelAftertouch->FilterResonance",
                ModSlot {
                    source: ModSource::ChannelAftertouch,
                    dest: ModDest::FilterResonance,
                    amount: 0.9,
                },
                &|e| e.set_channel_aftertouch(0.9),
            ),
            (
                "ModWheel->OscMix",
                ModSlot {
                    source: ModSource::ModWheel,
                    dest: ModDest::OscMix,
                    amount: 0.8,
                },
                &|e| e.set_mod_wheel(0.8),
            ),
            (
                "PolyTimbre->FilterCutoff",
                ModSlot {
                    source: ModSource::PolyTimbre,
                    dest: ModDest::FilterCutoff,
                    amount: 0.9,
                },
                &|e| e.set_poly_timbre(Some(1), None, None, 0.8),
            ),
        ];

        for &(label, slot, setup) in cases {
            let mut p = base_params;
            p.lfo1_rate_hz = 12.0;
            p.lfo2_rate_hz = 15.0;
            p.mod_slots[0] = slot;
            let out = render_n(p, setup);
            let diff: f32 = out
                .iter()
                .zip(&baseline)
                .map(|((l1, r1), (l2, r2))| (l1 - l2).abs() + (r1 - r2).abs())
                .sum();
            assert!(
                out.iter().all(|(l, r)| l.is_finite() && r.is_finite()),
                "non-finite output for {label}"
            );
            assert!(
                diff > 0.5,
                "routing {label} had negligible effect: diff={diff}"
            );
        }
    }
}
