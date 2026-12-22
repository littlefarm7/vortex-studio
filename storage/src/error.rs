use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, StorageError>;

/// Erros da persistência. As mensagens são exibidas ao usuário como estão.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("{0}")]
    Invalid(String),
    #[error("Canal não encontrado.")]
    ChannelNotFound,
    #[error("Vídeo não encontrado.")]
    ProjectNotFound,
    #[error("Conversa não encontrada.")]
    ConversationNotFound,
    #[error("Skill não encontrada.")]
    SkillNotFound,
    #[error("Pauta não encontrada neste canal.")]
    TopicNotFound,
    #[error("Roteiro não encontrado neste canal.")]
    ScriptNotFound,
    #[error("Referência não encontrada neste canal.")]
    VideoRefNotFound,
    #[error("Blueprint não encontrado neste canal.")]
    BlueprintNotFound,
    #[error("Fonte não encontrada neste canal.")]
    SourceNotFound,
    #[error("Já existe um canal chamado \"{0}\". Escolha outro nome.")]
    DuplicateName(String),
    #[error("A pasta {} não foi encontrada. Reconecte o disco ou localize a pasta do canal.", .0.display())]
    FolderMissing(PathBuf),
    #[error("O Vortex Studio não consegue gravar em {}. Verifique as permissões ou o espaço em disco.", .0.display())]
    FolderNotWritable(PathBuf),
    #[error("A pasta {} não pertence a este canal. Selecione a pasta que contém o arquivo .vortex-channel.json dele.", .0.display())]
    FolderMismatch(PathBuf),
    #[error("O banco de dados foi criado por uma versão mais nova do Vortex Studio. Atualize o aplicativo.")]
    DatabaseTooNew,
    #[error("Falha ao acessar {}: {source}", .path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("Falha no banco de dados: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Falha ao converter dados: {0}")]
    Json(#[from] serde_json::Error),
}

impl StorageError {
    /// Código estável, usado pela interface para decidir como reagir.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid",
            Self::ChannelNotFound
            | Self::ProjectNotFound
            | Self::ConversationNotFound
            | Self::SkillNotFound
            | Self::TopicNotFound
            | Self::ScriptNotFound
            | Self::SourceNotFound
            | Self::VideoRefNotFound
            | Self::BlueprintNotFound => "not_found",
            Self::DuplicateName(_) => "duplicate_name",
            Self::FolderMissing(_) => "folder_missing",
            Self::FolderNotWritable(_) => "folder_not_writable",
            Self::FolderMismatch(_) => "folder_mismatch",
            Self::DatabaseTooNew => "database_too_new",
            Self::Io { .. } => "io",
            Self::Database(_) => "database",
            Self::Json(_) => "json",
        }
    }

    pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}
