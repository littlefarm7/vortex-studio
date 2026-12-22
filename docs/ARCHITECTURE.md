# Arquitetura

## Módulos atuais

```
apps/desktop/            interface React + TypeScript
apps/desktop/src-tauri/  ponte Tauri: comandos, log, janela
storage/                 SQLite, pastas dos canais, vídeos e histórico
core/native-tools/       detecção de programas externos
```

Pastas de módulos futuros são criadas quando o módulo existir. A interface só fala com `src/api.ts`, que chama os comandos em `src-tauri/src/commands.rs`. Os comandos não têm regra de negócio. `storage` não conhece Tauri nem IA.

## Módulos previstos

```
core/model-router/   um adaptador por provedor            fase 2
core/agent/          agente único, contexto e memória     fase 2
core/native-tools/   arquivos, processos e permissões     fase 2
skill-factory/       registro, versões e validação        fase 3
intelligence/        pesquisa, roteiro, análise de vídeo  fases 4 e 5
production/          Remotion, FFmpeg e inspeção          fase 6
```

## Regras de armazenamento

1. **O canal tem um caminho próprio no banco.** Mudar o diretório principal afeta só canais novos.
2. **Cada pasta tem um marcador**, `.vortex-channel.json`, com o id do canal. Só a pasta com o marcador certo é aceita ao localizar um canal.
3. **O estado da pasta é lido do disco**, nunca do banco. Antes de gravar, o app exige que ela exista, tenha o marcador e aceite escrita.
4. **Nada é sobrescrito.** Pastas são criadas com uma operação que falha se o nome existe; então o próximo número é usado.
5. **Vídeos guardam caminho relativo ao canal.** Mover o canal não quebra os vídeos.
6. **Renomear o canal não renomeia a pasta.**
7. **Arquivar não apaga nada.** Ainda não há exclusão definitiva.
8. `Identity/identity.json` é uma cópia para leitura. A fonte oficial é o banco.

## Banco

SQLite em modo WAL. As migrações ficam em `storage/src/db.rs`; `user_version` conta as aplicadas. Nunca edite uma migração publicada: acrescente outra. Um banco mais novo que o app é recusado.

## Segurança

- A interface só acessa os comandos do app e o seletor de pastas (`capabilities/default.json`).
- Abrir pasta recebe um id cadastrado, não um caminho.
- A política de conteúdo (CSP) bloqueia scripts e conexões externas.

## Riscos conhecidos

| Risco | Tratamento |
|---|---|
| Modelos locais pequenos erram chamadas de ferramenta e roteiros longos | Fase 2 mede isso por modelo antes de liberar o uso no agente |
| Código gerado pelo agente roda no computador do usuário | Permissão por operação e processo restrito à pasta do vídeo; isolamento varia por sistema e precisa de estudo na fase 2 |
| Baixar vídeos por link pode violar termos ou direitos autorais | Arquivo local é o caminho principal; link é opcional |
| Remotion exige licença paga para algumas empresas | Conferir a licença antes da fase 6; FFmpeg e Motion Canvas são alternativas |
| No macOS, apps abertos pelo Finder podem não enxergar programas do terminal | Permitir informar o caminho do programa na fase 2 |
