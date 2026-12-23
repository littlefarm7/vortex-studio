# Instalar no Windows

Requer Windows 10 ou 11, de 64 bits.

## 1. Baixe o instalador

1. Entre no GitHub com a sua conta.
2. Abra [Actions, Windows](https://github.com/littlefarm7/vortex-studio/actions/workflows/windows.yml?query=is%3Asuccess).
3. Clique na execução mais recente com o sinal verde.
4. No fim da página, em **Artifacts**, baixe `vortex-studio-windows`.
5. Extraia o arquivo e abra o instalador.

O instalador ainda não tem assinatura digital, e o Windows pode mostrar um aviso. Continue só se o arquivo veio do endereço acima: clique em **Mais informações** e em **Executar assim mesmo**.

## 2. Instale os programas de apoio

No **Terminal** do Windows, execute um comando por vez:

```powershell
winget install --id Gyan.FFmpeg -e
```

```powershell
winget install --id OpenJS.NodeJS.LTS -e
```

Opcionais: `yt-dlp.yt-dlp`, para baixar referências autorizadas, e `Ollama.Ollama`, para usar IA no próprio computador.

Depois, feche e abra o Vortex Studio. Ele só encontra programas novos ao iniciar.

## 3. Prepare o aplicativo

1. Em **Ferramentas**, confira se FFmpeg e Node.js aparecem como instalados.
2. Em **Modelos de IA**, escolha o provedor e o modelo.
3. Em **Configurações**, instale um narrador e ouça a amostra.
4. Em **Produção**, instale o motor de vídeo.

## Problemas comuns

- **FFmpeg ou Node.js não encontrados:** reinicie o Windows, para atualizar a lista de programas.
- **A narração do Qwen é lenta:** sem placa NVIDIA, isso é esperado. Use o Kokoro nos rascunhos.
- **Outro erro:** os registros ficam na pasta mostrada em **Configurações**, em **Registros de execução**.

## Trabalhar no código

Além do Node.js, instale o [Rust](https://rustup.rs) e as [ferramentas de compilação C++](https://visualstudio.microsoft.com/visual-cpp-build-tools/), com a opção **Desenvolvimento para desktop com C++**. Depois, siga o README.
