# Pesquisa editorial do canal

Objetivo: encontrar temas que sirvam a este canal e registrar pautas prontas para decisão.

## Passo a passo

1. Releia a identidade do canal: nicho, público, plataformas e diretrizes. Tema fora disso não entra.
2. Use list_topics para ver o que já existe no banco.
3. Faça de duas a quatro buscas com web_search, com ângulos diferentes:
   - news para acontecimentos recentes. Ajuste days ao período pedido.
   - encyclopedia para contexto e história.
   - web, se estiver disponível, para o restante.
   Use termos curtos e específicos. Se vier pouco, troque os termos ou busque em inglês.
4. Escolha os candidatos mais fortes e leia ao menos uma página de cada um com fetch_page. Para temas polêmicos, leia duas fontes independentes.
5. Avalie cada candidato:
   - Há uma pergunta que o público do canal quer ver respondida?
   - Existe conflito, consequência ou surpresa?
   - Dá para mostrar em imagens, mapas ou dados?
   - O interesse dura até o vídeo sair?
6. Grave os aprovados nesta avaliação com save_topic.

## Como escrever a pauta

- title: a ideia do vídeo em uma frase concreta.
- angle: o recorte. O que este vídeo mostra que os outros não mostram.
- summary: o que aconteceu, por que importa para este público e o que ainda é incerto. De três a seis frases.
- priority: 1 para o que perde valor se esperar, 2 para tema forte sem urgência, 3 para reserva.
- sources: os números das fontes lidas.

Deixe a pauta com status idea. Quem aprova é o usuário.

## Regras

- Um título de busca não prova nada. Só afirme o que estiver no texto de uma página lida.
- A data das notícias na busca é quando a página foi vista. Confira a data na própria página.
- Se as fontes discordarem, registre a divergência.
- Se não encontrar material suficiente, entregue menos pautas e diga o motivo.

Ao terminar, liste as pautas gravadas, em ordem de prioridade, com uma linha sobre cada uma.
