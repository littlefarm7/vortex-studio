use crate::{ClaimStatus, Result, ScriptDoc, Section};
use serde_json::{json, Value};
use std::fmt::Write;
use vortex_native_tools::Workspace;
use vortex_storage::{Script, Source, StorageError, Store};

/// Grava as cópias em `Scripts/` e na pasta do vídeo ligado. Se o arquivo em
/// disco for diferente, a versão anterior vai para `History/versions`.
pub(crate) fn write(
    store: &Store,
    channel_id: &str,
    script: &Script,
    doc: &ScriptDoc,
) -> Result<()> {
    let root = store.require_available(channel_id)?;
    let workspace = Workspace::open(&root)?;
    let sources = used_sources(doc, store.list_sources(channel_id)?);
    let board_value = storyboard(doc, &sources, script);
    let board = serde_json::to_string_pretty(&board_value).map_err(StorageError::from)?;
    let page = crate::boards::html(doc, &board_value);
    let text = markdown(doc, &sources);

    let mut folders = vec![format!("Scripts/{}", script.dir_name)];
    if let Some(project) = &script.project_id {
        let project = store
            .list_projects()?
            .into_iter()
            .find(|p| &p.id == project && p.channel_id == channel_id);
        folders.extend(project.map(|p| format!("Projects/{}", p.dir_name)));
    }
    for folder in folders {
        for (name, content) in [
            ("script.md", &text),
            ("storyboard.json", &board),
            ("storyboard.html", &page),
        ] {
            workspace.sync(&format!("{folder}/{name}"), content)?;
        }
    }
    Ok(())
}

fn used_sources(doc: &ScriptDoc, all: Vec<Source>) -> Vec<Source> {
    let mut used: Vec<Source> = all
        .into_iter()
        .filter(|s| {
            doc.scenes
                .iter()
                .flat_map(|c| &c.claims)
                .any(|c| c.sources.contains(&s.id))
        })
        .collect();
    used.sort_by_key(|s| s.id);
    used
}

/// Formato lido pelo módulo de produção. Mudanças incompatíveis trocam o número em `schema`.
pub fn storyboard(doc: &ScriptDoc, sources: &[Source], script: &Script) -> Value {
    let mut start = 0.0;
    let scenes: Vec<Value> = doc
        .scenes
        .iter()
        .map(|scene| {
            let mut value = json!(scene);
            value["start_seconds"] = json!(start);
            start += scene.duration_seconds;
            value
        })
        .collect();
    json!({
        "schema": "vortex.storyboard/1",
        "script_id": script.id,
        "script_version": script.version,
        "title": doc.title,
        "format": doc.format,
        "target_seconds": doc.target_seconds,
        "total_seconds": start,
        "summary": doc.summary,
        "scenes": scenes,
        "sources": sources,
        "storyboard": {
            "version": 1,
            "panel_count": doc.scenes.len(),
            "panels": crate::boards::panels(doc, script.id, script.version),
        },
    })
}

pub fn markdown(doc: &ScriptDoc, sources: &[Source]) -> String {
    let mut out = format!("# {}\n\n", doc.title);
    let total: f64 = doc.scenes.iter().map(|s| s.duration_seconds).sum();
    let format = json!(doc.format);
    let _ = writeln!(
        out,
        "Proporção {}. Duração: {total:.0} s (pretendida: {} s).\n",
        format.as_str().unwrap_or_default(),
        doc.target_seconds
    );
    if !doc.summary.trim().is_empty() {
        let _ = writeln!(out, "{}\n", doc.summary.trim());
    }
    for scene in &doc.scenes {
        let section = match scene.section {
            Section::Hook => "Gancho",
            Section::Intro => "Introdução",
            Section::Development => "Desenvolvimento",
            Section::Climax => "Clímax",
            Section::Ending => "Encerramento",
        };
        let _ = writeln!(
            out,
            "## Cena {}: {section} ({:.0} s)\n",
            scene.number, scene.duration_seconds
        );
        for (label, text) in [
            ("Narração", scene.narration.trim()),
            ("Texto na tela", scene.on_screen_text.trim()),
            ("Visual", scene.visual.trim()),
            ("Direção", scene.direction.trim()),
            ("Efeitos sonoros", &scene.sound_effects.join(", ")),
            ("Trilha", scene.music.trim()),
            ("Materiais", &scene.assets.join(", ")),
        ] {
            if !text.is_empty() {
                let _ = writeln!(out, "**{label}:** {text}\n");
            }
        }
        for claim in &scene.claims {
            let status = match claim.status {
                ClaimStatus::Confirmed => "Confirmado",
                ClaimStatus::Uncertain => "Incerto",
            };
            let ids: Vec<String> = claim.sources.iter().map(|i| format!("[{i}]")).collect();
            let _ = writeln!(out, "- {status}: {} {}", claim.text.trim(), ids.join(" "));
        }
        if !scene.claims.is_empty() {
            out.push('\n');
        }
    }
    if !sources.is_empty() {
        out.push_str("## Fontes\n\n");
        for s in sources {
            let date = if s.date.is_empty() {
                "sem data"
            } else {
                &s.date
            };
            let _ = writeln!(
                out,
                "- [{}] {}. {}, {date}. {}",
                s.id, s.title, s.publisher, s.url
            );
        }
    }
    out
}
