use crate::{ClaimStatus, Scene, ScriptDoc, Section};
use serde::Serialize;
use std::collections::HashMap;
use vortex_storage::{Source, SourceKind};

/// Ritmo de narração em português: cerca de 150 palavras por minuto.
const WORDS_PER_SECOND: f64 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub severity: Severity,
    pub scene: Option<u32>,
    pub message: String,
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.scene {
            Some(n) => write!(f, "Cena {n}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// Erros impedem gravar. Avisos orientam a revisão.
/// `pace` é o ritmo da fala no molde, em palavras por minuto, quando acelerado.
pub fn check(doc: &ScriptDoc, sources: &[Source], pace: Option<f64>) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut add = |severity, scene, message: String| {
        issues.push(Issue {
            severity,
            scene,
            message,
        })
    };
    let title = doc.title.trim().chars().count();
    if title == 0 || title > 200 {
        add(
            Severity::Error,
            None,
            "O título deve ter de 1 a 200 caracteres.".into(),
        );
    }
    if !(5..=4 * 3600).contains(&doc.target_seconds) {
        add(
            Severity::Error,
            None,
            "A duração pretendida vai de 5 segundos a 4 horas.".into(),
        );
    }
    if doc.scenes.is_empty() {
        add(Severity::Error, None, "O roteiro não tem cenas.".into());
        return issues;
    }
    let kinds: HashMap<i64, SourceKind> = sources.iter().map(|s| (s.id, s.kind)).collect();
    for scene in &doc.scenes {
        for (severity, message) in check_scene(scene, &kinds, pace) {
            add(severity, Some(scene.number), message);
        }
    }

    let total: f64 = doc.scenes.iter().map(|s| s.duration_seconds).sum();
    let target = f64::from(doc.target_seconds);
    if (total - target).abs() > target * 0.15 {
        add(
            Severity::Warning,
            None,
            format!("As cenas somam {total:.0} s, e a duração pretendida é {target:.0} s."),
        );
    }
    if doc.scenes[0].section != Section::Hook {
        add(
            Severity::Warning,
            Some(1),
            "O roteiro não começa com um gancho.".into(),
        );
    }
    issues
}

fn check_scene(
    scene: &Scene,
    kinds: &HashMap<i64, SourceKind>,
    pace: Option<f64>,
) -> Vec<(Severity, String)> {
    let mut out = Vec::new();
    let narration = scene.narration.trim();
    if narration.is_empty()
        && scene.on_screen_text.trim().is_empty()
        && scene.visual.trim().is_empty()
    {
        out.push((
            Severity::Error,
            "Falta narração, texto na tela ou descrição visual.".into(),
        ));
    }
    if !(scene.duration_seconds >= 0.5 && scene.duration_seconds <= 600.0) {
        out.push((
            Severity::Error,
            "A duração deve ir de 0,5 a 600 segundos.".into(),
        ));
    }
    let words = narration.split_whitespace().count() as f64;
    let speed = pace.map_or(WORDS_PER_SECOND, |p| p / 60.0);
    let needed = words / speed;
    if pace.is_some() && words > 0.0 && needed < scene.duration_seconds * 0.6 {
        out.push((
            Severity::Warning,
            format!(
                "A narração das referências é rápida: nesta cena cabem cerca de {:.0} palavras, e há {words:.0}. Escreva mais ou encurte a cena, para não sobrar silêncio.",
                scene.duration_seconds * speed
            ),
        ));
    }
    if needed > scene.duration_seconds * 1.2 {
        out.push((
            Severity::Warning,
            format!(
                "A narração leva cerca de {needed:.0} s, mas a cena tem {:.0} s.",
                scene.duration_seconds
            ),
        ));
    }
    if scene.visual.trim().is_empty() {
        out.push((Severity::Warning, "Falta a descrição visual.".into()));
    }
    for claim in &scene.claims {
        let text: String = claim.text.chars().take(80).collect();
        if text.trim().is_empty() {
            out.push((Severity::Error, "Há uma afirmação sem texto.".into()));
        }
        for id in claim.sources.iter().filter(|id| !kinds.contains_key(id)) {
            out.push((
                Severity::Error,
                format!("A fonte {id} não existe neste canal."),
            ));
        }
        let was_read = claim
            .sources
            .iter()
            .any(|id| kinds.get(id) == Some(&SourceKind::Page));
        if claim.status == ClaimStatus::Confirmed && !was_read {
            out.push((
                Severity::Error,
                format!(
                    "\"{text}\" está como confirmada, mas nenhuma fonte dela foi lida. Leia a página ou marque como incerta."
                ),
            ));
        }
    }
    if scene.claims.is_empty() && narration.chars().any(|c| c.is_ascii_digit()) {
        out.push((
            Severity::Warning,
            "A narração cita números, mas não registra fontes.".into(),
        ));
    }
    out
}
