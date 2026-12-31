# Formato da resposta de engenharia reversa

Adaptado de rea-video (Apache-2.0). Use em português do Brasil, direto, sem elogios.

## Estrutura

1. **Veredito em uma frase** — como o vídeo foi feito, com proporções aproximadas por tipo de base e o pacote.
2. **Conteúdo e personagens** — duas ou três linhas.
3. **Tabela de planos** (um por plano):

| Tempo | O que se vê | Base (confiança) | Evidência | Pacote | Material | Refazer no Vortex |
|---|---|---|---|---|---|---|
| 0:00–0:02,5 | close do rosto; mão com 6 dedos em 1,2 s | IA (alta) | deformação na mão; textura de pele lisa demais; 24→30 fps | legenda branca embaixo; título "..." no topo | referência visual: rosto novo | generated-media com referência |
| 0:02,5–0:05 | cartela preta com contador | código (alta) | fundo liso, número vetorial, sem textura | selo laranja no canto | nenhum | camadas counter + text |

O que se vê é só o que o quadro mostra. Medidas e deduções vão na coluna Evidência. Em "Base (confiança)" use os nomes de `taxonomia.md`; em "Material" use "material real do usuário: ...", "referência visual: ...", "buscar banco: ..." ou "nenhum". Em "Refazer no Vortex" seja específico (camada, técnica, ferramenta ou "o usuário fornece").

4. **Pacote de edição** — legendas (posição, cores, contorno, fundo, animação, por plano se mudar), títulos/selos/stickers/PiP, camadas fixas, tempos de entrada e saída.
5. **Som** — só o que veio da transcrição/medidas (conteúdo, palavras por minuto, sincronia com cortes). O resto vai em Incertezas.
6. **Materiais reais para fornecer** — lista curta do que o usuário precisa entregar.
7. **Como refazer** — agrupado por rota (código/camadas prontas, material do usuário, gravação, IA permissionada). Diga o que depende de custo/autorização. Para IA, não gere antes de o usuário pedir.
8. **Incertezas e como confirmar** — o que ficou a confirmar.

## Versão curta

Se o usuário só perguntar "é IA?" ou "como foi feito?", a frase de veredito + tabela de planos (ou os planos mais importantes) + uma linha de incertezas bastam. Não despeje Markdown longo se a pergunta é simples.

## Quando gravar no molde

Se o pedido incluir criar/atualizar o molde do canal, siga a Skill `video-blueprint` e grave com `save_blueprint`, preenchendo também `shots` e `materials`. Na resposta, diga que o molde virou Skill do canal e que não é preciso criar outra Skill.

## O que nunca entra na resposta

- Números inventados de medidas que o aplicativo não deu.
- "Música épica em 120 BPM" quando você não ouviu.
- Afirmação de que um material real pode ser gerado por IA.
- Conteúdo da obra original (personagens, falas, marca, texto) além do necessário para identificar o estilo.
