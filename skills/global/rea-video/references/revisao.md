# Revisão, evidência e confiança

Adaptado de rea-video (Apache-2.0). No Vortex, as medidas vêm do FFmpeg e a leitura visual vem do modelo com visão (ou de você, se puder ver os quadros). Não há detector de IA nem separação de faixas sonoras.

## Regras de evidência

1. **Fale só do que foi observado.** Cite o tempo ou o número do quadro quando a afirmação for visual. "Parece moderno" não é evidência; "fundo #0b0c0f, título branco em 3 linhas, 30% da altura, entrada por baixo em 0,4 s" é.
2. **Diga a confiança.** Use alta, média, baixa ou "a confirmar". Ausência de evidência não é evidência de ausência.
3. **Julgue a base e o pacote separadamente.** Os dois podem ter origens diferentes no mesmo plano.
4. **Quando a medida e o olho discordarem, mostre os dois.** Ex.: "o detector não achou corte aos 2 s, mas os quadros 40 e 41 mostram troca total; contar como corte seco".
5. **Quando o modelo não vê imagens**, não escolha entre filmagem, IA, 3D e 2D: use as medidas, a transcrição e a lista de planos; marque a base como "a confirmar" e diga o que falta ver. O aplicativo já impede `save_blueprint` sem quadros vistos.
6. **Uma única fonte visual não é certeza.** Se só há uma leitura (a sua ou a do modelo), reduza para média no máximo quando a alternativa for plausível.
7. **Vídeo baixado de rede social** costuma ser recodificado: grão e ruído somem, 24 fps pode virar 30 com quadros repetidos e metadados são apagados. Nesses casos, "não tem grão" não prova IA, e "tem grão" não prova filmagem. Olhe mãos, texto, dentes, física, repetição de movimento.
8. **Filme/série** com ator reconhecível, cenário de equipe ou marca de emissora: é `film_footage`, mesmo que pareça "só um vídeo bonito". Sem reconhecer, "filme ou filmagem, a confirmar".
9. **Estilo não decide.** Cartum 3D pode ser IA ou Blender; animação 2D pode ser desenho ou IA. Procure animação física coerente, texto legível, mãos, repetição de padrão.
10. **Não invente áudio.** Sem transcrição, não há fala; sem ouvir, não há trilha, efeito, ambiência, TTS ou BGM. Isso vai para incertezas com o que confirmar.

## Escala de confiança

- **Alta:** dá para apontar o sinal decisivo em um quadro visto (ex.: mão com 6 dedos em 12,4 s; texto de interface com menus em 8 s; céu de plasma sem textura e sem sombra).
- **Média:** o sinais apontam para uma classe, mas outra é possível.
- **Baixa:** só um indício (um quadro suspeito, movimento estranho).
- **A confirmar:** falta ver quadro suficiente.

## O que dizer quando falta informação

Diga o que falta e como conseguir:

- "Sem quadro deste trecho: peça para ver os segundos X a Y."
- "Sem transcrição: clique em Transcrever na referência para saber o que é falado."
- "Não consigo ouvir: para saber se a trilha é IA ou de banco, confira o rótulo de música da plataforma ou use reconhecimento musical."
- "O modelo de visão não está configurado: escolha um modelo com visão em Modelos de IA."

## Falso positivo e falso negativo comuns

- **Tudo parece IA** quando o vídeo só tem cartoon/3D ou ilustração vetorial; confira estabilidade antes de decidir.
- **Tudo parece filme** quando há câmera lenta e cor de cinema; filme tem atores/reconhecimento, filmação tem grão e luz natural.
- **Tudo parece código** quando o texto é grande; uma captura de tela também pode ter texto grande.
- **Corte onde não há:** entrada de elemento ou brilho não é corte; olhe a tira de movimento em `view_frames(motion_at=...)`.
- **Narração "grave e pausada"**: só descreva isso com transcrição se ela mostrar ritmo de fala; timbre não se mede pelo texto.
