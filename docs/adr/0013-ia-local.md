# 0013. IA no computador do usuário, com um clique

**Decisão:** o Vortex instala o llama.cpp e oferece uma lista curta de modelos abertos, indicando o que cabe na máquina.
**Data:** 25/12/2026. **Estado:** aceita.

## Por que não o Ollama

Ele continua disponível para quem já o usa. Como caminho principal, pediria instalar outro programa, usar o terminal e ajustar o tamanho do contexto. O llama.cpp (MIT) baixa cerca de 30 MB, usa placas NVIDIA, AMD e Intel pelo Vulkan e, sem nenhuma, o processador.

## Como funciona

1. **Ver a máquina.** Lê a memória, o disco e a placa de vídeo. Esses dados não saem do computador.
2. **Indicar um modelo.** O mais capaz que cabe na placa de vídeo; senão, o mais capaz que responde bem no processador. Os outros aparecem com o motivo de caberem ou não.
3. **Baixar e testar.** Arquivos com versão e SHA-256 fixos. Uma pergunta de teste prova que o modelo responde e mede a velocidade.
4. **Ligar e desligar.** O servidor só atende este computador, com uma senha nova a cada vez, e abre quando o assistente precisa. Após 90 segundos sem uso, o modelo sai da memória, o que deixa espaço para a voz e a montagem.

## Modelos

Todos têm licença Apache 2.0, usam ferramentas e veem imagens.

| Nome | Modelo | Download | Memória, sem placa de vídeo |
|---|---|---|---|
| Equilibrado | Qwen3.5 4B | 3,4 GB | 8 GB |
| Forte | Qwen3.5 9B | 6,6 GB | 12 GB |
| Avançado | Gemma 4 26B | 15,4 GB | 20 GB |
| Profissional | Qwen3.8 27B | 20 GB | 24 GB |
| Máximo | Qwen4 35B | 33,5 GB | 40 GB |

## Medido

Em 4 núcleos, 16 GB e sem placa de vídeo, o Equilibrado gerou de 8 a 11 pedaços de palavra por segundo e gravou um roteiro de 3 cenas em cerca de 2 minutos e meio, pelo aplicativo. Ficou na memória com 7,7 GB, ou 4,2 GB no modo econômico, usado em computadores de 8 GB.

O Qwen3.5 2B foi testado e recusado: repetiu a mesma ação errada até o limite e não gravou o roteiro. Por causa disso, o assistente agora para quando a mesma ação falha 4 vezes seguidas.

**Não testado:** os quatro modelos maiores, por falta de memória na máquina de teste, e placas de vídeo reais. As indicações deles vêm do tamanho dos arquivos.
