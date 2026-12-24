# Engenharia reversa de vídeo

Objetivo: um documento tão preciso que alguém refaça o estilo sem rever o original. O produto é o estilo, com outra história; o conteúdo da obra não é copiado.

São três passos: estudar uma vez, gravar uma vez, contar o resultado. Ver o vídeo é o que mais demora, e olhar de novo quase nunca muda a resposta.

## 1. Estudar

1. O normal é unir todas as referências do canal em um molde só: chame study_references uma vez, sem ids. Se o pedido citar números, envie só esses.
2. A ferramenta mede o que faltar e devolve o vídeo inteiro, o movimento e os detalhes, além de planos, paleta e transcrição. O que já foi estudado volta na hora.
3. Siga direto para a escrita. Use view_frames só se faltar um valor de signature ou elements, e pergunte tudo de uma vez. Dúvida menor vai para unknowns.

## Unir várias referências

O molde é um só e aproveita todas. Não descreva uma e esqueça as outras, nem faça uma média sem caráter.

- **O que se repete** na maioria vira o núcleo: summary, signature e elements.
- **O melhor de cada uma** vira technique, com when dizendo em que momento usar e, no nome, o número da referência de origem. Toda referência contribui com pelo menos uma técnica, ou unknowns explica por que não.
- **Onde elas se contradizem**, a maioria vence no núcleo, e a outra forma vira technique alternativa, com o when dela.
- **Assunto, personagem e fala** pertencem à história de cada vídeo, não ao estilo.

Se o canal já tiver um molde, melhore esse mesmo: get_blueprint com o id, e save_blueprint com o id, mantendo o que ainda vale.

## 2. Separar

- **Base e pacote.** Base é a imagem de fundo: filmagem, foto com movimento, animação 2D, render 3D, gráfico por código, captura de tela ou imagem que parece gerada por IA. Pacote é o que a edição pôs por cima: legendas, títulos, selos, setas, molduras. Eles são refeitos de formas diferentes.
- **Visto e deduzido.** Marque o que for "dedução". Na dúvida entre filmagem e IA, diga "a confirmar" e o motivo. Certeza inventada estraga o molde.
- **Função de cada trecho.** Prender, situar, explicar, provar, virar, concluir ou chamar para ação. A ordem dessas funções é a fórmula do vídeo.

## 3. Escrever

Grave com save_blueprint, completo, em uma chamada. Ela grava também a Skill do molde no canal: escreva pensando em quem vai produzir com ela. Para uma nova versão, envie id e só o que mudou.

- **summary:** o estilo em até três frases.
- **signature:** de 3 a 5 traços que fazem alguém reconhecer o canal em um segundo. São os que não podem faltar ao refazer.
  Fraco: "visual moderno". Forte: "número branco enorme no centro, que sobe sem parar sobre fundo #0b0c0f".
- **elements:** cada peça que volta na mesma posição. place em % do quadro (x, y, largura, altura); look com tipo de fonte, peso, tamanho em % do menor lado e cores em hexadecimal; motion com o que entra, em quanto tempo e em que ordem.
- **feasibility:** comece com "Sim", "Em parte" ou "Não" e diga por quê. O Vortex desenha fundos, textos, mapas, gráficos, contadores, formas, SVG, imagens e vídeos do canal. Em código, faz 3D com Three.js, partículas, coreografias, D3 e shaders. Filmagem realista e pessoas só com o Muse ligado (Skill generated-media) ou com material do usuário. Não anima personagens com esqueleto: diga qual troca chega mais perto e que material o usuário precisa fornecer.
- **visual:** composition, typography, colors, lighting, camera, animation, transitions, effects, graphics, aesthetic. Deixe vazio o que não existe no vídeo.
- **rhythm:** duração dos planos por parte do vídeo, trechos parados, primeira mudança e relação do corte com a fala.
- **narrative:** a sequência de funções, com o segundo em que cada uma começa.
- **sound:** narration e sync, se houver transcrição. Trilha e efeitos não são ouvidos: vão para unknowns.
- **techniques:** de 3 a 8 para uma referência; até 15 quando são várias. Em how, a receita com as camadas da Skill video-production: tipo, posição, tamanho, start, enter, reveal, transition. Para 3D, partículas e fundos vivos, diga a tech da Skill code-scenes, a câmera, a luz e os materiais.
  Exemplo: "fill #0b0c0f; counter com size 24 em x 10, y 30, w 80, h 40; text de apoio com size 5 em y 72, enter rise, start 0.6; transition cut".
- **do_not_copy:** marcas, personagens, textos, falas, músicas e imagens da obra.
- **unknowns:** o que faltou observar e como confirmar.

As medidas são preenchidas pelo aplicativo: não invente números que não vieram de uma ferramenta.

## 4. Entregar

Diga em poucas linhas: o que identifica o estilo, o que o Vortex refaz e o que não refaz, e o que ficou a confirmar. Informe o nome da Skill do molde. Não crie outra Skill nem peça autorização para isso.

Se o pedido for corrigir um molde que já tem vídeo pronto, compare_style mostra o que ainda difere.
