# Engenharia reversa de vídeo (rea-video)

Objetivo: responder com precisão **como um vídeo foi feito**, plano a plano, e **o que é preciso para refazê-lo** — separando o que foi visto do que foi deduzido. O método vem do projeto aberto [rea-video](https://github.com/JuneYaooo/rea-video) (Apache-2.0), adaptado às ferramentas do Vortex: aqui não há CLI `rea-video`, e sim `get_reference`, `study_references`, `view_frames` e `save_blueprint`.

Use esta Skill quando o pedido for "como este vídeo foi feito?", "é IA?", "que técnica/material/ferramenta usa?", "como faço um assim?", uma análise plano a plano ou uma revisão de molde. Para criar ou atualizar o molde do canal, siga também a Skill `video-blueprint`.

## O que entregar

1. **Veredito em uma frase:** como o vídeo foi feito, em proporção aproximada por tipo de base (ex.: "60% IA, 30% código, 10% captura de tela real; pacote de legendas e títulos por cima").
2. **Conteúdo e personagens:** em duas ou três linhas, o que o vídeo mostra e quais são os personagens, cenários e objetos recorrentes.
3. **Tabela de planos**, um por plano, com: tempo, o que se vê, base (com confiança), evidência, pacote de edição, material real necessário e rota de refazer (modelo em `references/saida.md`).
4. **Pacote de edição:** legendas (posição, estilo, animação, duração), títulos, selos, stickers/GIF, PiP, camadas fixas e como entram e saem.
5. **Som:** o que o aplicativo mediu (fala transcrita, palavras por minuto, volume, silêncio) e o que **não** dá para afirmar sem ouvir (trilha, efeitos, ambiência).
6. **Materiais reais x referências:** o que o usuário precisa fornecer em arquivo (gravações, capturas, fotos, logos) e o que é só referência visual para gerar por IA ou desenhar.
7. **Como refazer no Vortex:** agrupe por rota (camadas prontas/código, material do usuário, geração por IA, gravação) e diga o que depende de autorização ou custo.
8. **Incertezas:** o que ficou "a confirmar" e como confirmar.

Responda em português do Brasil, direto, sem elogios e sem Markdown pesado no chat quando o pedido for conversa.

## Ferramentas

- **`get_reference`** — sem id, lista as referências; com id, devolve duração, resolução, planos com tempos e transcrição, paleta, brilho, contraste, saturação, movimento, volume e fala.
- **`study_references`** — mede o que faltar e olha cada referência com o modelo de visão: uma folha do vídeo inteiro, tiras de movimento e quadros grandes. O resultado fica guardado; chame uma vez antes de concluir.
- **`view_frames`** — tira uma dúvida que o estudo não respondeu (até 2 vezes por referência no mesmo pedido): folha do vídeo inteiro, até 6 quadros grandes em segundos escolhidos, ou uma tira de 8 instantes a partir de `motion_at` para ver animação e transição.
- **`save_blueprint` / `get_blueprint`** — gravam e leem o molde (Blueprint) do canal e a Skill de produção dele.
- **`compare_style`** — compara um vídeo produzido com o molde.
- Skills de produção: `video-production` (camadas prontas), `code-scenes` (3D, canvas, D3, SVG, shader), `generated-media` (Muse para imagem/vídeo por IA), `content-packaging` (títulos, capas, descrição), `scriptwriting` e `channel-research`.

**Limites do Vortex que você não pode esconder:**

- Você vê quadros e tiras, não assiste ao vídeo com som. **Não ouve** trilha, efeitos, ambiência nem timbre de voz.
- As medidas de corte, cor e movimento são objetivas; a classificação da base (filmagem x IA x 3D...) é uma **inferência sua** a partir do que viu, com confiança.
- Sem transcrição, não afirme o que é falado; sem quadros vistos, não descreva a imagem (o aplicativo recusa `save_blueprint` nesses casos).

## 1. Ver antes de concluir

1. Chame `study_references` (sem ids para o canal inteiro, ou com os ids citados). Leia primeiro as medidas e a lista de planos de `get_reference`; depois as descrições do estudo.
2. Se o estudo não respondeu a uma dúvida sobre um plano específico, use `view_frames` com `seconds` ou `frames` e uma pergunta objetiva. Para movimento, entrada de texto ou transição, peça `motion_at`.
3. Se o modelo não conseguir ver as imagens, diga isso no começo e **não** escolha entre filmagem, IA, 3D, 2D e filme: escreva "a confirmar" com o que as medidas e a transcrição permitem dizer.
4. Só descreva quadro que foi visto. O que foi deduzido leva "dedução" ou "a confirmar" e o motivo.

## 2. Separar a base do pacote

**Base** é o que preenche o quadro: filmagem, IA, avatar, 3D, animação 2D, código/template, captura de tela, foto com movimento, estática ou filme. **Pacote** é o que a edição põe por cima: legendas, títulos, selos, setas, molduras, stickers, PiP e camadas fixas. Eles se refazem de formas diferentes; nunca misture os dois na mesma classificação.

As 11 classes de base, os sinais de cada uma, a lista de edições por IA em filmagem (`ai_edits`) e a tabela de confusões estão em `references/taxonomia.md`. Consulte antes de classificar.

- Use **um rótulo por plano**: filmagem, IA, avatar, 3D, animação 2D, código, captura de tela, foto com movimento, estática ou filme (mais de um só se o plano realmente misturar, e diga isso).
- **Filme** é cena de filme/série/novela; **filmagem** é o que o autor ou o cliente gravou. Uma câmera boa não transforma filme em filmagem.
- **Edição por IA:** se a base é filmagem e há troca de rosto, boca, roupa, fundo, estilo ou objeto, registre na descrição do plano e em `evidence` (ex.: `ai_edits: face_swap`).
- **Jogo eletrônico** é `captura de tela` (HUD, placar, mira); CG de jogo é `3D`.
- **Estático** e **foto com movimento** (zoom/pan sobre uma foto) são coisas diferentes: a segunda tem movimento de câmera sobre uma imagem parada.
- **Código** cobre cartelas, tipografia cinética, gráficos, mapas, UI e animações vetoriais; código e 3D se distinguem por textura/material e estabilidade geométrica.

Marcas de confiança: **alta** (dá para apontar a evidência no quadro), **média** (sinais vão nessa direção, mas há alternativa), **baixa** (só indício), **a confirmar** (sem quadro/visual). Não dê alta certeza para filmagem x IA a partir de estilo: procure mãos, dentes, texto, deformação, física, repetição de quadros.

## 3. Materiais reais x referências

- **Material real do usuário:** pixels que não foram gerados nem desenhados pelo projeto — gravação própria, foto, captura de tela, gravação de tela, logo/embalagem fotografados. O usuário precisa fornecer o arquivo para refazer. **Não diga para gerar por IA.**
- **Referência visual:** produto, personagem, cenário ou logo que aparece dentro de uma cena de IA ou 3D; vira imagem de referência na geração ou modelagem, não arquivo obrigatório.
- **Banco de imagens/estoque:** imagens e vídeos genéricos de banco (aéreas, escritórios, natureza) e cenas de filme têm outra origem; diga "buscar equivalente" ou "licenciar", não peça como material próprio.
- Em `materials`, liste só o que o usuário precisa fornecer. Detalhes em `references/materiais.md`.

## 4. Ritmo, narrativa e som

- Use as medidas: duração típica de plano, cortes por minuto, imagem parada, primeira mudança forte, palavras por minuto. Elas valem mais que "ritmo acelerado".
- Função de cada trecho: prender, situar, explicar, provar, virar, concluir ou chamar para ação. Diga o segundo aproximado de cada virada, quando houver transcrição ou quadros suficientes.
- **Não ouve:** o aplicativo não escuta o áudio. `sound.narration` pode ser descrito só se houver transcrição (ex.: ritmo da fala, conteúdo). Trilha, efeitos, ambiência e origem (TTS x humano, IA x banco) **não podem ser afirmados**; vão para `unknowns` com o que confirmar. A Skill `references/audio.md` traz o que considerar caso o usuário descreva o som ou forneça informações.

## 5. Refazer no Vortex

Dê uma rota por plano ou por grupo de planos iguais:

| Base | Rota no Vortex | Depende de |
|---|---|---|
| Filmagem | O usuário grava ou fornece o vídeo; usar camada `video` | arquivo e direitos do usuário |
| Foto, captura de tela, gravação de tela | O usuário fornece o arquivo; usar `image` ou `video` | arquivo real |
| Filme | Não reutilizar sem licença; recriar com filmagem/IA ou material licenciado | direitos autorais |
| IA (imagem/vídeo) | Skill `generated-media` (Muse) + imagem de referência; ou `mixed` com camadas | autorização de custo e turned on |
| Avatar | Imagem retrato + narração/áudio; limite do Muse; se não houver, usar narrativa + camadas | geração por IA externa ou gravação |
| 3D, partículas, shader, dados | Skill `code-scenes` (three, canvas, d3, shader, anime, svg) | Node/Remotion instalado |
| Código/MG, tipografia, gráficos, mapas | Camadas prontas (`text`, `shape`, `svg`, `chart`, `counter`, `map`) e/ou `code-scenes` | nada além do motor |
| Estático | `image` em camada própria, na duração medida | material do usuário ou imagem nova |
| Foto com movimento | `image` com `motion` (zoom_in, zoom_out, pan...) na duração medida | material/ligação de imagem |
| Animação 2D/stop-motion | Desenhar em `code-scenes`/svg quando for vetorial simples; personagem com atuação: gravação ou IA (quando permitido); dizer o limite | material/ferramenta |

- O **pacote** não vai para a IA: refaça com camadas de texto, forma, svg e código nas posições e tempos medidos, deixando a área da legenda respeitada.
- Para AI generation, só proponha; não gere sem o usuário autorizar (custo). Diga o que será gerado e o que precisa de referência.
- Para cada plano, `remake` em `shots` deve ser curto e acionável: "camada text com ... + svg ..." ou "gravação do usuário (close de mãos)" etc.

## 6. Gravar no molde (`save_blueprint`)

Se o usuário estiver estudando o canal para criar um molde, carregue `video-blueprint` e grave um Blueprint completo. Campos desta Skill que entram lá:

- **`shots`**: lista dos planos que definem o estilo (o mais representativo de cada padrão, ou todos se forem poucos). Cada um: `time`, `description`, `base`, `confidence`, `evidence`, `overlay`, `material`, `remake`. Use `time` aproximado ("0:00–0:02,5") e cite a referência de origem quando unir várias ("ref. 1: ...").
- **`materials`**: lista de materiais reais que o usuário precisa fornecer para produzir no estilo (somente os que são de fato necessários).
- **`unknowns`**: tudo que ficou a confirmar, incluindo som não ouvido e classificação de baixa confiança.

Unindo várias referências: o que se repete vira o núcleo; o que é específico vira técnica alternativa; `shots` pode trazer os tipos de plano que formam o estilo (gancho, explicação, prova, CTA) com a base e o pacote típicos. Não invente números: use os das medidas e o que viu nos quadros.

## 7. Erros comuns (não faça)

- Julgar por "cara de IA" ou por estilo cartunesco sem evidência: 3D, 2D e IA imitam o mesmo visual; olhe deformação, estabilidade e física.
- Contar texto que faz parte do desenho/código como pacote de edição; e vice-versa.
- Dizer que material real do usuário "pode ser gerado por IA".
- Tratar ausência de metadados como prova de que não é IA (a plataforma costuma apagar).
- Inventar música, efeitos, TTS ou BGM sem ter ouvido.
- Copiar personagem, fala, marca, texto ou música da obra; o molde é da técnica.
- Passar certeza quando o próprio método pede "a confirmar".

## Referências

| Arquivo | Quando ler |
|---|---|
| `references/taxonomia.md` | Antes de classificar qualquer plano: 11 bases, edições por IA, confusões e transições |
| `references/revisao.md` | Como dar confiança, lidar com falta de visão, vídeo transcode e filme |
| `references/materiais.md` | O que é material real, referência ou banco de imagens |
| `references/audio.md` | O que dá e o que não dá para afirmar sobre o som |
| `references/saida.md` | Formato da resposta e da tabela de planos |
| `references/origem.md` | Origem e licença deste método |
