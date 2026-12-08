use nice_plug::prelude::*;
use synth_core::{FilterMode, MAX_UNISON_VOICES, NoiseType, SubOctave, SynthParams, Waveform};

/// CLAP polyphonic modulation ID for filter cutoff.
pub const POLY_MOD_ID_CUTOFF: u32 = 1;
/// CLAP polyphonic modulation ID for master gain.
pub const POLY_MOD_ID_GAIN: u32 = 2;
/// CLAP polyphonic modulation ID for detune / pitch.
pub const POLY_MOD_ID_DETUNE: u32 = 3;

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginWaveform {
    #[name = "Saw"]
    Saw,
    #[name = "Pulse"]
    Pulse,
    #[name = "Triangle"]
    Triangle,
    #[name = "Sine"]
    Sine,
}

impl From<PluginWaveform> for Waveform {
    fn from(value: PluginWaveform) -> Self {
        match value {
            PluginWaveform::Saw => Self::Saw,
            PluginWaveform::Pulse => Self::Pulse,
            PluginWaveform::Triangle => Self::Triangle,
            PluginWaveform::Sine => Self::Sine,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginFilterMode {
    #[name = "Low Pass"]
    Low,
    #[name = "Band Pass"]
    Band,
    #[name = "High Pass"]
    High,
}

impl From<PluginFilterMode> for FilterMode {
    fn from(value: PluginFilterMode) -> Self {
        match value {
            PluginFilterMode::Low => Self::LowPass,
            PluginFilterMode::Band => Self::BandPass,
            PluginFilterMode::High => Self::HighPass,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginNoiseType {
    #[name = "White"]
    White,
    #[name = "Pink"]
    Pink,
}

impl From<PluginNoiseType> for NoiseType {
    fn from(value: PluginNoiseType) -> Self {
        match value {
            PluginNoiseType::White => Self::White,
            PluginNoiseType::Pink => Self::Pink,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginSubOctave {
    #[name = "-1 Oct"]
    MinusOne,
    #[name = "-2 Oct"]
    MinusTwo,
}

impl From<PluginSubOctave> for SubOctave {
    fn from(value: PluginSubOctave) -> Self {
        match value {
            PluginSubOctave::MinusOne => Self::MinusOne,
            PluginSubOctave::MinusTwo => Self::MinusTwo,
        }
    }
}

#[derive(Params)]
pub struct VaSynthParams {
    #[id = "osc1_wave"]
    pub osc1_waveform: EnumParam<PluginWaveform>,

    #[id = "osc1_oct"]
    pub osc1_octave: IntParam,

    #[id = "osc1_semi"]
    pub osc1_semitones: IntParam,

    #[id = "osc1_detune"]
    pub osc1_detune_cents: FloatParam,

    #[id = "osc1_pw"]
    pub osc1_pulse_width: FloatParam,

    #[id = "osc1_lvl"]
    pub osc1_level: FloatParam,

    #[id = "osc2_wave"]
    pub osc2_waveform: EnumParam<PluginWaveform>,

    #[id = "osc2_oct"]
    pub osc2_octave: IntParam,

    #[id = "osc2_semi"]
    pub osc2_semitones: IntParam,

    #[id = "osc2_detune"]
    pub osc2_detune_cents: FloatParam,

    #[id = "osc2_pw"]
    pub osc2_pulse_width: FloatParam,

    #[id = "osc2_lvl"]
    pub osc2_level: FloatParam,

    #[id = "osc2_sync"]
    pub osc2_hard_sync: BoolParam,

    #[id = "sub_level"]
    pub sub_level: FloatParam,

    #[id = "sub_oct"]
    pub sub_octave: EnumParam<PluginSubOctave>,

    #[id = "noise_type"]
    pub noise_type: EnumParam<PluginNoiseType>,

    #[id = "noise_lvl"]
    pub noise_level: FloatParam,

    #[id = "filter_mode"]
    pub filter_mode: EnumParam<PluginFilterMode>,

    #[id = "cutoff"]
    pub filter_cutoff_hz: FloatParam,

    #[id = "resonance"]
    pub filter_resonance: FloatParam,

    #[id = "filter_env_amt"]
    pub filter_env_amount: FloatParam,

    #[id = "filter_drive"]
    pub filter_drive: FloatParam,

    #[id = "amp_attack"]
    pub amp_attack_s: FloatParam,

    #[id = "amp_decay"]
    pub amp_decay_s: FloatParam,

    #[id = "amp_sustain"]
    pub amp_sustain: FloatParam,

    #[id = "amp_release"]
    pub amp_release_s: FloatParam,

    #[id = "flt_attack"]
    pub filter_attack_s: FloatParam,

    #[id = "flt_decay"]
    pub filter_decay_s: FloatParam,

    #[id = "flt_sustain"]
    pub filter_sustain: FloatParam,

    #[id = "flt_release"]
    pub filter_release_s: FloatParam,

    #[id = "master_gain"]
    pub master_gain: FloatParam,

    #[id = "glide"]
    pub glide_s: FloatParam,

    #[id = "mono_mode"]
    pub mono_mode: BoolParam,

    #[id = "uni_voices"]
    pub unison_voices: IntParam,

    #[id = "uni_detune"]
    pub unison_detune_cents: FloatParam,

    #[id = "uni_spread"]
    pub unison_stereo_spread: FloatParam,

    #[id = "uni_phase"]
    pub unison_phase_spread: FloatParam,
}

fn time_param(name: &str, default_s: f32, min_s: f32, max_s: f32) -> FloatParam {
    FloatParam::new(
        name,
        default_s,
        FloatRange::Skewed {
            min: min_s,
            max: max_s,
            factor: FloatRange::skew_factor(-2.0),
        },
    )
    .with_unit(" s")
    .with_value_to_string(formatters::v2s_f32_rounded(3))
}

fn pw_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: 0.05,
            max: 0.95,
        },
    )
    .with_smoother(SmoothingStyle::Linear(10.0))
    .with_unit("%")
    .with_value_to_string(formatters::v2s_f32_percentage(0))
    .with_string_to_value(formatters::s2v_f32_percentage())
}

fn detune_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: -100.0,
            max: 100.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(10.0))
    .with_unit(" ct")
    .with_value_to_string(formatters::v2s_f32_rounded(1))
}

fn level_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_smoother(SmoothingStyle::Linear(10.0))
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

fn octave_param(name: &str, default: i8) -> IntParam {
    IntParam::new(
        name,
        i32::from(default),
        IntRange::Linear { min: -2, max: 2 },
    )
    .with_unit(" oct")
}

fn semitone_param(name: &str, default: i8) -> IntParam {
    IntParam::new(
        name,
        i32::from(default),
        IntRange::Linear { min: -12, max: 12 },
    )
    .with_unit(" st")
}

impl Default for VaSynthParams {
    fn default() -> Self {
        let defaults = SynthParams::default();

        Self {
            osc1_waveform: EnumParam::new("Osc 1 Waveform", PluginWaveform::Saw),
            osc1_octave: octave_param("Osc 1 Octave", defaults.osc1_octave),
            osc1_semitones: semitone_param("Osc 1 Semitones", defaults.osc1_semitones),
            osc1_detune_cents: detune_param("Osc 1 Detune", defaults.osc1_detune_cents),
            osc1_pulse_width: pw_param("Osc 1 Pulse Width", defaults.osc1_pulse_width),
            osc1_level: level_param("Osc 1 Level", defaults.osc1_level),
            osc2_waveform: EnumParam::new("Osc 2 Waveform", PluginWaveform::Saw),
            osc2_octave: octave_param("Osc 2 Octave", defaults.osc2_octave),
            osc2_semitones: semitone_param("Osc 2 Semitones", defaults.osc2_semitones),
            osc2_detune_cents: detune_param("Osc 2 Detune", defaults.osc2_detune_cents)
                .with_poly_modulation_id(POLY_MOD_ID_DETUNE),
            osc2_pulse_width: pw_param("Osc 2 Pulse Width", defaults.osc2_pulse_width),
            osc2_level: level_param("Osc 2 Level", defaults.osc2_level),
            osc2_hard_sync: BoolParam::new("Osc 2 Hard Sync", defaults.osc2_hard_sync),
            sub_level: level_param("Sub Level", defaults.sub_level),
            sub_octave: EnumParam::new("Sub Octave", PluginSubOctave::MinusOne),
            noise_type: EnumParam::new("Noise Type", PluginNoiseType::White),
            noise_level: level_param("Noise Level", defaults.noise_level),
            filter_mode: EnumParam::new("Filter Mode", PluginFilterMode::Low),
            filter_cutoff_hz: FloatParam::new(
                "Filter Cutoff",
                defaults.filter_cutoff_hz,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 20_000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(15.0))
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
            .with_string_to_value(formatters::s2v_f32_hz_then_khz())
            .with_poly_modulation_id(POLY_MOD_ID_CUTOFF),
            filter_resonance: FloatParam::new(
                "Filter Resonance",
                defaults.filter_resonance,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
            filter_env_amount: FloatParam::new(
                "Filter Env Amt",
                defaults.filter_env_amount,
                FloatRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
            filter_drive: FloatParam::new(
                "Filter Drive",
                defaults.filter_drive,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
            amp_attack_s: time_param("Amp Attack", defaults.amp_attack_s, 0.001, 5.0),
            amp_decay_s: time_param("Amp Decay", defaults.amp_decay_s, 0.001, 5.0),
            amp_sustain: FloatParam::new(
                "Amp Sustain",
                defaults.amp_sustain,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
            amp_release_s: time_param("Amp Release", defaults.amp_release_s, 0.001, 10.0),
            filter_attack_s: time_param("Filter Attack", defaults.filter_attack_s, 0.001, 5.0),
            filter_decay_s: time_param("Filter Decay", defaults.filter_decay_s, 0.001, 5.0),
            filter_sustain: FloatParam::new(
                "Filter Sustain",
                defaults.filter_sustain,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
            filter_release_s: time_param("Filter Release", defaults.filter_release_s, 0.001, 10.0),
            master_gain: FloatParam::new(
                "Master Gain",
                defaults.master_gain,
                FloatRange::Skewed {
                    min: 0.0,
                    max: 1.0,
                    factor: FloatRange::gain_skew_factor(-60.0, 0.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
            .with_string_to_value(formatters::s2v_f32_gain_to_db())
            .with_poly_modulation_id(POLY_MOD_ID_GAIN),
            glide_s: time_param("Glide", defaults.glide_s, 0.0, 2.0),
            mono_mode: BoolParam::new("Mono Mode", defaults.mono_mode),
            unison_voices: IntParam::new(
                "Unison Voices",
                i32::from(defaults.unison_voices),
                IntRange::Linear {
                    min: 1,
                    max: MAX_UNISON_VOICES as i32,
                },
            ),
            unison_detune_cents: FloatParam::new(
                "Unison Detune",
                defaults.unison_detune_cents,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit(" ct")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            unison_stereo_spread: level_param("Unison Spread", defaults.unison_stereo_spread),
            unison_phase_spread: level_param("Unison Phase", defaults.unison_phase_spread),
        }
    }
}

impl VaSynthParams {
    /// Reads one sample of smoothed/current parameter values into `SynthParams` without allocating.
    pub fn sample_synth_params(&self) -> SynthParams {
        SynthParams {
            osc1_waveform: self.osc1_waveform.value().into(),
            osc1_octave: self.osc1_octave.value().clamp(-2, 2) as i8,
            osc1_semitones: self.osc1_semitones.value().clamp(-12, 12) as i8,
            osc1_detune_cents: self.osc1_detune_cents.smoothed.next(),
            osc1_pulse_width: self.osc1_pulse_width.smoothed.next(),
            osc1_level: self.osc1_level.smoothed.next(),
            osc2_waveform: self.osc2_waveform.value().into(),
            osc2_octave: self.osc2_octave.value().clamp(-2, 2) as i8,
            osc2_semitones: self.osc2_semitones.value().clamp(-12, 12) as i8,
            osc2_detune_cents: self.osc2_detune_cents.smoothed.next(),
            osc2_pulse_width: self.osc2_pulse_width.smoothed.next(),
            osc2_level: self.osc2_level.smoothed.next(),
            osc2_hard_sync: self.osc2_hard_sync.value(),
            sub_level: self.sub_level.smoothed.next(),
            sub_octave: self.sub_octave.value().into(),
            noise_type: self.noise_type.value().into(),
            noise_level: self.noise_level.smoothed.next(),
            filter_mode: self.filter_mode.value().into(),
            filter_cutoff_hz: self.filter_cutoff_hz.smoothed.next(),
            filter_resonance: self.filter_resonance.smoothed.next(),
            filter_env_amount: self.filter_env_amount.smoothed.next(),
            filter_drive: self.filter_drive.smoothed.next(),
            amp_attack_s: self.amp_attack_s.value(),
            amp_decay_s: self.amp_decay_s.value(),
            amp_sustain: self.amp_sustain.smoothed.next(),
            amp_release_s: self.amp_release_s.value(),
            filter_attack_s: self.filter_attack_s.value(),
            filter_decay_s: self.filter_decay_s.value(),
            filter_sustain: self.filter_sustain.smoothed.next(),
            filter_release_s: self.filter_release_s.value(),
            master_gain: self.master_gain.smoothed.next(),
            glide_s: self.glide_s.value(),
            mono_mode: self.mono_mode.value(),
            unison_voices: self
                .unison_voices
                .value()
                .clamp(1, MAX_UNISON_VOICES as i32) as u8,
            unison_detune_cents: self.unison_detune_cents.smoothed.next(),
            unison_stereo_spread: self.unison_stereo_spread.smoothed.next(),
            unison_phase_spread: self.unison_phase_spread.smoothed.next(),
        }
    }

    /// Reads current parameter values without advancing smoothers (for trailing events).
    pub fn snapshot_synth_params(&self) -> SynthParams {
        SynthParams {
            osc1_waveform: self.osc1_waveform.value().into(),
            osc1_octave: self.osc1_octave.value().clamp(-2, 2) as i8,
            osc1_semitones: self.osc1_semitones.value().clamp(-12, 12) as i8,
            osc1_detune_cents: self.osc1_detune_cents.value(),
            osc1_pulse_width: self.osc1_pulse_width.value(),
            osc1_level: self.osc1_level.value(),
            osc2_waveform: self.osc2_waveform.value().into(),
            osc2_octave: self.osc2_octave.value().clamp(-2, 2) as i8,
            osc2_semitones: self.osc2_semitones.value().clamp(-12, 12) as i8,
            osc2_detune_cents: self.osc2_detune_cents.value(),
            osc2_pulse_width: self.osc2_pulse_width.value(),
            osc2_level: self.osc2_level.value(),
            osc2_hard_sync: self.osc2_hard_sync.value(),
            sub_level: self.sub_level.value(),
            sub_octave: self.sub_octave.value().into(),
            noise_type: self.noise_type.value().into(),
            noise_level: self.noise_level.value(),
            filter_mode: self.filter_mode.value().into(),
            filter_cutoff_hz: self.filter_cutoff_hz.value(),
            filter_resonance: self.filter_resonance.value(),
            filter_env_amount: self.filter_env_amount.value(),
            filter_drive: self.filter_drive.value(),
            amp_attack_s: self.amp_attack_s.value(),
            amp_decay_s: self.amp_decay_s.value(),
            amp_sustain: self.amp_sustain.value(),
            amp_release_s: self.amp_release_s.value(),
            filter_attack_s: self.filter_attack_s.value(),
            filter_decay_s: self.filter_decay_s.value(),
            filter_sustain: self.filter_sustain.value(),
            filter_release_s: self.filter_release_s.value(),
            master_gain: self.master_gain.value(),
            glide_s: self.glide_s.value(),
            mono_mode: self.mono_mode.value(),
            unison_voices: self
                .unison_voices
                .value()
                .clamp(1, MAX_UNISON_VOICES as i32) as u8,
            unison_detune_cents: self.unison_detune_cents.value(),
            unison_stereo_spread: self.unison_stereo_spread.value(),
            unison_phase_spread: self.unison_phase_spread.value(),
        }
    }
}
