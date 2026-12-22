# Fases

| Fase | Entrega | Estado |
|---|---|---|
| 1. Foundation | App, navegação, canais, pastas, SQLite, configurações | Concluída |
| 2. Agent Core | Model Router, agente, ferramentas nativas, permissões, painel de conversa | Concluída |
| 3. Skill System | Registro, criação, versões e validação de Skills | Concluída |
| 4. Editorial | Channel Research, Scriptwriting, pautas, roteiros em cenas | Concluída |
| 5. Video Intelligence | Referências, quadros, análise, Video Blueprint | Próxima |
| 6. Production | Cenas, Remotion, FFmpeg, inspeção, thumbnails, metadados | Pendente |

## Plano da fase 5

1. Adicionar referências por arquivo de vídeo. Link com yt-dlp, se instalado, com autorização e aviso sobre direitos.
2. Medidas por FFmpeg: duração, resolução, cortes, ritmo, volume e silêncio.
3. Extração de quadros e paleta de cores.
4. Transcrição da fala com um programa local, opcional.
5. Análise dos quadros por um modelo com visão, quando houver.
6. Video Blueprint estruturado, que separa o que foi medido do que foi interpretado.
7. Molde do canal, a partir de um ou mais Blueprints, e geração de Skill de produção.

## Teste de aceitação da versão 0.1

Etapas 1 a 4 (abrir, criar o canal, configurar, escolher o modelo) e 9 a 11 (pedir, gerar e aplicar a Skill no roteiro) funcionam. A etapa 15 (arquivos e histórico) funciona para canais e vídeos criados. As etapas 5 a 8 dependem da fase 5, e as 12 a 14, da fase 6. A base da etapa 8 (criar Skill de produção) já existe, mas criar uma a partir de um Blueprint é da fase 5.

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
- **Imagens:** o agente ainda não analisa imagens. Entra com a inspeção de quadros, na fase 5.
- **Exclusão de conversas:** ainda não existe.

## Pendências da fase 3

- **Blueprint para Skill:** depende do Video Blueprint, da fase 5.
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
