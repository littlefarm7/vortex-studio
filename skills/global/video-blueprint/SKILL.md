# Engenharia reversa de vídeo e molde do canal

Objetivo: descobrir como um vídeo ou canal é feito e transformar isso em um molde (Video Blueprint) tão claro e completo que outra pessoa consiga produzir vídeos novos no mesmo estilo, com outra história. O produto é o estilo — base, pacote de edição, ritmo e narrativa —, não o conteúdo.

Para uma análise forense plano a plano ("é IA?", "como este vídeo foi feito?", "que material usa?"), carregue também a Skill `rea-video`. Esta Skill cuida de transformar o estudo em molde do canal.

## Três passos

1. **Estudar uma vez.** Chame `study_references` uma vez, sem ids para pegar todas as referências do canal, ou com os ids citados. A ferramenta mede o que faltar e mostra o vídeo inteiro, tiras de movimento e quadros grandes. Use `view_frames` só para tirar dúvidas que faltarem, e pergunte tudo de uma vez. Dúvida menor vai para `unknowns`.
2. **Separar e classificar.** Base x pacote; visto x deduzido; material real do usuário x referência visual; função de cada trecho. Nada entra no molde sem evidência do que foi medido ou visto.
3. **Escrever.** Grave o Blueprint completo em uma chamada de `save_blueprint`. Ela grava também a Skill de produção do molde no canal; escreva pensando em quem vai produzir com ela. Para uma nova versão, envie `id` e só o que mudou.

## O que você pode afirmar

- O aplicativo mede: planos e tempos, paleta, brilho, contraste, saturação, movimento, imagem parada, volume, silêncio, palavras por minuto e transcrição.
- O modelo com visão vê: folha do vídeo inteiro, tiras de movimento e quadros grandes. O que você descreve da imagem vem daí.
- **Você não ouve o áudio.** Nunca preencha `sound.music`, `sound.effects` ou `sound.ambience`; o aplicativo recusa (`no_evidence`). Música, efeitos, ambiência e origem da voz ficam em `unknowns` com o que confirmar.
- Sem transcrição, não afirme o que é falado. Sem quadros vistos, não descreva imagem, elementos, assinatura nem planos.
- Não invente números: os valores de posição, tamanho, cor, tempo e ritmo vêm de ferramenta ou de quadro visto.

## Separar a base do pacote

- **Base** é o que preenche o quadro. Classifique cada plano em uma das 11 bases (detalhes em `references/taxonomia.md` da Skill `rea-video`): filmagem, vídeo por IA, avatar digital, 3D, animação 2D, código/template, captura de tela, foto com movimento, estático ou filme/série.
- **Pacote de edição** é o que a edição põe por cima: legendas, texto de destaque, títulos, capítulos, selos, setas, molduras, stickers/GIF, PiP e camadas fixas. Não conte texto que faz parte da cena de código como pacote.
- **Edição por IA sobre filmagem:** se a base é filmagem e há troca de rosto/boca/roupa/fundo ou estilização, registre na evidência do plano (`ai_edits`).
- **Material real do usuário** (vídeo próprio, foto, print, gravação de tela, logo) precisa ser fornecido em arquivo; não diga que se gera por IA. **Referência visual** (produto/personagem dentro de IA ou 3D) vira imagem de referência. **Banco de imagens/filme** não é material do usuário: peça "buscar equivalente/licenciar".
- **Visto x deduzido:** o que foi visto no quadro pode ser afirmado; o que foi concluído por medida ou indício leva "dedução" ou "a confirmar" e o motivo. Certeza inventada estraga o molde.

Detalhes de taxonomia, confiança e confusões frequentes estão em `taxonomia.md` (na Skill `rea-video`, carregue com `load_skill` se precisar); resuma no molde só o que se aplica ao canal.

## Unir várias referências

O molde é um só e aproveita todas. Não descreva uma e esqueça as outras, nem faça uma média sem caráter.

- **O que se repete** na maioria vira o núcleo: `summary`, `signature`, `elements`, `visual` e `shots` típicos.
- **O melhor de cada uma** vira `technique`, com `when` dizendo em que momento usar e, no nome, o número da referência de origem. Toda referência contribui com pelo menos uma técnica, ou `unknowns` explica por quê.
- **Onde elas se contradizem**, a maioria vence no núcleo, e a outra forma vira técnica alternativa, com o `when` dela.
- **Assunto, personagem e fala** pertencem à história de cada vídeo, não ao estilo; entram só em `do_not_copy` quando forem conteúdo da obra.
- Se o canal já tiver um molde, melhore esse mesmo: `get_blueprint` com o id, e `save_blueprint` com o id, mantendo o que ainda vale.

## Escrever o Blueprint

Grave completo em uma chamada. Campos vazios podem ser omitidos; campos ausentes numa nova versão mantêm o valor anterior.

- **summary:** o estilo em até três frases, com o que faz o canal ser reconhecido.
- **signature:** de 3 a 5 traços que fazem alguém reconhecer o canal em um segundo. São os que não podem faltar ao refazer. Seja concreto e visual:
  - Fraco: "visual moderno e limpo". Forte: "número branco enorme no centro, que sobe sem parar sobre fundo #0b0c0f".
  - Fraco: "cortes rápidos". Forte: "corte seco a cada 1,6 s em média, com a fala começando 0,2 s antes do corte".
- **elements:** cada peça fixa que volta na mesma posição (título, legenda, selo, contador, barra, logo, moldura). `place` em % do quadro (x, y, largura, altura); `look` com tipo/peso de fonte, tamanho em % do menor lado e cores em hexadecimal; `motion` com o que entra, em quanto tempo, de onde e em que ordem.
- **feasibility:** comece com **"Sim"**, **"Em parte"** ou **"Não"** e diga por quê. Seja específico sobre o que o Vortex refaz: camadas prontas, mapas, gráficos, contadores, formas, SVG, imagens e vídeos em `video-production`; 3D, partículas, D3, shaders e coreografias em `code-scenes`; filmagem realista, pessoas e animais só com `generated-media` (Muse ligado, custo) ou material do usuário; captura de tela e foto do usuário dependem do arquivo; animação de personagem com esqueleto não existe (diga qual troca chega mais perto e que material falta).
- **visual:** composition, typography, colors, lighting, camera, animation, transitions, effects, graphics, aesthetic. Descreva cada um com valores e evidência; deixe vazio o que não existe no vídeo. Nada de adjetivo solto: "fundo #0b0c0f, texto branco 92% #f5f5f5, contraste alto, brilho 22" vale mais que "bonito".
- **rhythm:** duração dos planos por parte do vídeo, proporção de imagem parada, primeira mudança forte, cortes por minuto e relação do corte com a fala (se há transcrição). Use os números medidos.
- **narrative:** a sequência de funções (prender, situar, explicar, provar, virar, concluir, chamar para ação) com o segundo aproximado de cada virada. Se não há transcrição nem quadros suficientes, deixe vazio e registre em `unknowns`.
- **sound:** `narration` e `sync` só com transcrição (ritmo, texto, se o corte cai na frase). Trilha, efeitos e ambiência não foram ouvidos: `unknowns`.
- **techniques:** de 3 a 8 para uma referência; até 15 quando são várias. Em `how`, a receita com as camadas da Skill `video-production`: tipo, posição, tamanho, `start`, `enter`, `reveal`, `transition`. Para 3D, partículas e fundos vivos, diga a tech da Skill `code-scenes`, a câmera, a luz e os materiais. Exemplo: "fill #0b0c0f; counter com size 24 em x 10, y 30, w 80, h 40; text de apoio com size 5 em y 72, enter rise, start 0,6; transition cut". Ferramentas em `tools` (`video-production`, `code-scenes`, `generated-media`, `imagem do usuário`...).
- **shots:** os planos que definem o estilo. Itens com `time`, `description`, `base`, `confidence`, `evidence`, `overlay`, `material` e `remake`:
  - `time`: faixa aproximada ("0:00–0:02,5") e, unindo referências, a origem ("ref. 1: ...").
  - `description`: só o que o quadro mostra (composição, assunto, ação, câmera).
  - `base`: um rótulo da taxonomia (filmagem, vídeo por IA, avatar, 3D, animação 2D, código, captura de tela, foto com movimento, estático, filme).
  - `confidence`: alta, média, baixa ou a confirmar.
  - `evidence`: o sinal visto/medido (ex.: "mão com seis dedos em 1,2 s; pele sem textura; 24→30 fps").
  - `overlay`: o pacote de edição daquele plano (legenda, título, selo, sticker...).
  - `material`: material real necessário, referência visual, banco/filme ou nenhum.
  - `remake`: rota curta no Vortex (camadas, code-scenes, material do usuário, generated-media, gravação).
  Em várias referências, liste os tipos de plano que formam o estilo (gancho, explicação, prova, CTA) e os mais representativos; não precisa repetir planos iguais.
- **materials:** só os materiais reais que o usuário precisa fornecer para produzir no estilo (foto do produto, captura de tela do painel, logo, gravação própria). Banco de imagens e filme não entram nesta lista: descreva em `shots` ou `techniques` como "buscar equivalente" ou "licenciar".
- **do_not_copy:** marcas, personagens, textos, falas, músicas e imagens da obra. Se a referência usa filme/ator/música reconhecível, diga para não reutilizar sem licença.
- **unknowns:** o que faltou observar, o que ficou "a confirmar" (incluindo todo o som não ouvido) e como confirmar (ex.: "transcrever com o ouvinte", "pedir print do painel ao usuário", "comparar com o original").

## Erros que pioram o molde

- Signature genérica ("estilo clean", "cores vibrantes") ou lista de adjetivos sem valores.
- Descrever uma referência e ignorar as outras; ou copiar o assunto de uma para o molde.
- Classificar por cara de IA sem olhar deformação/física; chamar cartoon 3D de IA ou de Blender sem evidência.
- Preencher música/efeitos/ambiência como se tivesse ouvido.
- Mandar gerar por IA um material real (print, foto do produto, gravação de tela).
- Inventar posição, tamanho, cor ou tempo que não vieram de medida/quadro: use "não determinado" ou `unknowns`.
- Prometer no `feasibility` o que o motor não faz (pessoa realista sem Muse, esqueleto de personagem, áudio não instalado).

## A Skill do molde

`save_blueprint` gera a Skill de produção do canal. Ela precisa ser um manual utilizável, não um resumo: por isso o texto do molde deve trazer valores, receitas e limites. Ao terminar, informe em poucas linhas o nome da Skill do molde; não crie outra Skill nem peça autorização para isso.

Se o pedido for corrigir um molde que já tem vídeo pronto, `compare_style` compara o vídeo produzido com o molde e mostra o que ainda difere.

## Antes de entregar, confira

- Os traços de `signature` estão concretos, visuais e sustentados por evidência?
- Todo item de `elements` tem posição/tamanho em % e cor em hexadecimal?
- `rhythm` usa durações e cortes medidos, não impressão?
- `shots` separa base, pacote, material e rota de refazer, com confiança?
- `feasibility` diz "Sim/Em parte/Não", o que o motor refaz e o que falta?
- `do_not_copy` e `unknowns` estão preenchidos (com todo o som não ouvido)?
- `materials` lista só o que o usuário precisa fornecer?
