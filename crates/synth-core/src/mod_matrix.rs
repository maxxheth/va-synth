pub const MOD_MATRIX_SLOTS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModSource {
    #[default]
    None,
    Lfo1,
    Lfo2,
    AuxEnv,
    FilterEnv,
    Velocity,
    PolyAftertouch,
    ChannelAftertouch,
    ModWheel,
    PolyTimbre,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModDest {
    #[default]
    None,
    Pitch,
    Osc1Pitch,
    Osc2Pitch,
    PulseWidth,
    OscMix,
    FilterCutoff,
    FilterResonance,
    Amp,
    Pan,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModSlot {
    pub source: ModSource,
    pub dest: ModDest,
    pub amount: f32,
}

impl Default for ModSlot {
    fn default() -> Self {
        Self {
            source: ModSource::None,
            dest: ModDest::None,
            amount: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ModInputs {
    pub lfo1: f32,
    pub lfo2: f32,
    pub aux_env: f32,
    pub filter_env: f32,
    pub velocity: f32,
    pub poly_aftertouch: f32,
    pub channel_aftertouch: f32,
    pub mod_wheel: f32,
    pub poly_timbre: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ModOutputs {
    pub pitch_semitones: f32,
    pub osc1_pitch_semitones: f32,
    pub osc2_pitch_semitones: f32,
    pub pulse_width: f32,
    pub osc_mix: f32,
    pub cutoff_octaves: f32,
    pub resonance: f32,
    pub amp: f32,
    pub pan: f32,
}

#[inline]
pub fn evaluate_mod_matrix(slots: &[ModSlot; MOD_MATRIX_SLOTS], inputs: &ModInputs) -> ModOutputs {
    let mut out = ModOutputs::default();

    for slot in slots {
        if slot.source == ModSource::None || slot.dest == ModDest::None {
            continue;
        }
        let amount = if slot.amount.is_finite() {
            slot.amount.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if amount == 0.0 {
            continue;
        }

        let raw_src = match slot.source {
            ModSource::None => 0.0,
            ModSource::Lfo1 => inputs.lfo1,
            ModSource::Lfo2 => inputs.lfo2,
            ModSource::AuxEnv => inputs.aux_env,
            ModSource::FilterEnv => inputs.filter_env,
            ModSource::Velocity => inputs.velocity,
            ModSource::PolyAftertouch => inputs.poly_aftertouch,
            ModSource::ChannelAftertouch => inputs.channel_aftertouch,
            ModSource::ModWheel => inputs.mod_wheel,
            ModSource::PolyTimbre => inputs.poly_timbre,
        };
        let src = if raw_src.is_finite() { raw_src } else { 0.0 };
        let val = src * amount;

        match slot.dest {
            ModDest::None => {}
            ModDest::Pitch => out.pitch_semitones += val * 12.0,
            ModDest::Osc1Pitch => out.osc1_pitch_semitones += val * 12.0,
            ModDest::Osc2Pitch => out.osc2_pitch_semitones += val * 12.0,
            ModDest::PulseWidth => out.pulse_width += val * 0.45,
            ModDest::OscMix => out.osc_mix += val * 1.0,
            ModDest::FilterCutoff => out.cutoff_octaves += val * 4.0,
            ModDest::FilterResonance => out.resonance += val * 0.5,
            ModDest::Amp => out.amp += val * 1.0,
            ModDest::Pan => out.pan += val * 1.0,
        }
    }

    out
}
