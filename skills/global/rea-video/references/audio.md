# Som: o que dá para afirmar no Vortex

Adaptado de rea-video (Apache-2.0), com os limites do Vortex.

## O que o Vortex mede

- **Fala:** transcrição (quando a referência foi transcrita com o ouvinte); palavras por minuto; texto por plano.
- **Volume:** loudness integrado em LUFS e variação; silêncio abaixo de -40 dB.
- Nada disso diz se a voz é TTS ou humana, nem se a música é de banco ou IA, nem o timbre.

## O que o Vortex não faz

- **Não ouve.** Não há reprodução de áudio para o agente nem separação de faixas (voz/música/efeitos) no aplicativo.
- Logo: **não preencha** `sound.music`, `sound.effects` ou `sound.ambience` no Blueprint. O aplicativo recusa (`no_evidence`). Vão para `unknowns`.

## O que dá para escrever em `sound`

- `narration`: conteúdo e ritmo da fala observados na transcrição (ex.: "fala masculina em primeira pessoa, 180 palavras por minuto; mais rápida no gancho"), sem afirmar timbre.
- `sync`: se o corte coincide com começo/fim de frase da transcrição (compare tempos dos planos com os segmentos).
- Se não há transcrição: deixe `sound` vazio e diga em `unknowns` "sem transcrição; transcrever a referência com o ouvinte".

## Se o usuário disser como é o som

Aí dá para registrar como informação do usuário ("o usuário descreveu BGM de suspense, 110 BPM") e sugerir a confirmação, desde que fique claro que veio do usuário e não foi medido.

## Orientações de origem (rea-video) para perguntar/confirmar

| Formato | Voz | Música | Efeitos |
|---|---|---|---|
| Clipe/音乐 MV (canção) | canção | provavelmente gerada por IA (Suno etc.), confirmar | biblioteca |
| Vídeo de IA com som nativo | gerada pelo modelo de vídeo | adicionada depois | gerada pelo modelo |
| Filmagem | voz real na hora ou dublagem | biblioteca/banco | som ambiente |
| Narração + trilha | TTS ou voz humana (não dá para decidir sem ouvir) | banco com mais frequência, mas IA (Suno) também é comum | biblioteca |
| Só trilha | — | banco | biblioteca |

Truques para confirmar música: etiqueta de música da plataforma (nome da canção = banco; "som original do autor" pode ser IA em MV); reconhecimento musical (Shazam/ACRCloud); letra que descreve exatamente o produto/personagem (indica música feita sob medida). Nenhum sinal isolado é certeza: escreva "tendência a ..., a confirmar".

## No plano de refazer

- Voz: no Vortex, a narração pode ser gerada com as vozes instaladas (Voicebox, Qwen, Kokoro, Piper) ou gravada pelo usuário; a escolha depende do estilo.
- Música e efeitos: o aplicativo não gera trilha; a produção precisa receber a trilha (usuário/banco) ou usar uma cena/silêncio. Registre em `unknowns` quando isso bloquear a fidelidade do som.
