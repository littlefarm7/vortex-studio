# 0004. Narração natural no computador do usuário

**Decisão:** o aplicativo instala, a pedido do usuário, dois narradores de código aberto: Kokoro e Qwen3-TTS. As vozes do sistema, o Piper e as gravações continuam disponíveis.
**Data:** 22/12/2026. **Estado:** aceita; o narrador principal passou a ser o Voicebox (ADR 0011).

## Opções comparadas

Mesmo texto em português do Brasil, em um computador com 4 núcleos e sem placa de vídeo.

| Narrador | Licença do modelo | 1 min de fala | Situação |
|---|---|---|---|
| Kokoro 82M | Apache 2.0 | cerca de 15 s | Escolhido: rápido e leve |
| Qwen3-TTS 0.6B | Apache 2.0 | de 3 a 4 min | Escolhido: mais entonação e voz própria |
| Chatterbox pt-BR | MIT | de 3,5 a 5 min | Abandonado pelos autores |
| Supertonic 3 | OpenRAIL | cerca de 15 s | Abandonado pelos autores; licença com restrições de uso |

A comparação mediu pronúncia, por transcrição automática, variação de tom e tempo. A naturalidade é julgada pelo usuário, ouvindo.

## Como funciona

1. **Instalação isolada.** Python, bibliotecas e modelos ficam na pasta `narrator/`, dentro dos dados do aplicativo. O Python do sistema não é alterado.
2. **Origem conferida.** O instalador `uv` e os modelos têm versão, tamanho e SHA-256 fixos no código. As versões das bibliotecas também são fixas, menos o PyTorch, que depende da placa de vídeo.
3. **Sem internet ao narrar.** O texto não sai do computador.
4. **Um processo por renderização.** O modelo é carregado uma vez e gera todas as cenas. Se parar no meio, as falas prontas são aproveitadas.
5. **Falhas do modelo.** Uma fala curta ou longa demais para o texto é gerada de novo, até três vezes.
6. **Voz constante.** O Qwen usa um áudio de referência. Os que acompanham o aplicativo foram criados por descrição.

## Clonagem de voz

O modelo consegue imitar uma voz a partir de uma gravação. O aplicativo não oferece isso, para evitar o uso da voz de alguém sem consentimento. Quem quer a própria voz pode gravar as cenas.

## Consequências

- O Qwen ocupa cerca de 4 GB, ou mais com placa NVIDIA. O criador de vozes ocupa outros 4,5 GB.
- No Mac, o Qwen usa o processador. A aceleração da Apple não foi testada.
- O PyTorch não tem mais versões para Mac com processador Intel; nele, o Qwen não deve instalar.
