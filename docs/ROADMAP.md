# Fases

| Fase | Entrega | Estado |
|---|---|---|
| 1. Foundation | App, navegação, canais, pastas, SQLite, configurações | Concluída |
| 2. Agent Core | Model Router, agente, ferramentas nativas, permissões, painel de conversa | Próxima |
| 3. Skill System | Registro, criação, versões e validação de Skills | Pendente |
| 4. Editorial | Channel Research, Scriptwriting, pautas, roteiros em cenas | Pendente |
| 5. Video Intelligence | Referências, quadros, análise, Video Blueprint | Pendente |
| 6. Production | Cenas, Remotion, FFmpeg, inspeção, thumbnails, metadados | Pendente |

## Plano da fase 2

1. `core/model-router`: adaptadores para Ollama, llama.cpp, Claude (chave de API) e OpenCode Go (chave de API), com teste de conexão.
2. Chaves guardadas no cofre do sistema operacional, nunca no SQLite.
3. Ferramentas de arquivo limitadas à pasta do canal ativo.
4. Execução de processos com tempo limite, cancelamento, registro e pedido de permissão.
5. Agente único com contexto do canal, histórico e memória no SQLite.
6. Painel de conversa no canal.

## Teste de aceitação da versão 0.1

Etapas 1 a 3 (abrir, criar o canal, configurar) funcionam. A etapa 15 (arquivos e histórico) funciona para canais e vídeos criados. As etapas 4 a 14 dependem das fases 2 a 6.

## Pendências da fase 1

- Histórico de versões dos vídeos: depende dos arquivos de produção da fase 6.
- Exportação em várias resoluções: fase 6.
- Testado só no Linux. Falta verificar no Windows e no macOS.
- O seletor de pastas do sistema e a abertura no gerenciador de arquivos não têm teste automático.
