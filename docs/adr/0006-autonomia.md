# 0006. Assistente sem interrupções

**Decisão:** o usuário pode autorizar tudo de antemão, com a opção **Fazer tudo sem perguntar**. Ela começa desligada.
**Data:** 24/12/2026. **Estado:** aceita. Complementa o ADR 0002.

## Com a opção ligada

- O agente executa comandos, substitui arquivos do canal, instala Skills e lê páginas sem pedir.
- O limite passa de 50 para 150 etapas por pedido.
- As instruções pedem que ele decida sozinho e conte as escolhas no fim.
- Cada ação que pediria autorização fica no Histórico, como `auto_approved`.

## O que não muda

- Os canais continuam isolados, e as ferramentas de arquivo não saem da pasta do canal.
- Arquivos substituídos têm a versão anterior guardada.
- Chaves não são repassadas a programas.
- A licença do Remotion e os logins continuam com o usuário.

## Risco

O agente lê páginas da internet. Um texto malicioso pode tentar convencê-lo a executar um comando, e com a opção ligada ninguém confere antes. As instruções mandam tratar esses textos como dados, mas isso reduz o risco, não o elimina. Por isso a opção começa desligada e a tela explica o que ela libera.

A produção de vídeo em si nunca precisou de autorização: plano, prévia, renderização e pacote usam só o motor do aplicativo.
