use crate::{
    fail,
    measure::{mean, median, round, Swatch},
    Measurements, Result, Transcript,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write, sync::Mutex};
use vortex_native_tools::Workspace;
use vortex_skill_factory::{Manifest, Package, Saved, Skills};
use vortex_storage::{folder_name, Author, Blueprint, StorageError, Store, VideoRef};

/// Documento técnico de um estilo audiovisual.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlueprintDoc {
    pub schema: String,
    pub title: String,
    /// Preenchido pelo aplicativo a partir das análises.
    pub measured: Measured,
    /// Escrito pelo agente ou pelo usuário.
    pub interpretation: Interpretation,
}

pub const SCHEMA: &str = "vortex.blueprint/1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefSummary {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
}

/// Médias entre as referências. Cada uma pesa igual, seja qual for a duração.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measured {
    pub references: Vec<RefSummary>,
    pub shot_median_seconds: f64,
    pub shot_shortest_seconds: f64,
    pub shot_longest_seconds: f64,
    pub cuts_per_minute: f64,
    pub palette: Vec<Swatch>,
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub motion: f64,
    pub loudness: Option<f64>,
    pub loudness_range: Option<f64>,
    pub silence_share: Option<f64>,
    /// Das referências com transcrição.
    pub words_per_minute: Option<f64>,
    #[serde(default)]
    pub still_share: Option<f64>,
    #[serde(default)]
    pub longest_still: Option<f64>,
    #[serde(default)]
    pub first_change: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interpretation {
    pub summary: String,
    /// O que faz reconhecer o estilo em um segundo.
    pub signature: Vec<String>,
    /// Se o motor do Vortex consegue desenhar o estilo, e o que fica diferente.
    pub feasibility: String,
    pub elements: Vec<Element>,
    pub visual: Visual,
    pub rhythm: String,
    pub narrative: Narrative,
    pub sound: Sound,
    pub techniques: Vec<Technique>,
    /// O que pertence à obra original e não deve ser reproduzido.
    pub do_not_copy: Vec<String>,
    pub unknowns: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Visual {
    pub composition: String,
    pub typography: String,
    pub colors: String,
    pub lighting: String,
    pub camera: String,
    pub animation: String,
    pub transitions: String,
    pub effects: String,
    pub graphics: String,
    pub aesthetic: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Narrative {
    pub hook: String,
    pub introduction: String,
    pub development: String,
    pub climax: String,
    pub ending: String,
    pub narration_and_image: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub narration: String,
    pub music: String,
    pub effects: String,
    pub ambience: String,
    pub sync: String,
}

/// Peça fixa da tela, como título, legenda ou selo, com valores para reproduzir.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    pub name: String,
    /// Posição e tamanho, em % do quadro.
    pub place: String,
    /// Fonte, peso, tamanho e cores.
    pub look: String,
    /// Como entra, fica e sai.
    pub motion: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Technique {
    pub name: String,
    /// Em que momento do vídeo usar.
    pub when: String,
    /// Como reproduzir, com parâmetros.
    pub how: String,
    pub tools: Vec<String>,
}

type Fields<'a> = Vec<(&'static str, &'a str)>;

impl Visual {
    fn fields(&self) -> Fields<'_> {
        vec![
            ("Composição", &self.composition),
            ("Tipografia", &self.typography),
            ("Cores", &self.colors),
            ("Iluminação", &self.lighting),
            ("Câmera", &self.camera),
            ("Animação", &self.animation),
            ("Transições", &self.transitions),
            ("Efeitos", &self.effects),
            ("Elementos gráficos", &self.graphics),
            ("Estética", &self.aesthetic),
        ]
    }
}

impl Narrative {
    fn fields(&self) -> Fields<'_> {
        vec![
            ("Gancho", &self.hook),
            ("Introdução", &self.introduction),
            ("Desenvolvimento", &self.development),
            ("Clímax", &self.climax),
            ("Encerramento", &self.ending),
            ("Narração e imagem", &self.narration_and_image),
        ]
    }
}

impl Sound {
    fn fields(&self) -> Fields<'_> {
        vec![
            ("Narração", &self.narration),
            ("Trilha", &self.music),
            ("Efeitos", &self.effects),
            ("Ambiência", &self.ambience),
            ("Sincronização", &self.sync),
        ]
    }
}

fn any(fields: &Fields) -> bool {
    fields.iter().any(|(_, v)| !v.trim().is_empty())
}

/// Grava o Blueprint ou uma nova versão. As medições são recalculadas a partir
/// das referências, e nunca vêm de quem chama.
#[allow(clippy::too_many_arguments)]
pub fn save(
    store: &mut Store,
    channel_id: &str,
    id: Option<i64>,
    title: &str,
    references: &[i64],
    interpretation: Interpretation,
    author: Author,
    notes: &str,
) -> Result<Blueprint> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return fail("invalid", "O título deve ter de 1 a 120 caracteres.");
    }
    if references.is_empty() {
        return fail("invalid", "Escolha ao menos uma referência analisada.");
    }
    let mut refs = Vec::new();
    for id in references {
        let reference = store.get_video_ref(channel_id, *id)?;
        let Some(m) = measurements(&reference) else {
            return fail(
                "not_analyzed",
                format!("A referência {id} ainda não foi analisada."),
            );
        };
        refs.push((reference, m));
    }
    if author == Author::Agent {
        check_evidence(&refs, &interpretation)?;
    }
    if interpretation
        .techniques
        .iter()
        .all(|t| t.how.trim().is_empty())
    {
        return fail(
            "invalid",
            "Descreva ao menos uma técnica e como reproduzi-la.",
        );
    }
    let doc = BlueprintDoc {
        schema: SCHEMA.into(),
        title: title.into(),
        measured: aggregate(&refs),
        interpretation,
    };
    if let Some(id) = id {
        if load(store, channel_id, id)? == doc {
            return fail("invalid", "Nada mudou em relação à versão atual.");
        }
    }
    let content = serde_json::to_value(&doc).map_err(StorageError::from)?;
    let blueprint = store.save_blueprint(channel_id, id, title, &content, author, notes)?;
    // O banco já tem o Blueprint. A cópia em disco é refeita na próxima versão.
    if let Ok(dir) = store.require_available(channel_id) {
        let folder = format!("Blueprints/{}", blueprint.dir_name);
        let workspace = Workspace::open(&dir)?;
        workspace.sync(&format!("{folder}/blueprint.md"), &doc.markdown())?;
        workspace.sync(&format!("{folder}/blueprint.json"), &pretty(&doc)?)?;
    }
    Ok(blueprint)
}

/// O agente só descreve o que teve como observar.
fn check_evidence(refs: &[(VideoRef, Measurements)], i: &Interpretation) -> Result<()> {
    let viewed = refs.iter().any(|(r, _)| r.frames_viewed);
    let transcribed = refs.iter().any(|(r, _)| r.transcript.is_some());
    let mut problems = Vec::new();
    let described = any(&i.visual.fields()) || !i.signature.is_empty() || !i.elements.is_empty();
    if described && !viewed {
        problems.push("Nenhum quadro foi visto. Use view_frames antes de descrever a parte visual, ou deixe visual, signature e elements vazios.");
    }
    if any(&i.narrative.fields()) && !viewed && !transcribed {
        problems.push("Sem transcrição nem quadros vistos, deixe narrative vazio.");
    }
    if !i.sound.narration.trim().is_empty() && !transcribed {
        problems.push("Sem transcrição, deixe sound.narration vazio.");
    }
    let heard = [&i.sound.music, &i.sound.effects, &i.sound.ambience];
    if heard.iter().any(|v| !v.trim().is_empty()) {
        problems.push("Nenhuma ferramenta ouve trilha, efeitos ou ambiência. Deixe esses campos vazios e registre em unknowns.");
    }
    if problems.is_empty() {
        Ok(())
    } else {
        fail("no_evidence", problems.join("\n"))
    }
}

fn measurements(reference: &VideoRef) -> Option<Measurements> {
    serde_json::from_value(reference.measurements.clone()?).ok()
}

pub fn load(store: &Store, channel_id: &str, id: i64) -> Result<BlueprintDoc> {
    let version = store.get_blueprint(channel_id, id)?.version;
    load_version(store, channel_id, id, version)
}

pub fn load_version(
    store: &Store,
    channel_id: &str,
    id: i64,
    version: u32,
) -> Result<BlueprintDoc> {
    let content = store.blueprint_content(channel_id, id, version)?;
    Ok(serde_json::from_value(content).map_err(StorageError::from)?)
}

fn aggregate(refs: &[(VideoRef, Measurements)]) -> Measured {
    let average = |get: fn(&Measurements) -> f64| {
        round(mean(&refs.iter().map(|(_, m)| get(m)).collect::<Vec<_>>()))
    };
    let optional = |values: Vec<f64>| (!values.is_empty()).then(|| round(mean(&values)));
    let audio: Vec<&Measurements> = refs
        .iter()
        .map(|(_, m)| m)
        .filter(|m| m.loudness.is_some())
        .collect();
    let lengths: Vec<Vec<f64>> = refs.iter().map(|(_, m)| m.shot_lengths()).collect();

    // Junta as paletas; cores iguais entre vídeos somam.
    let mut palette = BTreeMap::<&str, f64>::new();
    for (_, m) in refs {
        for s in &m.palette {
            *palette.entry(&s.hex).or_default() += s.share / refs.len() as f64;
        }
    }
    let mut palette: Vec<Swatch> = palette
        .into_iter()
        .map(|(hex, share)| Swatch {
            hex: hex.into(),
            share: round(share),
        })
        .collect();
    palette.sort_by(|a, b| b.share.total_cmp(&a.share));
    palette.truncate(8);

    Measured {
        references: refs
            .iter()
            .map(|(r, m)| RefSummary {
                id: r.id,
                title: r.title.clone(),
                url: r.url.clone(),
                duration: m.duration,
                width: m.width,
                height: m.height,
            })
            .collect(),
        shot_median_seconds: round(mean(
            &lengths
                .iter()
                .map(|l| median(l.clone()))
                .collect::<Vec<_>>(),
        )),
        shot_shortest_seconds: round(
            lengths
                .iter()
                .flatten()
                .copied()
                .fold(f64::INFINITY, f64::min),
        ),
        shot_longest_seconds: round(lengths.iter().flatten().copied().fold(0.0, f64::max)),
        cuts_per_minute: average(Measurements::cuts_per_minute),
        palette,
        brightness: average(|m| m.brightness),
        contrast: average(|m| m.contrast),
        saturation: average(|m| m.saturation),
        motion: average(|m| m.motion),
        loudness: optional(audio.iter().filter_map(|m| m.loudness).collect()),
        loudness_range: optional(audio.iter().filter_map(|m| m.loudness_range).collect()),
        silence_share: optional(audio.iter().map(|m| m.silence_share).collect()),
        still_share: optional(refs.iter().filter_map(|(_, m)| m.still_share).collect()),
        longest_still: optional(refs.iter().filter_map(|(_, m)| m.longest_still).collect()),
        first_change: optional(refs.iter().filter_map(|(_, m)| m.first_change).collect()),
        words_per_minute: optional(
            refs.iter()
                .filter_map(|(r, _)| {
                    let t: Transcript = serde_json::from_value(r.transcript.clone()?).ok()?;
                    Some(t.words_per_minute())
                })
                .collect(),
        ),
    }
}

impl Measured {
    fn lines(&self) -> Vec<String> {
        let colors: Vec<String> = self
            .palette
            .iter()
            .map(|s| format!("{} ({:.0}%)", s.hex, s.share * 100.0))
            .collect();
        let mut lines = vec![
            format!(
                "Duração típica de um plano: {} s. O mais curto tem {} s e o mais longo, {} s.",
                self.shot_median_seconds, self.shot_shortest_seconds, self.shot_longest_seconds
            ),
            format!("Cortes secos por minuto: {}.", self.cuts_per_minute),
            format!("Cores dominantes: {}.", colors.join(", ")),
            format!(
                "Brilho {}, contraste {} e saturação {}, de 0 a 100.",
                self.brightness, self.contrast, self.saturation
            ),
            format!("Movimento entre quadros: {}, de 0 a 100.", self.motion),
        ];
        if let (Some(share), Some(longest)) = (self.still_share, self.longest_still) {
            lines.push(format!(
                "Imagem parada: {:.0}% do tempo. O maior trecho parado tem {longest} s.",
                share * 100.0
            ));
        }
        if let Some(first) = self.first_change {
            lines.push(format!("Primeira mudança forte na imagem: aos {first} s."));
        }
        if let (Some(loudness), Some(range)) = (self.loudness, self.loudness_range) {
            lines.push(format!(
                "Volume: {loudness} LUFS, com variação de {range} LU."
            ));
        }
        if let Some(silence) = self.silence_share {
            lines.push(format!("Silêncio: {:.0}% do tempo.", silence * 100.0));
        }
        if let Some(wpm) = self.words_per_minute {
            lines.push(format!("Fala: {wpm:.0} palavras por minuto."));
            if wpm > vortex_storage::COMMON_PACE {
                lines.push(format!(
                    "Narração acelerada: escreva cerca de {:.1} palavras por segundo de cena. O aplicativo acelera a voz sozinho, sem mudar o tom.",
                    wpm / 60.0
                ));
            }
        }
        lines
    }
}

fn section(out: &mut String, title: &str, fields: Fields) {
    if any(&fields) {
        let _ = writeln!(out, "## {title}\n");
        for (label, value) in fields.iter().filter(|(_, v)| !v.trim().is_empty()) {
            let _ = writeln!(out, "- {label}: {}", value.trim());
        }
        out.push('\n');
    }
}

fn list(out: &mut String, title: &str, items: &[String]) {
    if !items.is_empty() {
        let _ = writeln!(out, "## {title}\n");
        for item in items {
            let _ = writeln!(out, "- {}", item.trim());
        }
        out.push('\n');
    }
}

impl BlueprintDoc {
    /// Corpo comum ao documento e às instruções da Skill.
    fn body(&self) -> String {
        let i = &self.interpretation;
        let mut out = String::new();
        if !i.summary.trim().is_empty() {
            let _ = writeln!(out, "{}\n", i.summary.trim());
        }
        list(&mut out, "Reconhecível em um segundo", &i.signature);
        list(&mut out, "Medidas", &self.measured.lines());
        section(
            &mut out,
            "Viabilidade no Vortex",
            vec![("Avaliação", &i.feasibility)],
        );
        if !i.elements.is_empty() {
            out.push_str("## Elementos fixos\n\n");
            for e in &i.elements {
                let details: Vec<&str> = [&e.place, &e.look, &e.motion]
                    .into_iter()
                    .map(|v| v.trim())
                    .filter(|v| !v.is_empty())
                    .collect();
                let _ = writeln!(out, "- {}: {}", e.name.trim(), details.join("; "));
            }
            out.push('\n');
        }
        section(&mut out, "Visual", i.visual.fields());
        section(&mut out, "Ritmo", vec![("Ritmo", &i.rhythm)]);
        section(&mut out, "Narrativa", i.narrative.fields());
        section(&mut out, "Som", i.sound.fields());
        if !i.techniques.is_empty() {
            out.push_str("## Técnicas\n\n");
            for t in &i.techniques {
                let _ = writeln!(out, "### {}\n", t.name.trim());
                for (label, value) in [
                    ("Quando", t.when.trim()),
                    ("Como", t.how.trim()),
                    ("Ferramentas", &t.tools.join(", ")),
                ] {
                    if !value.is_empty() {
                        let _ = writeln!(out, "- {label}: {value}");
                    }
                }
                out.push('\n');
            }
        }
        list(&mut out, "Não copiar", &i.do_not_copy);
        list(&mut out, "Não foi possível determinar", &i.unknowns);
        out
    }

    pub fn markdown(&self) -> String {
        let mut out = format!("# {}\n\n{}## Referências\n\n", self.title, self.body());
        for r in &self.measured.references {
            let _ = writeln!(
                out,
                "- [{}] {}, {:.0} s, {}x{} {}",
                r.id, r.title, r.duration, r.width, r.height, r.url
            );
        }
        out
    }

    /// Skill de produção que reproduz o estilo, sem o conteúdo das referências.
    fn package(&self) -> Result<Package> {
        let m = &self.measured;
        let formats: Vec<&str> = [("16:9", true), ("9:16", false)]
            .iter()
            .filter(|(_, wide)| m.references.iter().any(|r| (r.width >= r.height) == *wide))
            .map(|(f, _)| *f)
            .collect();
        let instructions = format!(
            "# Produção no estilo {}\n\n\
Use este estilo ao planejar e produzir as cenas de um roteiro do canal. Proporção das referências: {}.\n\n\
## Como aplicar\n\n\
1. Leia o roteiro com get_script.\n\
2. Ajuste a duração dos planos às medidas abaixo. Uma cena longa pode ter vários planos.\n\
3. Garanta os traços de \"Reconhecível em um segundo\" e use os elementos fixos com os valores deles.\n\
4. Para cada cena, escolha a técnica que serve ao momento da narrativa.\n\
5. Use as cores dominantes como base e a identidade do canal como prioridade, se houver conflito.\n\
6. Reproduza a técnica, nunca o conteúdo: textos, personagens, marcas, música e imagens das referências ficam de fora.\n\
7. Desenhe as cenas e use compare_style para corrigir as diferenças mais visíveis.\n\n{}\
Os valores exatos estão em blueprint.json.\n",
            self.title,
            formats.join(" e "),
            self.body()
        );
        let mut quality = vec![
            format!(
                "Planos com duração típica perto de {} s, entre {} e {} s.",
                m.shot_median_seconds, m.shot_shortest_seconds, m.shot_longest_seconds
            ),
            "Cores coerentes com a paleta do estilo.".into(),
            "Nenhum texto cortado ou ilegível.".into(),
            "Nada copiado do conteúdo das referências.".into(),
        ];
        if let Some(loudness) = m.loudness {
            quality.push(format!("Volume final perto de {loudness} LUFS."));
        }
        let content = json!(self);
        let content = serde_json::to_vec_pretty(&content).map_err(StorageError::from)?;
        Ok(Package {
            manifest: Manifest {
                id: format!("producao-{}", folder_name(&self.title).to_lowercase()),
                name: format!("Produção: {}", self.title).chars().take(80).collect(),
                description: format!(
                    "Estilo de produção \"{}\": ritmo, imagem, som e técnicas. Use ao planejar ou produzir um vídeo do canal neste estilo.",
                    self.title
                ),
                quality,
                ..Default::default()
            },
            instructions,
            files: [("blueprint.json".to_string(), content)].into(),
        })
    }
}

fn pretty(doc: &BlueprintDoc) -> Result<String> {
    Ok(serde_json::to_string_pretty(doc).map_err(StorageError::from)?)
}

/// Gera a Skill de produção do Blueprint ou uma nova versão dela.
pub async fn create_skill(
    store: &Mutex<Store>,
    skills: &Skills,
    channel_id: &str,
    id: i64,
    author: Author,
) -> Result<Saved> {
    let lock = || store.lock().unwrap_or_else(|e| e.into_inner());
    let (blueprint, doc) = {
        let store = lock();
        (
            store.get_blueprint(channel_id, id)?,
            load(&store, channel_id, id)?,
        )
    };
    let package = doc.package()?;
    let notes = format!(
        "Gerada do Blueprint {}, versão {}",
        doc.title, blueprint.version
    );
    let saved = match blueprint.skill_id {
        Some(skill) => {
            skills
                .update(&skill, package, author, &notes, false)
                .await?
        }
        None => {
            skills
                .create(Some(channel_id), package, author, &notes, false)
                .await?
        }
    };
    lock().set_blueprint_skill(channel_id, id, &saved.skill_id)?;
    Ok(saved)
}
