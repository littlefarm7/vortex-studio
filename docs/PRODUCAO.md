# Produção e publicação

## Antes do primeiro vídeo

1. Instale o [FFmpeg](https://ffmpeg.org/download.html) e o [Node.js](https://nodejs.org) 22 ou mais novo.
2. Em **Configurações**, instale um narrador, escolha a voz e clique em **Ouvir amostra**.
3. Em **Produção**, instale o motor de vídeo e confirme a licença do Remotion.

## O caminho mais curto

1. Na tela **Criar**, escreva o tema e escolha estilo, proporção, duração, visual e voz.
2. Marque **Fazer tudo sem perguntar**, se quiser que ele não pare, e envie.

Para um vídeo que já existe, use **Produzir até o fim** na página dele.

As cenas prontas ficam guardadas: ao mudar uma, só ela é desenhada de novo.

## Do roteiro ao vídeo

1. Em **Roteiros**, abra o roteiro e clique em **Criar vídeo**.
2. Em **Produção**, clique em **Produzir**. O primeiro plano tem o texto na tela e as imagens com o nome pedido na cena.
3. Clique em **Pedir visual ao assistente** ou edite as cenas.
4. Clique em **Desenhar** para ver uma cena sem renderizar tudo.
5. Escolha cores, trilha e legendas em **Estilo e som**. Salve o plano.
6. Escolha proporção e resolução e clique em **Renderizar vídeo**. Use 540p para rascunho.
7. Assista, leia o relatório e corrija o que for preciso.
8. Em **Publicação**, revise título, descrição e tags e salve. A thumbnail é desenhada.
9. Clique em **Exportar**.

## Inspeção automática

| Verificação | Resultado se falhar |
|---|---|
| Duração e tamanho da imagem | Reprova |
| Texto que não cabe, SVG inválido, fonte ausente | Reprova |
| Som mudo | Reprova |
| Tela preta por 1 s ou mais | Aviso |
| Imagem parada por mais de 6 s | Aviso |
| Volume distante de -14 LUFS, vídeo sem som, cena sem narração | Aviso |

A inspeção não avalia se o visual é bom. Para isso, assista ou peça ao assistente, que precisa de um modelo com visão.

## Narração

1. Em **Configurações**, seção Narração, instale o Kokoro ou o Qwen3-TTS.
2. Escolha o narrador e a voz e clique em **Ouvir amostra**.
3. Para um canal ter voz própria, abra **Identidade do canal** e escolha em **Voz do canal**.
4. Na página do vídeo, use **Ouvir narração** em cada cena antes de renderizar.
5. Se uma fala sair estranha, clique em **Refazer narração** e salve o plano. O botão aparece com o Qwen e o VoiceStudio: no Kokoro, a fala sai sempre igual, e a saída é mudar o texto no roteiro.

As opções:

- **Qwen3-TTS:** mais expressivo. Sem placa de vídeo NVIDIA, leva de 3 a 4 minutos por minuto de fala. O **Criador de vozes**, opcional, cria vozes a partir de uma descrição.
- **Kokoro:** natural e rápido em qualquer computador.
- **Voicebox:** o narrador principal. Vozes naturais, iguais em todas as cenas, em 23 línguas. Sem placa de vídeo, de 3 a 6 segundos por segundo de fala.
- **VoiceStudio:** usa as vozes do aplicativo VoiceStudio, instalado à parte. Confira a licença do motor escolhido: o OmniVoice, padrão dele, não permite uso comercial.
- **Voz do sistema:** robótica. No Linux, exige o pacote `espeak-ng`.
- **Piper:** o mais leve. O Vortex o instala com três vozes brasileiras em domínio público. Aceita também um arquivo `.onnx` seu, com o `.json` ao lado; confira a licença dele.
- **Ritmo:** o campo `pace` do plano, em palavras por minuto, vem do molde quando a fala das referências passa de 175. A voz acelera até 1,6 vez, sem mudar o tom.
- **Gravação:** adicione o áudio em **Assets** e escolha-o ao editar a cena.

Só as cenas que mudaram são narradas de novo.

## Arquivos

Em `Projects/Video-NNN/`:

- `production.json`: o plano atual.
- `audio/`: narrações geradas.
- `renders/`: todas as renderizações, inclusive as reprovadas.
- `final/`: último vídeo aprovado, `thumbnail.png` e `metadata.json`. A outra proporção sai com o formato no nome.

**Exportar** copia o final para `Exports/`, sem sobrescrever exportações anteriores.

O formato das camadas está na Skill **Video Production**, na biblioteca global.
