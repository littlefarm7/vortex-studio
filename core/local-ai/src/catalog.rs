//! Modelos abertos oferecidos. Todos têm licença Apache 2.0, conversam, usam as
//! ferramentas do assistente e veem imagens. Versões e arquivos são fixos e conferidos.

use vortex_production::Remote;

pub(crate) struct Model {
    pub id: &'static str,
    /// Nome para qualquer pessoa.
    pub name: &'static str,
    /// Nome técnico, para quem quiser pesquisar.
    pub full_name: &'static str,
    pub about: &'static str,
    /// O primeiro é o modelo; o último, a visão.
    pub files: &'static [Remote],
    /// Quanto do modelo é lido a cada palavra, em bytes. Menor que o arquivo nos
    /// modelos que só ligam uma parte por vez.
    pub active: u64,
}

const GB: u64 = 1_000_000_000;

/// Do mais simples ao mais capaz. O Qwen3.5 2B ficou de fora: no teste, não conseguiu
/// gravar um roteiro.
pub(crate) const MODELS: &[Model] = &[
    Model {
        id: "equilibrado",
        name: "Equilibrado",
        full_name: "Qwen3.5 4B",
        about: "Escreve roteiros curtos e funciona sem placa de vídeo. Em vídeos longos, erra mais.",
        active: 3 * GB,
        files: &[
            Remote { path: "modelo.gguf", url: "https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/resolve/8d43d974efc48399cb58957ad49c8b26bf5a109c/Qwen3.5-4B-Q4_K_M.gguf", size: 3032091584, sha256: "217002fa8008ef4fc6d548353a3aebef055a96e6ff8e0e2c0953ef8254a89c14" },
            Remote { path: "visao.gguf", url: "https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/resolve/8d43d974efc48399cb58957ad49c8b26bf5a109c/mmproj-Qwen3.5-4B-Q8_0.gguf", size: 366894560, sha256: "5a5ba634d46f9888599963bfc52194eadf099e1efdbee46d71957d911cf62654" },
        ],
    },
    Model {
        id: "forte",
        name: "Forte",
        full_name: "Qwen3.5 9B",
        about: "Textos melhores e menos erros. Ideal com placa de vídeo de 8 GB.",
        active: 57 * GB / 10,
        files: &[
            Remote { path: "modelo.gguf", url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf", size: 5680522464, sha256: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8" },
            Remote { path: "visao.gguf", url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/mmproj-F16.gguf", size: 918166080, sha256: "f70dc3509053962b0d0d3ee8a7eacebf5d60aa560cad78254ae8698516ae029f" },
        ],
    },
    Model {
        id: "avancado",
        name: "Avançado",
        full_name: "Gemma 4 26B",
        about: "Do Google. Usa bastante memória, mas é rápido para o tamanho, mesmo sem placa de vídeo.",
        active: 25 * GB / 10,
        files: &[
            Remote { path: "modelo.gguf", url: "https://huggingface.co/ggml-org/gemma-4-26B-A4B-it-GGUF/resolve/1ca99aae748b4b01f609fa51eb23682ee5f00b85/gemma-4-26B-A4B-it-Q4_0.gguf", size: 14618145824, sha256: "d208665ab1cd3a69f7a9a4bc59430e8448c8093d9b06334f566ac59d6d504a03" },
            Remote { path: "visao.gguf", url: "https://huggingface.co/ggml-org/gemma-4-26B-A4B-it-GGUF/resolve/1ca99aae748b4b01f609fa51eb23682ee5f00b85/mmproj-gemma-4-26B-A4B-it-Q8_0.gguf", size: 806408320, sha256: "cc4e855736da450bf1e162d8cccfe0ad685727d0c9e04ef7dd8d884f3121039b" },
        ],
    },
    Model {
        id: "profissional",
        name: "Profissional",
        full_name: "Qwen3.8 27B",
        about: "Para placas de vídeo de 24 GB. Planeja vídeos longos com poucos erros.",
        active: 194 * GB / 10,
        files: &[
            Remote { path: "modelo.gguf", url: "https://huggingface.co/ggml-org/Qwen3.8-27B-GGUF/resolve/04022f64f79dd60cc01a1916a0021683f6bf5a06/Qwen3.8-27B-Q4_K_M.gguf", size: 19403678976, sha256: "53c76c79094c8f908c185c12a7b341454be014f18bf43f140c4589890657c8cb" },
            Remote { path: "visao.gguf", url: "https://huggingface.co/ggml-org/Qwen3.8-27B-GGUF/resolve/04022f64f79dd60cc01a1916a0021683f6bf5a06/mmproj-Qwen3.8-27B-Q8_0.gguf", size: 629247008, sha256: "2e968a6af97ce35d8971890b257b9b7edabf20ad91450501fa53162a19ee33eb" },
        ],
    },
    Model {
        id: "maximo",
        name: "Máximo",
        full_name: "Qwen4 35B",
        about: "O mais novo e capaz da lista. Para computadores com 48 GB de memória ou mais.",
        active: 32 * GB / 10,
        files: &[
            // O llama.cpp encontra as partes pelo nome.
            Remote { path: "modelo-00001-of-00003.gguf", url: "https://huggingface.co/ggml-org/Qwen4-35B-A3B-GGUF/resolve/3491e7cd686ae33d406931faf76db98fc6cb9c06/Qwen4-35B-A3B-Q4_K_M-00001-of-00003.gguf", size: 10948032, sha256: "3541f3a49fa532033534566924d059f408365636fb0bb7e43743e3a1868e972c" },
            Remote { path: "modelo-00002-of-00003.gguf", url: "https://huggingface.co/ggml-org/Qwen4-35B-A3B-GGUF/resolve/3491e7cd686ae33d406931faf76db98fc6cb9c06/Qwen4-35B-A3B-Q4_K_M-00002-of-00003.gguf", size: 27989660224, sha256: "5adee87dac6970b651dae0221d822f8ffbe99f3dbd49b9f654c750ae091a0634" },
            Remote { path: "modelo-00003-of-00003.gguf", url: "https://huggingface.co/ggml-org/Qwen4-35B-A3B-GGUF/resolve/3491e7cd686ae33d406931faf76db98fc6cb9c06/Qwen4-35B-A3B-Q4_K_M-00003-of-00003.gguf", size: 4897230240, sha256: "70d8ede707bb6c36bdd91c3d728b76378e61a991177cdcc7b65bee70dde5f5e7" },
            Remote { path: "visao.gguf", url: "https://huggingface.co/ggml-org/Qwen4-35B-A3B-GGUF/resolve/3491e7cd686ae33d406931faf76db98fc6cb9c06/mmproj-Qwen4-35B-A3B-Q8_0.gguf", size: 614194208, sha256: "a9a7a9f782a7865bf7df063814d0c7914d4c726979c397f9bcad7bd8a79cc491" },
        ],
    },
];

pub(crate) const ENGINE_FOLDER: &str = "llama-b13709";

/// O llama.cpp (MIT). A versão com Vulkan usa placas NVIDIA, AMD e Intel e, sem
/// nenhuma, o processador.
pub(crate) const ENGINE: &[(&str, &str, Remote)] = &[
    ("linux", "x86_64", Remote { path: "motor.tar.gz", url: "https://github.com/ggml-org/llama.cpp/releases/download/b13709/llama-b13709-bin-ubuntu-vulkan-x64.tar.gz", size: 29525812, sha256: "d1a5d5be4bea0f141858469f7d4664911a2d68156176fb5114a5fa3dd8c2fdd3" }),
    ("linux", "aarch64", Remote { path: "motor.tar.gz", url: "https://github.com/ggml-org/llama.cpp/releases/download/b13709/llama-b13709-bin-ubuntu-vulkan-arm64.tar.gz", size: 24955127, sha256: "bad8f09170b7cceaebe433dc26fdc131ce8a384e47f8080ce8f4c4788ad655fa" }),
    ("windows", "x86_64", Remote { path: "motor.zip", url: "https://github.com/ggml-org/llama.cpp/releases/download/b13709/llama-b13709-bin-win-vulkan-x64.zip", size: 31191866, sha256: "017e29f2820f69d86201befdb816bce8f1f2cc525ec213b51ead2a826cfb1918" }),
    ("macos", "aarch64", Remote { path: "motor.tar.gz", url: "https://github.com/ggml-org/llama.cpp/releases/download/b13709/llama-b13709-bin-macos-arm64.tar.gz", size: 17924193, sha256: "3e2bdafa404724c798f578f72f1e11b17d4316207761ef133e0166fddd99c01b" }),
];
