# 0012. Ritmo da narração copiado das referências, e Piper instalado pelo Vortex

**Decisão:** o Vortex ouve as referências, mede as palavras por minuto e acelera a narração para chegar lá. O Piper passa a ser instalado com um clique.
**Data:** 25/12/2026. **Estado:** aceita; o ouvinte passou a ser o Hex (ADR 0014).

## Ritmo

1. **Ouvir.** Um ouvinte opcional roda no computador, sem internet (era o faster-whisper com o modelo `base`; hoje é o Hex, ADR 0014). Durante o estudo, ouve até 10 minutos de cada referência que não tem legenda. Um vídeo sem fala é marcado e não é ouvido de novo.
2. **Medir.** O molde guarda a média de palavras por minuto. Só acima de 175 a fala conta como acelerada.
3. **Escrever.** O roteiro é conferido com esse ritmo: sem mais texto, a cena rápida teria silêncio no fim.
4. **Acelerar.** O FFmpeg (`atempo`) muda a velocidade sem mudar o tom. Uma só velocidade vale para o vídeo todo, de 1,05 a 1,6 vez. A fala natural fica guardada, e as gravações do usuário não mudam.

A voz nunca é desacelerada: legendas costumam ficar na tela além da fala, e isso faria um ritmo comum parecer lento.

**Medido:** com uma referência 45% mais rápida, a narração saiu 46% mais rápida. Ouvir 1 minuto de vídeo levou 2 segundos em 4 núcleos. A conta por palavras não serve a línguas sem espaços, como o japonês.

## Piper

Versão 1.9.2, em ambiente próprio. A licença é GPL-3.0: roda como programa separado e não entra no código do Vortex. As vozes Faber, Cadu e Jeff são brasileiras e de domínio público (CC0). Um Piper instalado pelo usuário continua funcionando com o arquivo de voz dele.
