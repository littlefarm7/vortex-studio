# Produção de vídeo

Objetivo: dar um visual claro a cada cena e entregar um vídeo inspecionado.

## Passo a passo

1. Se o canal tiver uma Skill de produção (producao-...), carregue-a: ela define o estilo.
2. Use get_production com o número do vídeo. A narração e as durações vêm do roteiro.
3. Leia a descrição visual de cada cena com get_script e escolha as camadas.
4. Grave com save_production, até quatro cenas por chamada.
5. Confira com preview_scenes. Corrija avisos, textos cortados e cenas vazias.
6. Renderize com render_video. Se o relatório tiver erros, corrija e renderize de novo.
7. Veja quadros do resultado com inspect_render antes de dizer que terminou.

## Camadas

Cada cena tem layers, da de trás para a da frente. Toda camada aceita start e end, em segundos dentro da cena; enter: none, fade, rise ou wipe; e opacity, de 0 a 1.

x, y, w e h são % do quadro. Sem eles, a camada ocupa tudo. Cores são #rrggbb; sem cor, vale o estilo do vídeo.

- fundo: {"type":"fill","color":"#0b0c0f","color2":"#3a0d10","angle":160}
- texto: {"type":"text","text":"...","x":8,"y":25,"w":84,"h":40,"size":11,"font":"display","align":"left","reveal":"words"}
  font: display (títulos), sans ou serif. reveal: block, words ou typing. size é % do menor lado: 10 a 16 para título, 5 a 7 para apoio.
- mapa: {"type":"map","center":[60,70],"zoom":2,"to_center":[100,72],"to_zoom":3,"highlight":["RUS","NOR"],"labels":true,"routes":[[[30,70],[100,78],[180,70]]],"points":[{"at":[33,69],"label":"Murmansk"}]}
  Posições são [longitude, latitude]. Países usam o código ISO de três letras. zoom 1 mostra o mundo; 4, uma região; 10, um país.
- gráfico: {"type":"chart","kind":"bar","data":[{"label":"2010","value":4}],"unit":"viagens","x":8,"y":15,"w":84,"h":60}
  kind: bar ou line. Só com números que estejam no roteiro ou em uma fonte.
- contador: {"type":"counter","from":0,"to":12.5,"decimals":1,"suffix":"%","size":24,"x":10,"y":30,"w":80,"h":40}
- imagem: {"type":"image","src":"Assets/Images/arquivo.png","fit":"cover","motion":"zoom_in"}
  motion: none, zoom_in, zoom_out, pan_left, pan_right, pan_up ou pan_down. Só arquivos listados por get_production.
- vídeo: {"type":"video","src":"Assets/Graphics/arquivo.mp4","from":0}
- forma: {"type":"shape","shape":"line","x":8,"y":70,"w":30,"h":1,"thickness":0.8,"enter":"wipe"}
  shape: rect, ellipse ou line. thickness 0 preenche.
- desenho: {"type":"svg","markup":"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 60\">...</svg>","x":55,"y":20,"w":40,"h":50}
  Para ícones, diagramas e esquemas. Desenho parado, sem scripts nem imagens externas.

## Escolhas

- Lugar, rota ou disputa: mapa. Quantidade: contador. Comparação: gráfico. Ideia abstrata: texto forte ou desenho.
- Em cada cena, um elemento principal. Use start para revelar o segundo no momento da fala.
- A legenda ocupa a parte de baixo, a partir de y 82 em 16:9 e de y 72 em 9:16. Deixe essa área livre.
- Em 9:16, use mais altura e textos com até quatro palavras por linha.
- transition: cut é o padrão. Use fade, wipe ou slide só na mudança de parte.
- Se faltar uma imagem, resolva com mapa, texto, gráfico ou SVG e diga ao usuário o que ele pode acrescentar em Assets.
