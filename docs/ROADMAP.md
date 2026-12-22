# Fases

| Fase | Entrega | Estado |
|---|---|---|
| 1. Foundation | App, navegação, canais, pastas, SQLite, configurações | Concluída |
| 2. Agent Core | Model Router, agente, ferramentas nativas, permissões, painel de conversa | Concluída |
| 3. Skill System | Registro, criação, versões e validação de Skills | Concluída |
| 4. Editorial | Channel Research, Scriptwriting, pautas, roteiros em cenas | Próxima |
| 5. Video Intelligence | Referências, quadros, análise, Video Blueprint | Pendente |
| 6. Production | Cenas, Remotion, FFmpeg, inspeção, thumbnails, metadados | Pendente |

## Plano da fase 4

1. Skills globais Channel Research e Scriptwriting, instaladas com o aplicativo.
2. Ferramenta de leitura de páginas da internet, com registro da fonte e da data. A busca depende de um serviço: definir qual, sem torná-lo obrigatório.
3. Banco de pautas no SQLite, com estado, prioridade e fontes.
4. Roteiro estruturado em cenas, com validação do formato, exportação para `script.md` e `storyboard.json` e ligação com o vídeo.
5. Separação entre fato confirmado, incerto e sem fonte.
6. Telas de Pesquisa editorial, Banco de pautas e Roteiros.

## Teste de aceitação da versão 0.1

Etapas 1 a 4 (abrir, criar o canal, configurar, escolher o modelo) funcionam. A etapa 15 (arquivos e histórico) funciona para canais e vídeos criados. As etapas 5 a 14 dependem das fases 4 a 6. A base da etapa 8 (criar Skill de produção) já existe, mas criar uma a partir de um Blueprint é da fase 5. O agente já escreve textos em Scripts, mas o roteiro estruturado em cenas é da fase 4.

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
