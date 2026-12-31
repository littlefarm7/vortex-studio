//! Estudo de uma referência em um passo só.
//!
//! Antes, o agente pedia a folha, esperava, pedia uma tira, esperava, e assim por
//! diante, pensando entre cada uma. Aqui tudo é visto ao mesmo tempo, uma única vez.

use crate::{context::cut, tools::parse, Agent};
use futures_util::{future::join_all, stream, StreamExt};
use serde::Deserialize;
use vortex_model_router::ToolCall;
use vortex_video_analysis as video;

/// Espaço de cada referência na resposta. Um modelo pequeno recebe pouco, nunca nada.
fn share(limit: usize, count: usize) -> usize {
    ((limit - (limit / 4).min(1_500)) / count.max(1)).max(600)
}

/// Referências vistas ao mesmo tempo. Cada uma faz três consultas.
const TOGETHER: usize = 3;
/// Tamanho da ficha curta, usada quando muitas referências não cabem inteiras.
const SHORT: usize = 1_800;
/// Quadros extras que o agente pode pedir de cada referência, por pedido do usuário.
const EXTRA: u32 = 2;

const WHOLE: &str = "Descreva o estilo de edição deste vídeo com evidências: 1) para cada trecho ou plano, a base da imagem \
(filmagem, vídeo por IA, avatar, 3D, animação 2D, código/template, captura de tela, foto com movimento, estático ou filme), o sinal visto que sustenta isso e a confiança (alta, média, baixa ou a confirmar); \
2) o que a edição pôs por cima: legendas, títulos, selos, setas, molduras, stickers e PiP; 3) o que se repete, em que posição e tamanho aproximado; \
4) os tipos de tela que existem e em que ordem; 5) a função de cada trecho: prender, situar, explicar, provar, virar, concluir ou chamar para ação; \
6) materiais reais do usuário (capturas, fotos, gravações) e referências visuais. Seja direto; descreva só o que está visível e não elogie.";
const MOTION: &str = "Para cada tira, diga com tempos aproximados: o que se move, de onde para onde e em quanto tempo; como textos, selos e outros elementos do pacote entram e saem; \
se a câmera se move; e qual é a transição, se houver troca de cena (corte seco, fusão, fade, wipe, deslize, zoom, glitch). O que não mudar, diga que está parado. \
Se houver fala na transcrição, diga se o corte parece cair no começo ou no fim da frase.";
const DETAIL: &str = "Meça, sem elogiar. Para cada elemento de texto ou gráfico: posição e tamanho em % do quadro (x, y, largura, altura), \
tipo de fonte, peso, altura da letra em % do menor lado, cor em hexadecimal, contorno, sombra e fundo. Diga quais elementos são base e quais são pacote de edição. \
Depois, descreva a iluminação, a composição, a textura da imagem e se há material real do usuário (print, foto, gravação) incorporado ou referência visual.";

#[derive(Deserialize)]
struct Study {
    /// Vazio: todas as do canal.
    #[serde(default)]
    ids: Vec<i64>,
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Agent {
    pub(crate) async fn study_references(
        &self,
        channel_id: &str,
        call: &ToolCall,
        limit: usize,
    ) -> Result<String, String> {
        let mut ids = parse::<Study>(call)?.ids;
        let all = self.store().list_video_refs(channel_id).map_err(text)?;
        let everything = ids.is_empty();
        let mut skipped = vec![];
        if everything {
            for r in all.iter().rev() {
                if r.file.is_some() {
                    ids.push(r.id);
                } else {
                    skipped.push(format!("[{}] {}: falta o arquivo de vídeo", r.id, r.title));
                }
            }
        }
        let mut once = std::collections::HashSet::new();
        ids.retain(|id| once.insert(*id));
        if ids.is_empty() {
            return Err("O canal não tem referências com arquivo de vídeo. O usuário pode adicionar em Referências.".into());
        }
        // Medir usa todo o processador: uma de cada vez. Uma com defeito não para as outras.
        let mut good = vec![];
        for id in ids {
            let r = self.store().get_video_ref(channel_id, id).map_err(text)?;
            if r.measurements.is_none() {
                if let Err(e) = video::analyze(&self.store, channel_id, id, &|_| {}).await {
                    skipped.push(format!("[{id}] {}: {e}", r.title));
                    continue;
                }
            }
            good.push((id, r.title));
        }
        let seen: Vec<_> = stream::iter(good)
            .map(|(id, title)| async move {
                let (seen, ()) =
                    tokio::join!(self.study(channel_id, id), self.listen(channel_id, id));
                (id, title, seen)
            })
            .buffered(TOGETHER)
            .collect()
            .await;
        let mut studied = vec![];
        for (id, title, seen) in seen {
            match seen {
                Ok(seen) => studied.push((id, seen)),
                Err(e) => skipped.push(format!("[{id}] {title}: {e}")),
            }
        }
        if studied.is_empty() {
            return Err(format!(
                "Nenhuma referência foi estudada.\n{}",
                skipped.join("\n")
            ));
        }
        // Todas entram no molde: se não couberem inteiras, cada uma vira uma ficha curta.
        let share = share(limit, studied.len());
        let fits = studied
            .iter()
            .all(|(_, s)| s.chars().count() <= share * 2 / 3);
        if !fits && studied.len() > 1 {
            studied = stream::iter(studied)
                .map(|(id, seen)| async move { (id, self.shorten(channel_id, id, seen).await) })
                .buffered(TOGETHER * 2)
                .collect()
                .await;
        }
        let mut out = String::new();
        for (id, seen) in &studied {
            // As medidas ocupam até um terço: a lista de planos pode ser longa.
            out.push_str(&self.describe_reference(channel_id, *id, share / 3)?);
            out.push('\n');
            out.push_str(&cut(seen, share * 2 / 3));
            out.push_str("\n\n");
        }
        let numbers: Vec<String> = studied.iter().map(|(id, _)| id.to_string()).collect();
        self.studied
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(studied.iter().map(|(id, _)| *id));
        if !skipped.is_empty() {
            out.push_str(&format!(
                "Ficaram de fora, avise o usuário:\n{}\n\n",
                skipped.join("\n")
            ));
        }
        out.push_str(&format!(
            "Estudo completo: {} referências, {}. Grave agora com save_blueprint, unindo todas. O que não apareceu aqui vai para unknowns.",
            studied.len(),
            numbers.join(", ")
        ));
        let blueprints = self.store().list_blueprints(channel_id).map_err(text)?;
        if let Some(mold) = blueprints.iter().find(|b| everything && b.is_mold) {
            out.push_str(&format!(
                " O canal já tem o molde [{}] {}: envie id {} para melhorar esse mesmo molde.",
                mold.id, mold.title, mold.id
            ));
        }
        Ok(out)
    }

    /// Mede o ritmo da fala. Sem o ouvinte instalado, só não há esse dado.
    async fn listen(&self, channel_id: &str, id: i64) {
        if let Some(listener) = self.studio.as_ref().and_then(|s| s.narrator.listener()) {
            video::listen(&self.store, channel_id, id, &listener).await;
        }
    }

    /// Ficha curta de um estudo, guardada junto dele. Sem resposta, vale o estudo cortado.
    async fn shorten(&self, channel_id: &str, id: i64, seen: String) -> String {
        if let Some(short) = video::short_study(&self.store, channel_id, id) {
            return short;
        }
        let what = format!("Resuma as notas abaixo, sobre o estilo de edição de um vídeo, em até {SHORT} caracteres. \
Mantenha os valores exatos: posições em %, tamanhos, cores, fontes, tempos, evidências e confiança de cada base. \
Ordem: base da imagem por plano (filmagem, IA, 3D, código, captura de tela, estático...), pacote de edição e elementos fixos, movimento e transições, ritmo e função dos trechos, materiais reais, técnicas que só este vídeo usa. Corte elogios e repetições.");
        match self.look_at(&what, &seen, vec![]).await {
            Ok(short) => {
                let _ = video::save_short_study(&self.store, channel_id, id, &short);
                short
            }
            Err(_) => seen,
        }
    }

    async fn study(&self, channel_id: &str, id: i64) -> Result<String, String> {
        if let Some(text) = video::saved_study(&self.store, channel_id, id) {
            // O vídeo pode ter sido medido de novo desde então.
            self.store()
                .mark_frames_viewed(channel_id, id)
                .map_err(|e| e.to_string())?;
            return Ok(text);
        }
        let points = video::study_points(&self.store, channel_id, id).map_err(|e| e.to_string())?;
        let whole = async {
            let (sheet, labels) = video::overview(&self.store, channel_id, id, 20)
                .await
                .map_err(|e| e.to_string())?;
            let what = format!("A imagem é uma folha com quadros do vídeo inteiro, da esquerda para a direita e de cima para baixo. Na ordem: {}.", labels.join("; "));
            self.look_at(&what, WHOLE, vec![sheet]).await
        };
        let motion = async {
            let strips = join_all(points.motion.iter().map(|(start, seconds)| {
                video::motion(&self.store, channel_id, id, *start, *seconds)
            }))
            .await;
            let (mut images, mut times) = (vec![], vec![]);
            for (i, strip) in strips.into_iter().enumerate() {
                let (image, at) = strip.map_err(|e| e.to_string())?;
                let first = at.first().copied().unwrap_or_default();
                let last = at.last().copied().unwrap_or_default();
                images.push(image);
                times.push(format!("tira {}: de {first:.1} a {last:.1} s", i + 1));
            }
            let what = format!("Cada imagem é uma tira com 8 instantes seguidos de um vídeo, da esquerda para a direita e de cima para baixo. {}.", times.join("; "));
            self.look_at(&what, MOTION, images).await
        };
        let detail = async {
            let images = video::moments(&self.store, channel_id, id, &points.details)
                .await
                .map_err(|e| e.to_string())?;
            let times: Vec<String> = points.details.iter().map(|t| format!("{t:.1}")).collect();
            let what = format!(
                "As imagens são quadros de um vídeo nos segundos {}, nesta ordem.",
                times.join(", ")
            );
            self.look_at(&what, DETAIL, images).await
        };
        let (whole, motion, detail) = tokio::join!(whole, motion, detail);
        let parts = [
            ("O vídeo inteiro", whole),
            ("Movimento", motion),
            ("Detalhes", detail),
        ];
        if let [(_, Err(e)), (_, Err(_)), (_, Err(_))] = &parts {
            return Err(e.clone());
        }
        let complete = parts.iter().all(|(_, p)| p.is_ok());
        let whole = parts
            .into_iter()
            .map(|(title, part)| match part {
                Ok(text) => format!("## {title}\n{}", text.trim()),
                Err(e) => format!("## {title}\nNão foi visto: {e}"),
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        self.store()
            .mark_frames_viewed(channel_id, id)
            .map_err(|e| e.to_string())?;
        // Um estudo pela metade não fica guardado: na próxima vez, tenta de novo.
        if complete {
            let _ = video::save_study(&self.store, channel_id, id, &whole);
        }
        Ok(whole)
    }

    /// Pergunta ao modelo com visão.
    pub(crate) async fn look_at(
        &self,
        what: &str,
        question: &str,
        images: Vec<Vec<u8>>,
    ) -> Result<String, String> {
        let prompt = format!(
            "{what} Descreva só o que está visível. Se algo não puder ser visto, diga isso. \
Responda em português, citando o número ou o segundo.\n\n{question}"
        );
        let model = self.vision.as_deref().unwrap_or(self.model.as_ref());
        let answer = model.look(&prompt, images).await.map_err(|e| {
            format!("Não foi possível ver os quadros. {e} O usuário pode escolher um modelo com visão em Modelos de IA.")
        })?;
        if answer.trim().is_empty() {
            return Err("O modelo com visão não respondeu.".into());
        }
        Ok(answer)
    }

    /// Impede que o agente olhe a mesma referência sem parar.
    pub(crate) fn count_look(&self, id: i64) -> Result<(), String> {
        let mut looks = self.looks.lock().unwrap_or_else(|e| e.into_inner());
        let count = looks.entry(id).or_default();
        if *count >= EXTRA {
            return Err(format!("A referência {id} já foi vista o suficiente neste pedido. Use o que já sabe, grave com save_blueprint e registre o que faltou em unknowns."));
        }
        *count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_reference_gets_room() {
        assert_eq!(super::share(40_000, 1), 38_500);
        assert_eq!(super::share(40_000, 10), 3_850);
        assert_eq!(super::share(1_000, 1), 750);
        assert_eq!(super::share(1_000, 9), 600);
    }
}
