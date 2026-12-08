//! Pure Rust, zero-allocation, lock-free Virtual Analog DSP engine.

pub mod env;
pub mod filter;
pub mod osc;
pub mod voice;

use voice::Voice;

pub const MAX_VOICES: usize = 16;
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthParams {
    pub waveform: Waveform,
    pub pulse_width: f32,
    pub detune_cents: f32,
    pub sub_level: f32,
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
}

impl Default for SynthParams {
    fn default() -> Self {
        Self {
            waveform: Waveform::Saw,
            pulse_width: 0.5,
            detune_cents: 8.0,
            sub_level: 0.25,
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
            voices: [Voice::new(); MAX_VOICES],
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

            self.voices[0].start(voice_id, channel, note, velocity, age, prev_pitch, legato);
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

    pub fn next_frame(&mut self) -> (f32, f32) {
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;

        for i in 0..MAX_VOICES {
            if self.voices[i].is_active() {
                let mut just_finished = false;
                let (l, r) =
                    self.voices[i].next_frame(&self.params, self.sample_rate, &mut just_finished);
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
}
