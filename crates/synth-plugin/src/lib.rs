use std::sync::Arc;

use nice_plug::midi::{Channel, Key, VoiceID};
use nice_plug::prelude::*;
use synth_core::{MAX_VOICES, PolyModOffsets, SynthEngine, SynthParams};

mod params;

use params::{POLY_MOD_ID_CUTOFF, POLY_MOD_ID_DETUNE, POLY_MOD_ID_GAIN, VaSynthParams};

/// Fixed-capacity per-voice polyphonic modulation state (zero heap allocations).
#[derive(Debug, Clone, Copy, Default)]
struct VoicePolyModEntry {
    active: bool,
    voice_id: i32,
    has_cutoff_mod: bool,
    cutoff_norm_offset: f32,
    has_gain_mod: bool,
    gain_norm_offset: f32,
    has_detune_mod: bool,
    detune_norm_offset: f32,
}

pub struct VaSynthPlugin {
    params: Arc<VaSynthParams>,
    engine: SynthEngine,
    poly_mods: [VoicePolyModEntry; MAX_VOICES],
}

impl Default for VaSynthPlugin {
    fn default() -> Self {
        Self {
            params: Arc::new(VaSynthParams::default()),
            engine: SynthEngine::new(44_100.0),
            poly_mods: [VoicePolyModEntry::default(); MAX_VOICES],
        }
    }
}

impl VaSynthPlugin {
    fn upsert_poly_mod_offset(
        &mut self,
        voice_id: i32,
        poly_modulation_id: u32,
        offset: f32,
        synth_params: &SynthParams,
    ) {
        let idx = self
            .poly_mods
            .iter()
            .position(|entry| entry.active && entry.voice_id == voice_id)
            .or_else(|| self.poly_mods.iter().position(|entry| !entry.active));

        let Some(idx) = idx else {
            return;
        };

        let entry = &mut self.poly_mods[idx];
        if !entry.active {
            *entry = VoicePolyModEntry {
                active: true,
                voice_id,
                ..VoicePolyModEntry::default()
            };
        }

        match poly_modulation_id {
            POLY_MOD_ID_CUTOFF => {
                entry.has_cutoff_mod = true;
                entry.cutoff_norm_offset = offset;
            }
            POLY_MOD_ID_GAIN => {
                entry.has_gain_mod = true;
                entry.gain_norm_offset = offset;
            }
            POLY_MOD_ID_DETUNE => {
                entry.has_detune_mod = true;
                entry.detune_norm_offset = offset;
            }
            _ => {}
        }

        let entry_copy = *entry;
        let offsets = self.compute_poly_mod_offsets(&entry_copy, synth_params);
        self.engine.set_poly_mod(voice_id, offsets);
    }

    fn refresh_all_poly_mods(&mut self, synth_params: &SynthParams) {
        if !self.poly_mods.iter().any(|entry| entry.active) {
            return;
        }
        for idx in 0..MAX_VOICES {
            let entry = self.poly_mods[idx];
            if entry.active {
                let offsets = self.compute_poly_mod_offsets(&entry, synth_params);
                self.engine.set_poly_mod(entry.voice_id, offsets);
            }
        }
    }

    fn clear_poly_mod(&mut self, voice_id: i32) {
        for entry in &mut self.poly_mods {
            if entry.active && entry.voice_id == voice_id {
                *entry = VoicePolyModEntry::default();
            }
        }
    }

    /// Computes per-voice offsets relative to `synth_params` so CLAP polyphonic modulation
    /// overrides monophonic modulation rather than stacking with it.
    fn compute_poly_mod_offsets(
        &self,
        entry: &VoicePolyModEntry,
        synth_params: &SynthParams,
    ) -> PolyModOffsets {
        let cutoff_octaves = if entry.has_cutoff_mod {
            let unmod_norm = self.params.filter_cutoff_hz.unmodulated_normalized_value();
            let target_hz = self
                .params
                .filter_cutoff_hz
                .preview_plain(unmod_norm + entry.cutoff_norm_offset)
                .max(20.0);
            (target_hz / synth_params.filter_cutoff_hz.max(20.0)).log2()
        } else {
            0.0
        };

        let gain_db = if entry.has_gain_mod {
            let unmod_norm = self.params.master_gain.unmodulated_normalized_value();
            let target_gain = self
                .params
                .master_gain
                .preview_plain(unmod_norm + entry.gain_norm_offset);
            if target_gain <= 1.0e-5 {
                -96.0
            } else {
                let safe_current = synth_params.master_gain.max(1.0e-5);
                (20.0 * (target_gain / safe_current).log10()).clamp(-96.0, 48.0)
            }
        } else {
            0.0
        };

        let pitch_semitones = if entry.has_detune_mod {
            let unmod_norm = self.params.osc2_detune_cents.unmodulated_normalized_value();
            let base_detune = self.params.osc2_detune_cents.preview_plain(unmod_norm);
            let mod_detune = self
                .params
                .osc2_detune_cents
                .preview_plain(unmod_norm + entry.detune_norm_offset);
            (mod_detune - base_detune) / 100.0
        } else {
            0.0
        };

        PolyModOffsets {
            pitch_semitones,
            cutoff_octaves,
            gain_db,
            pan: 0.0,
        }
    }

    fn drain_terminated(&mut self, timing: u32, context: &mut impl ProcessContext<Self>) {
        let poly_mods = &mut self.poly_mods;
        self.engine.drain_terminated_voices(|terminated| {
            if let Some(id) = terminated.voice_id {
                for entry in poly_mods.iter_mut() {
                    if entry.active && entry.voice_id == id {
                        *entry = VoicePolyModEntry::default();
                    }
                }
            }
            let _ = context.try_send_event(NoteEvent::VoiceTerminated {
                timing,
                voice_id: terminated.voice_id.map_or(VoiceID::Wildcard, VoiceID::ID),
                channel: Channel::Number(terminated.channel),
                key: Key::Number(terminated.note),
            });
        });
    }

    fn handle_note_event(&mut self, event: PluginNoteEvent<Self>, synth_params: &SynthParams) {
        match event {
            NoteEvent::NoteOn {
                voice_id,
                channel,
                key,
                velocity,
                ..
            } => {
                if let Some(id) = voice_id.id() {
                    self.clear_poly_mod(id);
                }
                self.engine.note_on(
                    voice_id.id(),
                    channel.number().unwrap_or(0),
                    key.number_or_middle_c(),
                    velocity,
                );
            }
            NoteEvent::NoteOff {
                voice_id,
                channel,
                key,
                ..
            } => {
                self.engine
                    .note_off_matching(voice_id.id(), channel.number(), key.number());
            }
            NoteEvent::Choke {
                voice_id,
                channel,
                key,
                ..
            } => {
                if let Some(id) = voice_id.id() {
                    self.clear_poly_mod(id);
                }
                self.engine
                    .choke_matching(voice_id.id(), channel.number(), key.number());
            }
            NoteEvent::PolyModulation {
                voice_id,
                poly_modulation_id,
                normalized_offset,
                ..
            } => {
                self.upsert_poly_mod_offset(
                    voice_id,
                    poly_modulation_id,
                    normalized_offset,
                    synth_params,
                );
            }
            NoteEvent::MonoAutomation { .. } => {
                self.refresh_all_poly_mods(synth_params);
            }
            NoteEvent::PolyTuning {
                voice_id, tuning, ..
            } => {
                if let Some(id) = voice_id.id() {
                    self.engine.set_poly_tuning(id, tuning);
                }
            }
            NoteEvent::PolyVolume { voice_id, gain, .. } => {
                if let Some(id) = voice_id.id() {
                    self.engine.set_poly_gain(id, gain);
                }
            }
            NoteEvent::PolyPan { voice_id, pan, .. } => {
                if let Some(id) = voice_id.id() {
                    self.engine.set_poly_pan(id, pan);
                }
            }
            NoteEvent::PolyPressure {
                voice_id,
                channel,
                key,
                pressure,
                ..
            } => {
                self.engine.set_poly_pressure(
                    voice_id.id(),
                    channel.number(),
                    key.number(),
                    pressure,
                );
            }
            NoteEvent::PolyBrightness {
                voice_id,
                channel,
                key,
                brightness,
                ..
            } => {
                self.engine.set_poly_timbre(
                    voice_id.id(),
                    channel.number(),
                    key.number(),
                    brightness,
                );
            }
            NoteEvent::MidiChannelPressure { pressure, .. } => {
                self.engine.set_channel_aftertouch(pressure);
            }
            NoteEvent::MidiCC { cc: 1, value, .. } => {
                self.engine.set_mod_wheel(value);
            }
            _ => {}
        }
    }
}

impl Plugin for VaSynthPlugin {
    const NAME: &'static str = "VA Synth";
    const VENDOR: &'static str = "EDFX";
    const URL: &'static str = "https://edfx.co";
    const EMAIL: &'static str = "support@edfx.co";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type Editor = ();
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        None
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.engine.set_sample_rate(buffer_config.sample_rate);
        context.set_latency_samples(0);
        if context.plugin_api() == PluginApi::Clap {
            let capacity = if self.params.mono_mode.value() {
                1
            } else {
                MAX_VOICES as u32
            };
            context.set_current_voice_capacity(capacity);
        }
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.poly_mods = [VoicePolyModEntry::default(); MAX_VOICES];
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        if let Some(bpm) = context.transport().tempo {
            self.engine.set_host_bpm(bpm as f32);
        }

        let num_samples = buffer.samples() as u32;
        let mut next_event = context.next_event();

        for (sample_idx, channel_samples) in buffer.iter_samples().enumerate() {
            let sample_u32 = sample_idx as u32;
            let synth_params = self.params.sample_synth_params();
            self.engine.set_params(synth_params);

            while let Some(event) = next_event {
                if event.timing() > sample_u32 {
                    break;
                }
                self.handle_note_event(event, &synth_params);
                self.drain_terminated(sample_u32, context);
                next_event = context.next_event();
            }

            self.refresh_all_poly_mods(&synth_params);

            let (left, right) = self.engine.next_frame();
            self.drain_terminated(sample_u32, context);

            let mut ch_iter = channel_samples.into_iter();
            if let Some(l) = ch_iter.next() {
                *l = left;
            }
            if let Some(r) = ch_iter.next() {
                *r = right;
            }
        }

        // Flush any remaining events whose timing exceeded the buffer length.
        let tail_params = self.params.snapshot_synth_params();
        let tail_timing = num_samples.saturating_sub(1);
        while let Some(event) = next_event {
            self.handle_note_event(event, &tail_params);
            self.drain_terminated(tail_timing, context);
            next_event = context.next_event();
        }

        if self.engine.active_voice_count() > 0 {
            ProcessStatus::KeepAlive
        } else {
            ProcessStatus::Normal
        }
    }
}

impl ClapPlugin for VaSynthPlugin {
    const CLAP_ID: &'static str = "co.edfx.va-synth";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Polyphonic Virtual Analog Subtractive Synthesizer");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
    const CLAP_POLY_MODULATION_CONFIG: Option<PolyModulationConfig> = Some(PolyModulationConfig {
        max_voice_capacity: MAX_VOICES as u32,
        supports_overlapping_voices: true,
    });
}

impl Vst3Plugin for VaSynthPlugin {
    const VST3_CLASS_ID: [u8; 16] = *b"EdfxVaSynth00001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Instrument,
        Vst3SubCategory::Synth,
        Vst3SubCategory::Stereo,
    ];
}

nice_export_clap!(VaSynthPlugin);
nice_export_vst3!(VaSynthPlugin);

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use nice_plug::context::process::SendEventError;

    use super::*;

    struct MockProcessContext {
        in_events: VecDeque<PluginNoteEvent<VaSynthPlugin>>,
        out_events: Vec<PluginNoteEvent<VaSynthPlugin>>,
        transport: Transport,
    }

    impl MockProcessContext {
        fn new(events: Vec<PluginNoteEvent<VaSynthPlugin>>) -> Self {
            Self {
                in_events: VecDeque::from(events),
                out_events: Vec::new(),
                transport: Transport {
                    playing: true,
                    recording: false,
                    preroll_active: None,
                    sample_rate: 44_100.0,
                    tempo: Some(120.0),
                    time_sig_numerator: Some(4),
                    time_sig_denominator: Some(4),
                    pos_samples: Some(0),
                    pos_seconds: Some(0.0),
                    pos_beats: Some(0.0),
                    bar_start_pos_beats: Some(0.0),
                    bar_number: Some(0),
                    loop_range_samples: None,
                    loop_range_seconds: None,
                    loop_range_beats: None,
                },
            }
        }
    }

    impl ProcessContext<VaSynthPlugin> for MockProcessContext {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Clap
        }

        fn execute_background(&self, _task: ()) {}
        fn execute_gui(&self, _task: ()) {}

        fn transport(&self) -> &Transport {
            &self.transport
        }

        fn next_event(&mut self) -> Option<PluginNoteEvent<VaSynthPlugin>> {
            self.in_events.pop_front()
        }

        fn try_send_event(
            &mut self,
            event: PluginNoteEvent<VaSynthPlugin>,
        ) -> Result<(), (PluginNoteEvent<VaSynthPlugin>, SendEventError)> {
            self.out_events.push(event);
            Ok(())
        }

        fn set_latency_samples(&self, _samples: u32) {}
        fn request_restart(&self) {}
        fn set_current_voice_capacity(&self, _capacity: u32) {}
    }

    fn process_block(
        plugin: &mut VaSynthPlugin,
        samples: usize,
        events: Vec<PluginNoteEvent<VaSynthPlugin>>,
    ) -> (ProcessStatus, Vec<PluginNoteEvent<VaSynthPlugin>>) {
        let mut left = vec![0.0f32; samples];
        let mut right = vec![0.0f32; samples];
        let mut buffer = Buffer::default();
        // SAFETY: `left` and `right` remain valid for the duration of `buffer` within this call.
        unsafe {
            buffer.set_slices(samples, |slices| {
                slices.clear();
                slices.push(&mut left);
                slices.push(&mut right);
            });
        }
        let mut aux = AuxiliaryBuffers {
            inputs: &mut [],
            outputs: &mut [],
        };
        let mut ctx = MockProcessContext::new(events);
        let status = plugin.process(&mut buffer, &mut aux, &mut ctx);
        (status, ctx.out_events)
    }

    #[test]
    fn plugin_default_and_master_gain_smoothing_are_finite() {
        let plugin = VaSynthPlugin::default();
        assert_eq!(plugin.params.filter_cutoff_hz.value(), 2400.0);
        assert_eq!(plugin.params.master_gain.value(), 0.5);

        // Verify smoothing from 0.0 -> 1.0 produces no NaNs or panics.
        plugin.params.master_gain.smoothed.reset(0.0);
        plugin.params.master_gain.smoothed.set_target(44_100.0, 1.0);
        for _ in 0..512 {
            let v = plugin.params.master_gain.smoothed.next();
            assert!(v.is_finite(), "smoothed master_gain must be finite: {v}");
        }
    }

    #[test]
    fn voice_steal_and_same_buffer_polymod_on_17th_voice_succeeds() {
        let mut plugin = VaSynthPlugin::default();
        let mut events = Vec::new();
        for i in 0..MAX_VOICES {
            let id = (i + 1) as i32;
            events.push(NoteEvent::NoteOn {
                timing: 0,
                voice_id: VoiceID::ID(id),
                channel: Channel::Number(0),
                key: Key::Number(48 + i as u8),
                velocity: 0.8,
            });
            events.push(NoteEvent::PolyModulation {
                timing: 0,
                voice_id: id,
                poly_modulation_id: POLY_MOD_ID_CUTOFF,
                normalized_offset: 0.1,
            });
        }
        // Steal a voice at sample 4 and immediately apply poly-mod to voice 17 in the same buffer.
        events.push(NoteEvent::NoteOn {
            timing: 4,
            voice_id: VoiceID::ID(17),
            channel: Channel::Number(0),
            key: Key::Number(72),
            velocity: 0.9,
        });
        events.push(NoteEvent::PolyModulation {
            timing: 4,
            voice_id: 17,
            poly_modulation_id: POLY_MOD_ID_CUTOFF,
            normalized_offset: 0.25,
        });

        let (status, out_events) = process_block(&mut plugin, 16, events);
        assert_eq!(status, ProcessStatus::KeepAlive);
        assert_eq!(plugin.engine.active_voice_count(), MAX_VOICES);

        // Exactly one VoiceTerminated event must be emitted at sample timing 4.
        assert_eq!(out_events.len(), 1);
        assert!(matches!(
            out_events[0],
            NoteEvent::VoiceTerminated { timing: 4, .. }
        ));

        // Voice 17's poly-mod slot must be present and active.
        let v17 = plugin
            .poly_mods
            .iter()
            .find(|e| e.active && e.voice_id == 17);
        assert!(v17.is_some(), "17th voice poly_mods entry was dropped");
        assert!((v17.map_or(0.0, |e| e.cutoff_norm_offset) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn wildcard_choke_chokes_all_voices_and_clears_poly_mods() {
        let mut plugin = VaSynthPlugin::default();
        let events = vec![
            NoteEvent::NoteOn {
                timing: 0,
                voice_id: VoiceID::ID(1),
                channel: Channel::Number(0),
                key: Key::Number(60),
                velocity: 0.8,
            },
            NoteEvent::PolyModulation {
                timing: 0,
                voice_id: 1,
                poly_modulation_id: POLY_MOD_ID_CUTOFF,
                normalized_offset: 0.2,
            },
            NoteEvent::NoteOn {
                timing: 0,
                voice_id: VoiceID::ID(2),
                channel: Channel::Number(1),
                key: Key::Number(67),
                velocity: 0.8,
            },
            NoteEvent::PolyModulation {
                timing: 0,
                voice_id: 2,
                poly_modulation_id: POLY_MOD_ID_GAIN,
                normalized_offset: -0.2,
            },
            NoteEvent::Choke {
                timing: 8,
                voice_id: VoiceID::Wildcard,
                channel: Channel::Wildcard,
                key: Key::Wildcard,
            },
        ];

        let (status, out_events) = process_block(&mut plugin, 16, events);
        assert_eq!(status, ProcessStatus::Normal);
        assert_eq!(plugin.engine.active_voice_count(), 0);
        assert!(plugin.poly_mods.iter().all(|e| !e.active));
        assert_eq!(out_events.len(), 2);
        assert!(
            out_events
                .iter()
                .all(|e| matches!(e, NoteEvent::VoiceTerminated { timing: 8, .. }))
        );
    }

    #[test]
    fn polymod_overrides_monophonic_modulation_on_cutoff() {
        let plugin = VaSynthPlugin::default();
        let unmod_cutoff = plugin.params.filter_cutoff_hz.unmodulated_plain_value();

        // Simulate monophonic modulation pushing the smoothed cutoff to 4x (2 octaves above unmod).
        let synth_params = SynthParams {
            filter_cutoff_hz: unmod_cutoff * 4.0,
            ..SynthParams::default()
        };

        let entry = VoicePolyModEntry {
            active: true,
            voice_id: 1,
            has_cutoff_mod: true,
            cutoff_norm_offset: 0.0,
            ..VoicePolyModEntry::default()
        };
        let offsets = plugin.compute_poly_mod_offsets(&entry, &synth_params);

        // Effective cutoff = synth_params.filter_cutoff_hz * 2^cutoff_octaves must equal unmod_cutoff.
        let effective_cutoff = synth_params.filter_cutoff_hz * 2.0f32.powf(offsets.cutoff_octaves);
        assert!(
            (effective_cutoff - unmod_cutoff).abs() < 1.0e-2,
            "expected {unmod_cutoff}, got {effective_cutoff}"
        );
    }

    fn init_smoothers(params: &VaSynthParams, sample_rate: f32) {
        for (_, ptr, _) in params.param_map() {
            // SAFETY: `params` is alive for the duration of this call in tests.
            unsafe {
                ptr._internal_update_smoother(sample_rate, true);
            }
        }
    }

    fn process_block_audio(
        plugin: &mut VaSynthPlugin,
        samples: usize,
        tempo: Option<f64>,
        events: Vec<PluginNoteEvent<VaSynthPlugin>>,
    ) -> (Vec<f32>, Vec<f32>) {
        init_smoothers(&plugin.params, 44_100.0);
        let mut left = vec![0.0f32; samples];
        let mut right = vec![0.0f32; samples];
        let mut buffer = Buffer::default();
        // SAFETY: `left` and `right` remain valid for the duration of `buffer` within this call.
        unsafe {
            buffer.set_slices(samples, |slices| {
                slices.clear();
                slices.push(&mut left);
                slices.push(&mut right);
            });
        }
        let mut aux = AuxiliaryBuffers {
            inputs: &mut [],
            outputs: &mut [],
        };
        let mut ctx = MockProcessContext::new(events);
        ctx.transport.tempo = tempo;
        let _ = plugin.process(&mut buffer, &mut aux, &mut ctx);
        (left, right)
    }

    fn set_param<P: Param>(param: &P, value: P::Plain) {
        let normalized = param.preview_normalized(value);
        // SAFETY: `param` is alive for the duration of this call in tests.
        unsafe {
            param.as_ptr()._internal_set_normalized_value(normalized);
        }
    }

    #[test]
    fn midi_expression_and_tempo_transport_route_through_process() {
        use params::{PluginModDest, PluginModSource};

        // 1. ModWheel (CC 1) -> Pan = 1.0 shifts audio right; ChannelAftertouch -> Amp boosts gain.
        let mut plugin = VaSynthPlugin::default();
        set_param(&plugin.params.mod1_src, PluginModSource::ModWheel);
        set_param(&plugin.params.mod1_dst, PluginModDest::Pan);
        set_param(&plugin.params.mod1_amt, 1.0);
        set_param(&plugin.params.mod2_src, PluginModSource::ChannelAftertouch);
        set_param(&plugin.params.mod2_dst, PluginModDest::Amp);
        set_param(&plugin.params.mod2_amt, 0.5);
        set_param(&plugin.params.mod3_src, PluginModSource::PolyAftertouch);
        set_param(&plugin.params.mod3_dst, PluginModDest::FilterCutoff);
        set_param(&plugin.params.mod3_amt, 0.5);
        set_param(&plugin.params.mod4_src, PluginModSource::PolyTimbre);
        set_param(&plugin.params.mod4_dst, PluginModDest::OscMix);
        set_param(&plugin.params.mod4_amt, 0.5);
        plugin.params.mod1_amt.smoothed.reset(1.0);
        plugin.params.mod2_amt.smoothed.reset(0.5);
        plugin.params.mod3_amt.smoothed.reset(0.5);
        plugin.params.mod4_amt.smoothed.reset(0.5);

        let events = vec![
            NoteEvent::NoteOn {
                timing: 0,
                voice_id: VoiceID::ID(1),
                channel: Channel::Number(0),
                key: Key::Number(60),
                velocity: 0.8,
            },
            NoteEvent::MidiCC {
                timing: 0,
                channel: 0,
                cc: 1,
                value: 1.0,
            },
            NoteEvent::MidiChannelPressure {
                timing: 0,
                channel: 0,
                pressure: 0.8,
            },
            NoteEvent::PolyPressure {
                timing: 0,
                voice_id: VoiceID::ID(1),
                channel: Channel::Number(0),
                key: Key::Number(60),
                pressure: 0.7,
            },
            NoteEvent::PolyBrightness {
                timing: 0,
                voice_id: VoiceID::ID(1),
                channel: Channel::Number(0),
                key: Key::Number(60),
                brightness: 0.6,
            },
        ];

        let (left, right) = process_block_audio(&mut plugin, 256, Some(140.0), events);
        let left_energy: f32 = left.iter().map(|s| s * s).sum();
        let right_energy: f32 = right.iter().map(|s| s * s).sum();
        assert!(left.iter().all(|s| s.is_finite()));
        assert!(right.iter().all(|s| s.is_finite()));
        assert!(
            right_energy > left_energy * 10.0,
            "ModWheel CC1 -> Pan should pan audio hard right (left={left_energy}, right={right_energy})"
        );

        // 2. Host BPM transport drives tempo-synced LFO1 -> Pan.
        let mut p_slow = VaSynthPlugin::default();
        let mut p_fast = VaSynthPlugin::default();
        for p in [&p_slow, &p_fast] {
            set_param(&p.params.lfo1_tempo_sync, true);
            set_param(&p.params.mod1_src, PluginModSource::Lfo1);
            set_param(&p.params.mod1_dst, PluginModDest::Pan);
            set_param(&p.params.mod1_amt, 1.0);
            p.params.mod1_amt.smoothed.reset(1.0);
        }
        let note = vec![NoteEvent::NoteOn {
            timing: 0,
            voice_id: VoiceID::ID(1),
            channel: Channel::Number(0),
            key: Key::Number(60),
            velocity: 0.8,
        }];
        let (l_slow, _) = process_block_audio(&mut p_slow, 1024, Some(60.0), note.clone());
        let (l_fast, _) = process_block_audio(&mut p_fast, 1024, Some(240.0), note);
        let diff: f32 = l_slow
            .iter()
            .zip(l_fast.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(
            diff > 0.1,
            "Host transport BPM should change tempo-synced LFO output (diff={diff})"
        );
    }
}
