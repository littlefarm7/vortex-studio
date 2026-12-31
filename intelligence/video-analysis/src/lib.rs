//! Engenharia reversa audiovisual.
//!
//! O que é medido (cortes, cores, som) vem do FFmpeg e nunca do modelo de IA.
//! O que é interpretado (composição, narrativa, técnicas) é escrito pelo agente
//! ou pelo usuário e fica em campos separados no Blueprint.

mod blueprint;
mod library;
mod link;
mod measure;
mod sheet;
mod study;
mod transcript;

pub use blueprint::{
    create_skill, load, load_version, save, BlueprintDoc, Element, Interpretation, Measured,
    Narrative, RefSummary, ShotNote, Sound, Technique, Visual,
};
pub use library::{
    add_file, add_link, analyze, attach_file, download, frame, import_transcript, listen,
    transcribe, Listener,
};
pub use measure::{Measurements, Shot, Swatch};
pub use sheet::{columns, frames_at, moments, motion, overview, sheet};
pub use study::{save_short_study, save_study, saved_study, short_study, study_points, Points};
pub use transcript::{Segment, Transcript};

use vortex_skill_factory::SkillError;
use vortex_storage::StorageError;

#[derive(Debug, thiserror::Error)]
pub enum VideoError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Skill(#[from] SkillError),
    #[error("{0}")]
    File(#[from] vortex_native_tools::FileError),
    #[error("{message}")]
    Failed { code: &'static str, message: String },
    #[error("Falha ao acessar os arquivos da referência: {0}")]
    Io(#[from] std::io::Error),
}

impl VideoError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Storage(e) => e.code(),
            Self::Skill(e) => e.code(),
            Self::Failed { code, .. } => code,
            Self::File(_) | Self::Io(_) => "io",
        }
    }
}

pub type Result<T> = std::result::Result<T, VideoError>;

pub(crate) fn fail<T>(code: &'static str, message: impl Into<String>) -> Result<T> {
    Err(VideoError::Failed {
        code,
        message: message.into(),
    })
}
