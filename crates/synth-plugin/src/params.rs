use nice_plug::prelude::*;
use synth_core::{FilterMode, SynthParams, Waveform};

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

#[derive(Params)]
pub struct VaSynthParams {
    #[id = "waveform"]
    pub waveform: EnumParam<PluginWaveform>,

    #[id = "pulse_width"]
    pub pulse_width: FloatParam,

    #[id = "detune"]
    pub detune_cents: FloatParam,

    #[id = "sub_level"]
    pub sub_level: FloatParam,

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

impl Default for VaSynthParams {
    fn default() -> Self {
        let defaults = SynthParams::default();

        Self {
            waveform: EnumParam::new("Waveform", PluginWaveform::Saw),
            pulse_width: FloatParam::new(
                "Pulse Width",
                defaults.pulse_width,
                FloatRange::Linear {
                    min: 0.05,
                    max: 0.95,
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
            detune_cents: FloatParam::new(
                "Detune",
                defaults.detune_cents,
                FloatRange::Linear {
                    min: -100.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit(" ct")
            .with_value_to_string(formatters::v2s_f32_rounded(1))
            .with_poly_modulation_id(POLY_MOD_ID_DETUNE),
            sub_level: FloatParam::new(
                "Sub Level",
                defaults.sub_level,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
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
        }
    }
}

impl VaSynthParams {
    /// Reads one sample of smoothed/current parameter values into `SynthParams` without allocating.
    pub fn sample_synth_params(&self) -> SynthParams {
        SynthParams {
            waveform: self.waveform.value().into(),
            pulse_width: self.pulse_width.smoothed.next(),
            detune_cents: self.detune_cents.smoothed.next(),
            sub_level: self.sub_level.smoothed.next(),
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
        }
    }

    /// Reads current parameter values without advancing smoothers (for trailing events).
    pub fn snapshot_synth_params(&self) -> SynthParams {
        SynthParams {
            waveform: self.waveform.value().into(),
            pulse_width: self.pulse_width.value(),
            detune_cents: self.detune_cents.value(),
            sub_level: self.sub_level.value(),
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
        }
    }
}
