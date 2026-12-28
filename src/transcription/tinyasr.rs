use std::io::Read;

use color_eyre::eyre::{Result, WrapErr, eyre};
use flate2::read::GzDecoder;
use tinyasr::{Files, Models, Transcription};

const ASR: &[u8] = include_bytes!("../../../tinyasr/models/en-ru-uk.tzf.gz");
const VAD: &[u8] = include_bytes!("../../../tinyasr/models/silero_vad.onnx.gz");

fn unpack(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut data)?;
    Ok(data)
}

pub(super) fn load() -> Result<Models> {
    Models::load(Files {
        asr: &unpack(ASR).wrap_err("TinyASR: damaged en-ru-uk model")?,
        vad: &unpack(VAD).wrap_err("TinyASR: damaged Silero VAD")?,
    })
    .map_err(|error| eyre!("TinyASR model load failed: {error}"))
}

pub(super) fn transcribe(models: &Models, language: &str, samples: &[f32]) -> Result<String> {
    let mut session = Transcription::new(models, language, tinyasr::DEFAULT_BEAM)
        .map_err(|error| eyre!("TinyASR ({language}): {error}"))?;
    session.push(samples);
    session.finish();
    let mut text = String::new();
    for word in session.flatten() {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    Ok(text)
}

#[test]
fn hex2_rejects_truncated_model() {
    assert!(unpack(&ASR[..64]).is_err());
}
