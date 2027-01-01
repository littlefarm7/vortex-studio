# Roteiro em cenas

Objetivo: um roteiro que prenda a atenção e que o módulo de produção consiga executar.

## Passo a passo

1. Defina com base no pedido e no canal: tema, duração e proporção. YouTube horizontal usa 16:9; TikTok, Shorts e Reels usam 9:16. Se faltar a duração, use 480 segundos em 16:9 e 45 em 9:16, e avise.
2. Se houver uma pauta, encontre-a com list_topics e use topic_id.
3. Em conteúdo factual, leia as fontes com fetch_page antes de escrever. Se não houver fontes, pesquise.
4. Escreva em uma frase a pergunta central do vídeo e a resposta que o final entrega.
5. Monte a sequência: hook, intro, development, climax e ending.
6. Escreva as cenas e grave com save_script. Em roteiros longos, grave as primeiras cenas e envie as seguintes em novas chamadas com o mesmo id.
7. Leia os avisos devolvidos e corrija o que fizer sentido.

## Narrativa

- hook: comece no ponto de maior tensão, com um detalhe concreto. Sem saudação e sem resumo do vídeo.
- intro: dê só o contexto necessário para entender o que está em jogo.
- development: ligue as cenas por causa e consequência. Se couber "e depois" entre duas cenas, reescreva para caber "por isso" ou "mas". Abra uma pergunta nova antes de fechar a anterior.
- climax: a revelação ou virada que responde à pergunta central.
- ending: a consequência para quem assiste. Curto. Pedido de inscrição só se as diretrizes pedirem.

## Narração

- Frases curtas, voz ativa, palavras faladas no dia a dia do público.
- Cerca de 2,5 palavras por segundo. Uma cena de 8 segundos tem até 20 palavras.
- Evite fórmulas prontas, como "você não vai acreditar" ou "no mundo de hoje".
- Troque adjetivos por fatos, nomes, lugares e números.

## Cada cena

- narration: o texto exato a ser lido.
- on_screen_text: no máximo oito palavras. Vazio se não ajudar.
- visual: o que aparece, com elementos concretos: mapa, objeto, gráfico, enquadramento. Essa descrição também gera o desenho do quadro no storyboard visual.
- direction: movimento de câmera, ritmo e transição. Use termos claros como "plano geral", "plano médio", "close-up", "zoom in", "panorâmica" ou "fade", porque eles viram as indicações do storyboard.
- Cada cena salva gera um quadro do storyboard em `storyboard.html` e em `storyboard.json`, com tempo, narração e prompt de imagem. Se o usuário pedir um storyboard de uma história, divida a história em cenas e grave com save_script.
- duration_seconds: compatível com a narração. Cenas de 4 a 12 segundos em 16:9; de 2 a 5 em 9:16.
- sound_effects, music e assets: só o que a cena precisa.
- claims: uma para cada fato verificável.

## Fatos

- confirmed: só quando uma página lida sustenta a afirmação. Informe o número da fonte.
- uncertain: estimativa, previsão, versão de uma das partes ou fonte não lida. A narração precisa deixar isso claro: "segundo", "estima-se", "não há confirmação".
- Não invente citação, número nem fonte. Se um dado faltar, escreva a cena sem ele.
- Em ficção, claims fica vazio.

Ao terminar, diga o título, a duração total, o número de cenas e o que o usuário precisa conferir.
