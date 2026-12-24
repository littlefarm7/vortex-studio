//! Desenha o vídeo em partes, uma por cena, e reaproveita as que não mudaram.
//!
//! Corrigir uma cena é o caso mais comum: assim, só ela é desenhada de novo.

use crate::{
    audio::ffmpeg, engine::Engine, fail, inspect::Finding, plan::PlanDoc, render::FPS, Progress,
    Result,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Partes guardadas por vídeo. As menos usadas saem primeiro.
const KEPT: usize = 80;

/// Grava em `output` o vídeo mudo e devolve os problemas vistos ao desenhar.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn draw(
    engine: &Engine,
    plan: &PlanDoc,
    value: Value,
    channel_dir: &Path,
    cache: &Path,
    lines: u32,
    output: &Path,
    progress: &Progress,
) -> Result<Vec<Finding>> {
    fs::create_dir_all(cache)?;
    let keys = keys(plan, &value, channel_dir, lines, &Engine::version());
    let files: Vec<PathBuf> = keys
        .iter()
        .map(|k| cache.join(format!("{k}.mp4")))
        .collect();
    let mut parts = vec![];
    let mut drawn = vec![];
    let mut from = 0;
    for (i, file) in files.iter().enumerate() {
        let seconds = value["scenes"][i]["duration"].as_f64().unwrap_or(0.0);
        let to = from + ((seconds * f64::from(FPS)).round() as u64).max(1);
        if file.is_file() {
            // Marca como usada agora.
            let _ = fs::File::options()
                .write(true)
                .open(file)
                .and_then(|f| f.set_modified(SystemTime::now()));
        } else {
            let partial = file.with_extension("parcial.mp4");
            parts.push(json!({ "from": from, "to": to, "output": partial }));
            drawn.push((i, partial));
        }
        from = to;
    }
    let mut findings = vec![];
    if !parts.is_empty() {
        let step = match files.len() - parts.len() {
            0 => "Desenhando o vídeo".to_string(),
            same => format!(
                "Desenhando {} de {} cenas; {same} já estavam prontas",
                parts.len(),
                files.len()
            ),
        };
        progress(&step, Some(0));
        let job = json!({
            "action": "video",
            "plan": value,
            "parts": parts,
            "scale": f64::from(lines) / 1080.0,
        });
        findings = engine.call(job, progress, &step).await?;
    }
    for (i, partial) in &drawn {
        fs::rename(partial, &files[*i])?;
    }
    join(&files, output).await?;
    // Uma parte com problema é desenhada de novo, para o aviso reaparecer.
    let general = findings.iter().any(|f| f.scene.is_none());
    for (i, _) in &drawn {
        let number = plan.scenes[*i].number;
        if general || findings.iter().any(|f| f.scene == Some(number)) {
            let _ = fs::remove_file(&files[*i]);
        }
    }
    clean(cache);
    Ok(findings)
}

/// Uma chave por cena. Muda com tudo o que aparece nela, inclusive a cena
/// anterior, que fica por baixo durante a transição.
fn keys(plan: &PlanDoc, value: &Value, dir: &Path, lines: u32, engine: &str) -> Vec<String> {
    let mut common = value.clone();
    common["scenes"] = Value::Null;
    let content: Vec<String> = plan
        .scenes
        .iter()
        .enumerate()
        .map(|(i, scene)| {
            let mut drawn = value["scenes"][i].clone();
            for (n, layer) in scene.layers.iter().enumerate() {
                // O endereço temporário muda a cada vez: vale o arquivo de origem.
                let origin = |src: &str| {
                    let file = fs::metadata(dir.join(src)).ok();
                    let stamp = file.map(|m| (m.len(), m.modified().ok()));
                    format!("{src}|{stamp:?}")
                };
                if let Some(src) = layer.source() {
                    drawn["layers"][n]["src"] = origin(src).into();
                }
                if !layer.images().is_empty() {
                    let images: Vec<String> = layer.images().iter().map(|i| origin(i)).collect();
                    drawn["layers"][n]["images"] = images.into();
                }
            }
            drawn.to_string()
        })
        .collect();
    (0..content.len())
        .map(|i| {
            let mut hasher = Sha256::new();
            hasher.update(format!("{engine}|{lines}|{common}|{}|", i == 0));
            hasher.update(&content[i]);
            if i > 0 && value["scenes"][i]["transition"] != "cut" {
                hasher.update(&content[i - 1]);
            }
            let digest = hasher.finalize();
            digest[..12].iter().map(|b| format!("{b:02x}")).collect()
        })
        .collect()
}

/// Emenda sem recodificar: todas as partes têm o mesmo formato.
async fn join(files: &[PathBuf], output: &Path) -> Result<()> {
    let list = tempfile::NamedTempFile::new()?;
    let lines: String = files
        .iter()
        .map(|f| {
            let path = f.display().to_string().replace('\\', "/");
            format!("file '{}'\n", path.replace('\'', "'\\''"))
        })
        .collect();
    fs::write(list.path(), lines)?;
    let args = ["-f", "concat", "-safe", "0", "-i"]
        .map(String::from)
        .into_iter()
        .chain([list.path().display().to_string()])
        .chain(["-c", "copy"].map(String::from))
        .chain([output.display().to_string()])
        .collect();
    let done = ffmpeg(args).await?;
    if done.exit_code != Some(0) || !output.is_file() {
        // Partes estragadas não podem ser reaproveitadas para sempre.
        for file in files {
            let _ = fs::remove_file(file);
        }
        let reason = done.stderr.lines().last().unwrap_or_default().to_string();
        return fail(
            "render",
            format!("As cenas não foram emendadas. Renderize de novo. {reason}"),
        );
    }
    Ok(())
}

fn clean(cache: &Path) {
    let mut files: Vec<(SystemTime, PathBuf)> = fs::read_dir(cache)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort();
    let extra = files.len().saturating_sub(KEPT);
    for (_, file) in &files[..extra] {
        let _ = fs::remove_file(file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(texts: [&str; 3], transition: &str) -> (PlanDoc, Value) {
        let scenes: Vec<Value> = texts
            .iter()
            .enumerate()
            .map(|(i, t)| json!({"number": i + 1, "duration_seconds": 2, "transition": if i == 2 { transition } else { "cut" }, "layers": [{"type": "text", "text": t}]}))
            .collect();
        let plan = json!({"schema": "vortex.production/1", "title": "t", "format": "16:9", "script_version": 1, "captions": true, "music": null,
            "style": {"background": "#000000", "text": "#ffffff", "accent": "#ff0000"}, "scenes": scenes});
        let value = json!({"width": 1920, "background": "#000000", "scenes": scenes});
        (serde_json::from_value(plan).unwrap(), value)
    }

    #[test]
    fn only_changed_scenes_get_new_keys() {
        let keys = |texts, transition, lines| {
            let (plan, value) = plan(texts, transition);
            super::keys(&plan, &value, Path::new("."), lines, "v1")
        };
        let base = keys(["a", "b", "c"], "cut", 540);
        assert_eq!(base, keys(["a", "b", "c"], "cut", 540));
        let changed = keys(["a", "x", "c"], "cut", 540);
        assert!(base[0] == changed[0] && base[1] != changed[1] && base[2] == changed[2]);
        // Na fusão, a cena 2 aparece por baixo da 3.
        let (a, b) = (
            keys(["a", "b", "c"], "fade", 540),
            keys(["a", "x", "c"], "fade", 540),
        );
        assert!(a[0] == b[0] && a[1] != b[1] && a[2] != b[2]);
        assert!(base
            .iter()
            .zip(keys(["a", "b", "c"], "cut", 1080))
            .all(|(a, b)| *a != b));
    }
}
