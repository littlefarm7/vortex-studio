use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
};
use tempfile::TempDir;
use vortex_editorial::{Scene, ScriptDoc, Section};
use vortex_production::*;
use vortex_storage::*;

struct Fixture {
    tmp: TempDir,
    store: Mutex<Store>,
    channel: String,
    dir: PathBuf,
    project: Project,
}

fn scene(section: Section, narration: &str, text: &str, seconds: f64) -> Scene {
    Scene {
        section,
        narration: narration.into(),
        on_screen_text: text.into(),
        visual: "Mapa".into(),
        duration_seconds: seconds,
        ..Default::default()
    }
}

fn setup() -> Fixture {
    let tmp = TempDir::new().unwrap();
    let mut store = Store::open(&tmp.path().join("v.db")).unwrap();
    let channel = store
        .create_channel(
            &ChannelIdentity {
                name: "Canal".into(),
                ..Default::default()
            },
            tmp.path(),
        )
        .unwrap();
    let mut first = scene(
        Section::Hook,
        "O gelo do Ártico recuou, e uma rota apareceu.",
        "",
        2.0,
    );
    first.assets = vec!["Mapa do Ártico".into()];
    fs::write(
        channel.dir_path.join("Assets/Images/mapa-do-artico.png"),
        png(),
    )
    .unwrap();
    let doc = ScriptDoc {
        title: "A corrida pelo Ártico".into(),
        format: Format::Landscape,
        target_seconds: 5,
        summary: "Resumo".into(),
        scenes: vec![
            first,
            scene(Section::Ending, "", "QUEM CHEGA PRIMEIRO?", 2.0),
        ],
    };
    let script = vortex_editorial::save(&mut store, &channel.id, None, None, doc, Author::User, "")
        .unwrap()
        .script;
    let project = vortex_editorial::create_video(&mut store, &channel.id, script.id).unwrap();
    Fixture {
        tmp,
        store: Mutex::new(store),
        channel: channel.id,
        dir: channel.dir_path,
        project,
    }
}

fn png() -> Vec<u8> {
    let out = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:d=1",
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-c:v",
            "png",
            "-",
        ])
        .output()
        .unwrap();
    out.stdout
}

impl Fixture {
    fn plan(&self) -> PlanDoc {
        load_or_create(
            &mut self.store.lock().unwrap(),
            &self.channel,
            &self.project.id,
        )
        .unwrap()
        .1
    }
    fn save(&self, plan: PlanDoc) -> vortex_production::Result<(u32, Vec<Finding>)> {
        save(
            &mut self.store.lock().unwrap(),
            &self.channel,
            &self.project.id,
            plan,
            Author::Agent,
            "",
        )
    }
    fn with_layer(&self, layer: serde_json::Value) -> PlanDoc {
        let mut plan = self.plan();
        plan.scenes[1]
            .layers
            .push(serde_json::from_value(layer).unwrap());
        plan
    }
}

#[test]
fn first_plan_comes_from_the_script() {
    let f = setup();
    let plan = f.plan();
    let kinds: Vec<Vec<&str>> = plan
        .scenes
        .iter()
        .map(|s| {
            s.layers
                .iter()
                .map(|l| match l.kind {
                    LayerKind::Fill { .. } => "fill",
                    LayerKind::Image { .. } => "image",
                    LayerKind::Text { .. } => "text",
                    _ => "?",
                })
                .collect()
        })
        .collect();
    assert_eq!(kinds, [vec!["fill", "image"], vec!["fill", "text"]]);
    assert!(f.dir.join("Projects/Video-001/production.json").is_file());
    assert_eq!(f.save(plan).unwrap_err().code(), "invalid", "nada mudou");
}

#[test]
fn invalid_layers_are_explained() {
    let f = setup();
    fs::write(f.tmp.path().join("fora.png"), "x").unwrap();
    for (layer, expected) in [
        (
            json!({"type": "image", "src": "../fora.png"}),
            "fora da pasta",
        ),
        (
            json!({"type": "image", "src": "Assets/Images/nada.png"}),
            "não existe",
        ),
        (
            json!({"type": "image", "src": "Identity/identity.json"}),
            "tipo esperado",
        ),
        (json!({"type": "text", "text": " "}), "1 a 400"),
        (
            json!({"type": "text", "text": "a", "color": "red"}),
            "#rrggbb",
        ),
        (
            json!({"type": "text", "text": "a", "x": 120}),
            "fora do quadro",
        ),
        (json!({"type": "map", "center": [200, 0]}), "longitude"),
        (
            json!({"type": "map", "center": [0, 0], "highlight": ["Brasil"]}),
            "código de país",
        ),
        (json!({"type": "svg", "markup": "<b>oi</b>"}), "<svg>"),
        (
            json!({"type": "chart", "kind": "bar", "data": []}),
            "1 a 12",
        ),
        (json!({"type": "fill", "start": 2, "end": 1}), "tempo"),
    ] {
        let err = f.save(f.with_layer(layer.clone())).unwrap_err();
        assert_eq!(err.code(), "plan_problems");
        assert!(
            err.to_string().contains(expected) && err.to_string().contains("Cena 2: Camada 3"),
            "{layer}: {err}"
        );
    }
    let (version, _) = f
        .save(f.with_layer(
            json!({"type": "map", "center": [60, 60], "zoom": 3, "highlight": ["RUS"]}),
        ))
        .unwrap();
    assert_eq!(version, 2);
}

#[test]
fn script_changes_keep_the_visuals() {
    let f = setup();
    let mut plan = f.with_layer(json!({"type": "counter", "to": 10}));
    plan.scenes[0].narration_file = Some("Assets/Audio/voz.wav".into());
    fs::write(f.dir.join("Assets/Audio/voz.wav"), "x").unwrap();
    f.save(plan).unwrap();
    let mut store = f.store.lock().unwrap();
    let script = store
        .project_script(&f.channel, &f.project.id)
        .unwrap()
        .unwrap();
    let mut doc = vortex_editorial::load(&store, &f.channel, script.id).unwrap();
    doc.scenes[0].narration = "Outro texto.".into();
    doc.scenes.push(scene(Section::Ending, "Fim.", "FIM", 1.0));
    vortex_editorial::save(
        &mut store,
        &f.channel,
        Some(script.id),
        None,
        doc,
        Author::User,
        "",
    )
    .unwrap();
    let (_, plan) = refresh(&mut store, &f.channel, &f.project.id).unwrap();
    assert_eq!((plan.script_version, plan.scenes.len()), (2, 3));
    assert_eq!(plan.scenes[0].narration, "Outro texto.");
    assert_eq!(
        plan.scenes[0].narration_file, None,
        "a gravação era do texto antigo"
    );
    assert!(plan.scenes[1]
        .layers
        .iter()
        .any(|l| matches!(l.kind, LayerKind::Counter { .. })));
}

#[test]
fn assets_are_copied_without_overwriting() {
    let f = setup();
    let file = f.tmp.path().join("Meu Mapa.PNG");
    fs::write(&file, png()).unwrap();
    let files = [file.clone()];
    assert_eq!(
        import_assets(&f.dir, &files).unwrap(),
        ["Assets/Images/Meu-Mapa.png"]
    );
    assert_eq!(
        import_assets(&f.dir, &files).unwrap(),
        ["Assets/Images/Meu-Mapa-2.png"]
    );
    assert_eq!(list_assets(&f.dir).unwrap().len(), 3);
    let bad = f.tmp.path().join("v.db");
    assert_eq!(
        import_assets(&f.dir, &[bad]).unwrap_err().code(),
        "unsupported"
    );
}

#[test]
fn package_rules() {
    let f = setup();
    let mut store = f.store.lock().unwrap();
    let (version, doc) = load_package(&mut store, &f.channel, &f.project.id).unwrap();
    assert_eq!(
        (version, doc.title.as_str()),
        (None, "A corrida pelo Ártico")
    );
    let mut bad = doc.clone();
    bad.title = "x".repeat(101);
    assert!(save_package(&mut store, &f.channel, &f.project.id, bad, Author::User, "").is_err());
    let mut good = doc;
    good.tags = vec!["#ártico".into(), " ".into()];
    good.chapters = vec![
        Chapter {
            seconds: 0.0,
            label: "Início".into(),
        },
        Chapter {
            seconds: 75.0,
            label: "Fim".into(),
        },
    ];
    save_package(
        &mut store,
        &f.channel,
        &f.project.id,
        good,
        Author::User,
        "",
    )
    .unwrap();
    let text = fs::read_to_string(f.dir.join("Projects/Video-001/final/metadata.json")).unwrap();
    assert!(text.contains("1:15 Fim") && text.contains("\"ártico\""));
    assert_eq!(
        export(&store, &f.channel, &f.project.id)
            .unwrap_err()
            .code(),
        "invalid"
    );
}

/// `VORTEX_ENGINE_DIR` reaproveita um motor já instalado; `VORTEX_BROWSER`, um navegador.
fn engine(tmp: &Path) -> Engine {
    let dir = std::env::var_os("VORTEX_ENGINE_DIR").map_or(tmp.join("engine"), PathBuf::from);
    Engine::new(dir, std::env::var_os("VORTEX_BROWSER").map(PathBuf::from))
}

fn probe(path: &Path, entries: &str) -> String {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", entries, "-of", "csv=p=0"])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn code_layers_are_checked() {
    let f = setup();
    let problem = |layer| f.save(f.with_layer(layer)).unwrap_err().to_string();
    let bad = json!({"type": "code", "tech": "three", "code": "const a = 1;"});
    assert!(problem(bad).contains("return (t)"));
    let bad = json!({"type": "code", "tech": "shader", "code": "void main() {}"});
    assert!(problem(bad).contains("mainImage"));
    let bad = json!({"type": "code", "tech": "canvas", "code": "return () => {}", "images": ["../fora.png"]});
    assert!(problem(bad).contains("Camada"));
    let good = json!({"type": "code", "tech": "canvas", "code": "return (t) => {}", "images": ["Assets/Images/mapa-do-artico.png"]});
    f.save(f.with_layer(good)).unwrap();
}

/// Desenha os exemplos da Skill code-scenes: se um deles quebrar, o agente erra junto.
#[tokio::test]
#[ignore = "exige o motor instalado em VORTEX_ENGINE_DIR"]
async fn code_scene_examples_really_draw() {
    let f = setup();
    let engine = engine(f.tmp.path());
    if engine.status() != EngineStatus::Ready {
        let quiet: Progress = Arc::new(|_, _| {});
        engine.install(&quiet).await.unwrap();
    }
    let skill = include_str!("../../../skills/global/code-scenes/SKILL.md");
    let mut examples: Vec<(&str, &str)> = skill
        .split("```")
        .skip(1)
        .step_by(2)
        .filter_map(|block| block.split_once('\n'))
        .collect();
    assert_eq!(examples.len(), 5);
    let network = "return async () => { await fetch('https://example.com'); };";
    let picture = "return () => { ctx.drawImage(images[0], 0, 0, width, height); };";
    examples.extend([
        ("canvas", picture),
        ("canvas", "let x = 0; return () => { x += 300; ctx.fillStyle = '#fff'; ctx.fillRect(0, 0, x, 900); };"),
        ("three", "return () => { parent.document.title; };"),
        ("canvas", network),
    ]);
    let mut plan = f.plan();
    let base = plan.scenes[1].clone();
    plan.scenes = examples
        .iter()
        .enumerate()
        .map(|(i, (tech, code))| {
            let images = if *code == picture {
                vec!["Assets/Images/mapa-do-artico.png"]
            } else {
                vec![]
            };
            let mut scene = base.clone();
            scene.number = i as u32 + 1;
            scene.duration_seconds = 3.0;
            scene.layers = vec![serde_json::from_value(
                json!({"type": "code", "tech": tech, "code": code, "images": images}),
            )
            .unwrap()];
            scene
        })
        .collect();
    f.save(plan).unwrap();
    let scenes: Vec<u32> = (1..=9).collect();
    let started = std::time::Instant::now();
    let (images, findings) = preview(
        &f.store,
        &engine,
        &f.channel,
        &f.project.id,
        None,
        &scenes,
        None,
        &Voice::default(),
    )
    .await
    .unwrap();
    println!("ok: nove cenas em código em {:.1?}", started.elapsed());
    println!("{findings:#?}");
    if let Ok(out) = std::env::var("VORTEX_OUT") {
        for (n, jpeg) in &images {
            fs::write(format!("{out}/exemplo-{n}.jpg"), jpeg).unwrap();
        }
    }
    let mut broken: Vec<u32> = findings.iter().filter_map(|x| x.scene).collect();
    broken.sort();
    assert_eq!(broken, [7, 8, 9], "só as três cenas erradas têm aviso");
}

/// `cargo test -p vortex-production --test production -- --ignored --nocapture`
#[tokio::test]
#[ignore = "instala o motor pelo npm e renderiza vídeos; exige Node.js e uma voz do sistema"]
async fn produces_a_real_video() {
    let f = setup();
    let engine = engine(f.tmp.path());
    let steps = Arc::new(Mutex::new(vec![]));
    let sink = steps.clone();
    let progress: Progress = Arc::new(move |step, _| {
        let mut steps = sink.lock().unwrap();
        if steps.last().map(String::as_str) != Some(step) {
            println!("{step}");
            steps.push(step.to_string());
        }
    });
    if engine.status() != EngineStatus::Ready {
        let started = std::time::Instant::now();
        engine.install(&progress).await.unwrap();
        println!("ok: motor instalado em {:.1?}", started.elapsed());
    }
    assert_eq!(engine.status(), EngineStatus::Ready);

    // Trilha e efeito sonoro de teste.
    for (name, freq, seconds) in [("trilha", 110, 1), ("efeito", 880, 1)] {
        let out = f.dir.join(format!("Assets/Audio/{name}.wav"));
        let input = format!("sine=f={freq}:d={seconds}");
        assert!(Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", &input])
            .arg(out)
            .status()
            .unwrap()
            .success());
    }
    // Um clipe com som próprio, como os gerados por IA.
    let clip = f.dir.join("Assets/Graphics/clipe.mp4");
    fs::create_dir_all(clip.parent().unwrap()).unwrap();
    assert!(Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=1280x720:d=4:r=24"
        ])
        .args(["-f", "lavfi", "-i", "sine=f=440:d=4", "-pix_fmt", "yuv420p"])
        .arg(&clip)
        .status()
        .unwrap()
        .success());
    let mut plan = f.with_layer(json!({"type": "map", "center": [60, 60], "zoom": 2, "to_zoom": 3, "highlight": ["RUS"], "labels": true}));
    plan.music = Some(Music {
        file: "Assets/Audio/trilha.wav".into(),
        volume: 0.3,
    });
    plan.scenes[0].layers.insert(
        0,
        serde_json::from_value(
            json!({"type": "video", "src": "Assets/Graphics/clipe.mp4", "sound": 0.2, "end": 2.0}),
        )
        .unwrap(),
    );
    plan.scenes[1].transition = Transition::Fade;
    plan.scenes[1].sound_effects =
        vec![
            serde_json::from_value(json!({"file": "Assets/Audio/efeito.wav", "at": 0.5})).unwrap(),
        ];
    f.save(plan).unwrap();

    let options = |format, voice| RenderOptions {
        format,
        lines: 540,
        voice,
        narrator: Narrator::new(f.tmp.path().join("narrator")),
    };
    let voice = Voice::default();
    let started = std::time::Instant::now();
    let first = render(
        &f.store,
        &engine,
        &f.channel,
        &f.project.id,
        &options(None, voice.clone()),
        &progress,
    )
    .await
    .unwrap();
    println!(
        "ok: primeira renderização, {:.1} s de vídeo, em {:.1?}",
        first.seconds,
        started.elapsed()
    );
    println!("{:#}", first.report);
    assert_eq!(first.report["approved"], true);
    assert!(
        first.seconds > 4.0,
        "a cena 1 cresceu para caber a narração: {}",
        first.seconds
    );
    let project = f.dir.join("Projects/Video-001");
    let last = project.join("final/video.mp4");
    // Todo vídeo pronto já sai com thumbnail.
    let cover = project.join("final/thumbnail.png");
    assert_eq!(probe(&cover, "stream=width,height").trim(), "1280,720");
    // Nada mudou: nenhuma cena é desenhada de novo, e o resultado tem a mesma duração.
    let parts = || {
        fs::read_dir(project.join("renders/.partes"))
            .unwrap()
            .count()
    };
    let (before, started) = (parts(), std::time::Instant::now());
    let again = render(
        &f.store,
        &engine,
        &f.channel,
        &f.project.id,
        &options(None, voice.clone()),
        &progress,
    )
    .await
    .unwrap();
    println!("ok: sem mudanças em {:.1?}", started.elapsed());
    assert_eq!((again.seconds, parts()), (first.seconds, before));
    // Corrigir uma cena: ela é desenhada sozinha e emendada às que foram desenhadas juntas.
    let mut fixed = f.plan();
    fixed.scenes[1].layers.push(
        serde_json::from_value(json!({"type": "text", "text": "Corrigida", "y": 5, "h": 10}))
            .unwrap(),
    );
    f.save(fixed).unwrap();
    let corrected = render(
        &f.store,
        &engine,
        &f.channel,
        &f.project.id,
        &options(None, voice.clone()),
        &progress,
    )
    .await
    .unwrap();
    assert_eq!(corrected.report["approved"], true);
    assert_eq!((corrected.seconds, parts()), (first.seconds, before + 1));
    let packets = probe(
        &project.join(&corrected.file),
        "packet=stream_index,pts_time",
    );
    let times: Vec<f64> = packets
        .lines()
        .filter_map(|l| l.strip_prefix("0,")?.trim_matches(',').parse().ok())
        .collect();
    assert_eq!(times.len(), (first.seconds * 30.0).round() as usize);
    for pair in times.windows(2) {
        assert!((pair[1] - pair[0] - 1.0 / 30.0).abs() < 0.002, "{pair:?}");
    }
    let info = probe(&last, "stream=codec_name,width,height");
    assert!(info.contains("h264,960,540"), "{info}");
    assert!(info.contains("aac"));

    // Só a proporção muda; a narração já gerada é reaproveitada.
    let narration = fs::read_dir(project.join("audio")).unwrap().count();
    let second = render(
        &f.store,
        &engine,
        &f.channel,
        &f.project.id,
        &options(Some(Format::Portrait), voice.clone()),
        &progress,
    )
    .await
    .unwrap();
    assert_eq!(second.file, "renders/render-004-9x16-540p.mp4");
    assert!(project.join("final/video-9x16.mp4").is_file());
    assert_eq!(
        fs::read_dir(project.join("audio")).unwrap().count(),
        narration
    );

    let (images, findings) = preview(
        &f.store,
        &engine,
        &f.channel,
        &f.project.id,
        None,
        &[2],
        None,
        &voice,
    )
    .await
    .unwrap();
    assert!(images.len() == 1 && images[0].1.starts_with(&[0xff, 0xd8]) && findings.is_empty());
    assert_eq!(
        sample_frames(&f.store, &f.channel, first.id, &[1, 2])
            .await
            .unwrap()
            .len(),
        2
    );

    // Texto que não cabe reprova o vídeo, e o final aprovado continua no lugar.
    let before = fs::metadata(&last).unwrap().modified().unwrap();
    f.save(f.with_layer(json!({"type": "text", "text": "Texto grande demais para caber aqui", "size": 20, "x": 0, "y": 0, "w": 10, "h": 5}))).unwrap();
    let none = Voice {
        engine: VoiceEngine::None,
        ..Default::default()
    };
    let bad = render(
        &f.store,
        &engine,
        &f.channel,
        &f.project.id,
        &options(None, none),
        &progress,
    )
    .await
    .unwrap();
    assert_eq!(bad.report["approved"], false);
    let text = bad.report.to_string();
    assert!(
        text.contains("não cabe na área") && text.contains("nenhuma voz"),
        "{text}"
    );
    assert_eq!(fs::metadata(&last).unwrap().modified().unwrap(), before);

    let (_, doc) = load_package(&mut f.store.lock().unwrap(), &f.channel, &f.project.id).unwrap();
    let (png, _) = render_thumbnail(&f.store, &engine, &f.channel, &f.project.id, &doc, true)
        .await
        .unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    assert_eq!(
        probe(&project.join("final/thumbnail.png"), "stream=width,height").trim(),
        "1280,720"
    );
    let exported = export(&f.store.lock().unwrap(), &f.channel, &f.project.id).unwrap();
    assert!(
        exported.contains(&"Exports/Videos/001-A-corrida-pelo-Artico.mp4".to_string()),
        "{exported:?}"
    );
    let jobs = fs::read_dir(
        std::env::var_os("VORTEX_ENGINE_DIR")
            .map_or(f.tmp.path().join("engine"), PathBuf::from)
            .join("bundle/public"),
    )
    .unwrap()
    .filter(|e| {
        e.as_ref()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("job-")
    })
    .count();
    assert_eq!(jobs, 0, "as cópias temporárias foram apagadas");
    if let Some(keep) = std::env::var_os("VORTEX_KEEP") {
        for (from, to) in [
            ("final/video.mp4", "a.mp4"),
            ("final/video-9x16.mp4", "b.mp4"),
            ("final/thumbnail.png", "t.png"),
        ] {
            fs::copy(project.join(from), Path::new(&keep).join(to)).unwrap();
        }
    }
}

#[test]
fn style_uses_dark_and_vivid_colors_of_the_mold() {
    let f = setup();
    let mut store = f.store.lock().unwrap();
    let reference = store.add_video_ref(&f.channel, "R", "", "").unwrap().id;
    let palette = |colors: &[&str]| {
        let swatches: Vec<_> = colors
            .iter()
            .map(|c| json!({"hex": c, "share": 0.2}))
            .collect();
        json!({
            "duration": 10.0, "width": 1920, "height": 1080, "fps": 25.0, "shots": [{"start": 0.0, "end": 10.0, "frame": 1}],
            "palette": swatches, "brightness": 1.0, "contrast": 1.0, "saturation": 1.0, "motion": 1.0,
            "loudness": null, "loudness_range": null, "loudness_curve": [], "silence_share": 1.0
        })
    };
    let interpretation: vortex_video_analysis::Interpretation =
        serde_json::from_value(json!({"techniques": [{"name": "a", "how": "b"}]})).unwrap();
    let mut style = |colors: &[&str], id| {
        store
            .set_measurements(&f.channel, reference, &palette(colors))
            .unwrap();
        let b = vortex_video_analysis::save(
            &mut store,
            &f.channel,
            id,
            "Estilo",
            &[reference],
            interpretation.clone(),
            Author::User,
            "",
        )
        .unwrap();
        store.set_mold(&f.channel, b.id).unwrap();
        let project = store
            .create_project(&f.channel, "V", Format::Landscape)
            .unwrap();
        let script = store
            .project_script(&f.channel, &f.project.id)
            .unwrap()
            .unwrap();
        store
            .link_script(&f.channel, script.id, &project.id)
            .unwrap();
        let style = load_or_create(&mut store, &f.channel, &project.id)
            .unwrap()
            .1
            .style;
        store
            .link_script(&f.channel, script.id, &f.project.id)
            .unwrap();
        (style.background, style.accent, b.id)
    };
    let (background, accent, id) = style(&["#101418", "#c8b060", "#e8e8e8"], None);
    assert_eq!(
        (background.as_str(), accent.as_str()),
        ("#101418", "#c8b060")
    );
    let (background, _, _) = style(&["#0000ff", "#00ff00"], Some(id));
    assert_eq!(background, "#0b0c0f", "cor viva não vira fundo");
}
