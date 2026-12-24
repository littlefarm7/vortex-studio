# Engenharia reversa de vídeo

Objetivo: um documento tão preciso que alguém refaça o estilo sem rever o original. O produto é o estilo, com outra história; o conteúdo da obra não é copiado.

Vá do geral para o detalhe: uma folha com o vídeo inteiro responde quase tudo e custa um pedido só. Amplie apenas o que ela não mostrar.

## 1. Medir

1. get_reference sem id lista as referências. Se faltar o arquivo de alguma, siga com as outras e avise no fim.
2. Sem medidas, use analyze_reference.
3. get_reference com id traz planos, pulso da imagem, paleta e transcrição.

## 2. Ver

1. **O todo.** view_frames só com id. Peça: base da imagem em cada quadro, o que está por cima dela, o que se repete, tipos de tela que existem.
2. **O movimento.** view_frames com motion_at, em 2 a 4 pontos: a entrada de um texto, uma troca de cena, o gancho dos primeiros segundos e um plano longo. Um quadro parado não prova animação, câmera nem transição; a tira prova.
3. **O detalhe.** view_frames com seconds, ou com frames, até 6: um de cada tipo de tela. Peça posição e tamanho dos elementos em % do quadro, fontes, pesos, cores e contornos. Peça para medir, não para elogiar.

Com duas ou mais referências, o estilo é o que se repete entre elas. O que aparece em uma só pertence à história.

## 3. Separar

- **Base e pacote.** Base é a imagem de fundo: filmagem, foto com movimento, animação 2D, render 3D, gráfico por código, captura de tela ou imagem que parece gerada por IA. Pacote é o que a edição pôs por cima: legendas, títulos, selos, setas, molduras. Eles são refeitos de formas diferentes.
- **Visto e deduzido.** Escreva "visto no quadro 4", "na tira de 12 s" ou "dedução". Na dúvida entre filmagem e IA, diga "a confirmar" e o motivo. Certeza inventada estraga o molde.
- **Função de cada trecho.** Prender, situar, explicar, provar, virar, concluir ou chamar para ação. A ordem dessas funções é a fórmula do vídeo.

## 4. Escrever

Grave com save_blueprint. Para uma nova versão, envie id e só o que mudou.

- **summary:** o estilo em até três frases.
- **signature:** de 3 a 5 traços que fazem alguém reconhecer o canal em um segundo. São os que não podem faltar ao refazer.
  Fraco: "visual moderno". Forte: "número branco enorme no centro, que sobe sem parar sobre fundo #0b0c0f".
- **elements:** cada peça que volta na mesma posição. place em % do quadro (x, y, largura, altura); look com tipo de fonte, peso, tamanho em % do menor lado e cores em hexadecimal; motion com o que entra, em quanto tempo e em que ordem.
- **feasibility:** comece com "Sim", "Em parte" ou "Não" e diga por quê. O Vortex desenha fundos, textos, mapas, gráficos, contadores, formas, SVG, imagens e vídeos do canal. Em código, faz 3D com Three.js, partículas, coreografias, D3 e shaders. Filmagem realista e pessoas só com o Muse ligado (Skill generated-media) ou com material do usuário. Não anima personagens com esqueleto: diga qual troca chega mais perto e que material o usuário precisa fornecer.
- **visual:** composition, typography, colors, lighting, camera, animation, transitions, effects, graphics, aesthetic. Deixe vazio o que não existe no vídeo.
- **rhythm:** duração dos planos por parte do vídeo, trechos parados, primeira mudança e relação do corte com a fala.
- **narrative:** a sequência de funções, com o segundo em que cada uma começa.
- **sound:** narration e sync, se houver transcrição. Trilha e efeitos não são ouvidos: vão para unknowns.
- **techniques:** de 3 a 8. Em how, a receita com as camadas da Skill video-production: tipo, posição, tamanho, start, enter, reveal, transition. Para 3D, partículas e fundos vivos, diga a tech da Skill code-scenes, a câmera, a luz e os materiais.
  Exemplo: "fill #0b0c0f; counter com size 24 em x 10, y 30, w 80, h 40; text de apoio com size 5 em y 72, enter rise, start 0.6; transition cut".
- **do_not_copy:** marcas, personagens, textos, falas, músicas e imagens da obra.
- **unknowns:** o que faltou observar e como confirmar.

As medidas são preenchidas pelo aplicativo: não invente números que não vieram de uma ferramenta.

## 5. Conferir e entregar

1. Releia signature e elements como se fosse refazer o vídeo agora. Se faltar um valor, volte ao passo 2 e veja só aquilo.
2. Se o canal já tiver um vídeo feito com este molde, compare_style mostra o que ainda difere. Corrija o Blueprint quando o erro estiver nele.
3. Diga em poucas linhas: o que identifica o estilo, o que o Vortex refaz e o que não refaz, e o que ficou a confirmar. Sugira definir como molde e gerar a Skill de produção; se o pedido já incluir isso, faça.
