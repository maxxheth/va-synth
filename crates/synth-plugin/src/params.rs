use nice_plug::prelude::*;
use synth_core::{
    FilterMode, LfoShape, LfoSyncDiv, MAX_UNISON_VOICES, MOD_MATRIX_SLOTS, ModDest, ModSlot,
    ModSource, NoiseType, SubOctave, SynthParams, Waveform,
};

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

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginLfoShape {
    #[name = "Sine"]
    Sine,
    #[name = "Triangle"]
    Triangle,
    #[name = "Saw Up"]
    SawUp,
    #[name = "Saw Down"]
    SawDown,
    #[name = "Square"]
    Square,
    #[name = "S&H"]
    SampleAndHold,
}

impl From<PluginLfoShape> for LfoShape {
    fn from(value: PluginLfoShape) -> Self {
        match value {
            PluginLfoShape::Sine => Self::Sine,
            PluginLfoShape::Triangle => Self::Triangle,
            PluginLfoShape::SawUp => Self::SawUp,
            PluginLfoShape::SawDown => Self::SawDown,
            PluginLfoShape::Square => Self::Square,
            PluginLfoShape::SampleAndHold => Self::SampleAndHold,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginLfoSyncDiv {
    #[name = "1/1"]
    Whole,
    #[name = "1/2"]
    Half,
    #[name = "1/4"]
    Quarter,
    #[name = "1/8"]
    Eighth,
    #[name = "1/8."]
    EighthDotted,
    #[name = "1/8T"]
    EighthTriplet,
    #[name = "1/16"]
    Sixteenth,
    #[name = "1/16T"]
    SixteenthTriplet,
}

impl From<PluginLfoSyncDiv> for LfoSyncDiv {
    fn from(value: PluginLfoSyncDiv) -> Self {
        match value {
            PluginLfoSyncDiv::Whole => Self::Whole,
            PluginLfoSyncDiv::Half => Self::Half,
            PluginLfoSyncDiv::Quarter => Self::Quarter,
            PluginLfoSyncDiv::Eighth => Self::Eighth,
            PluginLfoSyncDiv::EighthDotted => Self::EighthDotted,
            PluginLfoSyncDiv::EighthTriplet => Self::EighthTriplet,
            PluginLfoSyncDiv::Sixteenth => Self::Sixteenth,
            PluginLfoSyncDiv::SixteenthTriplet => Self::SixteenthTriplet,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginModSource {
    #[name = "Off"]
    None,
    #[name = "LFO 1"]
    Lfo1,
    #[name = "LFO 2"]
    Lfo2,
    #[name = "Aux Env"]
    AuxEnv,
    #[name = "Filter Env"]
    FilterEnv,
    #[name = "Velocity"]
    Velocity,
    #[name = "Poly AT"]
    PolyAftertouch,
    #[name = "Chan AT"]
    ChannelAftertouch,
    #[name = "Mod Wheel"]
    ModWheel,
    #[name = "Poly Timbre"]
    PolyTimbre,
}

impl From<PluginModSource> for ModSource {
    fn from(value: PluginModSource) -> Self {
        match value {
            PluginModSource::None => Self::None,
            PluginModSource::Lfo1 => Self::Lfo1,
            PluginModSource::Lfo2 => Self::Lfo2,
            PluginModSource::AuxEnv => Self::AuxEnv,
            PluginModSource::FilterEnv => Self::FilterEnv,
            PluginModSource::Velocity => Self::Velocity,
            PluginModSource::PolyAftertouch => Self::PolyAftertouch,
            PluginModSource::ChannelAftertouch => Self::ChannelAftertouch,
            PluginModSource::ModWheel => Self::ModWheel,
            PluginModSource::PolyTimbre => Self::PolyTimbre,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginModDest {
    #[name = "Off"]
    None,
    #[name = "Pitch"]
    Pitch,
    #[name = "Osc 1 Pitch"]
    Osc1Pitch,
    #[name = "Osc 2 Pitch"]
    Osc2Pitch,
    #[name = "Pulse Width"]
    PulseWidth,
    #[name = "Osc Mix"]
    OscMix,
    #[name = "Filter Cutoff"]
    FilterCutoff,
    #[name = "Filter Res"]
    FilterResonance,
    #[name = "Amp"]
    Amp,
    #[name = "Pan"]
    Pan,
}

impl From<PluginModDest> for ModDest {
    fn from(value: PluginModDest) -> Self {
        match value {
            PluginModDest::None => Self::None,
            PluginModDest::Pitch => Self::Pitch,
            PluginModDest::Osc1Pitch => Self::Osc1Pitch,
            PluginModDest::Osc2Pitch => Self::Osc2Pitch,
            PluginModDest::PulseWidth => Self::PulseWidth,
            PluginModDest::OscMix => Self::OscMix,
            PluginModDest::FilterCutoff => Self::FilterCutoff,
            PluginModDest::FilterResonance => Self::FilterResonance,
            PluginModDest::Amp => Self::Amp,
            PluginModDest::Pan => Self::Pan,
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

    #[id = "lfo1_shape"]
    pub lfo1_shape: EnumParam<PluginLfoShape>,

    #[id = "lfo1_rate"]
    pub lfo1_rate_hz: FloatParam,

    #[id = "lfo1_sync"]
    pub lfo1_tempo_sync: BoolParam,

    #[id = "lfo1_div"]
    pub lfo1_sync_div: EnumParam<PluginLfoSyncDiv>,

    #[id = "lfo2_shape"]
    pub lfo2_shape: EnumParam<PluginLfoShape>,

    #[id = "lfo2_rate"]
    pub lfo2_rate_hz: FloatParam,

    #[id = "lfo2_sync"]
    pub lfo2_tempo_sync: BoolParam,

    #[id = "lfo2_div"]
    pub lfo2_sync_div: EnumParam<PluginLfoSyncDiv>,

    #[id = "aux_attack"]
    pub aux_attack_s: FloatParam,

    #[id = "aux_decay"]
    pub aux_decay_s: FloatParam,

    #[id = "aux_sustain"]
    pub aux_sustain: FloatParam,

    #[id = "aux_release"]
    pub aux_release_s: FloatParam,

    #[id = "mod1_src"]
    pub mod1_src: EnumParam<PluginModSource>,

    #[id = "mod1_dst"]
    pub mod1_dst: EnumParam<PluginModDest>,

    #[id = "mod1_amt"]
    pub mod1_amt: FloatParam,

    #[id = "mod2_src"]
    pub mod2_src: EnumParam<PluginModSource>,

    #[id = "mod2_dst"]
    pub mod2_dst: EnumParam<PluginModDest>,

    #[id = "mod2_amt"]
    pub mod2_amt: FloatParam,

    #[id = "mod3_src"]
    pub mod3_src: EnumParam<PluginModSource>,

    #[id = "mod3_dst"]
    pub mod3_dst: EnumParam<PluginModDest>,

    #[id = "mod3_amt"]
    pub mod3_amt: FloatParam,

    #[id = "mod4_src"]
    pub mod4_src: EnumParam<PluginModSource>,

    #[id = "mod4_dst"]
    pub mod4_dst: EnumParam<PluginModDest>,

    #[id = "mod4_amt"]
    pub mod4_amt: FloatParam,

    #[id = "mod5_src"]
    pub mod5_src: EnumParam<PluginModSource>,

    #[id = "mod5_dst"]
    pub mod5_dst: EnumParam<PluginModDest>,

    #[id = "mod5_amt"]
    pub mod5_amt: FloatParam,

    #[id = "mod6_src"]
    pub mod6_src: EnumParam<PluginModSource>,

    #[id = "mod6_dst"]
    pub mod6_dst: EnumParam<PluginModDest>,

    #[id = "mod6_amt"]
    pub mod6_amt: FloatParam,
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

fn lfo_rate_param(name: &str, default_hz: f32) -> FloatParam {
    FloatParam::new(
        name,
        default_hz,
        FloatRange::Skewed {
            min: 0.05,
            max: 20.0,
            factor: FloatRange::skew_factor(-2.0),
        },
    )
    .with_smoother(SmoothingStyle::Logarithmic(10.0))
    .with_unit(" Hz")
    .with_value_to_string(formatters::v2s_f32_rounded(2))
}

fn mod_amount_param(name: &str) -> FloatParam {
    FloatParam::new(
        name,
        0.0,
        FloatRange::Linear {
            min: -1.0,
            max: 1.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(10.0))
    .with_unit("%")
    .with_value_to_string(formatters::v2s_f32_percentage(0))
    .with_string_to_value(formatters::s2v_f32_percentage())
}

fn mod_slot(
    src: &EnumParam<PluginModSource>,
    dst: &EnumParam<PluginModDest>,
    amount: f32,
) -> ModSlot {
    ModSlot {
        source: src.value().into(),
        dest: dst.value().into(),
        amount,
    }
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
            lfo1_shape: EnumParam::new("LFO 1 Shape", PluginLfoShape::Sine),
            lfo1_rate_hz: lfo_rate_param("LFO 1 Rate", defaults.lfo1_rate_hz),
            lfo1_tempo_sync: BoolParam::new("LFO 1 Sync", defaults.lfo1_tempo_sync),
            lfo1_sync_div: EnumParam::new("LFO 1 Div", PluginLfoSyncDiv::Quarter),
            lfo2_shape: EnumParam::new("LFO 2 Shape", PluginLfoShape::Triangle),
            lfo2_rate_hz: lfo_rate_param("LFO 2 Rate", defaults.lfo2_rate_hz),
            lfo2_tempo_sync: BoolParam::new("LFO 2 Sync", defaults.lfo2_tempo_sync),
            lfo2_sync_div: EnumParam::new("LFO 2 Div", PluginLfoSyncDiv::Half),
            aux_attack_s: time_param("Aux Attack", defaults.aux_attack_s, 0.001, 5.0),
            aux_decay_s: time_param("Aux Decay", defaults.aux_decay_s, 0.001, 5.0),
            aux_sustain: level_param("Aux Sustain", defaults.aux_sustain),
            aux_release_s: time_param("Aux Release", defaults.aux_release_s, 0.001, 10.0),
            mod1_src: EnumParam::new("Mod 1 Source", PluginModSource::None),
            mod1_dst: EnumParam::new("Mod 1 Dest", PluginModDest::None),
            mod1_amt: mod_amount_param("Mod 1 Amount"),
            mod2_src: EnumParam::new("Mod 2 Source", PluginModSource::None),
            mod2_dst: EnumParam::new("Mod 2 Dest", PluginModDest::None),
            mod2_amt: mod_amount_param("Mod 2 Amount"),
            mod3_src: EnumParam::new("Mod 3 Source", PluginModSource::None),
            mod3_dst: EnumParam::new("Mod 3 Dest", PluginModDest::None),
            mod3_amt: mod_amount_param("Mod 3 Amount"),
            mod4_src: EnumParam::new("Mod 4 Source", PluginModSource::None),
            mod4_dst: EnumParam::new("Mod 4 Dest", PluginModDest::None),
            mod4_amt: mod_amount_param("Mod 4 Amount"),
            mod5_src: EnumParam::new("Mod 5 Source", PluginModSource::None),
            mod5_dst: EnumParam::new("Mod 5 Dest", PluginModDest::None),
            mod5_amt: mod_amount_param("Mod 5 Amount"),
            mod6_src: EnumParam::new("Mod 6 Source", PluginModSource::None),
            mod6_dst: EnumParam::new("Mod 6 Dest", PluginModDest::None),
            mod6_amt: mod_amount_param("Mod 6 Amount"),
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
            lfo1_shape: self.lfo1_shape.value().into(),
            lfo1_rate_hz: self.lfo1_rate_hz.smoothed.next(),
            lfo1_tempo_sync: self.lfo1_tempo_sync.value(),
            lfo1_sync_div: self.lfo1_sync_div.value().into(),
            lfo2_shape: self.lfo2_shape.value().into(),
            lfo2_rate_hz: self.lfo2_rate_hz.smoothed.next(),
            lfo2_tempo_sync: self.lfo2_tempo_sync.value(),
            lfo2_sync_div: self.lfo2_sync_div.value().into(),
            aux_attack_s: self.aux_attack_s.value(),
            aux_decay_s: self.aux_decay_s.value(),
            aux_sustain: self.aux_sustain.smoothed.next(),
            aux_release_s: self.aux_release_s.value(),
            mod_slots: self.sample_mod_slots(),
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
            lfo1_shape: self.lfo1_shape.value().into(),
            lfo1_rate_hz: self.lfo1_rate_hz.value(),
            lfo1_tempo_sync: self.lfo1_tempo_sync.value(),
            lfo1_sync_div: self.lfo1_sync_div.value().into(),
            lfo2_shape: self.lfo2_shape.value().into(),
            lfo2_rate_hz: self.lfo2_rate_hz.value(),
            lfo2_tempo_sync: self.lfo2_tempo_sync.value(),
            lfo2_sync_div: self.lfo2_sync_div.value().into(),
            aux_attack_s: self.aux_attack_s.value(),
            aux_decay_s: self.aux_decay_s.value(),
            aux_sustain: self.aux_sustain.value(),
            aux_release_s: self.aux_release_s.value(),
            mod_slots: self.snapshot_mod_slots(),
        }
    }

    fn sample_mod_slots(&self) -> [ModSlot; MOD_MATRIX_SLOTS] {
        [
            mod_slot(
                &self.mod1_src,
                &self.mod1_dst,
                self.mod1_amt.smoothed.next(),
            ),
            mod_slot(
                &self.mod2_src,
                &self.mod2_dst,
                self.mod2_amt.smoothed.next(),
            ),
            mod_slot(
                &self.mod3_src,
                &self.mod3_dst,
                self.mod3_amt.smoothed.next(),
            ),
            mod_slot(
                &self.mod4_src,
                &self.mod4_dst,
                self.mod4_amt.smoothed.next(),
            ),
            mod_slot(
                &self.mod5_src,
                &self.mod5_dst,
                self.mod5_amt.smoothed.next(),
            ),
            mod_slot(
                &self.mod6_src,
                &self.mod6_dst,
                self.mod6_amt.smoothed.next(),
            ),
        ]
    }

    fn snapshot_mod_slots(&self) -> [ModSlot; MOD_MATRIX_SLOTS] {
        [
            mod_slot(&self.mod1_src, &self.mod1_dst, self.mod1_amt.value()),
            mod_slot(&self.mod2_src, &self.mod2_dst, self.mod2_amt.value()),
            mod_slot(&self.mod3_src, &self.mod3_dst, self.mod3_amt.value()),
            mod_slot(&self.mod4_src, &self.mod4_dst, self.mod4_amt.value()),
            mod_slot(&self.mod5_src, &self.mod5_dst, self.mod5_amt.value()),
            mod_slot(&self.mod6_src, &self.mod6_dst, self.mod6_amt.value()),
        ]
    }
}
