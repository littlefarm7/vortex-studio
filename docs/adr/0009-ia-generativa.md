# 0009. IA generativa opcional, com o Muse

**Decisão:** o assistente pode gerar imagens com o Muse Image 2 e vídeos com o Muse Video 2, da Meta. A função vem desligada, e a escolha é feita em cada vídeo: código, IA generativa ou os dois.
**Data:** 24/12/2026. **Estado:** aceita.

## Dois caminhos, os dois oficiais

| | Muse Code | Meta Model API |
|---|---|---|
| Cobrança | Assinatura do usuário, na cota do plano | Por uso: US$ 0,08 por segundo de vídeo e US$ 0,01 por imagem |
| Acesso | Login feito pelo usuário no programa da Meta | Chave, no cofre do sistema |
| Como o Vortex usa | Comando `muse exec`, que a Meta oferece para outros programas | HTTP em `api.meta.ai/v1` |

O Vortex não lê a credencial do Muse Code. As chaves do ambiente não são repassadas a ele, porque teriam prioridade sobre a assinatura e gerariam cobrança. O modo Contributor, que cede o conteúdo para treino, é desligado em cada pedido.

## Dinheiro

1. Cada geração pede autorização, com o custo no título.
2. Com **Fazer tudo sem perguntar**, vale o limite por pedido, de US$ 5 no início. A geração que passaria dele não é feita.
3. Um vídeo aceito pela Meta é cobrado mesmo se o aplicativo fechar. O código dele fica gravado, e o mesmo pedido o retoma sem pagar de novo.
4. Um pedido marcado como **Código** nem recebe as ferramentas de geração.

## No vídeo

O arquivo vai para `Assets/`, com origem e descrição em `Assets/gerados.json`. Ele entra como camada de imagem ou vídeo, com narração, legenda e inspeção iguais às das outras cenas. A camada de vídeo ganhou `sound`, o volume do som do próprio clipe.

## Testado

O contrato da API foi seguido pela documentação da Meta e testado contra um servidor que a imita: geração, limite, recusa, retomada e uso na cena. **Nenhuma geração real foi feita**, por falta de conta. O caminho do Muse Code foi testado só até a coleta do arquivo.
