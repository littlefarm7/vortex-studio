# Arquitetura

## Módulos atuais

```
apps/desktop/            interface React + TypeScript
apps/desktop/src-tauri/  ponte Tauri: comandos, log, janela
production/engine/       plano, narração, renderização, inspeção e pacote
production/narrator/     vozes de referência e script dos narradores (Python)
production/remotion/     motor que desenha as camadas (TypeScript)
intelligence/video-analysis/  medição de vídeos, transcrição e Blueprint
intelligence/research/   busca na internet e leitura de páginas
intelligence/editorial/  formato do roteiro, verificação e exportação
skills/global/           Skills que vêm com o aplicativo
skill-factory/           criação, validação e versões de Skills
storage/                 SQLite, pastas dos canais, vídeos e histórico
core/model-router/       um adaptador por provedor de IA
core/agent/              agente único: contexto, ferramentas e permissões
core/native-tools/       arquivos, processos e detecção de programas
```

A interface só fala com `src/api.ts`, que chama os comandos em `src-tauri/src/commands.rs`. Os comandos não têm regra de negócio. `storage` não conhece Tauri nem IA.

## Regras de armazenamento

1. **O canal tem um caminho próprio no banco.** Mudar o diretório principal afeta só canais novos.
2. **Cada pasta tem um marcador**, `.vortex-channel.json`, com o id do canal. Só a pasta com o marcador certo é aceita ao localizar um canal.
3. **O estado da pasta é lido do disco**, nunca do banco. Antes de gravar, o app exige que ela exista, tenha o marcador e aceite escrita.
4. **Nada é sobrescrito.** Pastas são criadas com uma operação que falha se o nome existe; então o próximo número é usado.
5. **Vídeos guardam caminho relativo ao canal.** Mover o canal não quebra os vídeos.
6. **Renomear o canal não renomeia a pasta.**
7. **Arquivar não apaga nada.** Ainda não há exclusão definitiva.
8. `Identity/identity.json` é uma cópia para leitura. A fonte oficial é o banco.

## Agente

1. **Uma mensagem, um ciclo.** `Agent::run` chama o modelo, executa as ferramentas e repete até a resposta final, com limite de 30 etapas.
2. **Contexto do canal.** Identidade, vídeos e memória entram em todo pedido. Nada de outro canal é lido.
3. **Mensagens neutras.** O histórico gravado não depende do provedor. O raciocínio assinado do modelo só é reenviado dentro do mesmo ciclo, porque o Claude o recusa se o começo da conversa mudar.
4. **Resposta incompleta não executa nada.** Se ela foi cortada ou recusada, as chamadas de ferramenta são descartadas.
5. **Cancelar é descartar o ciclo.** Os programas iniciados são encerrados com seus filhos. Na próxima mensagem, a chamada interrompida é informada ao modelo como falha.
6. **Contexto local.** O tamanho é consultado no Ollama ou no llama.cpp; sem resposta, assume 4.096 tokens.

## Skills

1. **Banco e disco.** O SQLite guarda registro, estado, relatório e impressão digital (SHA-256). O conteúdo fica na pasta da versão.
2. **Versões não mudam.** Atualizar cria `v<N>`; restaurar troca qual está em uso.
3. **Nada entra em uso sem validação.** O banco também recusa ativar uma versão não validada.
4. **Integridade.** A impressão digital é conferida a cada carregamento. Arquivo alterado por fora bloqueia a versão.
5. **Níveis.** Globais ficam na pasta de dados do aplicativo; as do canal, em `Skills/` dentro dele. A do canal substitui a global de mesmo identificador.

## Editorial

1. **Fonte encontrada não é fonte lida.** Resultados de busca ficam como `result`; páginas abertas, como `page`. O roteiro só aceita um fato confirmado com ao menos uma `page`.
2. **O modelo cita números, não endereços.** Cada fonte tem um número no banco. Uma fonte inexistente impede gravar.
3. **Roteiro no banco, cópias em disco.** Cada gravação cria uma versão e atualiza `script.md` e `storyboard.json`. Uma edição manual nesses arquivos vai para `History/versions` antes da troca.
4. **Contrato com a produção.** `storyboard.json` tem o campo `schema`. Mudança incompatível troca o número.
5. **Rede.** A leitura recusa endereços do computador e da rede local, confere cada redirecionamento, limita a 5 MB e não executa scripts da página.

## Referências e Blueprint

1. **Medido e interpretado ficam separados.** O campo `measured` é calculado pelo aplicativo a cada gravação. O agente só escreve `interpretation`.
2. **O agente só descreve o que observou.** Sem quadros vistos, não grava a parte visual; sem transcrição, não descreve a fala; trilha e efeitos, nunca, porque nada no aplicativo ouve o som.
3. **Visão em um passo.** `study_references` faz todas as consultas ao mesmo tempo e guarda a resposta. `view_frames` só tira dúvidas, com limite, e envia os quadros a um modelo e devolve texto. Funciona mesmo que o modelo do agente não enxergue.
4. **Trabalhos longos** usam conexão própria com o banco, um por referência, e podem ser interrompidos.
5. **O molde é um Blueprint escolhido, e todo Blueprint é uma Skill.** Cada canal tem no máximo um molde. A Skill é gravada junto, sem autorização, porque é só texto feito dos dados do Blueprint. Ela guarda a versão de origem nas notas.

## Produção

1. **Plano, não código.** Cada cena é uma lista de camadas em JSON. O agente nunca escreve código que será executado (ADR 0003).
2. **Três etapas.** O Remotion desenha o vídeo mudo; o FFmpeg junta narração, trilha e efeitos; a inspeção confere o resultado.
3. **O roteiro manda na narração.** O plano guarda de qual versão do roteiro veio. Atualizar mantém o visual das cenas.
4. **A cena se ajusta à fala.** A duração cresce se a narração for maior que o previsto, sempre em quadros inteiros.
5. **Só um vídeo aprovado vira final.** Os reprovados ficam em `renders/`, com o relatório.
6. **Avisos do motor.** Ao desenhar, ele mede os textos e avisa o que não coube.
7. **Mídia na janela.** Um servidor em 127.0.0.1, com endereço secreto por sessão, entrega só materiais e renderizações do canal.
8. **Narração local.** Kokoro e Qwen3-TTS rodam em um Python isolado, instalado a pedido (ADR 0004). A voz é escolhida por canal.
9. **Motor versionado.** A pasta instalada guarda a impressão digital dos arquivos. Uma versão nova do aplicativo pede nova instalação.

## Banco

SQLite em modo WAL. As migrações ficam em `storage/src/db.rs`; `user_version` conta as aplicadas. Nunca edite uma migração publicada: acrescente outra. Um banco mais novo que o app é recusado.

## Segurança

- A interface só acessa os comandos do app e o seletor de pastas (`capabilities/default.json`).
- Abrir pasta recebe um id cadastrado, não um caminho.
- Chaves de API ficam no cofre do sistema e nunca voltam para a interface. São enviadas só ao endereço oficial do provedor.
- O agente só acessa arquivos dentro da pasta do canal, sem seguir atalhos para fora. As permissões estão no ADR 0002.
- A política de conteúdo (CSP) bloqueia scripts e conexões externas.

## Riscos conhecidos

| Risco | Tratamento |
|---|---|
| Modelos locais pequenos erram chamadas de ferramenta e roteiros longos | Erros voltam ao modelo para correção; os limites de cada modelo estão no README |
| Código gerado pelo agente roda no computador do usuário | Vídeos não usam código gerado (ADR 0003). Comandos e scripts de Skill exigem autorização, com limite de tempo e sem chaves no ambiente |
| Baixar vídeos por link pode violar termos ou direitos autorais | Arquivo local é o caminho principal; baixar exige yt-dlp instalado e confirmação de permissão a cada vez |
| Entre a conferência do endereço e a conexão, o DNS pode mudar | Risco aceito: exige um site malicioso ativo e só expõe texto ao agente |
| O GDELT e a Wikipédia podem mudar regras ou limites | Cada serviço fica isolado em uma função; o app respeita 5 s entre pedidos ao GDELT |
| Remotion exige licença paga para algumas empresas | O usuário confirma a licença antes de instalar; o motor fica isolado em `production/remotion` |
| No macOS, apps abertos pelo Finder podem não enxergar programas do terminal | Pendente: permitir informar o caminho do programa |

## Lançamento

1. Mude a versão em `Cargo.toml`, `apps/desktop/package.json` e `tauri.conf.json`.
2. Escreva `docs/releases/<versão>.md`.
3. Em [Actions, Lançamento](https://github.com/littlefarm7/vortex-studio/actions/workflows/release.yml), clique em **Run workflow**. O GitHub compila nos três sistemas, instala e abre cada pacote e só publica se todos passarem.
