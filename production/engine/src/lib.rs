//! Production Engine.
//!
//! O agente e o usuário descrevem cada cena em camadas (texto, mapa, gráfico,
//! imagem, SVG). O motor em `production/remotion` desenha as camadas. O código
//! de cenas escrito pelo agente roda isolado, no navegador do motor.

mod assets;
mod audio;
mod engine;
mod generate;
mod inspect;
mod narrator;
mod package;
mod parts;
mod plan;
mod programs;
mod render;

pub use assets::{import as import_assets, list as list_assets, Asset, AssetKind};
pub use audio::{speak_sample, Voice, VoiceEngine};
pub use engine::{Engine, EngineStatus};
pub use generate::{origins, GeneratedMedia, Generator, MediaKind, MediaRequest, Origin, Source};
pub use inspect::{Finding, Level};
pub use narrator::{client_builder, download, Remote};
pub use narrator::{
    Component, Narrator, NarratorStatus, NarratorVoice, VoiceStudioState, VoiceStudioStatus,
    VoiceStudioVoice,
};
pub use package::{
    export, load_package, render_thumbnail, save_package, Chapter, PackageDoc, Thumbnail,
};
pub use plan::{
    check, load_or_create, load_version, refresh, save, Layer, LayerKind, Music, PlanDoc,
    PlanScene, SoundEffect, Style, Transition,
};
pub use programs::{install_program, Program};
pub use render::{narrate, narrate_all, preview, render, sample_frames, RenderOptions};

use vortex_editorial::EditorialError;
use vortex_storage::StorageError;

#[derive(Debug, thiserror::Error)]
pub enum ProductionError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Editorial(#[from] EditorialError),
    #[error("{0}")]
    File(#[from] vortex_native_tools::FileError),
    #[error("{message}")]
    Failed { code: &'static str, message: String },
    #[error("Falha ao acessar os arquivos do vídeo: {0}")]
    Io(#[from] std::io::Error),
}

impl ProductionError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Storage(e) => e.code(),
            Self::Editorial(e) => e.code(),
            Self::Failed { code, .. } => code,
            Self::File(_) | Self::Io(_) => "io",
        }
    }
}

pub type Result<T> = std::result::Result<T, ProductionError>;

/// Recebe a etapa atual e, quando houver, a porcentagem.
pub type Progress = std::sync::Arc<dyn Fn(&str, Option<u8>) + Send + Sync>;

pub(crate) fn fail<T>(code: &'static str, message: impl Into<String>) -> Result<T> {
    Err(ProductionError::Failed {
        code,
        message: message.into(),
    })
}
