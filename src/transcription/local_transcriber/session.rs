use super::*;

pub(super) enum Session {
    Gguf(Box<OfflineGgufSession>),
    TinyAsr(Box<tinyasr::Models>),
}

impl Session {
    pub(super) fn gguf(&mut self) -> transcribe_cpp::Result<&mut OfflineGgufSession> {
        match self {
            Self::Gguf(session) => Ok(session),
            Self::TinyAsr(_) => Err(transcribe_cpp::Error::Unsupported(
                "TinyASR supports offline text only".into(),
            )),
        }
    }
}

impl LocalTranscriber {
    pub(super) fn load_tinyasr(
        selection: &TranscriptionSelection,
        canceled: &AtomicBool,
    ) -> Result<Self> {
        validate(selection)?;
        let models = crate::transcription::tinyasr::load()?;
        check_canceled(canceled)?;
        Ok(Self {
            session: Session::TinyAsr(Box::new(models)),
            selection: selection.clone(),
            options: RunOptions::default(),
            device_label: "TinyASR (CPU)".into(),
            backend: crate::transcription::SpeechBackend {
                kind: "cpu".into(),
                device: "CPU".into(),
                crash_fallback: false,
            },
            max_audio_samples: None,
            finest_timestamps: TimestampKind::None,
            gpu: None,
            preference: device(),
            warm_ms: 0,
            gpu_full: false,
            out_of_memory: None,
        })
    }
}
