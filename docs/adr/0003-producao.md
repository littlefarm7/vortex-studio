# 0003. Vídeo por camadas, com Remotion

**Decisão:** o agente descreve cada cena em camadas, em JSON. Um motor do próprio aplicativo, feito com Remotion, desenha as camadas. O som é tratado à parte, pelo FFmpeg.
**Data:** 22/12/2026. **Estado:** aceita.

## Motivos

1. **Segurança.** Se o agente escrevesse componentes React, cada renderização executaria código gerado, com acesso ao computador. O ADR 0002 exigia isolamento antes disso, e ele muda em cada sistema.
2. **Confiabilidade.** Um plano pode ser validado antes de desenhar: arquivo que falta, cor inválida, área fora do quadro, código de país errado. Um erro de código só apareceria no meio da renderização.
3. **Modelos locais.** Descrever camadas é mais fácil para um modelo pequeno do que programar animações.
4. **Edição.** O mesmo plano serve para o usuário, o agente, a prévia e as duas proporções.

## Camadas

Fundo, texto, imagem, vídeo, mapa, gráfico, contador, forma e SVG. O SVG dá liberdade de desenho: ele é mostrado como imagem, situação em que o navegador não executa scripts nem busca arquivos externos.

## Remotion

- **A favor:** quadros exatos, React e SVG, mapas com D3, renderização sem interface.
- **Contra:** licença paga para empresas com mais de 3 funcionários, dependência de Node.js e de um navegador.
- O aplicativo não distribui o Remotion. O usuário confirma a licença e o npm baixa as versões fixadas em `package-lock.json`, sem executar scripts de instalação dos pacotes.

## Som no FFmpeg

A mixagem não depende do navegador, aceita qualquer formato e permite abaixar a trilha durante a fala e ajustar o volume final para -14 LUFS.

## Consequências

- Um efeito que nenhuma camada oferece exige mudar o motor.
- Manim, Motion Canvas e cenas em código ficam fora da versão 0.1. Se entrarem, precisam do isolamento descrito no ADR 0002.
- Trocar o Remotion afeta só `production/remotion` e `production/engine/src/engine.rs`.
