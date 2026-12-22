# Engenharia reversa de vídeo

Objetivo: explicar como reproduzir a técnica de um estilo, sem copiar o conteúdo.

## Passo a passo

1. Use get_reference sem id para listar as referências. Se faltar o arquivo de alguma, avise o usuário e siga com as outras.
2. Para cada referência sem medidas, use analyze_reference.
3. Use get_reference com id para ler medidas, planos e transcrição.
4. Veja quadros com view_frames: os três primeiros, alguns do meio, os últimos e os de planos muito curtos ou muito longos. Faça perguntas objetivas: enquadramento, tipo e posição do texto, cores, luz, elementos gráficos.
5. Compare o que se repete entre os quadros e entre as referências. O estilo é o que se repete, não a exceção.
6. Grave com save_blueprint. Para uma nova versão, envie id e tudo o que mudou.

## O que escrever

- summary: o estilo em até três frases.
- visual: só o que foi visto nos quadros. Movimento de câmera e animação não aparecem em um quadro parado: deduza com cautela, pela sequência, e diga que é dedução.
- rhythm: relacione a duração dos planos com a fala e com as partes do vídeo.
- narrative: use a transcrição e os tempos. Diga em que segundo cada parte começa.
- sound: narration e sync, se houver transcrição. Trilha, efeitos e ambiência não podem ser ouvidos: registre em unknowns.
- techniques: de três a oito. Em how, dê passos, parâmetros e valores. Em tools, use ferramentas de programação, como Remotion, FFmpeg, Manim, SVG ou Canvas.
- do_not_copy: marcas, personagens, textos, falas, músicas e imagens da obra.
- unknowns: tudo o que faltou observar.

As medidas são preenchidas pelo aplicativo. Não repita números que não estejam em get_reference.

Ao terminar, resuma o estilo e diga o que o usuário precisa conferir. Sugira definir o Blueprint como molde do canal e gerar a Skill de produção.
