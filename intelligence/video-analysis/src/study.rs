//! O que o modelo com visão viu de uma referência. Fica guardado ao lado do vídeo:
//! olhar de novo demora, custa e dá a mesma resposta.

use crate::{
    fail,
    library::{lock, paths, SharedStore},
    measure::Measurements,
    Result,
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::UNIX_EPOCH};

/// Muda quando as perguntas do estudo mudam.
const VERSION: u32 = 1;
const FILE: &str = "estudo.json";
/// Quadros grandes no estudo.
const DETAILS: usize = 5;

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u32,
    /// Tamanho e data do vídeo: outro arquivo pede outro estudo.
    video: (u64, u64),
    text: String,
    /// O mesmo em poucas linhas, para juntar muitas referências.
    #[serde(default)]
    short: Option<String>,
}

/// Onde olhar em uma referência.
#[derive(Debug, PartialEq)]
pub struct Points {
    /// Começo e duração de cada tira de movimento.
    pub motion: Vec<(f64, f64)>,
    /// Segundos dos quadros grandes.
    pub details: Vec<f64>,
}

fn stamp(video: &Path) -> Result<(u64, u64)> {
    let meta = fs::metadata(video)?;
    let modified = meta.modified()?.duration_since(UNIX_EPOCH);
    Ok((meta.len(), modified.map_or(0, |d| d.as_secs())))
}

fn read(store: &SharedStore, channel_id: &str, id: i64) -> Option<Saved> {
    let (dir, video) = paths(store, channel_id, id).ok()?;
    let saved: Saved = serde_json::from_slice(&fs::read(dir.join(FILE)).ok()?).ok()?;
    (saved.version == VERSION && saved.video == stamp(&video).ok()?).then_some(saved)
}

pub fn saved_study(store: &SharedStore, channel_id: &str, id: i64) -> Option<String> {
    Some(read(store, channel_id, id)?.text)
}

pub fn short_study(store: &SharedStore, channel_id: &str, id: i64) -> Option<String> {
    read(store, channel_id, id)?.short
}

/// Guarda a versão curta ao lado do estudo, se ele existir.
pub fn save_short_study(store: &SharedStore, channel_id: &str, id: i64, short: &str) -> Result<()> {
    if let Some(mut saved) = read(store, channel_id, id) {
        saved.short = Some(short.into());
        write(store, channel_id, id, &saved)?;
    }
    Ok(())
}

fn write(store: &SharedStore, channel_id: &str, id: i64, saved: &Saved) -> Result<()> {
    let (dir, _) = paths(store, channel_id, id)?;
    let json = serde_json::to_vec_pretty(saved).map_err(std::io::Error::from)?;
    Ok(fs::write(dir.join(FILE), json)?)
}

pub fn save_study(store: &SharedStore, channel_id: &str, id: i64, text: &str) -> Result<()> {
    let (_, video) = paths(store, channel_id, id)?;
    let saved = Saved {
        version: VERSION,
        video: stamp(&video)?,
        text: text.into(),
        short: None,
    };
    write(store, channel_id, id, &saved)
}

/// Escolhe os trechos pelas medidas: o gancho, uma troca de cena e o plano mais longo.
pub fn study_points(store: &SharedStore, channel_id: &str, id: i64) -> Result<Points> {
    let reference = lock(store).get_video_ref(channel_id, id)?;
    let found = reference
        .measurements
        .and_then(|m| serde_json::from_value(m).ok());
    match found {
        Some(m) => Ok(points(&m)),
        None => fail("not_analyzed", "Esta referência ainda não foi analisada."),
    }
}

fn points(m: &Measurements) -> Points {
    let mut motion = vec![(0.0, 2.0)];
    if m.shots.len() > 1 {
        // O corte do meio: o começo já está na primeira tira.
        let cut = m.shots[m.shots.len() / 2].start;
        motion.push(((cut - 0.6).max(0.0), 1.6));
    }
    let longest = m
        .shots
        .iter()
        .max_by(|a, b| (a.end - a.start).total_cmp(&(b.end - b.start)));
    if let Some(shot) = longest.filter(|s| s.end - s.start > 1.0) {
        let length = (shot.end - shot.start - 0.2).min(4.0);
        let start = if m.shots.len() == 1 {
            m.duration * 0.5
        } else {
            shot.start + 0.1
        };
        motion.push((start, length));
    }
    let details = if m.shots.len() >= DETAILS {
        (0..DETAILS)
            .map(|i| &m.shots[i * m.shots.len() / DETAILS])
            .map(|s| s.start + (s.end - s.start) * 0.7)
            .collect()
    } else {
        (0..DETAILS)
            .map(|i| m.duration * (i as f64 + 0.5) / DETAILS as f64)
            .collect()
    };
    Points { motion, details }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shot;

    fn measured(cuts: &[f64]) -> Measurements {
        let shots: Vec<Shot> = cuts
            .windows(2)
            .map(|w| Shot {
                start: w[0],
                end: w[1],
                frame: None,
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "duration": cuts[cuts.len() - 1], "width": 1080, "height": 1920, "fps": 30.0, "shots": shots,
            "palette": [], "brightness": 0.0, "contrast": 0.0, "saturation": 0.0, "motion": 0.0,
            "loudness": null, "loudness_range": null, "loudness_curve": [], "silence_share": 0.0
        }))
        .unwrap()
    }

    #[test]
    fn points_cover_hook_cut_and_longest_shot() {
        let p = points(&measured(&[0.0, 2.0, 4.0, 10.0, 12.0, 14.0]));
        assert_eq!(p.motion, [(0.0, 2.0), (3.4, 1.6), (4.1, 4.0)]);
        assert_eq!(p.details.len(), DETAILS);
        // Um plano só: os quadros são tirados por tempo.
        let single = points(&measured(&[0.0, 20.0]));
        assert_eq!(single.motion, [(0.0, 2.0), (10.0, 4.0)]);
        assert_eq!(single.details, [2.0, 6.0, 10.0, 14.0, 18.0]);
        assert_eq!(points(&measured(&[0.0, 0.8])).motion.len(), 1);
    }
}
