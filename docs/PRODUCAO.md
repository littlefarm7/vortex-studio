# Produção e publicação

## Antes do primeiro vídeo

1. Instale o [FFmpeg](https://ffmpeg.org/download.html) e o [Node.js](https://nodejs.org) 22 ou mais novo.
2. Em **Configurações**, escolha a voz e clique em **Ouvir amostra**. No Linux, a voz do sistema exige o pacote `espeak-ng`.
3. Em **Produção**, instale o motor de vídeo e confirme a licença do Remotion.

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

- **Voz do sistema:** pronta para usar, mas artificial.
- **Piper:** mais natural. Instale com `pip install piper-tts`, baixe uma voz `.onnx` em português com o arquivo `.json` ao lado e escolha-a em Configurações. Confira a licença da voz.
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
