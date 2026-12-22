# Fases

| Fase | Entrega | Estado |
|---|---|---|
| 1. Foundation | App, navegação, canais, pastas, SQLite, configurações | Concluída |
| 2. Agent Core | Model Router, agente, ferramentas nativas, permissões, painel de conversa | Concluída |
| 3. Skill System | Registro, criação, versões e validação de Skills | Próxima |
| 4. Editorial | Channel Research, Scriptwriting, pautas, roteiros em cenas | Pendente |
| 5. Video Intelligence | Referências, quadros, análise, Video Blueprint | Pendente |
| 6. Production | Cenas, Remotion, FFmpeg, inspeção, thumbnails, metadados | Pendente |

## Plano da fase 3

1. `skill-factory`: formato de Skill com manifesto, instruções, dependências e arquivos.
2. Registro de Skills globais e de canal, com isolamento.
3. Validação antes de disponibilizar: manifesto, arquivos, dependências e teste próprio.
4. Versões imutáveis e restauração.
5. O agente lista, carrega, cria e atualiza Skills. Executar um script de Skill pede autorização.
6. Telas das duas bibliotecas de Skills.

## Teste de aceitação da versão 0.1

Etapas 1 a 4 (abrir, criar o canal, configurar, escolher o modelo) funcionam. A etapa 15 (arquivos e histórico) funciona para canais e vídeos criados. As etapas 5 a 14 dependem das fases 3 a 6. O agente já escreve textos em Scripts, mas o roteiro estruturado em cenas é da fase 4.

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
