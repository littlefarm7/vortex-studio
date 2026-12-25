//! Persistência local do Vortex Studio.
//!
//! [`Store`] é a única porta de entrada. Ele mantém o SQLite e as pastas dos
//! canais coerentes entre si e não conhece Tauri, modelos de IA nem produção.

mod channels;
mod conversations;
mod db;
mod editorial;
mod error;
mod history;
mod layout;
mod memories;
mod production;
mod projects;
mod settings;
mod skills;
mod video;

pub use channels::{Channel, ChannelIdentity};
pub use conversations::{Conversation, StoredMessage};
pub use editorial::{
    NewSource, Script, ScriptVersion, Source, SourceKind, Topic, TopicInput, TopicStatus,
};
pub use error::{Result, StorageError};
pub use history::Event;
pub use layout::{folder_name, FolderStatus, MARKER};
pub use memories::Memory;
pub use production::{DocKind, DocVersion, NewRender, Render};
pub use projects::{Format, Project};
pub use skills::{Author, Skill, SkillEvent, SkillVersion, VersionStatus};
pub use video::{Blueprint, BlueprintVersion, VideoRef, COMMON_PACE};

use rusqlite::Connection;
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(db_path: &Path) -> Result<Self> {
        Ok(Self {
            conn: db::open(db_path)?,
        })
    }
}

/// Milissegundos desde 1970 (UTC).
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
