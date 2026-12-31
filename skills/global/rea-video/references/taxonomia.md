# Taxonomia das bases e do pacote

Adaptado de rea-video (Apache-2.0) para uso com as ferramentas do Vortex.

## As 11 bases

| Rótulo | Em português | Sinais no quadro e nas medidas | Como refazer no Vortex |
|---|---|---|---|
| `filmagem` | Filmagem | Pessoas e objetos reais; grão/noise que muda a cada quadro; mãos, texto e física normais; pode ser 30/60 fps sem repetição; a plataforma costuma remover metadados | Material do usuário em camada `video` |
| `ia_video` | Vídeo por IA | Pele/luz "perfeitas" demais; mãos, dentes e texto deformam; bordas "fervem"; objetos somem ou trocam entre quadros; movimento lento e flutuante; muitas vezes 24 fps convertido para 30 (quadros repetidos) | `generated-media` (Muse) com referência; autorização de custo |
| `avatar` | Avatar digital | Plano fixo de rosto; só boca/cabeça se movem; voz sempre equalizada; olhos parados | Retrato + narração; geração externa/gravação quando limitado |
| `cg_3d` | Render 3D | Geometria e materiais estáveis; sombras e reflexos coerentes; textura de metal/madeira/tecido; câmera pode orbitar sem deformar | `code-scenes` (three) |
| `code_render` | Código/template | Blocos de cor chapada; poucas cores; bordas retas; fundo parado e elementos entrando/saindo; gradiente/brilho liso; partículas ou linhas finas; tipografia vetorial | Camadas prontas e/ou `code-scenes` (canvas, d3, svg, shader, anime, three) |
| `screen_capture` | Captura de tela/gravação | Interface com muitos textos pequenos, barras, menus; rolagem ou cursor; pode ser recorte estático ou gravação | Material real do usuário (`image`/`video`) |
| `still_motion` | Foto com movimento | Uma imagem parada com zoom/pan suave; não há movimento interno do assunto | Camada `image` com `motion` |
| `static_hold` | Estático | Quadro parado por um tempo; pode ser cartela ou foto | Camada `image` |
| `anim_2d` | Animação 2D | Traço e cores estáveis; personagens com atuação e timing desenhados; pode ser "um desenho a cada dois quadros"; ferramenta não distingue sozinha | Desenho vetorial em `code-scenes`/svg quando simples; atuação de personagem pede gravação ou IA permitida |
| `stop_motion` | Stop-motion | Material físico (massinha, feltro, papel); pequenas variações de luz entre quadros; movimento em saltos | Gravar de verdade; IA só aproxima |
| `film_footage` | Filme/série | Atores reconhecíveis ou cena conhecida; iluminação e cenografia de equipe; vários ângulos; marca d'água, letreiro, tarja preta com imagem larga; corte entre cenas de filmes diferentes | Não reutilizar sem licença; buscar original licenciado ou recriar |

`anim_2d`, `stop_motion` e `film_footage` só saem de quadro visto. Sem certeza, escreva "a confirmar".

## Edição por IA sobre filmagem (`ai_edits`)

Quando a base é `filmagem` (ou outra) e há IA depois, registre na descrição do plano:

| Edição | O que denuncia |
|---|---|
| Troca de rosto | Rosto/linha do cabelo piscando; pele e luz do rosto diferem do pescoço |
| Troca de boca / dublagem | Boca e queixo não acompanham o som; dentes borrados |
| Mudança de roupa | Textura da roupa piscando ou colando no braço |
| Troca de fundo | Halo no cabelo; direção de luz diferente da pessoa |
| Estilização | Movimento real, visual pintado/desenhado/anime, textura derretendo entre quadros |
| Inserir/remover objeto | Borda do objeto pisca; sombra some |

## Pacote de edição (não é base)

- **Legendas:** por frase, na parte de baixo; cor, contorno, fundo, palavra destacada, entrada (pop, digitação, subida).
- **Texto de destaque / 花字:** palavras grandes fora da legenda, com cor/contorno diferentes, animação própria.
- **Títulos, capítulos, selos, setas, molduras, linhas, etiquetas que seguem algo.**
- **Stickers, GIFs, emojis, memes, PiP, imagens flutuantes.**
- **Camadas fixas:** aviso legal, barra de título, logo no canto que não muda com o corte.
- **Template:** grade, divisão de tela, moldura, cabeçalho/rodapé repetido.

Texto que faz parte de uma cena de código (títulos, números, legendas do próprio gráfico) é base, não pacote. Texto de legenda ou sticker sobreposto à cena é pacote.

## Confusões frequentes

| Parece | Mas é | Como decidir |
|---|---|---|
| IA (visual cartum 3D) | Render 3D | Em 3D, geometria e material ficam estáveis; em IA, textura e forma derivam |
| 3D | Partículas/linhas em código | Partículas são pontos/linhas finas sem superfície contínua; 3D tem sombreado e material |
| 3D | Gradiente/brilho/plasma em código | Código não tem textura de material nem sombra entre objetos; é cor lisa, brilho, ruído procedural |
| Foto com movimento | Vídeo por IA com push-in | Foto mantém o assunto imóvel e o enquadramento muda igual em todo o quadro; IA mexe o sujeito e tem 24 fps |
| Filme | IA ou filmagem | Procure ator conhecido, cenário de equipe, letreiro; IA tem rostos "perfeitos" e texto torto |
| Captura de tela | Código | Captura tem menus, fonte pequena, cursor; código tem letras grandes, cores de marca, animação de entrada |
| Estático | Cartela de código parada | Cartela de código é cor chapada/desenhada; foto tem textura/profundidade |
| Filme | Trailer/jogo CG | Jogo/HUD = captura de tela; CG de jogo sem HUD = 3D |
| Estilização em IA | Filtro/estilo real | Se a textura muda entre quadros de forma incoerente, é IA |
| Vídeo real | Filme transcode | Cortes de filme em tarja preta, vozes e cortes de outra produção |

## Transições e corte

- **Corte seco:** troca total de imagem entre dois quadros; o aplicativo mede cortes; olhe as tiras para saber se é corte ou movimento brusco.
- **Fusão/escurecer:** vários quadros misturando as duas cenas ou passando por preto/branco.
- **Branco/estouro:** um ou dois quadros claros antes de revelar a nova cena.
- **Wipe/deslize:** uma borda reta ou forma revelando a nova cena; a direção importa.
- **Zoom/giro:** a câmera avança e "entra" na próxima cena.
- **Glitch:** saltos repetidos entre quadros antigos e novos.
- **Dentro do plano:** entrada de texto, pop de gráfico, partículas e movimento de câmera não são corte.
- **Corte no ritmo:** só afirme que o corte cai na batida quando a batida for conhecida (usuário informou ou é medida). Com transcrição, dá para dizer se o corte cai no começo/fim da fala.
