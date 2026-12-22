# Vortex Studio

Knowledge into Motion.

Aplicativo desktop para gerenciar canais de conteúdo e, nas próximas fases, estudar referências, escrever roteiros e produzir vídeos por código.

**Estado: fase 1 de 6 concluída.** Veja [docs/ROADMAP.md](docs/ROADMAP.md).

## O que funciona hoje

- Criar, editar, arquivar e restaurar canais.
- Pasta própria para cada canal, no diretório principal ou em outro disco.
- Detecção de pasta movida, sem permissão ou trocada, com opção de localizar de novo.
- Criar vídeos (16:9 ou 9:16), cada um com sua pasta. A geração e a renderização ainda não existem.
- Histórico por canal, registros de execução e detecção de programas instalados.

As áreas ainda não implementadas aparecem no aplicativo com a fase em que estão previstas.

## Como rodar

1. Instale [Rust](https://rustup.rs) 1.88 ou mais novo e [Node.js](https://nodejs.org) 22 ou mais novo.
2. Instale os [pré-requisitos do Tauri 2](https://v2.tauri.app/start/prerequisites/) do seu sistema.
3. Instale as dependências da interface:

   ```bash
   cd apps/desktop && npm install
   ```

4. Abra o aplicativo em modo de desenvolvimento:

   ```bash
   npm run tauri dev
   ```

Para gerar o instalador:

```bash
npm run tauri build
```

## Testes

| O quê | Comando | Pasta |
|---|---|---|
| Banco, pastas e ferramentas | `cargo test --workspace` | raiz (rode `npm run build` em `apps/desktop` antes) |
| Interface | `npm test` | `apps/desktop` |
| Aplicativo real, ponta a ponta | `npm run test:e2e` | `apps/desktop` |

O teste ponta a ponta exige `cargo install tauri-driver` e o driver do WebView (no Linux, o pacote `webkit2gtk-driver`). O macOS não é suportado pelo tauri-driver.

## Documentação

- [Arquitetura](docs/ARCHITECTURE.md)
- [Fases e pendências](docs/ROADMAP.md)
- [Decisão: reuso do OpenCode](docs/adr/0001-opencode.md)
