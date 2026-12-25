# 0011. Voicebox como narrador principal, e programas instalados pelo Vortex

**Decisão:** o Voicebox 0.7.3 passa a ser o narrador principal. O Vortex o instala com um clique, junto com FFmpeg, Node.js e yt-dlp.
**Data:** 25/12/2026. **Estado:** aceita. A pessoa responsável pelo projeto ouviu as amostras e aprovou.

## O que é

O [Voicebox](https://github.com/jamiepine/voicebox) é um estúdio de voz de código aberto, com licença MIT, que reúne vários motores. O Vortex usa dois:

| Motor | Para quê | Licença |
|---|---|---|
| Chatterbox Multilingual | Narrar, repetindo uma voz de referência, em 23 línguas | MIT |
| Qwen3-TTS VoiceDesign | Criar uma voz por descrição (opcional) | Apache 2.0 |

O OmniVoice ficou de fora: a licença dele não permite uso comercial.

## Como funciona

1. **Instalação própria.** O servidor vai para a pasta `narrator/voicebox`, com Python e bibliotecas em versões fixas e modelos conferidos por SHA-256. Um Voicebox instalado pelo usuário não é tocado.
2. **Sem internet ao narrar.** O servidor só atende neste computador e roda com o acesso a modelos na rede desligado.
3. **Abre e fecha sozinho.** Ocupa cerca de 5 GB de memória. Fecha após 5 minutos sem uso, quando o trabalho é cancelado e quando o Vortex fecha, mesmo à força: um vigia próprio cuida disso, porque o do Voicebox 0.7.3 não inicia neste modo.
4. **Um modelo grande por vez.** Criar uma voz e narrar juntos estourou 15 GB no teste. O Vortex fecha um antes de abrir o outro.
5. **Voz igual em todas as cenas.** Cada voz tem um áudio de referência. As sete que acompanham o Vortex foram criadas por descrição e não imitam ninguém.
6. **Língua.** Vem do idioma da identidade do canal.
7. **Marca d'água.** O Chatterbox põe uma marca inaudível nos áudios. Ela foi mantida.

O Vortex continua sem oferecer clonagem de voz de pessoas (ADR 0004).

## Medido

Computador de 4 núcleos, sem placa de vídeo: de 3 a 6 segundos por segundo de fala, com o modelo aberto. A instalação ocupa cerca de 5 GB. A naturalidade foi julgada por quem ouviu; um transcritor automático conferiu as palavras.

## Programas de apoio

O FFmpeg (pacote ffmpeg-static b6.1.1) e Node.js 22.24 têm versão e SHA-256 fixos. O yt-dlp vem na versão mais nova, conferido com a lista de assinaturas dele, porque versões antigas param de funcionar quando os sites mudam. Tudo fica em `programas/`, dentro dos dados do aplicativo, sem senha de administrador. A licença do Remotion continua sendo aceita pelo usuário.
