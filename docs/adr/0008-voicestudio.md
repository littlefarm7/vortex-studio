# 0008. VoiceStudio como narrador

**Decisão:** o VoiceStudio entra como mais um narrador, ao lado do Kokoro e do Qwen. O Vortex conversa com ele pela rede local do computador e não inclui nada dele.
**Data:** 24/12/2026. **Estado:** aceita. Complementa o ADR 0004.

## Por que um aplicativo à parte

- A licença é AGPL-3.0. Incluir o código obrigaria o Vortex a seguir a mesma licença.
- Ele já cuida de vozes, motores, modelos e placas de vídeo, e se atualiza sozinho.
- A API de fala dele é documentada e aceita programas do mesmo computador sem chave.

## Como funciona

1. O Vortex procura o servidor no endereço que o VoiceStudio publica e, depois, em `127.0.0.1:3900`.
2. Só aceita endereço deste computador. O texto do roteiro não vai para outra máquina.
3. Mostra as vozes salvas e as prontas, só dos motores instalados que falam português.
4. Se o VoiceStudio estiver fechado, abre em segundo plano pelo comando `voicestudio`, quando ele existe.
5. Uma fala por cena. As que já existem são reaproveitadas, como nos outros narradores.

## Licença das vozes

Cada motor tem a sua. O modelo padrão, OmniVoice, só permite uso **não comercial**, segundo o aviso do próprio VoiceStudio. A tela avisa quando a voz escolhida usa um modelo assim. O aceite de licenças é feito pelo usuário, no VoiceStudio.

## Clonagem

O Vortex continua sem clonar vozes (ADR 0004). Quem clona no VoiceStudio responde pelo consentimento da pessoa.

## Testado

VoiceStudio 0.6.3-beta.2 de verdade, no Linux, com o motor MOSS-TTS-Nano e oito vozes. A abertura automática pelo comando `voicestudio` e o uso no Windows não foram testados com o aplicativo real.
