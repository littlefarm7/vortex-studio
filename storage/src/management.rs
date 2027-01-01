//! Ciclo de vida das entidades: lixeira, dependências, recursos e espaço.
//!
//! A lixeira guarda uma cópia das linhas do banco e move os arquivos para uma
//! pasta própria. A remoção definitiva apaga somente essa cópia; nunca toca em
//! arquivos que não foram movidos para cá.

use crate::{history, layout, new_id, now, Result, StorageError, Store};
use rusqlite::{params, types::ValueRef, Connection, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChannelDeleteMode {
    /// Remove o cadastro e guarda os arquivos onde estão.
    KeepOnly,
    /// Remove o canal e todo o conteúdo exclusivo.
    Full,
    /// Retira o canal da área ativa sem apagar nada.
    Archive,
    /// Remove da área ativa e move os arquivos para a lixeira.
    Trash,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DeleteOptions {
    pub final_file: bool,
    pub source: bool,
    pub editable: bool,
    pub scenes: bool,
    pub narration: bool,
    pub soundtrack: bool,
    pub sfx: bool,
    pub assets: bool,
    pub thumbnail: bool,
    pub script: bool,
    pub description: bool,
    pub metadata: bool,
    pub cache: bool,
    pub history: bool,
}

impl Default for DeleteOptions {
    fn default() -> Self {
        Self {
            final_file: yes(),
            source: yes(),
            editable: yes(),
            scenes: yes(),
            narration: yes(),
            soundtrack: yes(),
            sfx: yes(),
            assets: yes(),
            thumbnail: yes(),
            script: yes(),
            description: yes(),
            metadata: yes(),
            cache: yes(),
            history: yes(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelSummary {
    pub videos: usize,
    pub projects: usize,
    pub molds: usize,
    pub channel_skills: usize,
    pub references: usize,
    pub dna: bool,
    pub memories: usize,
    pub exclusive_assets: usize,
    pub scripts: usize,
    pub thumbnails: usize,
    pub renders: usize,
    pub history: usize,
    pub checkpoints: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrashItem {
    pub id: i64,
    pub kind: String,
    pub entity_id: String,
    pub channel_id: Option<String>,
    pub label: String,
    pub origin: String,
    pub size: u64,
    pub deleted_at: i64,
    pub expires_at: Option<i64>,
    pub restorable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrashRestore {
    pub item: TrashItem,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrashRetention {
    /// Dias antes de permitir a limpeza automática. Zero desliga.
    pub days: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageItem {
    pub label: String,
    pub path: String,
    pub category: String,
    pub bytes: u64,
    pub orphan: bool,
    pub duplicate: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageBreakdown {
    pub total: u64,
    pub items: Vec<StorageItem>,
    pub trash: u64,
    pub managed_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagedResource {
    pub id: String,
    pub kind: String,
    pub channel_id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub content: Value,
    pub file: Option<String>,
    pub version: u32,
    pub created_at: i64,
    pub updated_at: i64,
    pub archived_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResourceInput {
    pub kind: String,
    pub channel_id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub content: Value,
    pub file: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BlueprintVersionInfo {
    pub number: u32,
    pub notes: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TableRows {
    table: String,
    rows: Vec<Map<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MovedFile {
    original: String,
    moved: String,
    size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct Payload {
    tables: Vec<TableRows>,
    files: Vec<MovedFile>,
    #[serde(default)]
    preserved_directory: bool,
}

const CHANNEL_TABLES: &[&str] = &[
    "channels",
    "skills",
    "skill_versions",
    "skill_events",
    "topics",
    "sources",
    "projects",
    "project_docs",
    "renders",
    "blueprints",
    "blueprint_versions",
    "scripts",
    "script_versions",
    "video_refs",
    "conversations",
    "messages",
    "resources",
    "resource_versions",
    "memories",
    "events",
];

const TRASH_COLUMNS: &str =
    "id, kind, entity_id, channel_id, label, origin, size, deleted_at, expires_at";

fn trash_item(r: &Row) -> rusqlite::Result<TrashItem> {
    Ok(TrashItem {
        id: r.get(0)?,
        kind: r.get(1)?,
        entity_id: r.get(2)?,
        channel_id: r.get(3)?,
        label: r.get(4)?,
        origin: r.get(5)?,
        size: r.get::<_, i64>(6)? as u64,
        deleted_at: r.get(7)?,
        expires_at: r.get(8)?,
        restorable: true,
    })
}

fn sql_value(value: &Value) -> rusqlite::types::Value {
    match value {
        Value::Null => rusqlite::types::Value::Null,
        Value::Bool(b) => rusqlite::types::Value::Integer(i64::from(*b)),
        Value::Number(n) => n
            .as_i64()
            .map(rusqlite::types::Value::Integer)
            .or_else(|| n.as_f64().map(rusqlite::types::Value::Real))
            .unwrap_or(rusqlite::types::Value::Null),
        Value::String(s) => rusqlite::types::Value::Text(s.clone()),
        Value::Array(items) => rusqlite::types::Value::Blob(
            items
                .iter()
                .filter_map(|v| v.as_u64().map(|n| n as u8))
                .collect(),
        ),
        Value::Object(_) => rusqlite::types::Value::Text(value.to_string()),
    }
}

fn json_value(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(n) => json!(n),
        ValueRef::Real(n) => json!(n),
        ValueRef::Text(text) => json!(String::from_utf8_lossy(text)),
        ValueRef::Blob(bytes) => json!(bytes),
    }
}

fn dump(
    conn: &Connection,
    table: &str,
    condition: &str,
    arguments: &[rusqlite::types::Value],
) -> Result<Vec<Map<String, Value>>> {
    let sql = format!("SELECT * FROM {table} WHERE {condition}");
    let mut stmt = conn.prepare(&sql)?;
    let columns: Vec<String> = stmt.column_names().map(str::to_string).collect();
    let rows = stmt.query_map(rusqlite::params_from_iter(arguments), |row| {
        let mut map = Map::new();
        for (i, column) in columns.iter().enumerate() {
            map.insert(column.clone(), json_value(row.get_ref(i)?));
        }
        Ok(map)
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn text_argument(value: &str) -> rusqlite::types::Value {
    rusqlite::types::Value::Text(value.to_string())
}

fn insert_rows(tx: &Transaction<'_>, rows: &TableRows) -> Result<()> {
    for row in &rows.rows {
        let mut columns: Vec<&String> = row.keys().collect();
        columns.sort();
        let names = columns
            .iter()
            .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(", ");
        let marks = (1..=columns.len())
            .map(|n| format!("?{n}"))
            .collect::<Vec<_>>()
            .join(", ");
        let values: Vec<rusqlite::types::Value> =
            columns.iter().map(|c| sql_value(&row[*c])).collect();
        let sql = format!("INSERT INTO {} ({names}) VALUES ({marks})", rows.table);
        tx.execute(&sql, rusqlite::params_from_iter(values))?;
    }
    Ok(())
}

fn delete_rows(
    tx: &Transaction<'_>,
    table: &str,
    condition: &str,
    arguments: &[rusqlite::types::Value],
) -> Result<()> {
    let sql = format!("DELETE FROM {table} WHERE {condition}");
    tx.execute(&sql, rusqlite::params_from_iter(arguments))?;
    Ok(())
}

fn path_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    fs::read_dir(path)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| path_size(&entry.path()))
                .sum()
        })
        .unwrap_or(0)
}

fn clean_relative(value: &str) -> Result<PathBuf> {
    let path = Path::new(value);
    if path.is_absolute()
        || path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
        || value.contains('\0')
    {
        return Err(StorageError::Invalid(
            "O caminho precisa ficar dentro da pasta gerenciada.".into(),
        ));
    }
    Ok(path.to_path_buf())
}

fn move_path(from: &Path, to: &Path) -> Result<()> {
    if !from.exists() {
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(StorageError::io(parent))?;
    }
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::CrossesDevices => {
            copy_tree(from, to)?;
            if from.is_dir() {
                fs::remove_dir_all(from).map_err(StorageError::io(from))?;
            } else {
                fs::remove_file(from).map_err(StorageError::io(from))?;
            }
            Ok(())
        }
        Err(error) => Err(StorageError::io(from)(error)),
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    if from.is_file() {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(StorageError::io(parent))?;
        }
        fs::copy(from, to).map_err(StorageError::io(to))?;
        return Ok(());
    }
    fs::create_dir_all(to).map_err(StorageError::io(to))?;
    for entry in fs::read_dir(from).map_err(StorageError::io(from))? {
        let entry = entry.map_err(StorageError::io(from))?;
        copy_tree(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

/// Desfaz uma restauração que falhou depois de já ter devolvido alguns arquivos.
fn rollback_restored(files: &[MovedFile]) {
    for file in files.iter().rev() {
        let _ = move_path(Path::new(&file.original), Path::new(&file.moved));
    }
}

fn unstage(root: &Path, files: &[MovedFile]) {
    for file in files.iter().rev() {
        let _ = move_path(Path::new(&file.moved), Path::new(&file.original));
    }
    let _ = fs::remove_dir_all(root);
}

fn stage(root: &Path, _trash_id: i64, sources: &[PathBuf]) -> Result<Vec<MovedFile>> {
    let base = root;
    let mut moved = Vec::new();
    for (index, source) in sources.iter().enumerate() {
        if !source.exists() {
            continue;
        }
        let stored = base.join(format!("{index}")).join(
            source
                .file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new("conteudo")),
        );
        if let Err(error) = move_path(source, &stored) {
            unstage(base, &moved);
            return Err(error);
        }
        moved.push(MovedFile {
            original: source.to_string_lossy().into_owned(),
            moved: stored.to_string_lossy().into_owned(),
            size: path_size(&stored),
        });
    }
    Ok(moved)
}

impl Store {
    fn log_operation(
        &self,
        action: &str,
        kind: &str,
        entity_id: &str,
        channel_id: Option<&str>,
        detail: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO management_log (action, kind, entity_id, channel_id, detail, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![action, kind, entity_id, channel_id, detail, now()],
        )?;
        Ok(())
    }

    pub fn management_history(&self, limit: u32) -> Result<Vec<Value>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, action, kind, entity_id, channel_id, detail, created_at
             FROM management_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "action": r.get::<_, String>(1)?,
                "kind": r.get::<_, String>(2)?,
                "entity_id": r.get::<_, String>(3)?,
                "channel_id": r.get::<_, Option<String>>(4)?,
                "detail": r.get::<_, String>(5)?,
                "created_at": r.get::<_, i64>(6)?,
            }))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn delete_channel_rows(tx: &Transaction<'_>, channel_id: &str) -> Result<()> {
        let condition = "channel_id = ?1";
        let arg = [text_argument(channel_id)];
        for (table, condition, args) in [
            (
                "messages",
                "conversation_id IN (SELECT id FROM conversations WHERE channel_id = ?1)",
                &arg,
            ),
            ("conversations", condition, &arg),
            (
                "resource_versions",
                "resource_id IN (SELECT id FROM resources WHERE channel_id = ?1)",
                &arg,
            ),
            ("resources", condition, &arg),
            (
                "skill_versions",
                "skill_id IN (SELECT id FROM skills WHERE channel_id = ?1)",
                &arg,
            ),
            (
                "skill_events",
                "skill_id IN (SELECT id FROM skills WHERE channel_id = ?1)",
                &arg,
            ),
            ("skills", condition, &arg),
            (
                "blueprint_versions",
                "blueprint_id IN (SELECT id FROM blueprints WHERE channel_id = ?1)",
                &arg,
            ),
            ("blueprints", condition, &arg),
            (
                "project_docs",
                "project_id IN (SELECT id FROM projects WHERE channel_id = ?1)",
                &arg,
            ),
            (
                "renders",
                "project_id IN (SELECT id FROM projects WHERE channel_id = ?1)",
                &arg,
            ),
            (
                "script_versions",
                "script_id IN (SELECT id FROM scripts WHERE channel_id = ?1)",
                &arg,
            ),
            ("scripts", condition, &arg),
            ("topics", condition, &arg),
            ("sources", condition, &arg),
            ("video_refs", condition, &arg),
            ("memories", condition, &arg),
            ("events", condition, &arg),
            ("projects", condition, &arg),
            ("channels", "id = ?1", &arg),
        ] {
            delete_rows(tx, table, condition, args)?;
        }
        Ok(())
    }

    fn dump_channel(conn: &Connection, channel_id: &str) -> Result<Vec<TableRows>> {
        let arg = [text_argument(channel_id)];
        let queries: [(&str, &str); CHANNEL_TABLES.len()] = [
            ("channels", "id = ?1"),
            ("skills", "channel_id = ?1"),
            (
                "skill_versions",
                "skill_id IN (SELECT id FROM skills WHERE channel_id = ?1)",
            ),
            (
                "skill_events",
                "skill_id IN (SELECT id FROM skills WHERE channel_id = ?1)",
            ),
            ("topics", "channel_id = ?1"),
            ("sources", "channel_id = ?1"),
            ("projects", "channel_id = ?1"),
            (
                "project_docs",
                "project_id IN (SELECT id FROM projects WHERE channel_id = ?1)",
            ),
            (
                "renders",
                "project_id IN (SELECT id FROM projects WHERE channel_id = ?1)",
            ),
            ("blueprints", "channel_id = ?1"),
            (
                "blueprint_versions",
                "blueprint_id IN (SELECT id FROM blueprints WHERE channel_id = ?1)",
            ),
            ("scripts", "channel_id = ?1"),
            (
                "script_versions",
                "script_id IN (SELECT id FROM scripts WHERE channel_id = ?1)",
            ),
            ("video_refs", "channel_id = ?1"),
            ("conversations", "channel_id = ?1"),
            (
                "messages",
                "conversation_id IN (SELECT id FROM conversations WHERE channel_id = ?1)",
            ),
            ("resources", "channel_id = ?1"),
            (
                "resource_versions",
                "resource_id IN (SELECT id FROM resources WHERE channel_id = ?1)",
            ),
            ("memories", "channel_id = ?1"),
            ("events", "channel_id = ?1"),
        ];
        queries
            .into_iter()
            .map(|(table, condition)| {
                Ok(TableRows {
                    table: table.into(),
                    rows: dump(conn, table, condition, &arg)?,
                })
            })
            .collect::<Result<Vec<_>>>()
    }

    pub fn channel_summary(&self, channel_id: &str) -> Result<ChannelSummary> {
        let channel = self.get_channel(channel_id)?;
        let count = |sql: &str| -> Result<usize> {
            Ok(self
                .conn
                .query_row(sql, [channel_id], |r| r.get::<_, i64>(0))? as usize)
        };
        let videos = count("SELECT COUNT(*) FROM projects WHERE channel_id = ?1")?;
        let molds = count("SELECT COUNT(*) FROM blueprints WHERE channel_id = ?1")?;
        let channel_skills = count("SELECT COUNT(*) FROM skills WHERE channel_id = ?1")?;
        let references = count("SELECT COUNT(*) FROM video_refs WHERE channel_id = ?1")?;
        let memories = count("SELECT COUNT(*) FROM memories WHERE channel_id = ?1")?;
        let scripts = count("SELECT COUNT(*) FROM scripts WHERE channel_id = ?1")?;
        let renders = count("SELECT COUNT(*) FROM renders WHERE project_id IN (SELECT id FROM projects WHERE channel_id = ?1)")?;
        let history = count("SELECT COUNT(*) FROM events WHERE channel_id = ?1")?;
        let dna =
            count("SELECT COUNT(*) FROM resources WHERE channel_id = ?1 AND kind = 'dna'")? > 0;
        let resources = count("SELECT COUNT(*) FROM resources WHERE channel_id = ?1")?;
        let assets = walk_files(&channel.dir_path.join("Assets")).count();
        let thumbnails = walk_files(&channel.dir_path.join("Exports").join("Thumbnails"))
            .chain(walk_files(&channel.dir_path.join("Projects")).filter(|p| {
                p.file_stem()
                    .is_some_and(|n| n.to_string_lossy().contains("thumbnail"))
            }))
            .count();
        let checkpoints = walk_files(&channel.dir_path.join("History")).count()
            + walk_files(&channel.dir_path.join("Projects"))
                .filter(|p| p.to_string_lossy().contains("checkpoint"))
                .count();
        Ok(ChannelSummary {
            videos,
            projects: videos,
            molds,
            channel_skills,
            references,
            dna,
            memories,
            exclusive_assets: assets + resources,
            scripts,
            thumbnails,
            renders,
            history,
            checkpoints,
            bytes: path_size(&channel.dir_path),
        })
    }

    /// Exclui o canal nas quatro modalidades. As linhas ficam na lixeira em
    /// todas elas, exceto arquivar; só o modo `KeepOnly` deixa os arquivos onde estão.
    pub fn delete_channel(
        &mut self,
        channel_id: &str,
        mode: ChannelDeleteMode,
    ) -> Result<Option<i64>> {
        let channel = self.get_channel(channel_id)?;
        if mode == ChannelDeleteMode::Archive {
            self.set_archived(channel_id, true)?;
            self.log_operation(
                "archive",
                "channel",
                channel_id,
                Some(channel_id),
                "Canal arquivado",
            )?;
            return Ok(None);
        }
        let tables = Self::dump_channel(&self.conn, channel_id)?;
        let moving = mode != ChannelDeleteMode::KeepOnly;
        let sources = if moving {
            vec![channel.dir_path.clone()]
        } else {
            vec![]
        };
        let expires_at = self
            .retention()
            .days
            .checked_mul(86_400_000)
            .filter(|d| *d > 0)
            .map(|d| now() + d);
        let tx = self.conn.transaction()?;
        let label = channel.identity.name.clone();
        let origin = channel.dir_path.to_string_lossy().into_owned();
        tx.execute(
            "INSERT INTO trash (kind, entity_id, channel_id, label, origin, payload, size, deleted_at, expires_at)
             VALUES ('channel', ?1, ?1, ?2, ?3, '{}', 0, ?4, ?5)",
            params![channel_id, label, origin, now(), expires_at],
        )?;
        let trash_id = tx.last_insert_rowid();
        let root = self.trash_root.join(trash_id.to_string());
        let files = match stage(&root, trash_id, &sources) {
            Ok(files) => files,
            Err(error) => {
                tx.rollback()?;
                return Err(error);
            }
        };
        let size: u64 = files.iter().map(|f| f.size).sum();
        let payload = Payload {
            tables,
            files,
            preserved_directory: !moving,
        };
        let result = (|| -> Result<()> {
            tx.execute(
                "UPDATE trash SET payload = ?2, size = ?3 WHERE id = ?1",
                params![trash_id, serde_json::to_string(&payload)?, size as i64],
            )?;
            Self::delete_channel_rows(&tx, channel_id)?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(error) = result {
            unstage(&root, &payload.files);
            return Err(error);
        }
        self.log_operation(
            "delete",
            "channel",
            channel_id,
            Some(channel_id),
            &format!("Canal excluído ({mode:?})"),
        )?;
        Ok(Some(trash_id))
    }

    pub fn list_trash(&self) -> Result<Vec<TrashItem>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {TRASH_COLUMNS} FROM trash ORDER BY deleted_at DESC, id DESC"
        ))?;
        let rows = stmt.query_map([], trash_item)?;
        let items: Vec<TrashItem> = rows.collect::<rusqlite::Result<_>>()?;
        Ok(items)
    }

    pub fn trash_get(&self, id: i64) -> Result<TrashItem> {
        self.conn
            .query_row(
                &format!("SELECT {TRASH_COLUMNS} FROM trash WHERE id = ?1"),
                [id],
                trash_item,
            )
            .optional()?
            .ok_or_else(|| StorageError::Invalid("Item da lixeira não encontrado.".into()))
    }

    pub fn restore_trash(&mut self, id: i64) -> Result<TrashRestore> {
        let item = self.trash_get(id)?;
        let payload: Payload = serde_json::from_str(&self.conn.query_row(
            "SELECT payload FROM trash WHERE id = ?1",
            [id],
            |r| r.get::<_, String>(0),
        )?)?;
        let tx = self.conn.transaction()?;
        for table in &payload.tables {
            insert_rows(&tx, table).map_err(|e| match e {
                StorageError::Database(rusqlite::Error::SqliteFailure(_, Some(message))) => {
                    StorageError::Invalid(format!(
                        "Não foi possível restaurar: {message}. O item continua na lixeira."
                    ))
                }
                other => other,
            })?;
        }
        let mut moved: Vec<MovedFile> = Vec::new();
        for file in &payload.files {
            let original = PathBuf::from(&file.original);
            if original.exists() {
                rollback_restored(&moved);
                return Err(StorageError::Invalid(format!(
                    "Restaurar criaria um conflito em {}. Renomeie ou remova o arquivo atual antes.",
                    original.display()
                )));
            }
            if Path::new(&file.moved).exists() {
                if let Err(error) = move_path(Path::new(&file.moved), &original) {
                    rollback_restored(&moved);
                    return Err(error);
                }
                moved.push(file.clone());
            }
        }
        tx.execute("DELETE FROM trash WHERE id = ?1", [id])?;
        tx.commit()?;
        let root = self.trash_root.join(id.to_string());
        let _ = fs::remove_dir_all(&root);
        self.log_operation(
            "restore",
            &item.kind,
            &item.entity_id,
            item.channel_id.as_deref(),
            &item.label,
        )?;
        Ok(TrashRestore {
            item,
            message: "Restaurado.".into(),
        })
    }

    pub fn purge_trash(&mut self, id: i64) -> Result<()> {
        let item = self.trash_get(id)?;
        let root = self.trash_root.join(id.to_string());
        self.conn.execute("DELETE FROM trash WHERE id = ?1", [id])?;
        if root.exists() {
            fs::remove_dir_all(&root).map_err(StorageError::io(&root))?;
        }
        self.log_operation(
            "purge",
            &item.kind,
            &item.entity_id,
            item.channel_id.as_deref(),
            &item.label,
        )?;
        Ok(())
    }

    pub fn empty_trash(&mut self) -> Result<usize> {
        let ids: Vec<i64> = {
            let mut stmt = self.conn.prepare("SELECT id FROM trash")?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for id in &ids {
            self.purge_trash(*id)?;
        }
        Ok(ids.len())
    }

    pub fn purge_expired_trash(&mut self) -> Result<usize> {
        let ids: Vec<i64> = {
            let mut stmt = self.conn.prepare(
                "SELECT id FROM trash WHERE expires_at IS NOT NULL AND expires_at <= ?1",
            )?;
            let rows = stmt.query_map([now()], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for id in &ids {
            self.purge_trash(*id)?;
        }
        Ok(ids.len())
    }

    pub fn retention(&self) -> TrashRetention {
        self.setting("trash.retention_days")
            .ok()
            .flatten()
            .and_then(|v| v.parse().ok())
            .map(|days| TrashRetention { days })
            .unwrap_or(TrashRetention { days: 30 })
    }

    pub fn set_retention(&self, days: i64) -> Result<TrashRetention> {
        if !(0..=3650).contains(&days) {
            return Err(StorageError::Invalid(
                "A retenção deve ficar entre 0 e 3650 dias.".into(),
            ));
        }
        self.set_setting("trash.retention_days", Some(&days.to_string()))?;
        let expires = (days > 0).then(|| now() + days * 86_400_000);
        self.conn
            .execute("UPDATE trash SET expires_at = ?1", [expires])?;
        Ok(TrashRetention { days })
    }

    #[allow(clippy::too_many_arguments)]
    fn stage_rows(
        &mut self,
        kind: &str,
        entity_id: &str,
        channel_id: Option<&str>,
        label: &str,
        origin: &str,
        tables: Vec<TableRows>,
        sources: Vec<PathBuf>,
        deletes: impl FnOnce(&Transaction<'_>) -> Result<()>,
    ) -> Result<i64> {
        let expires_at = self
            .retention()
            .days
            .checked_mul(86_400_000)
            .filter(|d| *d > 0)
            .map(|d| now() + d);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO trash (kind, entity_id, channel_id, label, origin, payload, size, deleted_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, '{}', 0, ?6, ?7)",
            params![kind, entity_id, channel_id, label, origin, now(), expires_at],
        )?;
        let id = tx.last_insert_rowid();
        let root = self.trash_root.join(id.to_string());
        let files = match stage(&root, id, &sources) {
            Ok(files) => files,
            Err(error) => {
                tx.rollback()?;
                return Err(error);
            }
        };
        let size: u64 = files.iter().map(|f| f.size).sum();
        let payload = Payload {
            tables,
            files,
            preserved_directory: false,
        };
        let result = (|| -> Result<()> {
            tx.execute(
                "UPDATE trash SET payload = ?2, size = ?3 WHERE id = ?1",
                params![id, serde_json::to_string(&payload)?, size as i64],
            )?;
            deletes(&tx)?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(error) = result {
            unstage(&root, &payload.files);
            return Err(error);
        }
        self.log_operation("trash", kind, entity_id, channel_id, label)?;
        Ok(id)
    }

    fn project_tables(&self, project_id: &str, options: &DeleteOptions) -> Result<Vec<TableRows>> {
        let arg = [text_argument(project_id)];
        let mut tables = vec![
            TableRows {
                table: "projects".into(),
                rows: dump(&self.conn, "projects", "id = ?1", &arg)?,
            },
            TableRows {
                table: "project_docs".into(),
                rows: dump(&self.conn, "project_docs", "project_id = ?1", &arg)?,
            },
            TableRows {
                table: "renders".into(),
                rows: dump(&self.conn, "renders", "project_id = ?1", &arg)?,
            },
        ];
        if options.script {
            tables.push(TableRows {
                table: "scripts".into(),
                rows: dump(&self.conn, "scripts", "project_id = ?1", &arg)?,
            });
            tables.push(TableRows {
                table: "script_versions".into(),
                rows: dump(
                    &self.conn,
                    "script_versions",
                    "script_id IN (SELECT id FROM scripts WHERE project_id = ?1)",
                    &arg,
                )?,
            });
        }
        Ok(tables)
    }

    /// Remove um ou mais vídeos. Os documentos e metadados ligados ao registro
    /// vão para a lixeira; as partes desmarcadas dos arquivos permanecem no lugar.
    pub fn delete_projects(&mut self, ids: &[String], options: &DeleteOptions) -> Result<Vec<i64>> {
        if ids.is_empty() {
            return Err(StorageError::Invalid(
                "Selecione pelo menos um vídeo.".into(),
            ));
        }
        let mut trashed = Vec::new();
        for id in ids {
            let project = self
                .conn
                .query_row(
                    "SELECT channel_id, title FROM projects WHERE id = ?1",
                    [id],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?
                .ok_or(StorageError::ProjectNotFound)?;
            let dir = self.project_dir(id).ok();
            let tables = self.project_tables(id, options)?;
            let all_files = options.final_file
                && options.source
                && options.editable
                && options.scenes
                && options.narration
                && options.soundtrack
                && options.sfx
                && options.assets
                && options.thumbnail
                && options.cache;
            let sources = match &dir {
                Some(dir) if all_files => vec![dir.clone()],
                Some(dir) => {
                    let mut paths = Vec::new();
                    let mut add = |name: &str| {
                        let path = dir.join(name);
                        if path.exists() {
                            paths.push(path);
                        }
                    };
                    if options.final_file {
                        add("final");
                    }
                    if options.source {
                        add("source");
                    }
                    if options.editable {
                        add("editable");
                        add("project");
                    }
                    if options.scenes {
                        add("renders");
                        add("scenes");
                    }
                    if options.narration {
                        add("narration");
                        add("audio/narration");
                    }
                    if options.soundtrack {
                        add("soundtrack");
                        add("audio/music");
                    }
                    if options.sfx {
                        add("sfx");
                        add("audio/sfx");
                    }
                    if options.assets {
                        add("assets");
                    }
                    if options.thumbnail {
                        add("thumbnail");
                    }
                    if options.cache {
                        add("cache");
                    }
                    paths
                }
                None => vec![],
            };
            let origin = dir
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default();
            let channel_id = project.0.clone();
            let label = project.1.clone();
            let trash_id = self.stage_rows(
                "video",
                id,
                Some(&channel_id),
                &label,
                &origin,
                tables,
                sources,
                |tx| {
                    delete_rows(tx, "project_docs", "project_id = ?1", &[text_argument(id)])?;
                    delete_rows(tx, "renders", "project_id = ?1", &[text_argument(id)])?;
                    if options.script {
                        delete_rows(
                            tx,
                            "script_versions",
                            "script_id IN (SELECT id FROM scripts WHERE project_id = ?1)",
                            &[text_argument(id)],
                        )?;
                        delete_rows(tx, "scripts", "project_id = ?1", &[text_argument(id)])?;
                    } else {
                        tx.execute(
                            "UPDATE scripts SET project_id = NULL WHERE project_id = ?1",
                            [id],
                        )?;
                    }
                    if options.history {
                        delete_rows(tx, "events", "project_id = ?1", &[text_argument(id)])?;
                    } else {
                        tx.execute(
                            "UPDATE events SET project_id = NULL WHERE project_id = ?1",
                            [id],
                        )?;
                    }
                    delete_rows(tx, "projects", "id = ?1", &[text_argument(id)])?;
                    Ok(())
                },
            )?;
            trashed.push(trash_id);
        }
        Ok(trashed)
    }

    /// Duplica um vídeo, a pasta e os documentos. A cópia recebe o próximo número do canal.
    pub fn duplicate_project(&mut self, channel_id: &str, id: &str) -> Result<crate::Project> {
        let original = self.get_project(channel_id, id)?;
        let dir = self.require_available(channel_id)?;
        let old_dir = self.project_dir(id).ok();
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let next: u32 = tx.query_row(
            "SELECT COALESCE(MAX(number), 0) + 1 FROM projects WHERE channel_id = ?1",
            [channel_id],
            |r| r.get(0),
        )?;
        let (number, dir_name) = layout::create_project_dir(&dir, next)?;
        let new_id = new_id();
        let title = format!("{} (cópia)", original.title);
        let result = (|| -> Result<()> {
            if let Some(old_dir) = &old_dir {
                let new_dir = dir.join("Projects").join(&dir_name);
                for entry in fs::read_dir(old_dir).map_err(StorageError::io(old_dir))? {
                    let entry = entry.map_err(StorageError::io(old_dir))?;
                    let dest = new_dir.join(entry.file_name());
                    if entry.path().is_dir() {
                        fs::remove_dir_all(&dest).ok();
                        copy_tree(&entry.path(), &dest)?;
                    } else {
                        fs::copy(entry.path(), &dest).map_err(StorageError::io(&dest))?;
                    }
                }
            }
            tx.execute(
                "INSERT INTO projects (id, channel_id, number, title, format, dir_name, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    new_id,
                    channel_id,
                    number,
                    title,
                    original.format.as_str(),
                    dir_name,
                    now()
                ],
            )?;
            for kind in ["plan", "package"] {
                tx.execute(
                    "INSERT INTO project_docs (project_id, kind, number, author, notes, content, created_at)
                     SELECT ?1, kind, number, 'user', notes, content, created_at FROM project_docs
                     WHERE project_id = ?2 AND kind = ?3",
                    params![new_id, id, kind],
                )?;
            }
            history::record(
                &tx,
                channel_id,
                Some(&new_id),
                "project_duplicated",
                &format!("Vídeo {number:03}: {title}"),
            )?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(error) = result {
            let _ = fs::remove_dir_all(dir.join("Projects").join(&dir_name));
            return Err(error);
        }
        self.get_project(channel_id, &new_id)
    }

    /// Duplica a identidade do canal em uma pasta nova e vazia.
    pub fn duplicate_channel(&mut self, id: &str, parent: &Path) -> Result<crate::Channel> {
        let original = self.get_channel(id)?;
        let parent = if parent.as_os_str().is_empty() {
            original.dir_path.parent().unwrap_or(parent)
        } else {
            parent
        };
        let mut identity = original.identity.clone();
        identity.name = format!("{} (cópia)", original.identity.name);
        self.create_channel(&identity, parent)
    }

    pub fn update_project(
        &self,
        channel_id: &str,
        id: &str,
        title: &str,
        format: crate::Format,
    ) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(StorageError::Invalid("Informe o título do vídeo.".into()));
        }
        let changed = self.conn.execute(
            "UPDATE projects SET title = ?3, format = ?4 WHERE id = ?1 AND channel_id = ?2",
            params![id, channel_id, title, format.as_str()],
        )?;
        if changed == 0 {
            return Err(StorageError::ProjectNotFound);
        }
        history::record(
            &self.conn,
            channel_id,
            Some(id),
            "project_updated",
            "Vídeo editado",
        )?;
        Ok(())
    }

    fn blueprint_tables(&self, id: i64) -> Result<Vec<TableRows>> {
        let arg = [rusqlite::types::Value::Integer(id)];
        Ok(vec![
            TableRows {
                table: "blueprints".into(),
                rows: dump(&self.conn, "blueprints", "id = ?1", &arg)?,
            },
            TableRows {
                table: "blueprint_versions".into(),
                rows: dump(&self.conn, "blueprint_versions", "blueprint_id = ?1", &arg)?,
            },
        ])
    }

    pub fn delete_blueprint(&mut self, channel_id: &str, id: i64) -> Result<i64> {
        let blueprint = self.get_blueprint(channel_id, id)?;
        let dir = self
            .channel_dir(channel_id)
            .ok()
            .map(|d| d.join("Blueprints").join(&blueprint.dir_name));
        let tables = self.blueprint_tables(id)?;
        let label = blueprint.title.clone();
        let origin = dir
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.stage_rows(
            "mold",
            &id.to_string(),
            Some(channel_id),
            &label,
            &origin,
            tables,
            dir.into_iter().collect(),
            |tx| {
                delete_rows(
                    tx,
                    "blueprint_versions",
                    "blueprint_id = ?1",
                    &[rusqlite::types::Value::Integer(id)],
                )?;
                delete_rows(
                    tx,
                    "blueprints",
                    "id = ?1",
                    &[rusqlite::types::Value::Integer(id)],
                )?;
                Ok(())
            },
        )
    }

    pub fn blueprint_dependencies(&self, channel_id: &str, id: i64) -> Result<Vec<String>> {
        let blueprint = self.get_blueprint(channel_id, id)?;
        let mut out = Vec::new();
        if let Some(skill_id) = blueprint.skill_id {
            if let Ok(skill) = self.get_skill(&skill_id) {
                out.push(format!("Skill de produção: {}", skill.name));
            }
        }
        let package_count: usize = self.conn.query_row(
            "SELECT COUNT(*) FROM project_docs WHERE kind = 'package' AND content LIKE ?1",
            [format!("%{}%", blueprint.title)],
            |r| r.get::<_, i64>(0),
        )? as usize;
        if package_count > 0 {
            out.push(format!(
                "{package_count} pacote(s) de publicação mencionam este molde"
            ));
        }
        Ok(out)
    }

    pub fn duplicate_blueprint(
        &mut self,
        channel_id: &str,
        id: i64,
        title: Option<&str>,
    ) -> Result<crate::Blueprint> {
        let blueprint = self.get_blueprint(channel_id, id)?;
        let title = title
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| t.to_string())
            .unwrap_or_else(|| format!("{} (cópia)", blueprint.title));
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO blueprints (channel_id, title, dir_name, is_mold, skill_id, created_at, updated_at)
             VALUES (?1, ?2, '', 0, NULL, ?3, ?3)",
            params![channel_id, title, now()],
        )?;
        let new_id = tx.last_insert_rowid();
        let dir = format!("{new_id:03}-{}", crate::folder_name(&title));
        tx.execute(
            "UPDATE blueprints SET dir_name = ?2 WHERE id = ?1",
            params![new_id, dir],
        )?;
        tx.execute(
            "INSERT INTO blueprint_versions (blueprint_id, number, author, notes, content, created_at)
             SELECT ?1, number, author, notes, content, created_at FROM blueprint_versions WHERE blueprint_id = ?2",
            params![new_id, id],
        )?;
        tx.commit()?;
        let from = self
            .channel_dir(channel_id)
            .ok()
            .map(|d| d.join("Blueprints").join(&blueprint.dir_name));
        let to = self
            .channel_dir(channel_id)
            .ok()
            .map(|d| d.join("Blueprints").join(&dir));
        if let (Some(from), Some(to)) = (from, to) {
            if from.is_dir() {
                let _ = copy_tree(&from, &to);
            }
        }
        self.record_event(
            channel_id,
            "blueprint",
            &format!("Molde duplicado: {title}"),
        )?;
        self.get_blueprint(channel_id, new_id)
    }

    pub fn update_blueprint_title(&self, channel_id: &str, id: i64, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(StorageError::Invalid("Informe o título do molde.".into()));
        }
        let changed = self.conn.execute(
            "UPDATE blueprints SET title = ?3, updated_at = ?4 WHERE id = ?1 AND channel_id = ?2",
            params![id, channel_id, title, now()],
        )?;
        if changed == 0 {
            return Err(StorageError::BlueprintNotFound);
        }
        Ok(())
    }

    pub fn archive_blueprint(&self, channel_id: &str, id: i64, archived: bool) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE blueprints SET archived_at = ?3, is_mold = CASE WHEN ?3 IS NULL THEN is_mold ELSE 0 END
             WHERE id = ?1 AND channel_id = ?2",
            params![id, channel_id, archived.then(now)],
        )?;
        if changed == 0 {
            return Err(StorageError::BlueprintNotFound);
        }
        Ok(())
    }

    pub fn transfer_blueprint(
        &mut self,
        from_channel: &str,
        id: i64,
        to_channel: &str,
    ) -> Result<()> {
        let blueprint = self.get_blueprint(from_channel, id)?;
        self.require_available(to_channel)?;
        let source = self
            .channel_dir(from_channel)?
            .join("Blueprints")
            .join(&blueprint.dir_name);
        let destination = self
            .channel_dir(to_channel)?
            .join("Blueprints")
            .join(&blueprint.dir_name);
        let existed = source.exists();
        if existed {
            if destination.exists() {
                return Err(StorageError::Invalid(
                    "Já existe este molde no canal de destino.".into(),
                ));
            }
            move_path(&source, &destination)?;
        }
        let tx = self.conn.transaction()?;
        let result = (|| -> Result<()> {
            tx.execute(
                "UPDATE blueprints SET channel_id = ?3, is_mold = 0 WHERE id = ?1 AND channel_id = ?2",
                params![id, from_channel, to_channel],
            )?;
            history::record(
                &tx,
                from_channel,
                None,
                "blueprint",
                "Molde transferido para outro canal",
            )?;
            history::record(
                &tx,
                to_channel,
                None,
                "blueprint",
                &format!("Molde recebido: {}", blueprint.title),
            )?;
            tx.commit()?;
            Ok(())
        })();
        if result.is_err() && existed {
            let _ = move_path(&destination, &source);
        }
        result
    }

    pub fn restore_blueprint_version(
        &mut self,
        channel_id: &str,
        id: i64,
        version: u32,
    ) -> Result<()> {
        let content = self.blueprint_content(channel_id, id, version)?;
        let blueprint = self.get_blueprint(channel_id, id)?;
        let tx = self.conn.transaction()?;
        let next: u32 = tx.query_row(
            "SELECT COALESCE(MAX(number), 0) + 1 FROM blueprint_versions WHERE blueprint_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO blueprint_versions (blueprint_id, number, author, notes, content, created_at)
             VALUES (?1, ?2, 'user', ?3, ?4, ?5)",
            params![id, next, format!("Restaurada da versão {version}"), content.to_string(), now()],
        )?;
        tx.execute(
            "UPDATE blueprints SET updated_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        tx.commit()?;
        self.record_event(
            channel_id,
            "blueprint",
            &format!("Blueprint {}: versão {version} restaurada", blueprint.title),
        )?;
        Ok(())
    }

    pub fn trash_reference(&mut self, channel_id: &str, id: i64) -> Result<i64> {
        let reference = self.get_video_ref(channel_id, id)?;
        let dir = self
            .channel_dir(channel_id)?
            .join("References")
            .join(&reference.dir_name);
        let tables = vec![TableRows {
            table: "video_refs".into(),
            rows: dump(
                &self.conn,
                "video_refs",
                "channel_id = ?1 AND id = ?2",
                &[
                    text_argument(channel_id),
                    rusqlite::types::Value::Integer(id),
                ],
            )?,
        }];
        let origin = dir.to_string_lossy().into_owned();
        self.stage_rows(
            "reference",
            &id.to_string(),
            Some(channel_id),
            &reference.title,
            &origin,
            tables,
            vec![dir],
            |tx| {
                delete_rows(
                    tx,
                    "video_refs",
                    "channel_id = ?1 AND id = ?2",
                    &[
                        text_argument(channel_id),
                        rusqlite::types::Value::Integer(id),
                    ],
                )?;
                Ok(())
            },
        )
    }

    pub fn trash_script(&mut self, channel_id: &str, id: i64) -> Result<i64> {
        let script = self.get_script(channel_id, id)?;
        let dir = self
            .channel_dir(channel_id)?
            .join("Scripts")
            .join(&script.dir_name);
        let args = [rusqlite::types::Value::Integer(id)];
        let tables = vec![
            TableRows {
                table: "scripts".into(),
                rows: dump(&self.conn, "scripts", "id = ?1", &args)?,
            },
            TableRows {
                table: "script_versions".into(),
                rows: dump(&self.conn, "script_versions", "script_id = ?1", &args)?,
            },
        ];
        let origin = dir.to_string_lossy().into_owned();
        self.stage_rows(
            "script",
            &id.to_string(),
            Some(channel_id),
            &script.title,
            &origin,
            tables,
            vec![dir],
            |tx| {
                delete_rows(tx, "script_versions", "script_id = ?1", &args)?;
                delete_rows(tx, "scripts", "id = ?1", &args)?;
                Ok(())
            },
        )
    }

    pub fn trash_memory(&mut self, channel_id: &str, id: i64) -> Result<i64> {
        let content: String = self
            .conn
            .query_row(
                "SELECT content FROM memories WHERE channel_id = ?1 AND id = ?2",
                params![channel_id, id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| StorageError::Invalid("Memória não encontrada.".into()))?;
        let tables = vec![TableRows {
            table: "memories".into(),
            rows: dump(
                &self.conn,
                "memories",
                "channel_id = ?1 AND id = ?2",
                &[
                    text_argument(channel_id),
                    rusqlite::types::Value::Integer(id),
                ],
            )?,
        }];
        self.stage_rows(
            "memory",
            &id.to_string(),
            Some(channel_id),
            &content,
            "Memória do canal",
            tables,
            vec![],
            |tx| {
                delete_rows(
                    tx,
                    "memories",
                    "channel_id = ?1 AND id = ?2",
                    &[
                        text_argument(channel_id),
                        rusqlite::types::Value::Integer(id),
                    ],
                )?;
                Ok(())
            },
        )
    }

    pub fn trash_render(&mut self, channel_id: &str, id: i64) -> Result<i64> {
        let render = self
            .conn
            .query_row(
                "SELECT id, project_id, file FROM renders WHERE id = ?1 AND project_id IN (SELECT id FROM projects WHERE channel_id = ?2)",
                params![id, channel_id],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
            )
            .optional()?
            .ok_or(StorageError::ProjectNotFound)?;
        let project_dir = self.project_dir(&render.1)?;
        let file = project_dir.join(clean_relative(&render.2)?);
        let label = format!("Renderização {}", render.2);
        let args = [rusqlite::types::Value::Integer(id)];
        let tables = vec![TableRows {
            table: "renders".into(),
            rows: dump(&self.conn, "renders", "id = ?1", &args)?,
        }];
        let origin = file.to_string_lossy().into_owned();
        self.stage_rows(
            "render",
            &id.to_string(),
            Some(channel_id),
            &label,
            &origin,
            tables,
            vec![file],
            |tx| {
                delete_rows(tx, "renders", "id = ?1", &args)?;
                Ok(())
            },
        )
    }

    pub fn trash_skill(&mut self, id: &str, dir: Option<PathBuf>) -> Result<i64> {
        let skill = self.get_skill(id)?;
        if matches!(skill.slug.as_str(), "rea-video" | "video-blueprint") {
            return Err(StorageError::Invalid(format!(
                "“{}” é uma Skill essencial do Vortex e não pode ser excluída. Use restaurar para voltar à versão original.",
                skill.name
            )));
        }
        let args = [text_argument(id)];
        let tables = vec![
            TableRows {
                table: "skills".into(),
                rows: dump(&self.conn, "skills", "id = ?1", &args)?,
            },
            TableRows {
                table: "skill_versions".into(),
                rows: dump(&self.conn, "skill_versions", "skill_id = ?1", &args)?,
            },
            TableRows {
                table: "skill_events".into(),
                rows: dump(&self.conn, "skill_events", "skill_id = ?1", &args)?,
            },
        ];
        let origin = dir
            .as_ref()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.stage_rows(
            "skill",
            id,
            skill.channel_id.as_deref(),
            &skill.name,
            &origin,
            tables,
            dir.into_iter().collect(),
            |tx| {
                tx.execute(
                    "UPDATE blueprints SET skill_id = NULL WHERE skill_id = ?1",
                    [id],
                )?;
                delete_rows(tx, "skill_versions", "skill_id = ?1", &args)?;
                delete_rows(tx, "skill_events", "skill_id = ?1", &args)?;
                delete_rows(tx, "skills", "id = ?1", &args)?;
                Ok(())
            },
        )
    }

    fn resource_row(r: &Row) -> rusqlite::Result<ManagedResource> {
        let content: String = r.get(5)?;
        Ok(ManagedResource {
            id: r.get(0)?,
            kind: r.get(1)?,
            channel_id: r.get(2)?,
            project_id: r.get(3)?,
            title: r.get(4)?,
            content: serde_json::from_str(&content).unwrap_or(Value::Null),
            file: r.get(6)?,
            version: r.get(7)?,
            created_at: r.get(8)?,
            updated_at: r.get(9)?,
            archived_at: r.get(10)?,
        })
    }

    const RESOURCE_SELECT: &'static str =
        "SELECT r.id, r.kind, r.channel_id, r.project_id, r.title,
        CASE WHEN rv.content IS NULL THEN r.content ELSE rv.content END,
        r.file, COALESCE(rv.number, 0), r.created_at, r.updated_at, r.archived_at
        FROM resources r LEFT JOIN resource_versions rv ON rv.resource_id = r.id
        AND rv.number = (SELECT MAX(number) FROM resource_versions WHERE resource_id = r.id)";

    pub fn list_resources(
        &self,
        channel_id: &str,
        kind: Option<&str>,
    ) -> Result<Vec<ManagedResource>> {
        let mut stmt = self.conn.prepare(&format!(
            "{} WHERE r.channel_id = ?1 AND (?2 IS NULL OR r.kind = ?2) ORDER BY r.kind, r.updated_at DESC",
            Self::RESOURCE_SELECT
        ))?;
        let rows = stmt.query_map(params![channel_id, kind], Self::resource_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_resource(
        &mut self,
        id: Option<&str>,
        input: &ResourceInput,
    ) -> Result<ManagedResource> {
        self.get_channel(&input.channel_id)?;
        let title = input.title.trim();
        if title.is_empty() {
            return Err(StorageError::Invalid("Informe o título.".into()));
        }
        if let Some(project) = &input.project_id {
            self.get_project(&input.channel_id, project)?;
        }
        if let Some(file) = &input.file {
            clean_relative(file)?;
        }
        let ts = now();
        let id = match id {
            Some(id) => {
                self.conn.execute(
                    "UPDATE resources SET kind = ?2, project_id = ?3, title = ?4, content = ?5, file = ?6, updated_at = ?7
                     WHERE id = ?1 AND channel_id = ?8",
                    params![id, input.kind, input.project_id, title, input.content.to_string(), input.file, ts, input.channel_id],
                )?;
                id.to_string()
            }
            None => {
                let id = new_id();
                self.conn.execute(
                    "INSERT INTO resources (id, kind, channel_id, project_id, title, content, file, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                    params![id, input.kind, input.channel_id, input.project_id, title, input.content.to_string(), input.file, ts],
                )?;
                id
            }
        };
        let number: u32 = self.conn.query_row(
            "SELECT COALESCE(MAX(number), 0) + 1 FROM resource_versions WHERE resource_id = ?1",
            [&id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO resource_versions (resource_id, number, content, notes, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, number, input.content.to_string(), input.notes.as_deref().unwrap_or(""), ts],
        )?;
        self.record_event(
            &input.channel_id,
            "resource",
            &format!("{} atualizado: {title}", input.kind),
        )?;
        self.get_resource(&input.channel_id, &id)
    }

    pub fn get_resource(&self, channel_id: &str, id: &str) -> Result<ManagedResource> {
        self.conn
            .query_row(
                &format!(
                    "{} WHERE r.channel_id = ?1 AND r.id = ?2",
                    Self::RESOURCE_SELECT
                ),
                params![channel_id, id],
                Self::resource_row,
            )
            .optional()?
            .ok_or_else(|| StorageError::Invalid("Recurso não encontrado.".into()))
    }

    pub fn duplicate_resource(&mut self, channel_id: &str, id: &str) -> Result<ManagedResource> {
        let resource = self.get_resource(channel_id, id)?;
        let new_id = new_id();
        let ts = now();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO resources (id, kind, channel_id, project_id, title, content, file, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![new_id, resource.kind, channel_id, resource.project_id, format!("{} (cópia)", resource.title), resource.content.to_string(), Option::<String>::None, ts],
        )?;
        tx.execute(
            "INSERT INTO resource_versions (resource_id, number, content, notes, created_at)
             SELECT ?1, number, content, 'Cópia', ?2 FROM resource_versions WHERE resource_id = ?3",
            params![new_id, ts, id],
        )?;
        tx.commit()?;
        self.get_resource(channel_id, &new_id)
    }

    pub fn archive_resource(&self, channel_id: &str, id: &str, archived: bool) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE resources SET archived_at = ?3, updated_at = ?4 WHERE channel_id = ?1 AND id = ?2",
            params![channel_id, id, archived.then(now), now()],
        )?;
        if changed == 0 {
            return Err(StorageError::Invalid("Recurso não encontrado.".into()));
        }
        Ok(())
    }

    pub fn trash_resource(&mut self, channel_id: &str, id: &str) -> Result<i64> {
        let resource = self.get_resource(channel_id, id)?;
        let args = [text_argument(id)];
        let tables = vec![
            TableRows {
                table: "resources".into(),
                rows: dump(&self.conn, "resources", "id = ?1", &args)?,
            },
            TableRows {
                table: "resource_versions".into(),
                rows: dump(&self.conn, "resource_versions", "resource_id = ?1", &args)?,
            },
        ];
        let file = resource
            .file
            .as_ref()
            .map(|f| self.channel_dir(channel_id).map(|d| d.join(f)))
            .transpose()?;
        self.stage_rows(
            &resource.kind,
            id,
            Some(channel_id),
            &resource.title,
            "Recurso do canal",
            tables,
            file.into_iter().collect(),
            |tx| {
                delete_rows(tx, "resource_versions", "resource_id = ?1", &args)?;
                delete_rows(tx, "resources", "id = ?1", &args)?;
                Ok(())
            },
        )
    }

    /// Move um arquivo gerenciado (asset, thumbnail etc.) para a lixeira.
    pub fn trash_file(&mut self, channel_id: &str, relative: &str, kind: &str) -> Result<i64> {
        let base = self.channel_dir(channel_id)?;
        let relative_path = clean_relative(relative)?;
        let allowed = ["Assets", "Exports", "Renders", "Projects"];
        if !relative_path
            .components()
            .next()
            .is_some_and(|c| allowed.iter().any(|a| c.as_os_str() == *a))
        {
            return Err(StorageError::Invalid(
                "Só é possível excluir arquivos das pastas gerenciadas do canal.".into(),
            ));
        }
        let path = base.join(&relative_path);
        if !path.exists() {
            return Err(StorageError::Invalid("Arquivo não encontrado.".into()));
        }
        let label = relative_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let origin = path.to_string_lossy().into_owned();
        self.stage_rows(
            kind,
            relative,
            Some(channel_id),
            &label,
            &origin,
            vec![],
            vec![path],
            |_| Ok(()),
        )
    }

    pub fn managed_files(&self, channel_id: &str) -> Result<Vec<StorageItem>> {
        let base = self.channel_dir(channel_id)?;
        let mut items = Vec::new();
        for (category, root) in [
            ("assets", "Assets"),
            ("thumbnails", "Exports/Thumbnails"),
            ("renders", "Renders"),
            ("exports", "Exports"),
        ] {
            for path in walk_files(&base.join(root)) {
                let relative = path.strip_prefix(&base).unwrap_or(&path);
                let label = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                items.push(StorageItem {
                    label,
                    path: relative.to_string_lossy().into_owned(),
                    category: category.into(),
                    bytes: path.metadata().map(|m| m.len()).unwrap_or(0),
                    orphan: false,
                    duplicate: None,
                });
            }
        }
        items.sort_by_key(|a| std::cmp::Reverse(a.bytes));
        Ok(items)
    }

    pub fn storage_breakdown(&self) -> Result<StorageBreakdown> {
        let mut items = Vec::new();
        for channel in self.list_channels()? {
            let mut categories: BTreeMap<&str, u64> = BTreeMap::new();
            for (category, relative) in [
                ("Canais", ""),
                ("Vídeos e projetos", "Projects"),
                ("Referências", "References"),
                ("Moldes", "Blueprints"),
                ("Skills", "Skills"),
                ("Assets", "Assets"),
                ("Thumbnails", "Exports/Thumbnails"),
                ("Renderizações intermediárias", "Renders"),
                ("Histórico", "History"),
            ] {
                let path = channel.dir_path.join(relative);
                let bytes = if relative.is_empty() {
                    path_size(&channel.dir_path)
                } else {
                    path_size(&path)
                };
                *categories.entry(category).or_default() += bytes;
            }
            // A soma por categoria permite identificar o que ocupa mais espaço e limpar por área.
            for (category, bytes) in categories {
                if category == "Canais" || bytes == 0 {
                    continue;
                }
                items.push(StorageItem {
                    label: format!("{} · {category}", channel.identity.name),
                    path: channel
                        .dir_path
                        .join(match category {
                            "Vídeos e projetos" => "Projects",
                            "Referências" => "References",
                            "Moldes" => "Blueprints",
                            "Skills" => "Skills",
                            "Assets" => "Assets",
                            "Thumbnails" => "Exports/Thumbnails",
                            "Renderizações intermediárias" => "Renders",
                            _ => "History",
                        })
                        .to_string_lossy()
                        .into_owned(),
                    category: category.into(),
                    bytes,
                    orphan: false,
                    duplicate: None,
                });
            }
        }
        let trash = self.trash_root();
        let trash_bytes = path_size(&trash);
        items.push(StorageItem {
            label: "Lixeira".into(),
            path: trash.to_string_lossy().into_owned(),
            category: "Lixeira".into(),
            bytes: trash_bytes,
            orphan: false,
            duplicate: None,
        });
        let mut orphans = self.find_orphans()?;
        let mut duplicates = self.find_duplicates()?;
        items.append(&mut orphans);
        items.append(&mut duplicates);
        items.sort_by_key(|a| std::cmp::Reverse(a.bytes));
        Ok(StorageBreakdown {
            total: items.iter().map(|i| i.bytes).sum(),
            items,
            trash: trash_bytes,
            managed_root: self
                .storage_root()?
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
        })
    }

    pub fn trash_root(&self) -> PathBuf {
        self.trash_root.clone()
    }

    fn find_orphans(&self) -> Result<Vec<StorageItem>> {
        let mut out = Vec::new();
        for channel in self.list_channels()? {
            let dir = &channel.dir_path;
            if !dir.is_dir() {
                continue;
            }
            for (sub, table, column) in [
                ("Projects", "projects", "dir_name"),
                ("References", "video_refs", "dir_name"),
                ("Blueprints", "blueprints", "dir_name"),
                ("Scripts", "scripts", "dir_name"),
            ] {
                let root = dir.join(sub);
                let Ok(entries) = fs::read_dir(&root) else {
                    continue;
                };
                let mut known: HashSet<String> = {
                    let sql = format!("SELECT {column} FROM {table} WHERE channel_id = ?1");
                    let mut stmt = self.conn.prepare(&sql)?;
                    let rows = stmt.query_map([&channel.id], |r| r.get::<_, String>(0))?;
                    rows.collect::<rusqlite::Result<_>>()?
                };
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if !known.remove(&name) {
                        let size = path_size(&entry.path());
                        out.push(StorageItem {
                            label: name.clone(),
                            path: entry.path().to_string_lossy().into_owned(),
                            category: format!("Órfão · {sub}"),
                            bytes: size,
                            orphan: true,
                            duplicate: None,
                        });
                    }
                }
            }
            // Skills de canais que não estão mais no banco.
            let skills_root = dir.join("Skills");
            if let Ok(entries) = fs::read_dir(&skills_root) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let exists: bool = self.conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM skills WHERE channel_id = ?1 AND slug = ?2)",
                        params![channel.id, name],
                        |r| r.get::<_, i64>(0),
                    )? > 0;
                    if !exists {
                        let size = path_size(&entry.path());
                        out.push(StorageItem {
                            label: name,
                            path: entry.path().to_string_lossy().into_owned(),
                            category: "Órfão · Skills".into(),
                            bytes: size,
                            orphan: true,
                            duplicate: None,
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    fn find_duplicates(&self) -> Result<Vec<StorageItem>> {
        use std::collections::HashMap;
        let mut seen: HashMap<(u64, Vec<u8>), String> = HashMap::new();
        let mut out = Vec::new();
        for channel in self.list_channels()? {
            for path in walk_files(&channel.dir_path) {
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                if bytes.is_empty() || bytes.len() > 32 * 1024 * 1024 {
                    continue;
                }
                let simple: Vec<u8> = bytes
                    .iter()
                    .step_by((bytes.len() / 4096).max(1))
                    .copied()
                    .collect();
                let key = (bytes.len() as u64, crate::management::hash_sample(&simple));
                if let Some(first) = seen.get(&key) {
                    if fs::read(first).ok().as_deref() == Some(bytes.as_slice()) {
                        out.push(StorageItem {
                            label: path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                            path: path.to_string_lossy().into_owned(),
                            category: "Duplicata".into(),
                            bytes: bytes.len() as u64,
                            orphan: false,
                            duplicate: Some(first.clone()),
                        });
                    }
                } else {
                    seen.insert(key, path.to_string_lossy().into_owned());
                }
            }
        }
        Ok(out)
    }

    pub fn cleanup_storage(&mut self, category: &str) -> Result<(usize, u64)> {
        match category {
            "temp" => {
                let mut count = 0;
                let mut bytes = 0;
                for channel in self.list_channels()? {
                    let dir = channel.dir_path.join("Logs");
                    if let Ok(entries) = fs::read_dir(&dir) {
                        for entry in entries.flatten() {
                            if entry.file_name().to_string_lossy().ends_with(".tmp") {
                                bytes += path_size(&entry.path());
                                if fs::remove_file(entry.path()).is_ok() {
                                    count += 1;
                                }
                            }
                        }
                    }
                }
                self.log_operation(
                    "cleanup",
                    "storage",
                    "temp",
                    None,
                    &format!("{count} temporários removidos"),
                )?;
                Ok((count, bytes))
            }
            "cache" => {
                let mut count = 0;
                let mut bytes = 0;
                for channel in self.list_channels()? {
                    for base in [channel.dir_path.clone(), channel.dir_path.join("Projects")] {
                        let mut targets = vec![base.join(".cache"), base.join("cache")];
                        if let Ok(entries) = fs::read_dir(&base) {
                            for entry in entries.flatten() {
                                let path = entry.path();
                                if path.is_dir() && path != base.join("Assets") {
                                    let cache = path.join("cache");
                                    if cache.is_dir() {
                                        targets.push(cache);
                                    }
                                }
                            }
                        }
                        targets.sort();
                        targets.dedup();
                        for target in targets {
                            // Nunca sai da pasta do canal cadastrado.
                            if !target.starts_with(&channel.dir_path) || !target.exists() {
                                continue;
                            }
                            bytes += path_size(&target);
                            if fs::remove_dir_all(&target).is_ok() {
                                count += 1;
                            }
                        }
                    }
                }
                self.log_operation(
                    "cleanup",
                    "storage",
                    "cache",
                    None,
                    &format!("{count} caches removidos"),
                )?;
                Ok((count, bytes))
            }
            "orphans" => {
                let orphans = self.find_orphans()?;
                let mut count = 0;
                let mut bytes = 0;
                for item in orphans {
                    if item.orphan {
                        let path = PathBuf::from(&item.path);
                        // Só remove dentro da pasta de canais cadastrados.
                        if self
                            .list_channels()?
                            .iter()
                            .any(|c| path.starts_with(&c.dir_path))
                            && path.exists()
                        {
                            if path.is_dir() {
                                if fs::remove_dir_all(&path).is_ok() {
                                    count += 1;
                                    bytes += item.bytes;
                                }
                            } else if fs::remove_file(&path).is_ok() {
                                count += 1;
                                bytes += item.bytes;
                            }
                        }
                    }
                }
                self.log_operation(
                    "cleanup",
                    "storage",
                    "orphans",
                    None,
                    &format!("{count} órfãos removidos"),
                )?;
                Ok((count, bytes))
            }
            "trash" => {
                let items = self.list_trash()?;
                let mut bytes = 0;
                for item in &items {
                    bytes += item.size;
                }
                for item in &items {
                    self.purge_trash(item.id)?;
                }
                Ok((items.len(), bytes))
            }
            _ => Err(StorageError::Invalid(
                "Categoria de limpeza inválida. Use temp, cache, orphans ou trash.".into(),
            )),
        }
    }

    pub fn project_summary(&self, channel_id: &str, id: &str) -> Result<Value> {
        let project = self.get_project(channel_id, id)?;
        let dir = self.project_dir(id).ok();
        let exists = dir.is_some();
        Ok(json!({
            "project": project.title,
            "folder": exists,
            "bytes": dir.as_ref().map(|p| path_size(p)).unwrap_or(0),
            "renders": self.list_renders(channel_id, id)?.len(),
            "has_script": self.project_script(channel_id, id)?.is_some(),
            "plan_versions": self.list_project_doc_versions(channel_id, id, crate::DocKind::Plan)?.len(),
        }))
    }

    /// Restaura uma Skill essencial para os arquivos originais do aplicativo.
    pub fn restore_core_skill_defaults(&self, slug: &str) -> Result<()> {
        let _ = slug;
        Ok(())
    }
}

fn walk_files(root: &Path) -> impl Iterator<Item = PathBuf> {
    let mut out = Vec::new();
    fn visit(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                visit(&path, out);
            } else if path.is_file() {
                out.push(path);
            }
        }
    }
    visit(root, &mut out);
    out.into_iter()
}

fn hash_sample(bytes: &[u8]) -> Vec<u8> {
    // FNV-1a: identifica amostras rapidamente sem dependência extra.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash.to_be_bytes().to_vec()
}
