# Fases

| Fase | Entrega | Estado |
|---|---|---|
| 1. Foundation | App, navegação, canais, pastas, SQLite, configurações | Concluída |
| 2. Agent Core | Model Router, agente, ferramentas nativas, permissões, painel de conversa | Concluída |
| 3. Skill System | Registro, criação, versões e validação de Skills | Concluída |
| 4. Editorial | Channel Research, Scriptwriting, pautas, roteiros em cenas | Concluída |
| 5. Video Intelligence | Referências, quadros, análise, Video Blueprint | Concluída |
| 6. Production | Cenas, Remotion, FFmpeg, inspeção, thumbnails, metadados | Concluída |

## Teste de aceitação da versão 0.1

As 15 etapas estão implementadas e passam no teste ponta a ponta, no Linux, com renderização real. Nesse teste, as respostas da IA são simuladas: ele prova que o aplicativo funciona, não a qualidade do conteúdo gerado.

O que falta para considerar a versão 0.1 aprovada:

1. Fazer o percurso completo com um modelo de IA real e avaliar roteiro, Blueprint e visual.
2. Testar a renderização e as vozes no macOS. Nele, o pacote abre e os testes internos passam. No Windows, o aplicativo, a renderização, as vozes e o instalador são testados a cada mudança, em máquinas do GitHub.
3. Conferir no computador do usuário os serviços que a rede de desenvolvimento bloqueia: GDELT, download com yt-dlp e o navegador do Remotion.

## Pendências da fase 1

- Falta verificar no macOS.
- O seletor de pastas do sistema e a abertura no gerenciador de arquivos não têm teste automático.

## Pendências da fase 2

- **Provedores não testados com conta real:** Claude pela assinatura, Claude pela API e OpenCode Go. O Claude Code real foi testado com um servidor falso; no OpenCode Go, o pedido de login foi aceito pelo servidor real, mas a confirmação e o uso do plano só foram testados com um servidor falso. O llama.cpp foi testado só por dentro do Ollama.
- **macOS:** cofre de senhas, encerramento de processos e caminhos não foram testados.
- **Isolamento de processos:** um programa autorizado tem acesso ao computador todo. Veja o ADR 0002.
- **Resumo de conversa longa:** hoje as mensagens mais antigas deixam de ser enviadas, com aviso. Elas continuam gravadas.
- **Autorizações salvas:** cada comando pede uma nova autorização.
- **Exclusão de conversas:** ainda não existe.

## Pendências da fase 3

- **Edição de arquivos na tela:** scripts entram por importação de pasta ou pelo agente.
- **Exclusão de Skill:** só é possível desativar. As versões nunca são apagadas.
- **Pacotes npm:** são declarados, mas não verificados.
- **Exportar em arquivo único:** ainda não existe. A pasta da versão pode ser copiada.

## Pendências da fase 4

- **GDELT:** testado só com respostas simuladas. O serviço recusou os pedidos do ambiente de desenvolvimento por limite de uso do endereço de rede. Conferir em um computador comum com `cargo test -p vortex-research --test live -- --ignored`.
- **Brave Search:** não testado com uma chave real.
- **PDF e páginas que exigem JavaScript ou login:** não são lidos. O aplicativo avisa.
- **Tendências:** a pesquisa usa notícias recentes. Dados de busca do Google e do YouTube não são consultados.
- **Exclusão** de fontes, pautas e roteiros: ainda não existe. Pautas podem ser descartadas.
- **Qualidade do roteiro:** depende do modelo. O aplicativo verifica formato, duração e fontes, não a qualidade do texto.
- **Identificação na rede:** o aplicativo se apresenta como VortexStudio, sem contato. A Wikimedia recomenda incluir um endereço de contato.

## Pendências da fase 5

- **Whisper e download com yt-dlp:** testados com programas simulados. O yt-dlp real leu os dados de um vídeo do YouTube, mas o download não foi testado: a rede de desenvolvimento bloqueia os servidores de vídeo.
- **Blueprint com IA real:** a visão foi testada com um modelo pequeno, em uma imagem simples. A qualidade do Blueprint não foi avaliada.
- **Transições graduais:** fusões não são detectadas como cortes.
- **Trilha, efeitos e ambiência:** só podem ser descritos pelo usuário.
- **Limites de movimento:** os valores que separam baixo, médio e alto foram escolhidos por estimativa.
- **Exclusão** de referências e Blueprints: ainda não existe.

## Pendências da fase 6

- **Navegador do Remotion:** o download automático foi testado no Windows. No Linux, o teste usa um navegador já existente.
- **Instalador do Windows:** não tem assinatura digital, que exige um certificado pago.
- **Vozes:** Kokoro, Qwen3-TTS, criador de vozes e eSpeak NG foram testados no Linux, sem placa de vídeo. Kokoro, Qwen3-TTS e a voz do sistema também passam no Windows. Faltam placa NVIDIA, macOS e Piper.
- **Legendas:** o tempo é proporcional ao tamanho do texto. Pode adiantar ou atrasar alguns décimos de segundo.
- **Edição visual das camadas:** é feita em JSON. Falta um editor com controles.
- **Geração de imagens por IA:** não há integração. O usuário adiciona as imagens em Assets.
- **Fontes importadas** em Assets ainda não são usadas nos vídeos.
- **Manim, Motion Canvas, WebGL e cenas em código:** fora da versão 0.1, conforme o ADR 0003.
- **Publicação automática** nas plataformas: não existe.
