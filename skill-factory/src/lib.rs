//! Skill Factory: cria, valida, versiona e carrega Skills.
//!
//! Uma Skill é uma pasta com `skill.json` (manifesto), `SKILL.md` (instruções)
//! e os arquivos dela. Cada versão fica em `<skill>/v<N>/` e nunca é alterada:
//! atualizar cria outra versão, restaurar só troca a que está em uso.

mod builtin;
mod package;
mod registry;
mod validate;

pub use package::{Dependencies, Manifest, Package};
pub use registry::{
    AvailableSkill, FileInfo, LoadedSkill, Saved, SkillDetail, Skills, VersionView,
};
pub use validate::{interpreter, Check, Level};

use vortex_storage::StorageError;

pub type Result<T> = std::result::Result<T, SkillError>;

/// As mensagens são exibidas ao usuário e ao agente.
#[derive(Debug, thiserror::Error)]
pub enum SkillError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("{0}")]
    Invalid(String),
    #[error("Os arquivos da versão {1} da Skill \"{0}\" foram alterados fora do aplicativo. Restaure outra versão ou importe a pasta como uma nova versão.")]
    Tampered(String, u32),
    #[error("Falha nos arquivos da Skill: {0}")]
    Io(#[from] std::io::Error),
}

impl SkillError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Storage(e) => e.code(),
            Self::Invalid(_) => "invalid",
            Self::Tampered(..) => "skill_tampered",
            Self::Io(_) => "io",
        }
    }
}

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(SkillError::Invalid(message.into()))
}
