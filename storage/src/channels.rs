use crate::{
    history, layout, new_id, now, settings::path_text, FolderStatus, Result, StorageError, Store,
};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// O que define o canal. É o contexto permanente que o agente receberá.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChannelIdentity {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub niche: String,
    #[serde(default)]
    pub audience: String,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub guidelines: String,
    #[serde(default)]
    pub visual_style: String,
    #[serde(default)]
    pub language: String,
}

impl ChannelIdentity {
    fn validated(&self) -> Result<Self> {
        let clean = |s: &str| s.trim().to_string();
        let name = clean(&self.name);
        if name.is_empty() {
            return Err(StorageError::Invalid("Informe o nome do canal.".into()));
        }
        if name.chars().count() > 80 {
            return Err(StorageError::Invalid(
                "O nome do canal pode ter até 80 caracteres.".into(),
            ));
        }
        let mut platforms: Vec<String> = Vec::new();
        for p in self.platforms.iter().map(|p| clean(p)) {
            if !p.is_empty() && !platforms.contains(&p) {
                platforms.push(p);
            }
        }
        Ok(Self {
            name,
            description: clean(&self.description),
            niche: clean(&self.niche),
            audience: clean(&self.audience),
            platforms,
            guidelines: clean(&self.guidelines),
            visual_style: clean(&self.visual_style),
            language: clean(&self.language),
        })
    }

    fn name_key(&self) -> String {
        self.name.to_lowercase()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Channel {
    pub id: String,
    #[serde(flatten)]
    pub identity: ChannelIdentity,
    pub dir_path: PathBuf,
    /// Verificado no disco a cada leitura; nunca vem do banco.
    pub folder_status: FolderStatus,
    pub created_at: i64,
    pub updated_at: i64,
    pub archived_at: Option<i64>,
}

const COLUMNS: &str = "id, name, description, niche, audience, platforms, guidelines, \
                       visual_style, language, dir_path, created_at, updated_at, archived_at";

fn from_row(r: &Row) -> rusqlite::Result<Channel> {
    let id: String = r.get(0)?;
    let platforms: String = r.get(5)?;
    let dir_path = PathBuf::from(r.get::<_, String>(9)?);
    Ok(Channel {
        folder_status: layout::inspect(&dir_path, &id),
        identity: ChannelIdentity {
            name: r.get(1)?,
            description: r.get(2)?,
            niche: r.get(3)?,
            audience: r.get(4)?,
            platforms: serde_json::from_str(&platforms).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    5,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?,
            guidelines: r.get(6)?,
            visual_style: r.get(7)?,
            language: r.get(8)?,
        },
        id,
        dir_path,
        created_at: r.get(10)?,
        updated_at: r.get(11)?,
        archived_at: r.get(12)?,
    })
}

impl Store {
    /// Cria a pasta em `parent` e o cadastro. Ou os dois existem no fim, ou nenhum.
    pub fn create_channel(&mut self, identity: &ChannelIdentity, parent: &Path) -> Result<Channel> {
        let identity = identity.validated()?;
        if !parent.is_absolute() {
            return Err(StorageError::Invalid(
                "Escolha um caminho completo para a pasta do canal.".into(),
            ));
        }
        self.ensure_name_free(&identity, None)?;

        let id = new_id();
        let dir = layout::create_channel_dir(parent, &identity.name, &id)?;
        let saved = (|| {
            write_identity(&dir, &identity)?;
            let tx = self.conn.transaction()?;
            let ts = now();
            tx.execute(
                "INSERT INTO channels (id, name, name_key, description, niche, audience, platforms,
                     guidelines, visual_style, language, dir_path, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
                params![
                    id,
                    identity.name,
                    identity.name_key(),
                    identity.description,
                    identity.niche,
                    identity.audience,
                    serde_json::to_string(&identity.platforms)?,
                    identity.guidelines,
                    identity.visual_style,
                    identity.language,
                    path_text(&dir)?,
                    ts
                ],
            )?;
            history::record(&tx, &id, None, "channel_created", "Canal criado")?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = saved {
            // A pasta acabou de ser criada por esta chamada; nada do usuário está nela.
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e);
        }
        self.get_channel(&id)
    }

    /// Todos os canais, inclusive arquivados, em ordem alfabética.
    pub fn list_channels(&self) -> Result<Vec<Channel>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM channels ORDER BY name_key"))?;
        let rows = stmt.query_map([], from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn get_channel(&self, id: &str) -> Result<Channel> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM channels WHERE id = ?1"),
                [id],
                from_row,
            )
            .optional()?
            .ok_or(StorageError::ChannelNotFound)
    }

    /// Atualiza a identidade. A pasta mantém o nome original, para que
    /// caminhos já usados em projetos continuem válidos.
    pub fn update_channel(&mut self, id: &str, identity: &ChannelIdentity) -> Result<Channel> {
        let identity = identity.validated()?;
        let current = self.get_channel(id)?;
        if current.identity == identity {
            return Ok(current);
        }
        self.ensure_name_free(&identity, Some(id))?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE channels SET name = ?2, name_key = ?3, description = ?4, niche = ?5,
                 audience = ?6, platforms = ?7, guidelines = ?8, visual_style = ?9,
                 language = ?10, updated_at = ?11
             WHERE id = ?1",
            params![
                id,
                identity.name,
                identity.name_key(),
                identity.description,
                identity.niche,
                identity.audience,
                serde_json::to_string(&identity.platforms)?,
                identity.guidelines,
                identity.visual_style,
                identity.language,
                now()
            ],
        )?;
        history::record(&tx, id, None, "identity_updated", "Identidade atualizada")?;
        // Com a pasta indisponível, o cadastro é salvo e a cópia em disco é
        // refeita quando a pasta for localizada.
        if current.folder_status == FolderStatus::Available {
            layout::ensure_channel_tree(&current.dir_path)?;
            write_identity(&current.dir_path, &identity)?;
        }
        tx.commit()?;
        self.get_channel(id)
    }

    /// Arquivar tira o canal das listas. Nenhum arquivo ou registro é apagado.
    pub fn set_archived(&mut self, id: &str, archived: bool) -> Result<Channel> {
        let current = self.get_channel(id)?;
        if current.archived_at.is_some() == archived {
            return Ok(current);
        }
        let (kind, message) = if archived {
            ("channel_archived", "Canal arquivado")
        } else {
            ("channel_restored", "Canal restaurado")
        };
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE channels SET archived_at = ?2 WHERE id = ?1",
            params![id, archived.then(now)],
        )?;
        history::record(&tx, id, None, kind, message)?;
        tx.commit()?;
        self.get_channel(id)
    }

    /// Aponta o cadastro para a nova localização de uma pasta movida pelo usuário.
    /// Só aceita a pasta que contém o marcador deste canal.
    pub fn relocate_channel(&mut self, id: &str, dir: &Path) -> Result<Channel> {
        let current = self.get_channel(id)?;
        check(dir, layout::inspect(dir, id))?;
        layout::ensure_channel_tree(dir)?;
        write_identity(dir, &current.identity)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE channels SET dir_path = ?2 WHERE id = ?1",
            params![id, path_text(dir)?],
        )?;
        history::record(
            &tx,
            id,
            None,
            "folder_relocated",
            &format!("Pasta localizada em {}", dir.display()),
        )?;
        tx.commit()?;
        self.get_channel(id)
    }

    /// Verificação obrigatória antes de qualquer operação que grave na pasta do canal.
    pub fn require_available(&self, id: &str) -> Result<PathBuf> {
        let channel = self.get_channel(id)?;
        check(&channel.dir_path, channel.folder_status)?;
        layout::ensure_channel_tree(&channel.dir_path)?;
        Ok(channel.dir_path)
    }

    /// Caminho para leitura: exige que a pasta exista e seja do canal.
    pub fn channel_dir(&self, id: &str) -> Result<PathBuf> {
        let channel = self.get_channel(id)?;
        if channel.folder_status != FolderStatus::NotWritable {
            check(&channel.dir_path, channel.folder_status)?;
        }
        Ok(channel.dir_path)
    }

    fn ensure_name_free(&self, identity: &ChannelIdentity, except: Option<&str>) -> Result<()> {
        let owner: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM channels WHERE name_key = ?1",
                [identity.name_key()],
                |r| r.get(0),
            )
            .optional()?;
        match owner {
            Some(owner) if Some(owner.as_str()) != except => {
                Err(StorageError::DuplicateName(identity.name.clone()))
            }
            _ => Ok(()),
        }
    }
}

fn check(dir: &Path, status: FolderStatus) -> Result<()> {
    match status {
        FolderStatus::Available => Ok(()),
        FolderStatus::Missing => Err(StorageError::FolderMissing(dir.into())),
        FolderStatus::NotWritable => Err(StorageError::FolderNotWritable(dir.into())),
        FolderStatus::Mismatch => Err(StorageError::FolderMismatch(dir.into())),
    }
}

fn write_identity(dir: &Path, identity: &ChannelIdentity) -> Result<()> {
    layout::write_json(&dir.join("Identity").join("identity.json"), identity)
}
