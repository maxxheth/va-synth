use std::io::Cursor;

use synth_core::{
    FilterMode, LfoShape, LfoSyncDiv, ModDest, ModSlot, ModSource, NoiseType, PolyModOffsets,
    SubOctave, SynthEngine, SynthParams, TerminatedVoice, Waveform,
};

#[test]
fn render_polyphonic_chord_sweep_and_polymod_to_wav() -> Result<(), Box<dyn std::error::Error>> {
    let sample_rate = 48_000.0_f32;
    let mut engine = SynthEngine::new(sample_rate);

    let mut params = SynthParams {
        osc1_waveform: Waveform::Saw,
        osc2_waveform: Waveform::Saw,
        osc2_detune_cents: 10.0,
        sub_level: 0.3,
        filter_mode: FilterMode::LowPass,
        filter_cutoff_hz: 600.0,
        filter_resonance: 0.45,
        filter_env_amount: 0.5,
        filter_drive: 0.25,
        amp_attack_s: 0.01,
        amp_decay_s: 0.2,
        amp_sustain: 0.75,
        amp_release_s: 0.12,
        master_gain: 0.5,
        ..SynthParams::default()
    };
    engine.set_params(params);

    // Trigger a 4-note chord with distinct voice IDs
    let chord = [(10, 60_u8), (11, 64), (12, 67), (13, 71)];
    for &(vid, note) in &chord {
        engine.note_on(Some(vid), 0, note, 0.85);
    }
    assert_eq!(engine.active_voice_count(), 4);

    let total_samples = 48_000; // 1.0 second
    let note_off_sample = 24_000; // 0.5 second

    let mut rendered_l = Vec::with_capacity(total_samples);
    let mut rendered_r = Vec::with_capacity(total_samples);
    let mut terminated: Vec<TerminatedVoice> = Vec::new();

    for i in 0..total_samples {
        let t = i as f32 / sample_rate;

        // Filter cutoff sweep during held portion
        params.filter_cutoff_hz = 400.0 + 3600.0 * (t * 2.0).min(1.0);
        engine.set_params(params);

        // Poly-mod glide + pan on voice 13
        engine.set_poly_mod(
            13,
            PolyModOffsets {
                pitch_semitones: 0.5 * (t * 4.0).sin(),
                cutoff_octaves: 0.5,
                gain_db: 0.0,
                pan: (t * 2.0 - 0.5).clamp(-1.0, 1.0),
            },
        );

        if i == note_off_sample {
            for &(vid, note) in &chord {
                engine.note_off(Some(vid), 0, note);
            }
        }

        let (l, r) = engine.next_frame();
        assert!(l.is_finite() && r.is_finite(), "non-finite sample at {i}");
        assert!(
            l.abs() <= 1.0 && r.abs() <= 1.0,
            "sample exceeded [-1.0, 1.0] at {i}: ({l}, {r})"
        );

        rendered_l.push(l);
        rendered_r.push(r);

        engine.drain_terminated_voices(|tv| terminated.push(tv));
    }

    assert_eq!(
        engine.active_voice_count(),
        0,
        "all voices should have finished releasing by 1.0s"
    );
    assert_eq!(
        terminated.len(),
        4,
        "expected 4 terminated voices, got {terminated:?}"
    );

    // Verify WAV round-trip in memory using hound
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };

    let mut wav_bytes = Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(&mut wav_bytes, spec)?;
        for (&l, &r) in rendered_l.iter().zip(rendered_r.iter()) {
            writer.write_sample(l)?;
            writer.write_sample(r)?;
        }
        writer.finalize()?;
    }

    wav_bytes.set_position(0);
    let mut reader = hound::WavReader::new(&mut wav_bytes)?;
    let samples: Vec<f32> = reader.samples::<f32>().collect::<Result<Vec<_>, _>>()?;

    assert_eq!(samples.len(), total_samples * 2);

    let peak = samples.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs()));
    let rms = (samples.iter().map(|&x| x * x).sum::<f32>() / samples.len() as f32).sqrt();

    assert!(peak > 0.05 && peak <= 1.0, "unexpected peak {peak}");
    assert!(rms > 0.01, "rendered audio is too quiet (rms={rms})");
    Ok(())
}

#[test]
fn render_dual_osc_hard_sync_and_noise_to_wav() -> Result<(), Box<dyn std::error::Error>> {
    let sample_rate = 48_000.0_f32;
    let mut engine = SynthEngine::new(sample_rate);

    let mut params = SynthParams {
        osc1_waveform: Waveform::Saw,
        osc1_octave: 0,
        osc1_level: 0.75,
        osc2_waveform: Waveform::Pulse,
        osc2_octave: 1,
        osc2_semitones: 7,
        osc2_pulse_width: 0.35,
        osc2_level: 0.85,
        osc2_hard_sync: true,
        sub_level: 0.35,
        sub_octave: SubOctave::MinusTwo,
        noise_type: NoiseType::Pink,
        noise_level: 0.25,
        filter_mode: FilterMode::LowPass,
        filter_cutoff_hz: 3200.0,
        filter_resonance: 0.35,
        amp_attack_s: 0.005,
        amp_decay_s: 0.15,
        amp_sustain: 0.8,
        amp_release_s: 0.05,
        master_gain: 0.55,
        ..SynthParams::default()
    };
    engine.set_params(params);

    engine.note_on(Some(1), 0, 45, 0.9);
    engine.note_on(Some(2), 0, 52, 0.85);

    let total_samples = 48_000;
    let note_off_sample = 24_000;
    let mut rendered_l = Vec::with_capacity(total_samples);
    let mut rendered_r = Vec::with_capacity(total_samples);

    for i in 0..total_samples {
        let t = i as f32 / sample_rate;
        // Sweep Osc 2 detune under hard sync for classic sync sweep timbre
        params.osc2_detune_cents = -50.0 + 100.0 * (t * 3.0).min(1.0);
        engine.set_params(params);

        if i == note_off_sample {
            engine.note_off(Some(1), 0, 45);
            engine.note_off(Some(2), 0, 52);
        }

        let (l, r) = engine.next_frame();
        assert!(l.is_finite() && r.is_finite(), "non-finite sample at {i}");
        assert!(
            l.abs() <= 1.0 && r.abs() <= 1.0,
            "sample exceeded [-1.0, 1.0] at {i}: ({l}, {r})"
        );
        rendered_l.push(l);
        rendered_r.push(r);
    }

    assert_eq!(engine.active_voice_count(), 0);

    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };

    let mut wav_bytes = Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(&mut wav_bytes, spec)?;
        for (&l, &r) in rendered_l.iter().zip(rendered_r.iter()) {
            writer.write_sample(l)?;
            writer.write_sample(r)?;
        }
        writer.finalize()?;
    }

    wav_bytes.set_position(0);
    let mut reader = hound::WavReader::new(&mut wav_bytes)?;
    let samples: Vec<f32> = reader.samples::<f32>().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(samples.len(), total_samples * 2);

    let peak = samples.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs()));
    let rms = (samples.iter().map(|&x| x * x).sum::<f32>() / samples.len() as f32).sqrt();
    assert!(peak > 0.05 && peak <= 1.0, "unexpected peak {peak}");
    assert!(rms > 0.01, "rendered audio is too quiet (rms={rms})");
    Ok(())
}

#[test]
fn render_supersaw_unison_stereo_to_wav() -> Result<(), Box<dyn std::error::Error>> {
    let sample_rate = 48_000.0_f32;
    let mut engine = SynthEngine::new(sample_rate);

    let params = SynthParams {
        osc1_waveform: Waveform::Saw,
        osc1_level: 0.85,
        osc2_waveform: Waveform::Saw,
        osc2_detune_cents: 5.0,
        osc2_level: 0.75,
        sub_level: 0.25,
        noise_level: 0.0,
        filter_mode: FilterMode::LowPass,
        filter_cutoff_hz: 6500.0,
        filter_resonance: 0.25,
        filter_env_amount: 0.3,
        amp_attack_s: 0.01,
        amp_decay_s: 0.15,
        amp_sustain: 0.8,
        amp_release_s: 0.08,
        master_gain: 0.5,
        unison_voices: 7,
        unison_detune_cents: 22.0,
        unison_stereo_spread: 0.9,
        unison_phase_spread: 0.75,
        ..SynthParams::default()
    };
    engine.set_params(params);

    let chord = [(1, 48_u8), (2, 55), (3, 60), (4, 67)];
    for &(vid, note) in &chord {
        engine.note_on(Some(vid), 0, note, 0.85);
    }

    let total_samples = 48_000;
    let note_off_sample = 24_000;
    let mut rendered_l = Vec::with_capacity(total_samples);
    let mut rendered_r = Vec::with_capacity(total_samples);

    for i in 0..total_samples {
        if i == note_off_sample {
            for &(vid, note) in &chord {
                engine.note_off(Some(vid), 0, note);
            }
        }
        let (l, r) = engine.next_frame();
        assert!(l.is_finite() && r.is_finite(), "non-finite sample at {i}");
        assert!(
            l.abs() <= 1.0 && r.abs() <= 1.0,
            "sample exceeded [-1.0, 1.0] at {i}: ({l}, {r})"
        );
        rendered_l.push(l);
        rendered_r.push(r);
    }

    assert_eq!(engine.active_voice_count(), 0);

    let diff_energy: f32 = rendered_l
        .iter()
        .zip(rendered_r.iter())
        .map(|(&l, &r)| {
            let d = l - r;
            d * d
        })
        .sum();
    assert!(
        diff_energy > 1.0,
        "expected strong stereo difference energy in 7-voice supersaw render, got {diff_energy}"
    );

    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };

    let mut wav_bytes = Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(&mut wav_bytes, spec)?;
        for (&l, &r) in rendered_l.iter().zip(rendered_r.iter()) {
            writer.write_sample(l)?;
            writer.write_sample(r)?;
        }
        writer.finalize()?;
    }

    wav_bytes.set_position(0);
    let mut reader = hound::WavReader::new(&mut wav_bytes)?;
    let samples: Vec<f32> = reader.samples::<f32>().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(samples.len(), total_samples * 2);

    let peak = samples.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs()));
    let rms = (samples.iter().map(|&x| x * x).sum::<f32>() / samples.len() as f32).sqrt();
    assert!(peak > 0.05 && peak <= 1.0, "unexpected peak {peak}");
    assert!(rms > 0.01, "rendered audio is too quiet (rms={rms})");
    Ok(())
}

#[test]
fn render_mod_matrix_tempo_lfo_aux_env_and_aftertouch_to_wav()
-> Result<(), Box<dyn std::error::Error>> {
    let sample_rate = 48_000.0_f32;
    let mut engine = SynthEngine::new(sample_rate);
    engine.set_host_bpm(132.0);

    let mut params = SynthParams {
        osc1_waveform: Waveform::Saw,
        osc2_waveform: Waveform::Pulse,
        osc2_pulse_width: 0.35,
        filter_mode: FilterMode::LowPass,
        filter_cutoff_hz: 1100.0,
        filter_resonance: 0.3,
        lfo1_shape: LfoShape::Sine,
        lfo1_tempo_sync: true,
        lfo1_sync_div: LfoSyncDiv::Eighth,
        lfo2_shape: LfoShape::Triangle,
        lfo2_rate_hz: 3.0,
        aux_attack_s: 0.01,
        aux_decay_s: 0.25,
        aux_sustain: 0.2,
        aux_release_s: 0.15,
        amp_attack_s: 0.005,
        amp_decay_s: 0.2,
        amp_sustain: 0.8,
        amp_release_s: 0.08,
        master_gain: 0.55,
        ..SynthParams::default()
    };
    params.mod_slots[0] = ModSlot {
        source: ModSource::Lfo1,
        dest: ModDest::FilterCutoff,
        amount: 0.65,
    };
    params.mod_slots[1] = ModSlot {
        source: ModSource::Lfo2,
        dest: ModDest::Pan,
        amount: 0.75,
    };
    params.mod_slots[2] = ModSlot {
        source: ModSource::AuxEnv,
        dest: ModDest::Pitch,
        amount: 0.25,
    };
    params.mod_slots[3] = ModSlot {
        source: ModSource::PolyAftertouch,
        dest: ModDest::FilterResonance,
        amount: 0.6,
    };
    engine.set_params(params);

    engine.note_on(Some(101), 0, 57, 0.9);
    engine.note_on(Some(102), 0, 64, 0.85);

    let total_samples = 48_000;
    let note_off_sample = 24_000;
    let mut rendered_l = Vec::with_capacity(total_samples);
    let mut rendered_r = Vec::with_capacity(total_samples);

    for i in 0..total_samples {
        let t = i as f32 / sample_rate;
        engine.set_poly_pressure(Some(101), None, None, (t * 2.0).min(1.0));
        if i == note_off_sample {
            engine.note_off(Some(101), 0, 57);
            engine.note_off(Some(102), 0, 64);
        }
        let (l, r) = engine.next_frame();
        assert!(l.is_finite() && r.is_finite(), "non-finite sample at {i}");
        assert!(
            l.abs() <= 1.0 && r.abs() <= 1.0,
            "sample exceeded [-1.0, 1.0] at {i}: ({l}, {r})"
        );
        rendered_l.push(l);
        rendered_r.push(r);
    }

    assert_eq!(engine.active_voice_count(), 0);

    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav_bytes = Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(&mut wav_bytes, spec)?;
        for (&l, &r) in rendered_l.iter().zip(rendered_r.iter()) {
            writer.write_sample(l)?;
            writer.write_sample(r)?;
        }
        writer.finalize()?;
    }
    wav_bytes.set_position(0);
    let mut reader = hound::WavReader::new(&mut wav_bytes)?;
    let samples: Vec<f32> = reader.samples::<f32>().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(samples.len(), total_samples * 2);

    let peak = samples.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs()));
    let rms = (samples.iter().map(|&x| x * x).sum::<f32>() / samples.len() as f32).sqrt();
    assert!(peak > 0.05 && peak <= 1.0, "unexpected peak {peak}");
    assert!(rms > 0.01, "rendered audio is too quiet (rms={rms})");
    Ok(())
}
