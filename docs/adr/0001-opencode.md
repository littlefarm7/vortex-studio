# 0001. Reuso do OpenCode

**Decisão:** não fazer fork. Usar o crate `opencode-ai` como base do Model Router e escrever o agente em Rust.
**Data:** 22/12/2026. **Estado:** aceita e aplicada na fase 2.

## O que foi estudado

Repositório do OpenCode, versão 2.6.7, commit `46db28b5`, licença MIT.

| Parte | Tamanho aproximado | Conclusão |
|---|---|---|
| `packages/core` (sessão, ferramentas, permissões, Skills) | 137 mil linhas de TypeScript | Não reutilizar o código |
| `packages/ai-rs` (crate `opencode-ai`) | 91 mil linhas de Rust | Reutilizar como dependência |
| `packages/cli-rs` | 303 mil linhas de Rust | Não serve: é só cliente do servidor TypeScript |

## Motivos

1. O `core` depende do framework Effect na maioria dos arquivos (429 de 629), com variantes para Bun e Node. Um fork exigiria embarcar outro runtime e acompanhar um projeto grande que muda rápido.
2. Ele foi feito para editar código em um repositório. O Vortex precisa de canais isolados, Skills versionadas e produção de vídeo.
3. O `opencode-ai` já cobre a parte repetitiva: provedores, streaming, erros e o ciclo de chamada de ferramentas. Tem suporte a OpenCode Go por chave de API, Anthropic por chave de API e servidores compatíveis com OpenAI, como Ollama e llama.cpp. Não exige MCP.

## Verificação

Um programa de teste usou `opencode-ai` 0.1.1 contra um servidor local simulado, no formato da OpenAI e sem chave. O ciclo completo funcionou: o modelo pediu a ferramenta, ela foi executada e o resultado voltou ao modelo. Na fase 2, o agente completo foi testado com o Ollama real e o modelo Qwen3 0.6B. Claude e OpenCode Go não foram testados com contas reais.

## Ideias a reaproveitar

- Regras de permissão por ferramenta, com decisões salvas (`core/src/permission`).
- Resumo do contexto quando a conversa fica longa (`core/src/session/compaction.ts`).
- Descoberta de Skills em pastas (`core/src/skill`).

Se algum trecho for copiado, o aviso da licença MIT deve ir junto.

## Consequências

- O crate está na versão 0.1.x e pode mudar. Só `core/model-router` poderá importá-lo, com versão fixada. Trocar a biblioteca não deve afetar o agente.
- Assinaturas de consumidor não serão usadas por extração de credenciais. Claude entra por chave de API.
