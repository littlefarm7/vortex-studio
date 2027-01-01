# Vortex Studio

Knowledge into Motion.

Aplicativo desktop para gerenciar canais de conteúdo, estudar referências, escrever roteiros e produzir vídeos por código.

**Estado: versão 0.9.0.** Inclui gerenciamento de entidades, lixeira, limpeza de armazenamento e Skill Manager. O login do ChatGPT foi testado com respostas simuladas; a validação com uma conta real está pendente.

**[Baixar para Windows, macOS, Linux ou Android](https://github.com/littlefarm7/vortex-studio/releases/latest)**

O que falta está em [docs/ROADMAP.md](docs/ROADMAP.md).


Página e downloads: https://littlefarm7.github.io/vortex-studio/. O código dela fica em `site/` e é publicado no ramo `gh-pages`.

## O que funciona hoje

- Administrar todo o ciclo de vida pela área **Gerenciamento**: conteúdo, lixeira com retenção, limpeza de armazenamento, histórico e Skill Manager.
- Excluir canais com resumo de dependências, preservar os arquivos ou mover o conteúdo exclusivo para a lixeira; excluir vídeos em lote escolhendo as partes.
- Criar, editar, arquivar, duplicar e restaurar canais, vídeos, moldes, Skills e recursos de estilo, DNA, storyboards e perfis.
- Pasta própria para cada canal, no diretório principal ou em outro disco.
- Detecção de pasta movida, sem permissão ou trocada, com opção de localizar de novo.
- Criar vídeos (16:9 ou 9:16), cada um com sua pasta.
- Conectar um plano elegível do ChatGPT pelo navegador, o Claude pelo Claude Code ou o OpenCode Go. Os limites e o uso de créditos dependem da conta.
- Usar uma IA grátis no próprio computador: o Vortex indica o modelo que cabe, baixa e liga sozinho.
- Ou escolher outro modelo de IA: Ollama, llama.cpp ou a API do Claude.
- Conversar com o agente dentro do canal. Ele conhece a identidade do canal, lê e grava arquivos, executa programas, cria vídeos e guarda memórias.
- Autorizar ou negar cada programa e cada troca de arquivo. A versão anterior do arquivo é guardada.
- Criar, importar, testar e versionar Skills, globais ou de um canal, e voltar a versões anteriores.
- Buscar notícias (GDELT) e artigos (Wikipédia) sem chave, e na web com uma chave opcional do Brave Search.
- Ler páginas e guardar o texto como fonte. Só fontes lidas sustentam um fato confirmado.
- Banco de pautas, com recorte, prioridade e fontes.
- Roteiros em cenas, com versões, e criação do vídeo com `script.md` e `storyboard.json`.
- Estudar vídeos de referência: cortes, ritmo, cores, movimento e som, medidos com FFmpeg.
- Video Blueprint com versões, molde do canal e geração de uma Skill de produção.
- Produzir o vídeo do roteiro: mapas, gráficos, textos, imagens, narração, legendas, trilha e efeitos, em 16:9 e 9:16, até 4K.
- Narração com voz natural gerada no computador (Voicebox, Qwen3-TTS, Kokoro ou Piper), com uma voz por canal, em 23 línguas.
- Narração no ritmo das referências: se a fala delas é acelerada, a sua também sai acelerada, no mesmo tom.
- Instalação do que falta com um clique: FFmpeg, Node.js, motor de vídeo, voz e yt-dlp.
- Inspeção automática do resultado, player no aplicativo e exportação.
- Título, descrição, tags, capítulos e thumbnail.
- Usar tudo isso pelo celular Android, ligado ao computador. O código fica em `apps/android`.
- Histórico por canal, registros de execução e detecção de programas instalados.

O caminho completo está em [docs/PRODUCAO.md](docs/PRODUCAO.md).

## Como rodar

1. Instale o [FFmpeg](https://ffmpeg.org/download.html), usado na análise de vídeos.
2. Instale [Rust](https://rustup.rs) 1.88 ou mais novo e [Node.js](https://nodejs.org) 22 ou mais novo.
3. Instale os [pré-requisitos do Tauri 2](https://v2.tauri.app/start/prerequisites/) do seu sistema.
4. Instale as dependências da interface:

   ```bash
   cd apps/desktop && npm install
   ```

5. Abra o aplicativo em modo de desenvolvimento:

   ```bash
   npm run tauri dev
   ```

Para gerar o instalador:

```bash
npm run tauri build
```

## Como usar uma IA local

Em **Modelos de IA**, clique em **Baixar e usar** no modelo indicado. O Vortex cuida do resto.

Quem já usa o Ollama pode conectá-lo:

1. Instale o [Ollama](https://ollama.com).
2. Defina a variável `OLLAMA_CONTEXT_LENGTH` como 16384 ou mais e reinicie o Ollama. Com o padrão, o contexto pode ser pequeno demais para o agente.
3. Baixe um modelo com suporte a ferramentas:

   ```bash
   ollama pull qwen3:8b
   ```

4. No Vortex Studio, abra Modelos de IA, clique em Conectar e escolha o modelo.

Modelos muito pequenos funcionam, mas erram nomes e instruções com frequência.

## Testes

| O quê | Comando | Pasta |
|---|---|---|
| Banco, pastas e ferramentas | `cargo test --workspace` | raiz (rode `npm run build` em `apps/desktop` antes) |
| Análise de vídeo | `cargo test -p vortex-video-analysis` (exige FFmpeg) | raiz |
| Assinatura do Claude | `cargo test -p vortex-model-router real_claude -- --ignored` (exige o Claude Code; não usa nenhuma conta) | raiz |
| Renderização real | `cargo test -p vortex-production --test production -- --ignored` (instala o motor; exige Node.js e uma voz do sistema) | raiz |
| Vozes naturais | `cargo test -p vortex-production --test narrator -- --ignored` (baixa alguns GB) | raiz |
| Motor de vídeo | `npm install && npm run typecheck` | `production/remotion` |
| Skills | `cargo test -p vortex-skill-factory` (exige Python e Node.js) | raiz |
| Agente com um modelo local real | `VORTEX_LIVE_MODEL=nome cargo test -p vortex-agent --test live -- --ignored` | raiz, com o Ollama aberto |
| Busca com os serviços reais | `cargo test -p vortex-research --test live -- --ignored --nocapture` | raiz, com internet |
| Interface | `npm test` | `apps/desktop` |
| Aplicativo real, ponta a ponta | `npm run test:e2e` | `apps/desktop` |

O teste ponta a ponta exige `cargo install tauri-driver` e o driver do WebView (no Linux, o pacote `webkit2gtk-driver`). O macOS não é suportado pelo tauri-driver.

Para incluir a renderização no teste ponta a ponta, defina `VORTEX_ENGINE_DIR` com a pasta de um motor já instalado e, se quiser, `VORTEX_BROWSER` com um Chrome Headless Shell. Com `VORTEX_NARRATOR_DIR`, o teste usa também um narrador natural já instalado; `E2E_VOICE` escolhe `kokoro` ou `qwen`.

## Licença do Remotion

O aplicativo não distribui o Remotion: ele é baixado pelo usuário. O uso é gratuito para pessoas físicas, organizações sem fins lucrativos e empresas com até 3 funcionários. As demais precisam de uma [licença paga](https://www.remotion.dev/docs/license/pricing).

## Documentação

- [Skills: formato e uso](docs/SKILLS.md)
- [Pesquisa, pautas e roteiros](docs/EDITORIAL.md)
- [Referências, Blueprint e molde](docs/REFERENCIAS.md)
- [Instalar no Windows](docs/WINDOWS.md)
- [Produção e publicação](docs/PRODUCAO.md)
- [Arquitetura](docs/ARCHITECTURE.md)
- [Fases e pendências](docs/ROADMAP.md)
- [Decisão: reuso do OpenCode](docs/adr/0001-opencode.md)
- [Decisão: permissões do agente](docs/adr/0002-permissoes.md)
- [Decisão: vídeo por camadas, com Remotion](docs/adr/0003-producao.md)
- [Decisão: narração natural](docs/adr/0004-narracao.md)
- [Decisão: uso das assinaturas](docs/adr/0005-assinaturas.md)
- [Manual de uso](docs/MANUAL.md)
- [Decisão: IA generativa com o Muse](docs/adr/0009-ia-generativa.md)
- [Decisão: VoiceStudio como narrador](docs/adr/0008-voicestudio.md)
- [Decisão: Voicebox como narrador principal](docs/adr/0011-voicebox.md)
- [Decisão: ritmo da narração e Piper](docs/adr/0012-ritmo-e-piper.md)
- [Decisão: IA local com um clique](docs/adr/0013-ia-local.md)
- [Decisão: Hex como ouvinte das referências](docs/adr/0014-hex.md)
- [Decisão: cenas em código](docs/adr/0007-cenas-em-codigo.md)
- [Decisão: assistente sem interrupções](docs/adr/0006-autonomia.md)
