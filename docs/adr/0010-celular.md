# 0010. Vortex no celular, ligado ao computador

**Decisão:** o aplicativo Android mostra a interface do Vortex aberto no computador, por HTTPS na rede local. O computador executa tudo.
**Data:** 24/12/2026. **Estado:** aceita.

## Por que assim

O Vortex depende de FFmpeg, Node.js, um navegador para desenhar as cenas, narradores em Python e do Claude Code. Isso não roda em um celular. Uma versão independente perderia a maior parte das funções, e o pedido foi ter todas.

## Uma implementação só

- O servidor (`src-tauri/src/celular`) entrega a mesma interface do pacote e acrescenta `ponte.js`, que faz o papel do Tauri.
- Cada pedido entra pelo mesmo caminho que a janela usa (`Webview::on_message`). Os comandos não sabem de onde ele veio, e um comando novo já funciona no celular.
- As respostas e o progresso voltam numerados por um canal de eventos. Depois de uma queda, a página recebe o que perdeu, sem repetição.
- Respostas e fila do agente vivem no computador. `run_state` e `watch_run` deixam qualquer tela entrar no meio.

## Segurança

Um celular pareado tem o mesmo poder de quem usa o computador, inclusive o de executar programas pelo assistente.

1. O servidor vem desligado.
2. O QR code leva um código de 128 bits. Ele vale uma vez, por cinco minutos, e morre após cinco erros.
3. O QR code também leva a impressão digital do certificado. O aplicativo só fala com o computador que a tiver, em qualquer endereço.
4. Cada aparelho recebe uma credencial própria. O computador guarda só o resumo dela, e remover o aparelho corta o acesso na hora.
5. A credencial vai em um cookie `HttpOnly` e `SameSite=Strict`, e todo pedido que muda algo exige um cabeçalho próprio. Outra página aberta no celular não consegue agir por ele.
6. Pelo celular não se pareiam nem se removem aparelhos.
7. Um link `vortex://` aberto por outro aplicativo pede confirmação.

Não há servidor na internet nem acesso de fora da rede. Quem precisar pode usar uma rede privada, como a do Tailscale.

## Compilação sem o Android SDK

`apps/android` é Java puro, com uma biblioteca: ZXing, para o QR code. O Gradle baixa peças de código aberto: o sistema do AOSP (`android-all`), aapt2, R8 e apksig. Assim ninguém precisa aceitar o contrato do SDK para compilar.

## Limites

- O computador precisa estar ligado, com a janela do Vortex aberta.
- Com a tela apagada por muito tempo, o Android pode atrasar os avisos.
- Testado em Android simulado (Robolectric) contra o aplicativo real, e em Chromium com tela de celular. **Falta um aparelho real.**
