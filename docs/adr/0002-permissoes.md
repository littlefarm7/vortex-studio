# 0002. Permissões do agente

**Decisão:** autorizar por tipo de operação, com pedido ao usuário para o que pode destruir dados ou sair da pasta do canal.
**Data:** 22/12/2026. **Estado:** aceita.

| Operação | Autorização |
|---|---|
| Listar e ler arquivos do canal | Não pede |
| Criar arquivo novo, vídeo ou memória; excluir memória | Não pede |
| Substituir arquivo | Pede; a versão anterior vai para `History/versions` |
| Executar programa | Pede sempre, com o comando exato |
| Carregar Skill e ler arquivos dela | Não pede |
| Executar script de Skill | Pede sempre, com o comando exato |
| Criar ou atualizar Skill do canal | Pede; mostra as instruções, o código e o teste que será executado |
| Alterar Skill global | O agente não pode; só o usuário, pela tela |
| Buscar na internet; ler página que você citou ou que veio de uma busca | Não pede |
| Ler página de outro endereço | Pede, porque o endereço pode levar dados do canal |
| Gravar pauta ou roteiro | Não pede; roteiros têm versões |
| Analisar referência e ver quadros | Não pede; os quadros vão para o modelo escolhido pelo usuário |
| Baixar vídeo por link | O agente não pode; só o usuário, com confirmação |
| Gravar Blueprint | Não pede; tem versões |
| Gerar Skill de produção | Pede; mostra o Blueprint |
| Gravar plano ou pacote, desenhar cenas e renderizar | Não pede; usa só o motor do aplicativo |
| Instalar o motor de vídeo | O agente não pode; só o usuário, que confirma a licença |
| Arquivos fora do canal, marcador e identidade | Recusado |

Não há ferramenta para apagar arquivos nem para instalar dependências. Instalar exige `run_command`, que sempre pede autorização.

## Limite conhecido

Um programa autorizado roda com as permissões do usuário e pode ler ou alterar qualquer arquivo dele. O aplicativo informa isso no pedido. Ele não usa shell, tem limite de tempo, é encerrado com seus filhos e não recebe variáveis de ambiente que pareçam chaves ou senhas.

Isolamento de verdade depende do sistema: bubblewrap ou Landlock no Linux, sandbox no macOS e AppContainer no Windows. A produção de vídeo dispensou esse passo: as camadas são só dados (ADR 0003), e as cenas em código rodam na caixa isolada do navegador (ADR 0007). O limite continua valendo para comandos e scripts de Skill.

## Alternativas descartadas

- **Pedir autorização para tudo:** treina o usuário a aceitar sem ler.
- **Lista de programas seguros:** `python` e `ffmpeg` também podem apagar arquivos; o nome não basta.
