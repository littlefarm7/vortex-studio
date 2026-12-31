# Materiais reais, referências e banco de imagens

Adaptado de rea-video (Apache-2.0).

## Três origens diferentes

1. **Material real do usuário** — pixels que o projeto não gerou nem desenhou: vídeo gravado pelo autor/cliente, foto de produto, captura de tela, gravação de tela, print de conversa, logo fotografado/escaneado. Para refazer, o usuário precisa fornecer o arquivo. **Nunca diga para gerar por IA** nem prometa recriar um print.
2. **Referência visual** — coisa que aparece dentro de uma cena gerada por IA, um render 3D ou um desenho: personagem, produto, ambiente, logo. Não é arquivo obrigatório; vira imagem de referência para a geração/modelagem.
3. **Banco de imagens, banco de vídeo, trilha e filme** — aéreas, escritórios, natureza, cenas de filme, músicas. Não são material próprio do usuário: diga "buscar equivalente" ou "licenciar", e para filme "não reutilizar sem direitos".

## Como identificar no que foi visto

- **Integral:** um plano inteiro que é foto, print ou gravação de tela; a classificação da base já é o material (`screen_capture`, `still_motion` de foto).
- **Embutido:** uma janela, um print, um vídeo pequeno ou uma foto dentro de uma cartela de código, de um 3D ou de uma captura. Olhe atrás dos textos e das formas; logos e imagens pequenas também contam.
- **Personagem/produto dentro de IA/3D:** referência visual, não material real.
- **Texto de interface:** menus, barras, abas e campos denunciam captura real; texto de cartela não conta.
- **Fundo escuro com foto ou textura:** pode ser imagem de banco; se for só textura gráfica, é base de código.

## O que registrar em `shots` e `materials`

- Em cada plano, no campo `material`: "material real do usuário: captura do painel X", "referência visual: foto do produto", "nenhum material externo" ou "plano de código próprio".
- Em `materials` (lista do Blueprint), só o que o usuário **tem de fornecer** para produzir algo no estilo, por exemplo:
  - "Captura de tela do painel do produto (substituir pelo print novo)".
  - "Foto do produto com fundo limpo (para a cena de referência)".
  - "Logo em SVG/PNG".
- Para banco/filme, use o campo `material` do plano para dizer "buscar imagem de banco equivalente" ou "licenciar clipe"; não coloque em `materials`.
- Se não tem certeza se uma imagem embutida é real ou gerada, escreva "foto/print, real ou IA a confirmar".

## Falta de material

Se o usuário não tem a captura/foto, a produção deve ser adaptada: cartela com texto, gráfico ou composição em camadas no lugar; o plano de refazer deve dizer o que será substituído, não fingir que a IA consegue desenhar o print real.
