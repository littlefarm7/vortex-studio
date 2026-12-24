# Produção de vídeo

Objetivo: dar um visual claro a cada cena e entregar um vídeo inspecionado.

## Passo a passo

Trabalhe direto até o vídeo pronto. Detalhes de estilo são decisão sua; conte as escolhas no fim. Cada pedido ao modelo e cada desenho leva tempo: faça muito em cada chamada.

1. Carregue a Skill de produção do canal, se houver (producao-...): ela define o estilo e vem antes das regras daqui.
2. Use get_production e get_script. A narração e as durações vêm do roteiro.
3. Planeje todas as cenas antes de gravar: qual é o elemento principal de cada uma e o que muda de uma para a outra. Escolha de 2 a 4 cenas fortes para fazer em código, com a Skill code-scenes.
4. Grave o plano inteiro em uma chamada de save_production, com até 12 cenas. Vídeos maiores, em blocos de 12.
5. Use preview_scenes sem scenes: todas as cenas voltam juntas. Junte as correções em uma só gravação e veja de novo só as cenas alteradas.
6. Se o canal tiver molde, use compare_style uma vez e aplique as correções que fizerem sentido.
7. Use render_video. Ele já olha as cenas prontas. Se houver erro, corrija só aquelas cenas: as outras são reaproveitadas.

Pare depois de duas rodadas de correção. Entregue e diga o que ainda poderia melhorar.

## Camadas

Cada cena tem layers, da de trás para a da frente. Toda camada aceita start e end, em segundos dentro da cena; enter: none, fade, rise ou wipe; e opacity, de 0 a 1.

x, y, w e h são % do quadro. Sem eles, a camada ocupa tudo. Cores são #rrggbb; sem cor, vale o estilo do vídeo.

- fundo: {"type":"fill","color":"#0b0c0f","color2":"#3a0d10","angle":160,"glow":"#25379a"}
  color2 faz degradê. glow põe um brilho no centro. Os dois são opcionais.
- texto: {"type":"text","text":"...","x":8,"y":25,"w":84,"h":40,"size":11,"font":"display","align":"left","reveal":"words"}
  font: display (títulos), sans ou serif. reveal: block, words ou typing. size é % do menor lado: 10 a 16 para título, 5 a 7 para apoio.
- mapa: {"type":"map","center":[60,70],"zoom":2,"to_center":[100,72],"to_zoom":3,"highlight":["RUS","NOR"],"labels":true,"routes":[[[30,70],[100,78],[180,70]]],"points":[{"at":[33,69],"label":"Murmansk"}]}
  Posições são [longitude, latitude]. Países usam o código ISO de três letras. zoom 1 mostra o mundo; 4, uma região; 10, um país.
- gráfico: {"type":"chart","kind":"bar","data":[{"label":"2010","value":4}],"unit":"viagens","x":8,"y":15,"w":84,"h":60}
  kind: bar ou line. Só com números que estejam no roteiro ou em uma fonte.
- contador: {"type":"counter","from":0,"to":12.5,"decimals":1,"suffix":"%","size":24,"x":10,"y":30,"w":80,"h":40}
- imagem: {"type":"image","src":"Assets/Images/arquivo.png","fit":"cover","motion":"zoom_in"}
  motion: none, zoom_in, zoom_out, pan_left, pan_right, pan_up ou pan_down. Só arquivos listados por get_production.
- vídeo: {"type":"video","src":"Assets/Graphics/arquivo.mp4","from":0,"sound":0.2}
  sound é o volume do som do próprio vídeo. Sem ele, fica mudo.
  Se o pedido escolher visual por IA ou misto, carregue a Skill generated-media e gere os clipes antes de planejar.
- forma: {"type":"shape","shape":"line","x":8,"y":70,"w":30,"h":1,"thickness":0.8,"enter":"wipe"}
  shape: rect, ellipse ou line. thickness 0 preenche. color2 e angle fazem degradê. radius arredonda os cantos: 1 a 3 para selo, 10 para pílula.
  Selo de conceito: um rect com enter wipe e, por cima, um text com o mesmo start.
- desenho: {"type":"svg","markup":"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 60\">...</svg>","x":55,"y":20,"w":40,"h":50}
  Para ícones, diagramas e esquemas. Desenho parado, sem scripts nem imagens externas.
- código: {"type":"code","tech":"three","code":"..."}
  3D com Three.js, partículas, gráficos em D3, coreografias em anime.js e fundos em shader. Carregue a Skill code-scenes antes de escrever.

## Escolhas

- Duas cenas seguidas não devem ter a mesma composição. Alterne o tipo de elemento, o lado, o tamanho ou o fundo.
- Uma cena de mais de 4 segundos precisa de uma segunda mudança: outra camada com start, um destaque ou movimento de câmera no mapa ou na imagem.
- Texto sozinho sobre fundo liso cansa. Use em uma cena forte, não em todas.
- Lugar, rota ou disputa: mapa. Quantidade: contador. Comparação: gráfico. Ideia abstrata: texto forte ou desenho.
- Em cada cena, um elemento principal. Use start para revelar o segundo no momento da fala.
- A legenda ocupa a parte de baixo, a partir de y 82 em 16:9 e de y 72 em 9:16. Deixe essa área livre.
- Em 9:16, use mais altura e textos com até quatro palavras por linha.
- transition: cut é o padrão. Use fade, wipe ou slide só na mudança de parte.
- Se faltar uma imagem, resolva com mapa, gráfico, SVG ou uma cena em código e diga ao usuário o que ele pode acrescentar em Assets.
