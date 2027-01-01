//! Abertura do banco e migrações. Cada item de `MIGRATIONS` roda uma única vez,
//! na ordem, e `PRAGMA user_version` guarda quantas já foram aplicadas.

use crate::{Result, StorageError};
use rusqlite::Connection;
use std::{path::Path, time::Duration};

const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    ) STRICT;

    CREATE TABLE channels (
        id           TEXT PRIMARY KEY,
        name         TEXT NOT NULL,
        -- Nome em minúsculas (Unicode), para impedir duplicatas como 'Ação' e 'AÇÃO'.
        name_key     TEXT NOT NULL UNIQUE,
        description  TEXT NOT NULL,
        niche        TEXT NOT NULL,
        audience     TEXT NOT NULL,
        platforms    TEXT NOT NULL,
        guidelines   TEXT NOT NULL,
        visual_style TEXT NOT NULL,
        language     TEXT NOT NULL,
        dir_path     TEXT NOT NULL UNIQUE,
        created_at   INTEGER NOT NULL,
        updated_at   INTEGER NOT NULL,
        archived_at  INTEGER
    ) STRICT;

    CREATE TABLE projects (
        id         TEXT PRIMARY KEY,
        channel_id TEXT NOT NULL REFERENCES channels(id),
        number     INTEGER NOT NULL,
        title      TEXT NOT NULL,
        format     TEXT NOT NULL CHECK (format IN ('16:9', '9:16')),
        -- Relativo à pasta do canal: mover o canal não invalida os vídeos.
        dir_name   TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        UNIQUE (channel_id, number)
    ) STRICT;

    CREATE TABLE events (
        id         INTEGER PRIMARY KEY,
        channel_id TEXT NOT NULL REFERENCES channels(id),
        project_id TEXT REFERENCES projects(id),
        kind       TEXT NOT NULL,
        message    TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX events_by_channel ON events (channel_id, id DESC);
",
    "
    CREATE TABLE conversations (
        id         TEXT PRIMARY KEY,
        channel_id TEXT NOT NULL REFERENCES channels(id),
        title      TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX conversations_by_channel ON conversations (channel_id, updated_at DESC);

    -- content é o JSON da mensagem neutra definida em core/model-router.
    CREATE TABLE messages (
        id              INTEGER PRIMARY KEY,
        conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
        content         TEXT NOT NULL,
        created_at      INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX messages_by_conversation ON messages (conversation_id, id);

    CREATE TABLE memories (
        id         INTEGER PRIMARY KEY,
        channel_id TEXT NOT NULL REFERENCES channels(id),
        content    TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX memories_by_channel ON memories (channel_id, id);
",
    "
    CREATE TABLE skills (
        id             TEXT PRIMARY KEY,
        -- NULL: Skill global.
        channel_id     TEXT REFERENCES channels(id),
        slug           TEXT NOT NULL,
        -- Nome e descrição da versão em uso, ou da mais recente se não houver.
        name           TEXT NOT NULL,
        description    TEXT NOT NULL,
        active_version INTEGER,
        enabled        INTEGER NOT NULL DEFAULT 1,
        created_at     INTEGER NOT NULL
    ) STRICT;
    CREATE UNIQUE INDEX skills_by_slug ON skills (IFNULL(channel_id, ''), slug);

    CREATE TABLE skill_versions (
        skill_id   TEXT NOT NULL REFERENCES skills(id),
        number     INTEGER NOT NULL,
        author     TEXT NOT NULL CHECK (author IN ('user', 'agent')),
        notes      TEXT NOT NULL,
        status     TEXT NOT NULL CHECK (status IN ('pending', 'valid', 'invalid')),
        hash       TEXT NOT NULL,
        report     TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (skill_id, number)
    ) STRICT;

    CREATE TABLE skill_events (
        id         INTEGER PRIMARY KEY,
        skill_id   TEXT NOT NULL REFERENCES skills(id),
        message    TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
",
    "
    -- Recria a tabela para aceitar Skills que vêm com o aplicativo.
    CREATE TABLE skill_versions_new (
        skill_id   TEXT NOT NULL REFERENCES skills(id),
        number     INTEGER NOT NULL,
        author     TEXT NOT NULL CHECK (author IN ('user', 'agent', 'app')),
        notes      TEXT NOT NULL,
        status     TEXT NOT NULL CHECK (status IN ('pending', 'valid', 'invalid')),
        hash       TEXT NOT NULL,
        report     TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (skill_id, number)
    ) STRICT;
    INSERT INTO skill_versions_new SELECT * FROM skill_versions;
    DROP TABLE skill_versions;
    ALTER TABLE skill_versions_new RENAME TO skill_versions;

    CREATE TABLE sources (
        id          INTEGER PRIMARY KEY,
        channel_id  TEXT NOT NULL REFERENCES channels(id),
        url         TEXT NOT NULL,
        title       TEXT NOT NULL,
        publisher   TEXT NOT NULL,
        date        TEXT NOT NULL,
        -- result: só apareceu em uma busca. page: o aplicativo leu a página.
        kind        TEXT NOT NULL CHECK (kind IN ('result', 'page')),
        content     TEXT NOT NULL,
        accessed_at INTEGER NOT NULL,
        UNIQUE (channel_id, url)
    ) STRICT;

    CREATE TABLE topics (
        id         INTEGER PRIMARY KEY,
        channel_id TEXT NOT NULL REFERENCES channels(id),
        title      TEXT NOT NULL,
        angle      TEXT NOT NULL,
        summary    TEXT NOT NULL,
        status     TEXT NOT NULL CHECK (status IN ('idea', 'approved', 'discarded')),
        priority   INTEGER NOT NULL CHECK (priority BETWEEN 1 AND 3),
        sources    TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX topics_by_channel ON topics (channel_id);

    CREATE TABLE scripts (
        id         INTEGER PRIMARY KEY,
        channel_id TEXT NOT NULL REFERENCES channels(id),
        topic_id   INTEGER REFERENCES topics(id),
        project_id TEXT REFERENCES projects(id),
        title      TEXT NOT NULL,
        dir_name   TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX scripts_by_channel ON scripts (channel_id);

    CREATE TABLE script_versions (
        script_id  INTEGER NOT NULL REFERENCES scripts(id),
        number     INTEGER NOT NULL,
        author     TEXT NOT NULL CHECK (author IN ('user', 'agent')),
        notes      TEXT NOT NULL,
        content    TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (script_id, number)
    ) STRICT;
",
    "
    CREATE TABLE video_refs (
        id            INTEGER PRIMARY KEY,
        channel_id    TEXT NOT NULL REFERENCES channels(id),
        title         TEXT NOT NULL,
        author        TEXT NOT NULL,
        url           TEXT NOT NULL,
        dir_name      TEXT NOT NULL,
        -- Nome do vídeo dentro da pasta. NULL: falta o arquivo.
        file          TEXT,
        measurements  TEXT,
        transcript    TEXT,
        frames_viewed INTEGER NOT NULL DEFAULT 0,
        created_at    INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX video_refs_by_channel ON video_refs (channel_id);

    CREATE TABLE blueprints (
        id         INTEGER PRIMARY KEY,
        channel_id TEXT NOT NULL REFERENCES channels(id),
        title      TEXT NOT NULL,
        dir_name   TEXT NOT NULL,
        is_mold    INTEGER NOT NULL DEFAULT 0,
        skill_id   TEXT REFERENCES skills(id),
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX blueprints_by_channel ON blueprints (channel_id);

    CREATE TABLE blueprint_versions (
        blueprint_id INTEGER NOT NULL REFERENCES blueprints(id),
        number       INTEGER NOT NULL,
        author       TEXT NOT NULL CHECK (author IN ('user', 'agent')),
        notes        TEXT NOT NULL,
        content      TEXT NOT NULL,
        created_at   INTEGER NOT NULL,
        PRIMARY KEY (blueprint_id, number)
    ) STRICT;
",
    "
    -- Documentos com versões de cada vídeo: plano de produção e pacote de publicação.
    CREATE TABLE project_docs (
        project_id TEXT NOT NULL REFERENCES projects(id),
        kind       TEXT NOT NULL CHECK (kind IN ('plan', 'package')),
        number     INTEGER NOT NULL,
        author     TEXT NOT NULL CHECK (author IN ('user', 'agent', 'app')),
        notes      TEXT NOT NULL,
        content    TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, kind, number)
    ) STRICT;

    CREATE TABLE renders (
        id           INTEGER PRIMARY KEY,
        project_id   TEXT NOT NULL REFERENCES projects(id),
        plan_version INTEGER NOT NULL,
        format       TEXT NOT NULL CHECK (format IN ('16:9', '9:16')),
        height       INTEGER NOT NULL,
        -- Relativo à pasta do vídeo.
        file         TEXT NOT NULL,
        seconds      REAL NOT NULL,
        report       TEXT NOT NULL,
        created_at   INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX renders_by_project ON renders (project_id, id DESC);
",
    "
    ALTER TABLE blueprints ADD COLUMN archived_at INTEGER;

    CREATE TABLE trash (
        id         INTEGER PRIMARY KEY,
        kind       TEXT NOT NULL,
        entity_id  TEXT NOT NULL,
        channel_id TEXT,
        label      TEXT NOT NULL,
        origin     TEXT NOT NULL,
        payload    TEXT NOT NULL,
        size       INTEGER NOT NULL DEFAULT 0,
        deleted_at INTEGER NOT NULL,
        expires_at INTEGER
    ) STRICT;
    CREATE INDEX trash_by_date ON trash (deleted_at DESC);

    CREATE TABLE management_log (
        id          INTEGER PRIMARY KEY,
        action      TEXT NOT NULL,
        kind        TEXT NOT NULL,
        entity_id   TEXT NOT NULL,
        channel_id  TEXT,
        detail      TEXT NOT NULL,
        created_at  INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX management_log_by_date ON management_log (id DESC);

    -- Recursos menores (estilos, DNA, storyboards e perfis) têm conteúdo JSON
    -- próprio e pertencem a um canal. Arquivos opcionais ficam em Media.
    CREATE TABLE resources (
        id         TEXT PRIMARY KEY,
        kind       TEXT NOT NULL,
        channel_id TEXT NOT NULL REFERENCES channels(id),
        project_id TEXT REFERENCES projects(id),
        title      TEXT NOT NULL,
        content    TEXT NOT NULL,
        file       TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        archived_at INTEGER
    ) STRICT;
    CREATE INDEX resources_by_channel ON resources (channel_id, kind);
    CREATE TABLE resource_versions (
        resource_id TEXT NOT NULL REFERENCES resources(id),
        number      INTEGER NOT NULL,
        content     TEXT NOT NULL,
        notes       TEXT NOT NULL,
        created_at  INTEGER NOT NULL,
        PRIMARY KEY (resource_id, number)
    ) STRICT;
",
];

pub(crate) fn open(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(StorageError::io(parent))?;
    }
    let mut conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> Result<()> {
    // Immediate: duas instâncias abertas juntas não aplicam a mesma migração.
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let applied: usize = tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
    if applied > MIGRATIONS.len() {
        return Err(StorageError::DatabaseTooNew);
    }
    for sql in &MIGRATIONS[applied..] {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", MIGRATIONS.len() as i64)?;
    tx.commit()?;
    Ok(())
}
