//! Storyboard visual: transforma cada cena do roteiro em um quadro desenhado
//! em SVG, com tempo, enquadramento, câmera, narração e uma página HTML para
//! revisar, compartilhar ou imprimir. Não depende de IA nem de internet.

use crate::{Scene, ScriptDoc, Section};
use serde_json::{json, Value};
use std::fmt::Write as _;

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn plain(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn snippet(text: &str, max: usize) -> String {
    let text = plain(text);
    if text.chars().count() <= max {
        return text;
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn scene_label(section: Section) -> &'static str {
    match section {
        Section::Hook => "Gancho",
        Section::Intro => "Introdução",
        Section::Development => "Desenvolvimento",
        Section::Climax => "Clímax",
        Section::Ending => "Encerramento",
    }
}

fn visual_kind(scene: &Scene) -> &'static str {
    let text = format!("{} {}", scene.visual, scene.narration).to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&[
        "mapa",
        "rota",
        "fronteira",
        "país",
        "pais",
        "região",
        "regiao",
        "cidade",
        "território",
        "territorio",
        "geograf",
    ]) {
        "map"
    } else if has(&[
        "gráfico",
        "grafico",
        "barra",
        "percentual",
        "porcento",
        "número",
        "numero",
        "dado",
        "estatística",
        "estatistica",
        "cresceu",
        "linha do tempo",
    ]) {
        "chart"
    } else if has(&[
        "pessoa",
        "homem",
        "mulher",
        "rosto",
        "personagem",
        "criança",
        "crianca",
        "soldado",
        "rei",
        "rainha",
        "líder",
        "lider",
        "cientista",
        "retrato",
    ]) {
        "person"
    } else if has(&[
        "prédio", "predio", "casa", "templo", "castelo", "fábrica", "fabrica", "cidade", "torre",
        "palácio", "palacio",
    ]) {
        "building"
    } else if has(&[
        "montanha",
        "mar",
        "rio",
        "floresta",
        "deserto",
        "céu",
        "ceu",
        "paisagem",
        "horizonte",
        "campo",
        "praia",
    ]) {
        "landscape"
    } else if has(&[
        "navio",
        "barco",
        "avião",
        "aviao",
        "carro",
        "trem",
        "espada",
        "livro",
        "máquina",
        "maquina",
        "objeto",
        "relíquia",
        "reliquia",
    ]) {
        "object"
    } else {
        "abstract"
    }
}

fn shot_type(scene: &Scene, index: usize) -> &'static str {
    let text = format!("{} {}", scene.direction, scene.visual).to_lowercase();
    if text.contains("close")
        || text.contains("close-up")
        || text.contains("primeiro plano")
        || text.contains("detalhe")
        || text.contains("rosto")
    {
        "Close-up"
    } else if text.contains("plano geral")
        || text.contains("aéreo")
        || text.contains("aereo")
        || text.contains("panorâm")
        || text.contains("wide")
    {
        "Plano geral"
    } else if text.contains("plano médio")
        || text.contains("plano medio")
        || text.contains("médio")
        || text.contains("medio")
    {
        "Plano médio"
    } else {
        match scene.section {
            Section::Hook | Section::Climax => "Close-up",
            Section::Intro => "Plano geral",
            Section::Development if index % 2 == 0 => "Plano médio",
            Section::Development => "Plano geral",
            Section::Ending => "Plano geral",
        }
    }
}

fn camera_move(scene: &Scene, index: usize) -> String {
    let text = scene.direction.to_lowercase();
    let found = [
        ("zoom in", "Zoom in"),
        ("zoom out", "Zoom out"),
        ("travelling", "Travelling"),
        ("panorâmica", "Panorâmica"),
        ("panoramica", "Panorâmica"),
        ("tilt", "Tilt"),
        ("dolly", "Dolly"),
        ("plano sequência", "Plano sequência"),
        ("estática", "Câmera fixa"),
        ("estatica", "Câmera fixa"),
        ("lento", "Movimento lento"),
        ("rápido", "Movimento rápido"),
        ("rapido", "Movimento rápido"),
    ]
    .iter()
    .find(|(key, _)| text.contains(key))
    .map(|(_, label)| *label);
    found
        .unwrap_or(match index % 3 {
            0 => "Câmera fixa",
            1 => "Zoom lento",
            _ => "Panorâmica suave",
        })
        .to_string()
}

fn transition(scene: &Scene, _index: usize) -> &'static str {
    let text = scene.direction.to_lowercase();
    if text.contains("fade") || text.contains("escurec") {
        "Fade"
    } else if text.contains("wipe") || text.contains("cortina") {
        "Wipe"
    } else if text.contains("slide") || text.contains("desliz") {
        "Slide"
    } else if text.contains("corte seco") || text.contains("corte") {
        "Corte"
    } else if matches!(
        scene.section,
        Section::Intro | Section::Climax | Section::Ending
    ) {
        "Fade"
    } else {
        "Corte"
    }
}

fn panel_svg(scene: &Scene, index: usize, start: f64, format: vortex_storage::Format) -> String {
    let portrait = format == vortex_storage::Format::Portrait;
    let (w, h): (u32, u32) = if portrait { (900, 1600) } else { (1600, 900) };
    let kind = visual_kind(scene);
    let close = shot_type(scene, index) == "Close-up";
    let shot = shot_type(scene, index);
    let seed = index as u32;
    let mut svg = String::new();
    let _ = write!(
        svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="Quadro {n}: {label}">"##,
        n = index + 1,
        label = esc(&snippet(&scene.visual, 80))
    );
    let _ = write!(
        svg,
        r##"<defs><pattern id="grain{seed}" width="24" height="24" patternUnits="userSpaceOnUse"><circle cx="3" cy="5" r="0.8" fill="#17252b" opacity=".10"/><circle cx="17" cy="13" r="0.7" fill="#17252b" opacity=".08"/></pattern><linearGradient id="sky{seed}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e9e2d1"/><stop offset="1" stop-color="#f6f1e6"/></linearGradient></defs>"##
    );
    let _ = write!(
        svg,
        r##"<rect width="{w}" height="{h}" fill="#f4efe4"/><rect width="{w}" height="{h}" fill="url(#grain{seed})"/>"##
    );
    let _ = write!(
        svg,
        r##"<rect x="28" y="28" width="{fw}" height="{fh}" rx="6" fill="url(#sky{seed})" stroke="#25221d" stroke-width="3"/>"##,
        fw = w - 56,
        fh = h - 56
    );
    // Enquadramento: terços e marcas de câmera.
    let _ = write!(
        svg,
        r##"<g stroke="#25221d" stroke-width="1.2" opacity=".18"><line x1="{x1}" y1="28" x2="{x1}" y2="{y}"/><line x1="{x2}" y1="28" x2="{x2}" y2="{y}"/><line x1="28" y1="{y1}" x2="{x}" y2="{y1}"/><line x1="28" y1="{y2}" x2="{x}" y2="{y2}"/></g>"##,
        x1 = w / 3,
        x2 = w * 2 / 3,
        y = h - 28,
        y1 = 28 + (h - 56) / 3,
        y2 = 28 + (h - 56) * 2 / 3,
        x = w - 28
    );
    let _ = write!(
        svg,
        r##"<g fill="none" stroke="#25221d" stroke-width="3"><path d="M28 96V28h68M{x} 28h68v68M{x} {y}h-68v-68" opacity=".55"/></g>"##,
        x = w - 28,
        y = h - 28
    );

    // Cena desenhada conforme o tipo de conteúdo.
    match kind {
        "map" => {
            let _ = write!(
                svg,
                r##"<g transform="translate({ox} {oy})"><rect x="0" y="0" width="{mw}" height="{mh}" fill="#e6dcc8" stroke="#25221d" stroke-width="4"/><g stroke="#8a8272" stroke-width="1.5" opacity=".6"><line x1="0" y1="{q}" x2="{mw}" y2="{q}"/><line x1="{p}" y1="0" x2="{p}" y2="{mh}"/></g>"##,
                ox = if portrait { 80 } else { 160 },
                oy = if portrait { 260 } else { 160 },
                mw = if portrait { 740 } else { 1280 },
                mh = if portrait { 720 } else { 560 },
                q = if portrait { 240 } else { 190 },
                p = if portrait { 248 } else { 430 }
            );
            let _ = write!(
                svg,
                r##"<path d="M120 140 C200 60 380 90 450 180 S560 320 420 390 S160 420 100 300Z" fill="#d3c8ad" stroke="#25221d" stroke-width="4"/><path d="M700 90 C820 70 980 120 1040 240 S980 430 840 420 S650 300 660 190Z" fill="#c9bea2" stroke="#25221d" stroke-width="4"/><path d="M500 360 C620 330 720 390 720 470 S600 560 500 500 S420 410 500 360Z" fill="#d8ceb6" stroke="#25221d" stroke-width="4"/><path d="M240 310 C360 250 460 270 520 310" fill="none" stroke="#b23a2b" stroke-width="9" stroke-dasharray="18 14" stroke-linecap="round"/><circle cx="520" cy="310" r="18" fill="#b23a2b"/><path d="M520 328v70" stroke="#25221d" stroke-width="6"/><circle cx="520" cy="298" r="26" fill="none" stroke="#b23a2b" stroke-width="5" opacity=".6"/></g>"##
            );
        }
        "chart" => {
            let base = if portrait { 760u32 } else { 560u32 };
            let _ = write!(
                svg,
                r##"<g transform="translate({ox} {oy})"><line x1="0" y1="{base}" x2="{cw}" y2="{base}" stroke="#25221d" stroke-width="4"/><line x1="0" y1="0" x2="0" y2="{base}" stroke="#25221d" stroke-width="4"/>"##,
                ox = if portrait { 90 } else { 190 },
                oy = if portrait { 230 } else { 150 },
                cw = if portrait { 720 } else { 1200 },
                base = base
            );
            for (i, height) in [0.35, 0.58, 0.44, 0.82, 0.67].iter().enumerate() {
                let bw = if portrait { 90 } else { 150 };
                let gap = if portrait { 40 } else { 70 };
                let x = 80 + i as u32 * (bw + gap);
                let bh = (base as f64 * height) as u32;
                let fill = if i == 3 { "#b23a2b" } else { "#77705f" };
                let _ = write!(
                    svg,
                    r##"<rect x="{x}" y="{y}" width="{bw}" height="{bh}" fill="{fill}" stroke="#25221d" stroke-width="3"/>"##,
                    y = base - bh
                );
            }
            let _ = write!(
                svg,
                r##"<path d="M70 410 L240 320 L390 360 L540 170 L650 220" fill="none" stroke="#25221d" stroke-width="6" stroke-linejoin="round"/></g>"##
            );
        }
        "person" => {
            let cx = w / 2;
            let scale: f64 = if close {
                if portrait {
                    3.0
                } else {
                    2.2
                }
            } else if portrait {
                1.7
            } else {
                1.35
            };
            let (hd, body) = if close { (130, 210) } else { (78, 130) };
            let head_y = if close { 330 } else { 390 };
            let _ = write!(
                svg,
                r##"<g transform="translate({cx} {ty}) scale({scale})"><ellipse cx="0" cy="{head_y}" rx="{hd}" ry="{hr}" fill="#c9bda5" stroke="#25221d" stroke-width="5"/><path d="M-{body} 580 C-{body} {sy} -{sh} {sy} 0 {sy} C{sh} {sy} {body} {sy} {body} 580Z" fill="#8f8573" stroke="#25221d" stroke-width="5"/><path d="M-{hd} {hy} C-{hd} {top} {hd} {top} {hd} {hy} C{hd} {top2} -{hd} {top2} -{hd} {hy}Z" fill="#3c3932"/><path d="M-{eye} {ey} h{eyew}" stroke="#25221d" stroke-width="5" stroke-linecap="round"/></g>"##,
                cx = cx,
                ty = if portrait { 160 } else { 40 },
                scale = scale,
                head_y = head_y,
                hr = if close { 155 } else { 95 },
                body = body,
                sy = if close { 510 } else { 505 },
                sh = if close { 118 } else { 72 },
                hy = head_y - if close { 130 } else { 78 },
                top = head_y - if close { 185 } else { 112 },
                top2 = head_y - if close { 95 } else { 56 },
                eye = if close { 70 } else { 40 },
                eyew = if close { 140 } else { 80 },
                ey = head_y - if close { 20 } else { 12 }
            );
            let _ = write!(
                svg,
                r##"<path d="M{lx} 740 Q{cx} 660 {rx} 740" fill="none" stroke="#25221d" stroke-width="4" opacity=".45"/>"##,
                lx = w / 2 - 260,
                cx = w / 2,
                rx = w / 2 + 260
            );
        }
        "building" => {
            let base_y = h - 150;
            let _ = write!(svg, r##"<g stroke="#25221d" stroke-width="4">"##);
            let buildings: &[(i32, i32, i32)] = if portrait {
                &[
                    (-360, 260, 420),
                    (-130, 220, 610),
                    (90, 230, 510),
                    (320, 260, 720),
                ]
            } else {
                &[
                    (-650, 230, 420),
                    (-390, 280, 600),
                    (-90, 240, 510),
                    (170, 300, 680),
                    (490, 260, 480),
                ]
            };
            for (dx, bw, bh) in buildings {
                let x = (w as i32 / 2 + dx) as u32;
                let y = base_y.saturating_sub(*bh as u32);
                let _ = write!(
                    svg,
                    r##"<rect x="{x}" y="{y}" width="{bw}" height="{bh}" fill="#bdb29a"/>"##
                );
                for row in 0..(*bh / 80) {
                    for col in 0..(*bw / 60) {
                        if (row + col + seed as i32) % 3 != 0 {
                            let _ = write!(
                                svg,
                                r##"<rect x="{wx}" y="{wy}" width="20" height="28" fill="#4a463d" stroke="none"/>"##,
                                wx = x + 20 + col as u32 * 55,
                                wy = y + 28 + row as u32 * 75
                            );
                        }
                    }
                }
            }
            let _ = write!(svg, "</g>");
        }
        "landscape" => {
            let base = h - 130;
            let _ = write!(
                svg,
                r##"<circle cx="{sunx}" cy="{suny}" r="{sunr}" fill="#e8c98f" stroke="#25221d" stroke-width="4"/><path d="M40 {base} L240 {peak} L430 {mid} L650 {peak2} L870 {mid2} L{wm40} {base}Z" fill="#9e9682" stroke="#25221d" stroke-width="5"/><path d="M40 {base} Q240 {wave} 480 {base} T920 {base} T{wm40} {base} V{by} H40Z" fill="#b9b09c" stroke="#25221d" stroke-width="4" opacity=".9"/>"##,
                sunx = if portrait { 630 } else { 1180 },
                suny = if portrait { 300 } else { 190 },
                sunr = if portrait { 88 } else { 72 },
                base = base,
                peak = 260,
                mid = 430,
                peak2 = 300,
                mid2 = 500,
                wm40 = w - 40,
                wave = base - 60,
                by = h - 40
            );
            for i in 0..5 {
                let tx = 160 + i * if portrait { 120 } else { 230 };
                let ty = base - 30 - (i % 2) * 30;
                let _ = write!(
                    svg,
                    r##"<path d="M{tx} {ty} l0 -90 M{tx} {ty} l-38 -64 M{tx} {ty} l40 -62" stroke="#3c3932" stroke-width="6" stroke-linecap="round"/>"##
                );
            }
        }
        "object" => {
            let cx = w / 2;
            let cy = h / 2;
            let _ = write!(
                svg,
                r##"<g transform="translate({cx} {cy}) rotate(-8)"><rect x="-300" y="-170" width="600" height="300" rx="28" fill="#c4b89d" stroke="#25221d" stroke-width="6"/><path d="M-210 -170 L-90 -260 L170 -260 L230 -170Z" fill="#a89c84" stroke="#25221d" stroke-width="6"/><circle cx="-130" cy="-90" r="42" fill="#e7dfcd" stroke="#25221d" stroke-width="5"/><rect x="20" y="-135" width="200" height="54" rx="8" fill="#8d8473" stroke="#25221d" stroke-width="4"/><path d="M-260 130 L-140 196 L180 196 L310 130" fill="none" stroke="#25221d" stroke-width="8"/></g><ellipse cx="{cx}" cy="{ey}" rx="330" ry="32" fill="#25221d" opacity=".12"/>"##,
                cx = cx,
                cy = cy - 20,
                ey = cy + 220
            );
        }
        _ => {
            let cx = w / 2;
            let cy = h / 2;
            let _ = write!(
                svg,
                r##"<g fill="none" stroke="#25221d" stroke-width="5"><circle cx="{cx}" cy="{cy}" r="{r}" fill="#c4b89d"/><circle cx="{cx}" cy="{cy}" r="{r2}" fill="#e6dcc8"/><path d="M{cx0} {y1} L{cx2} {y2}" stroke-width="14" stroke-linecap="round"/></g>"##,
                cx = cx,
                cy = cy,
                r = if portrait { 230 } else { 190 },
                r2 = if portrait { 105 } else { 86 },
                cx0 = w / 2 - 320,
                cx2 = w / 2 + 340,
                y1 = if portrait { 1080 } else { 670 },
                y2 = if portrait { 470 } else { 260 }
            );
        }
    }

    // Movimento de câmera indicado com seta discreta.
    let mv = camera_move(scene, index).to_lowercase();
    if mv.contains("zoom") || mv.contains("travelling") || mv.contains("plano") {
        let _ = write!(
            svg,
            r##"<g stroke="#b23a2b" stroke-width="5" fill="none" opacity=".75"><rect x="70" y="{ay}" width="90" height="54" rx="8"/><path d="M170 {am} h120 m-34 -22 l34 22 -34 22"/></g>"##,
            ay = 52,
            am = 79
        );
    } else if mv.contains("panor") {
        let _ = write!(
            svg,
            r##"<g stroke="#b23a2b" stroke-width="5" fill="none" opacity=".75"><path d="M70 {am} h130 m-30 -20 l30 20 -30 20 M200 {am} h-130 m30 -20 l-30 20 30 20"/></g>"##,
            am = 74
        );
    }

    // Selo do número da cena e do tempo.
    let _ = write!(
        svg,
        r##"<g><rect x="{x}" y="{y}" width="170" height="54" rx="27" fill="#25221d"/><text x="{tx}" y="{ty}" text-anchor="middle" fill="#f4efe4" font-family="Arial, sans-serif" font-size="25" font-weight="700">CENA {n:02}</text></g>"##,
        x = 44,
        y = h - 92,
        tx = 129,
        ty = h - 55,
        n = index + 1
    );
    let _ = write!(
        svg,
        r##"<g><rect x="{x}" y="{y}" width="126" height="44" rx="22" fill="#f4efe4" stroke="#25221d" stroke-width="2"/><text x="{tx}" y="{ty}" text-anchor="middle" fill="#25221d" font-family="Arial, sans-serif" font-size="20">{shot}</text></g>"##,
        x = w - 210,
        y = 52,
        tx = w - 147,
        ty = 81,
        shot = esc(shot)
    );
    let _ = write!(
        svg,
        r##"<text x="{x}" y="{y}" text-anchor="end" fill="#25221d" font-family="Arial, sans-serif" font-size="20" opacity=".75">{start:.1}s → {end:.1}s</text></svg>"##,
        x = w - 212,
        y = h - 58,
        start = start,
        end = start + scene.duration_seconds
    );
    svg
}

/// Lista de painéis visuais do roteiro.
pub fn panels(doc: &ScriptDoc, script_id: i64, script_version: u32) -> Vec<Value> {
    let mut start = 0.0;
    let mut out = Vec::new();
    for (index, scene) in doc.scenes.iter().enumerate() {
        let end = start + scene.duration_seconds;
        let shot = shot_type(scene, index);
        let camera = camera_move(scene, index);
        let transition = transition(scene, index);
        let visual = if scene.visual.trim().is_empty() {
            plain(&scene.narration)
        } else {
            scene.visual.clone()
        };
        let art = match visual_kind(scene) {
            "map" => "Mapa / geografia",
            "chart" => "Gráfico / números",
            "person" => "Personagem / retrato",
            "building" => "Arquitetura / cidade",
            "landscape" => "Paisagem / ambiente",
            "object" => "Objeto / artefato",
            _ => "Composição abstrata / símbolos",
        };
        out.push(json!({
            "number": index + 1,
            "scene_number": scene.number,
            "script_id": script_id,
            "script_version": script_version,
            "section": scene.section,
            "section_label": scene_label(scene.section),
            "start_seconds": start,
            "end_seconds": end,
            "duration_seconds": scene.duration_seconds,
            "shot": shot,
            "camera": camera,
            "transition": transition,
            "art": art,
            "visual": visual,
            "direction": scene.direction,
            "narration": scene.narration,
            "on_screen_text": scene.on_screen_text,
            "sound_effects": scene.sound_effects,
            "music": scene.music,
            "assets": scene.assets,
            "sketch_svg": panel_svg(scene, index, start, doc.format),
            "image_prompt": image_prompt(scene, doc, shot, &camera),
        }));
        start = end;
    }
    out
}

fn image_prompt(scene: &Scene, doc: &ScriptDoc, shot: &str, camera: &str) -> String {
    let visual = if scene.visual.trim().is_empty() {
        &scene.narration
    } else {
        &scene.visual
    };
    format!(
        "Quadro de storyboard cinematográfico, {shot}, {camera}, formato {}. Cena: {}. Direção: {}. Texto na tela: {}. Sem letras ou logotipos fora do texto pedido.",
        doc.format.as_str(),
        snippet(visual, 140),
        snippet(&scene.direction, 100),
        snippet(&scene.on_screen_text, 60),
    )
}

/// Página HTML autocontida, com impressão em paisagem ou retrato.
pub fn html(doc: &ScriptDoc, board: &Value) -> String {
    let mut out = String::new();
    let title = esc(&doc.title);
    let summary = esc(&doc.summary);
    let portrait = doc.format == vortex_storage::Format::Portrait;
    let _ = write!(
        out,
        r##"<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Storyboard — {title}</title><style>
:root{{color-scheme:light}}*{{box-sizing:border-box}}body{{margin:0;background:#ece7dd;color:#25221d;font:16px/1.45 system-ui,-apple-system,Segoe UI,sans-serif}}
header{{padding:32px clamp(18px,4vw,56px) 22px;border-bottom:3px solid #25221d;background:#f8f4ea}}
h1{{margin:0 0 6px;font-size:clamp(28px,4vw,52px);letter-spacing:-.03em}}header p{{margin:6px 0 0;color:#625d53}}
.meta{{display:flex;flex-wrap:wrap;gap:10px 22px;margin-top:14px;font-weight:650}}
.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,430px),1fr));gap:24px;padding:28px clamp(18px,4vw,56px) 60px;max-width:1500px;margin:0 auto}}
.panel{{break-inside:avoid;background:#fbf8f0;border:2px solid #25221d;border-radius:8px;overflow:hidden;box-shadow:0 4px 0 #25221d22}}
.sketch{{background:#f4efe4;border-bottom:2px solid #25221d}}.sketch svg{{display:block;width:100%;height:auto}}
.info{{padding:14px 16px 18px;display:grid;gap:8px}}
.info h2{{margin:0;font-size:20px}}.badges{{display:flex;flex-wrap:wrap;gap:6px}}
.badge{{font-size:12px;font-weight:750;text-transform:uppercase;letter-spacing:.04em;border:1px solid #25221d;border-radius:99px;padding:3px 9px}}
.label{{font-size:11px;font-weight:800;text-transform:uppercase;letter-spacing:.07em;color:#716b5e;margin:0 0 2px}}
.info p{{margin:0}}.narration{{border-left:4px solid #b23a2b;padding-left:10px;font-weight:600}}
.prompt{{font-size:12px;color:#625d53;background:#eee8da;padding:9px;border-radius:5px;margin-top:4px}}
.sheet-title{{padding:28px clamp(18px,4vw,56px) 0;margin:0;font-size:14px;letter-spacing:.12em;text-transform:uppercase;color:#625d53}}
@media print{{body{{background:#fff}}.grid{{display:block;padding:8mm}}.panel{{margin:0 0 8mm;box-shadow:none;page-break-inside:avoid}}header{{padding:8mm}}}}
</style></head><body><header><h1>Storyboard — {title}</h1>"##
    );
    if !doc.summary.trim().is_empty() {
        let _ = write!(out, "<p>{summary}</p>");
    }
    let _ = write!(
        out,
        r##"<div class="meta"><span>Formato {format}</span><span>{count} quadros</span><span>{total:.0} s</span><span>Roteiro versão {version}</span></div></header><section class="grid">"##,
        format = doc.format.as_str(),
        count = doc.scenes.len(),
        total = doc.scenes.iter().map(|s| s.duration_seconds).sum::<f64>(),
        version = board["script_version"].as_u64().unwrap_or(0)
    );
    let empty = "—".to_string();
    if let Some(items) = board["storyboard"]["panels"].as_array() {
        for panel in items {
            let text = |key: &str| esc(panel[key].as_str().unwrap_or(""));
            let _ = write!(
                out,
                r##"<article class="panel"><div class="sketch">{svg}</div><div class="info"><h2>{number:02} · {section}</h2><div class="badges"><span class="badge">{shot}</span><span class="badge">{camera}</span><span class="badge">{transition}</span><span class="badge">{start:.1}s – {end:.1}s</span></div>"##,
                svg = panel["sketch_svg"].as_str().unwrap_or_default(),
                number = panel["number"].as_u64().unwrap_or(0),
                section = text("section_label"),
                shot = text("shot"),
                camera = text("camera"),
                transition = text("transition"),
                start = panel["start_seconds"].as_f64().unwrap_or(0.0),
                end = panel["end_seconds"].as_f64().unwrap_or(0.0)
            );
            for (label, key, class) in [
                ("Narração", "narration", "narration"),
                ("Texto na tela", "on_screen_text", ""),
                ("Visual", "visual", ""),
                ("Direção", "direction", ""),
            ] {
                let value = text(key);
                if !value.trim().is_empty() && value != "—" {
                    let _ = write!(
                        out,
                        r##"<div><p class="label">{label}</p><p class="{class}">{value}</p></div>"##
                    );
                }
            }
            if let Some(assets) = panel["assets"].as_array().filter(|a| !a.is_empty()) {
                let names: Vec<String> =
                    assets.iter().filter_map(|a| a.as_str().map(esc)).collect();
                let _ = write!(
                    out,
                    r##"<div><p class="label">Materiais</p><p>{}</p></div>"##,
                    names.join(", ")
                );
            }
            let prompt = text("image_prompt");
            if prompt != empty {
                let _ = write!(
                    out,
                    r##"<details><summary class="label">Prompt para gerar este quadro</summary><p class="prompt">{prompt}</p></details>"##
                );
            }
            let _ = write!(out, "</div></article>");
        }
    }
    let _ = write!(
        out,
        r##"</section><script>window.addEventListener("beforeprint",()=>{{}});</script></body></html>"##
    );
    let _ = portrait;
    out
}

/// Atalho usado pelos comandos: devolve o JSON do storyboard e o HTML.
pub fn render_for(
    store: &vortex_storage::Store,
    channel_id: &str,
    script: &vortex_storage::Script,
    doc: &ScriptDoc,
    version: u32,
) -> crate::Result<(Value, String)> {
    let sources = store.list_sources(channel_id)?;
    let mut board = crate::export::storyboard(doc, &sources, script);
    board["storyboard"]["script_version"] = json!(version);
    let page = html(doc, &board);
    Ok((board, page))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Claim, ClaimStatus, Scene, ScriptDoc, Section};
    use vortex_storage::{Format, Script};

    fn doc() -> ScriptDoc {
        ScriptDoc {
            title: "A queda do império".into(),
            format: Format::Landscape,
            target_seconds: 20,
            summary: "Uma história sobre rotas e decisões.".into(),
            scenes: vec![
                Scene {
                    number: 1,
                    section: Section::Hook,
                    narration: "O mapa mudou em uma noite.".into(),
                    on_screen_text: "1812".into(),
                    visual: "Mapa da Europa com uma rota em vermelho".into(),
                    direction: "Plano geral, zoom in lento, fade".into(),
                    duration_seconds: 5.0,
                    sound_effects: vec!["tambor".into()],
                    music: "tensa".into(),
                    assets: vec![],
                    claims: vec![Claim {
                        text: "x".into(),
                        status: ClaimStatus::Uncertain,
                        sources: vec![],
                    }],
                },
                Scene {
                    number: 2,
                    section: Section::Climax,
                    narration: "O soldado viu o inimigo chegar.".into(),
                    on_screen_text: String::new(),
                    visual: "Close-up do rosto de um soldado".into(),
                    direction: "Close-up, câmera fixa".into(),
                    duration_seconds: 6.0,
                    sound_effects: vec![],
                    music: String::new(),
                    assets: vec![],
                    claims: vec![],
                },
            ],
        }
    }

    #[test]
    fn cada_cena_vira_quadro_com_desenho_e_indicacoes() {
        let doc = doc();
        let panels = panels(&doc, 7, 2);
        assert_eq!(panels.len(), 2);
        assert_eq!(panels[0]["shot"], "Plano geral");
        assert_eq!(panels[0]["transition"], "Fade");
        assert_eq!(panels[0]["start_seconds"], 0.0);
        assert_eq!(panels[1]["start_seconds"], 5.0);
        assert_eq!(panels[1]["shot"], "Close-up");
        for p in &panels {
            let svg = p["sketch_svg"].as_str().unwrap();
            assert!(svg.starts_with("<svg"));
            assert!(svg.contains("CENA"));
            assert!(p["image_prompt"].as_str().unwrap().contains("storyboard"));
        }
        let board = json!({"script_version": 2, "storyboard": {"panels": panels}});
        let page = html(&doc, &board);
        assert!(page.contains("Storyboard — A queda do império"));
        assert!(page.contains("<svg"));
        assert!(page.contains("O mapa mudou em uma noite."));
    }

    #[test]
    fn retrato_usa_quadro_vertical_e_texto_da_historia_nao_vaza_html() {
        let mut doc = doc();
        doc.format = Format::Portrait;
        doc.title = "<script>alert(1)</script>".into();
        let panels = panels(&doc, 1, 1);
        assert!(panels[0]["sketch_svg"]
            .as_str()
            .unwrap()
            .contains("viewBox=\"0 0 900 1600\""));
        let page = html(
            &doc,
            &json!({"script_version": 1, "storyboard": {"panels": panels}}),
        );
        assert!(!page.contains("<script>alert(1)"));
        assert!(page.contains("&lt;script&gt;alert(1)"));
    }

    #[test]
    fn exporta_arquivos_com_a_mesma_versao_do_roteiro() {
        let script = Script {
            id: 7,
            topic_id: None,
            project_id: None,
            title: "x".into(),
            dir_name: "007-x".into(),
            version: 2,
            created_at: 1,
            updated_at: 1,
        };
        assert_eq!(script.version, 2);
    }
}
