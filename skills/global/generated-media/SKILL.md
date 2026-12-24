# Imagens e vídeos gerados por IA

O Muse filma o que não dá para desenhar em código: gente, lugares, objetos reais, clima. Ele erra texto, números e mapas. Divida o trabalho:

| Gerado | Em camadas ou código |
|---|---|
| Lugares, pessoas anônimas, natureza, objetos, ação | Títulos, dados, mapas, contadores, legendas |

Cada geração custa dinheiro ou cota e demora minutos. Planeje tudo antes e gere uma vez.

## Passo a passo

1. Leia o roteiro e liste as cenas. Marque quais pedem filmagem. No visual misto, de um terço à metade costuma bastar.
2. Escreva uma frase de estilo para o vídeo todo: luz, cores, lente e época. Repita-a em todos os pedidos.
3. Se um personagem, produto ou lugar aparece em mais de uma cena, faça antes a imagem dele com generate_image. Para personagem, peça frente, lado e costas na mesma imagem, com fundo liso. Use-a em references nas outras gerações.
4. Gere os clipes com generate_video, com a duração da cena: de 4 a 30 segundos. Perto de 10 segundos a qualidade é melhor. Para uma cena longa, divida em dois clipes.
5. Leia a avaliação que volta com cada material. Refaça só se o defeito aparecer para quem assiste, e no máximo uma vez.
6. Grave o plano com save_production, veja com preview_scenes e renderize.

## Escrever o pedido

Em inglês, uma tomada por pedido, como um plano de filmagem: quem, onde, o que acontece, câmera, luz e som.

> A lone icebreaker pushes through thick sea ice at blue hour, seen from a low drone shot that slowly rises. Cracks spread ahead of the bow. Cold blue light, warm deck lamps, light snow. Wide 35mm look. Sound of ice breaking and wind. No speech, no music, no on-screen text.

- Descreva só o que se vê e se ouve. Diga o que quer, e não uma lista do que evitar.
- Termine com "No speech, no music, no on-screen text": a narração, a trilha e os textos são do Vortex.
- Uma ação por clipe. Muitos acontecimentos em um clipe saem trocados.
- Referências: diga para que serve cada uma. "The sailor from @Image1 stands on the deck from @Image2."
- Para animar uma imagem pronta: "Open exactly on @Image1", e depois o movimento.
- Para seguir a mesma ação, use continue_from com o clipe anterior e descreva só o que vem depois.

## Usar na cena

- vídeo: {"type":"video","src":"Assets/Graphics/navio.mp4","sound":0.25}
  sound é o volume do som do clipe. Com narração, use de 0.15 a 0.3; sem ela, até 1. Sem sound, fica mudo.
- imagem: {"type":"image","src":"Assets/Images/porto.png","motion":"zoom_in"}
- Ponha títulos em uma camada text por cima. Para o texto ficar legível, use entre os dois uma camada fill com opacity de 0.3 a 0.5.
- A cena não pode ser mais longa que o clipe: ele congela no fim. Ajuste duration_seconds ou use dois clipes, o segundo com start.

## Limites

- Não peça celebridades, políticos, marcas nem personagens de filmes: a Meta recusa, e o uso pode ser ilegal.
- Não apresente cena gerada como registro real. Em notícia ou história, diga no roteiro ou na tela que é uma recriação.
- Se a ferramenta avisar que o limite de gasto acabou, faça o resto em código e conte ao usuário.
- No fim, diga quais cenas foram geradas. Várias plataformas pedem que o vídeo seja marcado como feito com IA.

Baseado nos guias da Meta para o Muse Image e o Muse Video.
