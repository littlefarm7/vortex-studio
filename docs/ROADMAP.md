# Fases

| Fase | Entrega | Estado |
|---|---|---|
| 1. Foundation | App, navegação, canais, pastas, SQLite, configurações | Concluída |
| 2. Agent Core | Model Router, agente, ferramentas nativas, permissões, painel de conversa | Concluída |
| 3. Skill System | Registro, criação, versões e validação de Skills | Concluída |
| 4. Editorial | Channel Research, Scriptwriting, pautas, roteiros em cenas | Concluída |
| 5. Video Intelligence | Referências, quadros, análise, Video Blueprint | Concluída |
| 6. Production | Cenas, Remotion, FFmpeg, inspeção, thumbnails, metadados | Próxima |

## Plano da fase 6

1. `production`: projeto Remotion por vídeo, a partir de `storyboard.json` e da Skill de produção.
2. Isolamento do código gerado, conforme o ADR 0002, antes de executar qualquer projeto escrito pelo agente.
3. Narração por voz local, importação de áudio, trilha e legendas.
4. Renderização em 16:9 e 9:16, com progresso, cancelamento e exportação para `final/` e `Exports/`.
5. Inspeção: quadros do resultado, texto cortado, elementos ausentes, duração e volume.
6. Assets do canal.
7. Content Packaging: thumbnails, títulos, descrição, capítulos e metadados.
8. Player do resultado no aplicativo e o teste de aceitação completo.

## Teste de aceitação da versão 0.1

Etapas 1 a 11 funcionam: abrir, criar o canal, configurar, escolher o modelo, adicionar referência, analisar, gerar Blueprint, criar a Skill de produção, pedir e gerar o roteiro, usar a Skill do canal. Faltam as etapas 12 a 14: criar, renderizar e ver o vídeo. A 15 funciona para tudo o que já existe.

## Pendências da fase 1

- Histórico de versões dos vídeos: depende dos arquivos de produção da fase 6.
- Exportação em várias resoluções: fase 6.
- Testado só no Linux. Falta verificar no Windows e no macOS.
- O seletor de pastas do sistema e a abertura no gerenciador de arquivos não têm teste automático.

## Pendências da fase 2

- **Provedores não testados com conta real:** Claude e OpenCode Go. O endereço do OpenCode Go veio do código oficial. O llama.cpp foi testado só por dentro do Ollama.
- **Windows e macOS:** cofre de senhas, encerramento de processos e caminhos não foram testados.
- **Isolamento de processos:** um programa autorizado tem acesso ao computador todo. Veja o ADR 0002.
- **Resumo de conversa longa:** hoje as mensagens mais antigas deixam de ser enviadas, com aviso. Elas continuam gravadas.
- **Autorizações salvas:** cada comando pede uma nova autorização.
- **Exclusão de conversas:** ainda não existe.

## Pendências da fase 3

- **Edição de arquivos na tela:** scripts entram por importação de pasta ou pelo agente.
- **Exclusão de Skill:** só é possível desativar. As versões nunca são apagadas.
- **Pacotes npm:** são declarados, mas não verificados.
- **Exportar em arquivo único:** ainda não existe. A pasta da versão pode ser copiada.

## Pendências da fase 4

- **GDELT:** testado só com respostas simuladas. O serviço recusou os pedidos do ambiente de desenvolvimento por limite de uso do endereço de rede. Conferir em um computador comum com `cargo test -p vortex-research --test live -- --ignored`.
- **Brave Search:** não testado com uma chave real.
- **PDF e páginas que exigem JavaScript ou login:** não são lidos. O aplicativo avisa.
- **Tendências:** a pesquisa usa notícias recentes. Dados de busca do Google e do YouTube não são consultados.
- **Exclusão** de fontes, pautas e roteiros: ainda não existe. Pautas podem ser descartadas.
- **Qualidade do roteiro:** depende do modelo. O aplicativo verifica formato, duração e fontes, não a qualidade do texto.
- **Identificação na rede:** o aplicativo se apresenta como VortexStudio, sem contato. A Wikimedia recomenda incluir um endereço de contato.

## Pendências da fase 5

- **Whisper e download com yt-dlp:** testados com programas simulados. O yt-dlp real leu os dados de um vídeo do YouTube, mas o download não foi testado: a rede de desenvolvimento bloqueia os servidores de vídeo.
- **Blueprint com IA real:** a visão foi testada com um modelo pequeno, em uma imagem simples. A qualidade do Blueprint não foi avaliada.
- **Transições graduais:** fusões não são detectadas como cortes.
- **Trilha, efeitos e ambiência:** só podem ser descritos pelo usuário.
- **Limites de movimento:** os valores que separam baixo, médio e alto foram escolhidos por estimativa.
- **Exclusão** de referências e Blueprints: ainda não existe.
