# Referências, Blueprint e molde

O objetivo é aprender a técnica de um estilo, sem copiar o conteúdo. O usuário responde pelo direito de usar os vídeos que adiciona.

## Passo a passo

1. **Referências:** adicione um arquivo de vídeo ou um link. Com o link, o aplicativo busca título e autor no YouTube, Vimeo ou TikTok.
2. Se só houver o link, escolha o arquivo ou baixe com o yt-dlp, se estiver instalado. É preciso confirmar a permissão.
3. Clique em **Analisar**.
4. Opcional: importe uma legenda `.srt` ou `.vtt`, ou transcreva com o ouvinte (Hex com Parakeet v3). Isso permite estudar a narrativa.
5. **Engenharia reversa:** clique em **Criar o molde com as referências**. Entram todas as do canal. Para usar só algumas, abra **Fazer um Blueprint só com algumas**.
6. Confira o Blueprint e edite, se precisar. Ele já é uma Skill do canal, e cada mudança atualiza a Skill.
7. O primeiro Blueprint vira o molde do canal. Para trocar, abra outro e clique em **Usar como molde do canal**.

## Como o assistente estuda

1. `study_references`, sem números, pega todas as referências do canal com arquivo de vídeo e mede as que faltarem. Uma com defeito é avisada e não para as outras.
2. De cada uma, três consultas saem ao mesmo tempo: o vídeo inteiro em uma folha, três trechos em movimento e cinco quadros grandes.
3. A resposta fica em `estudo.json`. O mesmo vídeo não é visto de novo, a não ser que o arquivo mude.
4. O que se repete vira o núcleo do molde. As melhores técnicas de cada vídeo entram com o momento de usar. Se o canal já tiver molde, ele ganha uma nova versão.
5. Quando muitas referências não cabem inteiras no contexto do modelo, cada uma vira uma ficha curta, também guardada.
6. Depois disso, o assistente pode tirar até duas dúvidas por referência em cada pedido.

## O que é medido

| Medida | Como | Limite |
|---|---|---|
| Cortes e planos | Mudança brusca entre quadros | Fusões não são detectadas |
| Paleta | Cores dominantes de até 40 quadros | Amostra, não o vídeo inteiro |
| Brilho, contraste, saturação | Quatro quadros por segundo | Média do vídeo |
| Movimento | Diferença entre quadros a cada 0,25 s | Não distingue câmera de objeto |
| Volume e silêncio | Norma EBU R128; silêncio abaixo de -40 dB por 0,4 s | Não identifica música nem efeitos |
| Fala | Legenda ou transcrição | Depende da qualidade do texto |

Um vídeo de 10 minutos em Full HD levou 46 segundos em um computador de 4 núcleos. Desde a versão 0.3.2, o som é medido junto com a imagem, e um vídeo de 5 minutos caiu de 33 para 28 segundos.

## Programas opcionais

- **yt-dlp:** baixa vídeos por link. Os termos de alguns sites, como o YouTube, limitam downloads.
- **Ouvir as referências:** usa o [Hex](https://github.com/anomalyco/hex) 3.9.1 (MIT) com o modelo Parakeet v3 em GGUF (CC-BY-4.0). O aplicativo baixa o Hex e o modelo uma vez, na pasta dele; a transcrição roda sem internet. No macOS, exige chip Apple.
- **Whisper:** pacote Python `openai-whisper`, usado só como alternativa quando o ouvinte não está instalado. Na primeira vez, ele baixa um modelo da internet.

## Modelo com visão

O assistente precisa de um modelo que analise imagens para ver os quadros. Se o modelo do agente não faz isso, escolha outro em **Modelos de IA**, no campo **Modelo para imagens**. Com um provedor na nuvem, os quadros são enviados a ele.

## Arquivos

- `References/<número>-<título>/`: vídeo, quadros e `measurements.json` e `estudo.json`.
- `Blueprints/<número>-<título>/`: `blueprint.md` e `blueprint.json`.

## Origem do método

A Skill Video Blueprint e a ferramenta compare_style usam ideias de dois projetos abertos. Os textos e o código são próprios.

- [REV, reverse-engineer-video](https://github.com/Bajanpunkw/reverse-engineer-video), licença MIT: traços reconhecíveis em um segundo, avaliação de viabilidade, tabela de elementos, pulso da imagem e o crítico que compara o resultado com o original.
- [rea-video](https://github.com/JuneYaooo/rea-video), licença Apache 2.0: classificação da base em 11 tipos, pacote de edição, material real x referência, visto x deduzido, função narrativa de cada trecho e ver o todo antes do detalhe.

O método do rea-video virou a Skill global **rea-video** (engenharia reversa plano a plano, com as referências de taxonomia, revisão, materiais, som e saída) e também orienta a Skill **video-blueprint** e a Skill de produção gerada pelo molde do canal. A adaptação usa as ferramentas do Vortex (`get_reference`, `study_references`, `view_frames`, `save_blueprint`); o CLI externo do rea-video não é necessário. Os textos foram traduzidos e condensados sob a licença Apache 2.0, com aviso em `skills/global/rea-video/NOTICE` e licença em `skills/global/rea-video/LICENSE`.

A Skill foi aplicada à mão, passo a passo, em um exemplo do REV, e o resultado foi comparado com a ficha técnica do autor. Volume, selo, fundo e brilho coincidiram, com diferenças de tom nas cores. Isso confere o método e as imagens que o agente recebe. Não mede como cada modelo de IA segue a Skill.
