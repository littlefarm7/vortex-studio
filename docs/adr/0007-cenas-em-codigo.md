# 0007. Cenas em código, com Three.js

**Decisão:** uma camada `code` aceita código escrito pelo agente, em cinco tecnologias. O 3D é feito com Three.js, não com Blender.
**Data:** 24/12/2026. **Estado:** aceita. Complementa o ADR 0003.

| Tecnologia | Uso | Licença |
|---|---|---|
| Three.js | 3D | MIT |
| Canvas 2D | Partículas e desenho | Do navegador |
| D3 | Dados e mapas | ISC |
| anime.js | Coreografia de SVG | MIT |
| GLSL (WebGL 2) | Fundos calculados | Do navegador |

## Por que não Blender

Exige outra instalação grande, scripts em Python com acesso ao computador e um processo de renderização separado. O Three.js roda no navegador que o motor já usa e se combina com textos, legendas e transições. O custo: menos realismo do que um render do Blender.

## Isolamento

O código roda em um `iframe` com `sandbox="allow-scripts"` e uma política de conteúdo que nega tudo, menos o próprio script. Assim, ele não:

- acessa a internet ou outros endereços por `fetch`, imagens ou scripts;
- alcança a página do vídeo, os arquivos do canal ou o computador.

Só sai de lá uma imagem por quadro: um bitmap ou um SVG mostrado como `<img>`. Um teste confere os bloqueios no motor real.

Por isso, desenhar cenas em código não pede autorização. Um código que não termina derruba só aquela renderização, com o número da cena.

## Quadros iguais em qualquer ordem

Várias abas desenham o vídeo ao mesmo tempo. O código prepara a cena uma vez e devolve uma função de `t`. Nas prévias, o motor desenha o mesmo instante duas vezes, com outro no meio, e avisa se os dois forem diferentes.

## Descartadas

- **GSAP:** gratuito, mas com licença própria, que não é de código aberto. O anime.js faz o mesmo papel com licença MIT.
- **Manim:** exige Python e LaTeX.
- **p5.js:** o Canvas direto faz o mesmo, sem outra biblioteca.

## Consequências

- No Linux, o WebGL é calculado pelo processador, para funcionar em qualquer computador. No Windows e no macOS, o sistema usa a placa de vídeo, se houver. O 3D é a parte mais lenta da renderização.
- Vídeos sem cena em código são desenhados sem WebGL.
- As bibliotecas são baixadas pelo npm na instalação do motor, com versões fixas.
