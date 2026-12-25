# Instalar no Windows

Requer Windows 10 ou 11, de 64 bits.

## 1. Baixe o instalador

1. Abra [Releases](https://github.com/littlefarm7/vortex-studio/releases/latest).
2. Baixe o arquivo que termina em `windows_x64.exe`.
3. Abra o instalador.

O instalador ainda não tem assinatura digital, e o Windows pode mostrar um aviso. Continue só se o arquivo veio do endereço acima: clique em **Mais informações** e em **Executar assim mesmo**.

## 2. Prepare o computador

1. Abra o Vortex Studio. Em **Visão geral**, aparece **Prepare o computador**.
2. Marque a licença do Remotion e clique em **Instalar tudo o que falta**. O Vortex baixa FFmpeg, Node.js, o motor de vídeo, a voz e o yt-dlp para a pasta dele.
3. Clique em **Conectar IA** e entre com a sua conta do Claude ou do OpenCode Go.

## Problemas comuns

- **FFmpeg ou Node.js não encontrados:** abra **Ferramentas** e clique em **Instalar tudo o que falta**.
- **A narração é lenta:** sem placa NVIDIA, isso é esperado. Use o Kokoro nos rascunhos.
- **Outro erro:** os registros ficam na pasta mostrada em **Configurações**, em **Registros de execução**.

## Trabalhar no código

Além do Node.js, instale o [Rust](https://rustup.rs) e as [ferramentas de compilação C++](https://visualstudio.microsoft.com/visual-cpp-build-tools/), com a opção **Desenvolvimento para desktop com C++**. Depois, siga o README.
