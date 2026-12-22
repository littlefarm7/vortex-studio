use crate::{fail, measure::round, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Transcript {
    pub segments: Vec<Segment>,
}

impl Transcript {
    /// Lê SRT, VTT ou o JSON do Whisper.
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim_start_matches('\u{feff}').trim();
        let mut segments = if text.starts_with('{') {
            whisper(text)
        } else {
            subtitles(text)
        };
        segments.retain(|s| !s.text.is_empty() && s.end > s.start);
        if segments.is_empty() {
            return fail(
                "invalid_transcript",
                "O arquivo não tem falas com tempo. Use uma legenda .srt ou .vtt, ou o .json do Whisper.",
            );
        }
        Ok(Self { segments })
    }

    pub fn words(&self) -> usize {
        self.segments
            .iter()
            .map(|s| s.text.split_whitespace().count())
            .sum()
    }

    /// Palavras por minuto de fala, sem contar as pausas entre legendas.
    pub fn words_per_minute(&self) -> f64 {
        let spoken: f64 = self.segments.iter().map(|s| s.end - s.start).sum();
        round(self.words() as f64 / (spoken / 60.0))
    }

    /// Falas que começam no intervalo.
    pub fn between(&self, start: f64, end: f64) -> String {
        self.segments
            .iter()
            .filter(|s| s.start >= start && s.start < end)
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn whisper(text: &str) -> Vec<Segment> {
    let json: Value = serde_json::from_str(text).unwrap_or_default();
    json["segments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(Segment {
                start: round(s["start"].as_f64()?),
                end: round(s["end"].as_f64()?),
                text: s["text"].as_str()?.trim().into(),
            })
        })
        .collect()
}

fn subtitles(text: &str) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    let mut previous_lines: Vec<String> = vec![];
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((start, end)) = line.split_once("-->") else {
            continue;
        };
        let end = end.split_whitespace().next().unwrap_or_default();
        let (Some(start), Some(end)) = (timestamp(start), timestamp(end)) else {
            continue;
        };
        let mut current = Vec::new();
        while let Some(line) = lines.next_if(|l| !l.trim().is_empty() && !l.contains("-->")) {
            let clean = strip_tags(line);
            if !clean.is_empty() {
                current.push(clean);
            }
        }
        // Legendas automáticas repetem a linha anterior enquanto a nova aparece.
        let fresh: Vec<&str> = current
            .iter()
            .filter(|l| !previous_lines.contains(l))
            .map(String::as_str)
            .collect();
        if !fresh.is_empty() {
            segments.push(Segment {
                start,
                end,
                text: fresh.join(" "),
            });
        }
        if !current.is_empty() {
            previous_lines = current;
        }
    }
    segments
}

/// `01:02:03,450`, `02:03.450` ou `3.4`.
fn timestamp(text: &str) -> Option<f64> {
    let mut seconds = 0.0;
    for part in text.trim().replace(',', ".").split(':') {
        seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(round(seconds))
}

fn strip_tags(line: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in line.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&nbsp;", " ")
        .trim()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_common_formats() {
        let srt = "1\r\n00:00:01,000 --> 00:00:03,000\r\nOlá, <i>mundo</i>\r\nde novo\r\n\r\n2\r\n00:01:00,500 --> 00:01:02,500\r\nFim\r\n";
        let t = Transcript::parse(srt).unwrap();
        assert_eq!(t.segments[0].text, "Olá, mundo de novo");
        assert_eq!(t.segments[1].start, 60.5);
        assert_eq!(t.words_per_minute(), 75.0);
        assert_eq!(t.between(0.0, 30.0), "Olá, mundo de novo");

        let auto = "WEBVTT\nKind: captions\n\n00:01.000 --> 00:02.000 align:start\n \no gelo<00:01.5><c> recuou</c>\n\n00:02.000 --> 00:02.010\no gelo recuou\n\n00:02.010 --> 00:04.000\no gelo recuou\ne a rota abriu\n";
        let t = Transcript::parse(auto).unwrap();
        let text: Vec<_> = t.segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(text, ["o gelo recuou", "e a rota abriu"]);

        let json = r#"{"segments":[{"start":0.0,"end":1.5,"text":" Oi "}]}"#;
        assert_eq!(Transcript::parse(json).unwrap().segments[0].text, "Oi");
        assert!(Transcript::parse("texto qualquer").is_err());
    }
}
