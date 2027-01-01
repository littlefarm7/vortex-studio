# Pesquisa, pautas e roteiros

## Do tema ao vídeo

1. **Pesquisa editorial:** busque um tema ou clique em **Pedir temas ao assistente**.
2. Leia as páginas importantes. O texto fica guardado e a fonte recebe um número.
3. **Banco de pautas:** aprove, edite ou descarte as ideias.
4. Em uma pauta aprovada, clique em **Pedir roteiro ao assistente**. Também é possível escrever à mão em **Roteiros**.
5. Confira os pontos de atenção, edite as cenas e salve.
6. Clique em **Ver storyboard** para revisar os quadros visuais de cada cena. A página também pode ser aberta no navegador e impressa.
7. Clique em **Criar vídeo**. O roteiro e o storyboard vão para a pasta do vídeo.

Para partir de uma história pronta, escolha **Novo roteiro**, preencha o título e cole a história no campo **História pronta**. O assistente a transforma em cenas e o Vortex gera o storyboard visual automaticamente.

## Serviços de busca

| Onde | Serviço | Chave |
|---|---|---|
| Notícias | GDELT, últimos 90 dias no máximo | Não precisa |
| Enciclopédia | Wikipédia | Não precisa |
| Web | Brave Search | Opcional, paga por uso |

Nas notícias, a data é quando o GDELT viu a página. Confira a data na própria página.

## Fatos

- **Confirmado:** exige ao menos uma fonte lida.
- **Incerto:** estimativa, versão de uma das partes ou fonte não lida.

O aplicativo confere se a fonte existe e foi lida. Ele não confere se o texto dela sustenta a frase: essa revisão é sua.

## Avisos ao salvar

- Narração longa demais para a duração da cena, a 2,5 palavras por segundo.
- Soma das cenas mais de 15% distante da duração pretendida.
- Números na narração sem fato registrado.
- Falta de gancho ou de descrição visual.

## Arquivos

`Scripts/<número>-<título>/` e, depois de criar o vídeo, `Projects/Video-NNN/` recebem:

- `script.md`: para ler e revisar.
- `storyboard.json`: dados das cenas e o bloco `storyboard`, com um painel visual por cena (quadro SVG, enquadramento, câmera, transição, tempo e prompt de imagem). O campo `schema` continua `vortex.storyboard/1`.
- `storyboard.html`: página autocontida com os quadros desenhados, narração, direção e materiais, pronta para revisar, compartilhar ou imprimir.

O storyboard visual é desenhado no próprio computador, sem gastar IA: mapas, gráficos, personagens, prédios, paisagens, objetos ou composições abstratas são escolhidos pelos termos concretos da descrição visual e da direção. Ajuste `visual` e `direction` na cena e salve para redesenhar os quadros.

As Skills **Channel Research** e **Scriptwriting** vêm com o aplicativo, na biblioteca global. Edite-as ou copie-as para um canal para mudar o método.
