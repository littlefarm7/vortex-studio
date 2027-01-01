# Manual do Vortex Studio

O Vortex Studio organiza canais de conteúdo e produz vídeos com a ajuda de um assistente de IA. Este manual segue a ordem de uso. Os nomes em negrito são os que aparecem na tela.

## 1. Preparar o computador

Faça uma vez só. O Vortex instala o que falta.

1. Abra **Visão geral**. Se faltar algo, aparece o quadro **Prepare o computador**. Ele também fica em **Ferramentas**.
2. Leia e marque a licença do Remotion, o motor que desenha os vídeos.
3. Desmarque o que não quiser. A voz natural é a maior parte: cerca de 5 GB.
4. Clique em **Instalar tudo o que falta** e espere. Pode levar vários minutos, conforme a internet.

Tudo vai para a pasta do Vortex. Ele não pede senha nem muda o seu sistema. Se um item falhar, os outros continuam: clique de novo para tentar só o que faltou.

## 2. Conectar a IA

1. Abra **Modelos de IA**.
2. Escolha uma opção:
   - **OpenAI · ChatGPT:** clique em **Continuar com ChatGPT** e autorize o Vortex no navegador do computador. É necessário um plano elegível com permissão para uso em aplicativos locais. Selecione um modelo da sua conta para o assistente ou para analisar imagens. Em **Gerenciar uso no ChatGPT**, confira limites e o uso de créditos. Para trocar de conta, selecione outra ou **Adicionar outra conta** e confirme no navegador. **Sair da conta** encerra a sessão ativa e preserva o nome para o próximo login. O Vortex usa o cofre de senhas do sistema.
   - **OpenCode Go:** clique em **Entrar com a conta do OpenCode** e confirme no navegador.
   - **Claude:** instale o Claude Code e clique em **Entrar com a conta Claude**.
   - **IA grátis neste computador:** o Vortex mostra o modelo indicado para a sua máquina. Clique em **Baixar e usar** e espere. Não precisa de conta nem, depois do download, de internet. Pede 8 GB de memória ou mais.
3. Escolha o modelo do assistente.
4. Escolha também um modelo com visão. Sem ele, o assistente não vê as cenas nem as referências.

A IA local é mais simples que as das assinaturas. Sem placa de vídeo, um roteiro curto leva alguns minutos, e o modelo erra mais em vídeos longos. Em **Ver outros modelos**, cada um mostra se cabe no seu computador. O modelo sai da memória sozinho quando fica 90 segundos sem uso.

## 3. Escolher a voz

1. Abra **Configurações** e vá até **Narração**.
2. O **Voicebox** é o narrador principal. Se não o instalou no passo 1, clique em **Instalar** ao lado dele.
3. Escolha a voz e clique em **Ouvir amostra**. Narrador, Narradora, Mistério e Energia foram criadas para o português do Brasil.

O Voicebox fala 23 línguas. Ele usa o **Idioma** escrito em **Identidade do canal**: em um canal com “Inglês”, a mesma voz narra em inglês.

Sem placa de vídeo, cada segundo de fala leva de 3 a 6 segundos. Para rascunhos, o **Kokoro** é mais rápido. O **Piper** é o mais leve: narra quase na hora, mesmo em computador simples, com três vozes brasileiras ou um arquivo de voz seu. O **Qwen** continua disponível.

### Narração no ritmo das referências

Alguns vídeos têm a fala acelerada. O Vortex copia isso:

1. Em **Ferramentas**, instale **Ouvir as referências**. Ele usa o Hex com o modelo Parakeet v3, que rodam no seu computador sem internet.
2. Adicione os vídeos em **Referências** e peça o molde ao assistente. Ele ouve cada um e mede as palavras por minuto.
3. Crie o vídeo. Se as referências falam rápido, o roteiro vem com mais texto por cena, e a voz acelera sem ficar mais fina.

Um molde feito antes desta versão não tem essa medida: peça ao assistente para refazê-lo. Para mudar em um vídeo só, use **Ritmo da narração**, em **Estilo e som**. As suas gravações não são aceleradas.

Para criar uma voz sua, instale o **Criador de vozes** e descreva idade, timbre e ritmo.

Cada canal pode ter a própria voz, em **Identidade do canal**.

Para usar as suas vozes do VoiceStudio:

1. Instale o VoiceStudio, gratuito, em voicestudio.sh. Abra-o e conclua a configuração.
2. Instale nele um motor que fale português e salve uma voz.
3. No Vortex, em **Narrador**, escolha **VoiceStudio, com as suas vozes**.
4. Escolha a voz e clique em **Ouvir amostra**.

O modelo padrão dele, OmniVoice, não permite uso comercial. Para canal monetizado, use outro motor. Só use a voz de alguém com autorização da pessoa.

## 4. Criar um canal

1. Clique em **Novo canal**.
2. Preencha nome, nicho, público e tom. O assistente usa essas informações em tudo o que escreve.
3. Clique em **Criar canal**.

Cada canal tem pasta própria. O assistente não mistura informações de canais diferentes.

## 5. Instalar o motor de vídeo

1. Abra o canal e entre em **Produção**.
2. Leia e confirme a licença do Remotion.
3. Clique em **Instalar motor** e espere terminar.

Depois de atualizar o aplicativo, este botão pode aparecer de novo. Clique nele outra vez.

## 6. Fazer um vídeo do jeito rápido

1. Abra o canal. A tela **Criar** aparece primeiro.
2. Escreva o tema. Um tema por linha: cada linha vira um vídeo, um depois do outro.
3. Escolha embaixo da caixa:
   - **Estilo:** um dos prontos ou um Blueprint do canal.
   - **Proporção:** 9:16 ou 16:9. Clique para trocar.
   - **Duração:** de 20 segundos a 5 minutos.
   - **Visual:** código, IA generativa ou os dois.
   - **Voz e legenda:** o narrador e as legendas.
4. Se não quiser confirmar cada ação, marque **Fazer tudo sem perguntar**.
5. Clique na seta ou aperte Enter. Para escrever outra linha, use Shift+Enter.
6. Acompanhe a conversa. O vídeo pronto aparece nela.
7. Assista e peça mudanças ali mesmo, como em um chat.

As outras abas da caixa:

- **Referências:** cole links de vídeos que você tem permissão para estudar. O assistente grava o estilo deles.
- **Roteiro e voz:** cole um texto pronto. Ele é narrado como está.

O tema fica melhor quando é específico. Fraco: “Ártico”. Bom: “Por que a Rússia está construindo quebra-gelos no Ártico”.

**O que a opção libera:** o assistente executa comandos no computador e substitui arquivos do canal sem pedir. Ele também lê páginas da internet, e uma página mal-intencionada pode tentar enganá-lo. Se preferir conferir cada ação, deixe a opção desmarcada. Tudo o que foi feito sem perguntar fica em **Histórico**.

## 7. Fazer um vídeo passo a passo

Use este caminho para controlar cada etapa.

1. **Pesquisa editorial:** clique em **Pedir temas ao assistente** ou faça uma busca.
2. **Banco de pautas:** escolha uma pauta e clique em **Pedir roteiro ao assistente**.
3. **Roteiros:** abra o roteiro, leia, corrija as cenas e confira **Pontos a conferir** e **Fontes lidas**.
4. Clique em **Criar vídeo**.
5. **Produção:** clique em **Produzir** e depois em **Pedir visual ao assistente**.
6. Clique em **Desenhar** para ver uma cena e em **Ouvir narração** para ouvi-la.
7. Em **Estilo e som**, escolha cores, trilha e legendas. Clique em **Salvar plano**.
8. Escolha a resolução e clique em **Renderizar vídeo**. Use 540p para rascunho e 1080p para o final.
9. Em **Publicação**, revise título, descrição e tags.
10. Clique em **Exportar**.

Se o roteiro já estiver bom, o botão **Produzir até o fim** faz as etapas 5 a 9 de uma vez.

## 8. Copiar o estilo de um vídeo

1. Em **Referências**, adicione um arquivo ou um link. Use vídeos que você tem permissão para baixar e estudar.
2. Em **Engenharia reversa**, clique em **Analisar**.
3. Clique em **Criar o molde com as referências**. O assistente une todas as do canal. Se quiser só algumas, abra **Fazer um Blueprint só com algumas**.
4. Abra o Blueprint e leia **Reconhecível em um segundo** e **Viabilidade no Vortex**. Corrija o que estiver errado em **Editar**.
5. Pronto: o primeiro Blueprint já é o molde do canal, e já é uma Skill própria dele. Se o canal tiver outro molde, clique em **Usar como molde do canal** para trocar.

Ao adicionar uma referência nova, clique de novo: o mesmo molde melhora, e a versão anterior fica guardada. Prefira referências de estilos parecidos: quanto mais diferentes, menos se repete entre elas.

O assistente vê cada vídeo uma vez e guarda o que viu. Um novo pedido com o mesmo vídeo começa pela escrita.

Os vídeos do canal seguem esse estilo. Para comparar, peça ao assistente: “Compare o vídeo 3 com o molde”.

O aplicativo copia o estilo, não o conteúdo. Marcas, personagens e músicas da referência ficam de fora.

## 9. Tecnologias de vídeo

O assistente escolhe sozinho. Para pedir uma, diga o nome dela.

- **Three.js:** 3D, como globos, objetos, cidades e câmera em movimento.
- **Shaders:** fundos vivos, como névoa, fogo e água.
- **Canvas:** partículas e desenho quadro a quadro.
- **D3:** gráficos, redes e mapas de dados.
- **anime.js:** vários elementos entrando em sequência.
- **Remotion:** textos, mapas, contadores, imagens, vídeos e transições.

Exemplos de pedido:

- “Refaça a cena 2 em 3D com Three.js: um globo que gira até o Brasil.”
- “Ponha um fundo de névoa em shader na cena 1.”
- “Mostre os dados da cena 4 em um anel feito com D3.”

O 3D é o mais lento. Em um computador com 4 núcleos e sem placa de vídeo, 3 segundos de um globo em 1080p levaram 16 segundos. As cenas prontas são reaproveitadas.

Para filmagens e pessoas, ligue a IA generativa, no capítulo 10, ou adicione vídeos seus em **Assets**.

## 10. Cenas geradas por IA

Opcional. O Muse, da Meta, cria filmagens e imagens para as cenas.

1. Em **Modelos de IA**, vá até **Imagem e vídeo por IA**.
2. Escolha o gerador:
   - **Muse pela assinatura:** instale o Muse Code com o comando da tela, execute `muse` no terminal e entre pelo navegador. Usa a cota do seu plano.
   - **Muse pela API:** crie uma chave em dev.meta.ai e salve. Cobra US$ 0,08 por segundo de vídeo e US$ 0,01 por imagem.
3. Clique em **Testar conexão**. O teste não gera nada nem cobra.
4. Na API, defina o **Gasto máximo por pedido**.
5. Na tela **Criar**, em **Visual**, escolha **IA generativa** ou **Os dois**.

**Os dois** costuma ser a melhor escolha: a IA filma lugares e pessoas, e o código faz textos, mapas e números, que a IA erra.

Várias plataformas pedem que você avise que o vídeo tem cenas feitas com IA. A Meta recusa famosos, políticos, marcas e personagens conhecidos.

## 11. Corrigir e melhorar

- Peça uma mudança por cena, com o número dela: “Na cena 3, aumente o título e troque o mapa por um gráfico”.
- Uma fala saiu estranha? Clique em **Refazer narração** ou mude o texto.
- Não gostou da mudança? Abra **Versões do plano** e clique em **Restaurar esta versão**.
- O mesmo problema volta sempre? Peça ao assistente para guardar a regra na memória do canal.

## 12. Antes de publicar

Todo vídeo aprovado já sai com uma thumbnail, no cartão da conversa e na página do vídeo. Para mudar, peça ao assistente ou edite em **Pacote de publicação**.

1. Assista ao vídeo inteiro.
2. Confira números, nomes e datas nas fontes. A IA erra.
3. Leia os avisos do relatório.
4. Confira se você pode usar as imagens, as músicas e a voz.

## 13. Usar no celular

O aplicativo Android abre este mesmo Vortex, com todas as telas e funções. O computador faz o trabalho e guarda os arquivos. Por isso ele precisa estar ligado, com o Vortex aberto, na mesma rede do celular.

**Ligar pela primeira vez**

1. Copie o arquivo `.apk` para o celular e toque nele. O Android pede para permitir a instalação desta fonte. É preciso Android 10 ou mais novo.
2. No computador, abra **Configurações** e marque **Permitir o acesso pelo celular**.
3. Clique em **Parear um celular**.
4. No celular, abra o Vortex Studio e toque em **Ler QR code**. Sem câmera, use **Colar código em texto**.

**No dia a dia**

- O que você pede em um aparelho aparece no outro. Um vídeo pode começar no celular e terminar no computador.
- Pode apagar a tela: o computador continua. O celular avisa quando o pedido termina ou precisa de autorização.
- Para enviar arquivos, escolha entre os do celular e os do computador.
- Em um vídeo pronto, use **Salvar no celular** ou **Compartilhar**.
- **Abrir pasta** e o login da conta Claude abrem na tela do computador.

**Segurança**

- Quem pareia um celular controla o Vortex, com acesso aos arquivos e programas do computador. Não mostre o QR code a outras pessoas.
- Perdeu o celular? Em **Configurações**, clique em **Remover** ao lado dele. O acesso acaba na hora.
- Fora de casa, os dois aparelhos precisam estar na mesma rede privada, como a do Tailscale. Não abra a porta do Vortex no roteador.

## 14. Gerenciar e recuperar conteúdo

Abra **Gerenciamento** na barra lateral.

- **Conteúdo:** escolha um canal e um tipo (moldes, perfis de estilo, DNA audiovisual, storyboards, perfis de voz, assets ou thumbnails catalogadas). Crie, edite, duplique, arquive ou mova para a lixeira. Nos moldes, também é possível renomear, regenerar a Skill de produção, restaurar uma versão e transferir para outro canal.
- **Seus canais:** o menu de três pontos (ou o clique direito) reúne Abrir, Editar, Arquivar, Duplicar e Excluir. Antes de excluir, o Vortex mostra a contagem de vídeos, projetos, moldes, Skills do canal, referências, DNA, memórias, assets, roteiros, thumbnails, renderizações, histórico e checkpoints. Escolha entre excluir somente o cadastro (os arquivos ficam onde estão), excluir o canal e o conteúdo exclusivo (recuperável na lixeira), arquivar ou mover para a lixeira. Recursos globais e de outros canais nunca são apagados.
- **Produção:** marque vários vídeos para excluir em lote. Escolha quais partes entram na lixeira: vídeo final, código-fonte, projeto editável, cenas intermediárias, narração, trilha, efeitos, assets, thumbnail, roteiro, descrição, metadados, cache e histórico. Excluir no Vortex não apaga publicações no YouTube, TikTok ou outras plataformas.
- **Lixeira:** mostra tipo, origem, data, espaço ocupado e expiração. Restaure um item ou vários, exclua permanentemente, esvazie a lixeira ou configure a retenção automática (30 dias por padrão; zero desliga). A restauração de um canal traz de volta também registros, projetos, moldes, referências e arquivos movidos.
- **Armazenamento:** mostra o espaço por canal e categoria, arquivos órfãos, duplicatas e arquivos gerenciados. É possível limpar temporários, remover órfãos e esvaziar a lixeira. A limpeza só age dentro das pastas gerenciadas pelo Vortex; arquivos originais do usuário fora delas não são tocados.
- **Skills:** o Skill Manager lista categoria (Core, Global, Channel, Custom, Imported ou Experimental), origem, versão, canais, dependências, ferramentas, testes e histórico. Permite ativar, desativar, copiar, exportar, excluir e restaurar originais. A **rea-video** e a **video-blueprint** são essenciais e protegidas contra exclusão; **Restaurar original** reinstala a versão distribuída com o aplicativo.
- **Operações:** registra quem excluiu, restaurou, moveu, limpou ou regenerou, com data e alvo.

O agente também pode fazer essas operações por linguagem natural, como “exclua os vídeos 2 e 3”, “limpe os temporários” ou “restaure o molde da lixeira”. Exclusões, limpezas e regenerações pedem autorização; com **Fazer tudo sem perguntar**, ficam registradas no histórico como aprovadas automaticamente. Exclusões são recusadas enquanto houver produção, renderização ou análise em andamento; cancele a tarefa ou aguarde.

## 15. Problemas comuns

- **“Instale o motor de vídeo”, FFmpeg ou Node.js não encontrado:** abra **Ferramentas** e clique em **Instalar tudo o que falta**.
- **O Voicebox não abriu ou parou:** costuma ser falta de memória. Feche outros programas ou use o Kokoro.
- **O assistente diz que não viu as cenas:** escolha um modelo com visão em **Modelos de IA**.
- **O assistente para e pede autorização:** clique em **Autorizar** ou marque **Fazer tudo sem perguntar**.
- **“A cena não terminou de desenhar”:** peça ao assistente para simplificar o código dessa cena.
- **“O limite por pedido” do Muse foi atingido:** aumente-o em **Modelos de IA** ou use menos cenas geradas.
- **Limite da assinatura atingido:** espere a renovação ou troque o modelo.
- **A pasta do canal sumiu:** se você a moveu, o aplicativo oferece localizar a pasta.
- **O VoiceStudio não aparece conectado:** abra-o, espere carregar e clique em **Verificar de novo**.
- **O celular não encontra o computador:** confira se os dois estão no mesmo Wi-Fi, e não na rede de visitantes. No Windows, permita o Vortex Studio no firewall, em redes privadas. No Linux com `ufw`, execute `sudo ufw allow 47810/tcp`.
- **O aviso do celular atrasou:** o Android segura avisos com a tela apagada há muito tempo. Nas configurações de bateria do celular, deixe o Vortex Studio sem restrição.
- **A voz sai robótica:** instale um narrador em **Configurações**.

## 16. Onde ficam os arquivos

Na pasta do canal, que abre em **Abrir pasta**:

- `Projects/Video-001/final/`: o vídeo pronto, a thumbnail e os textos.
- `Exports/`: as cópias exportadas.
- `Assets/`: suas imagens, vídeos e músicas.
- `Scripts/` e `Blueprints/`: roteiros e estilos.

Para fazer uma cópia de segurança, copie a pasta do canal inteira e a pasta de dados mostrada em **Configurações**. Os itens excluídos ficam em `trash/` dentro dessa pasta de dados até serem restaurados ou excluídos definitivamente.
