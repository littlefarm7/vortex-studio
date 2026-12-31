//! Arquivos dos narradores, com versão, tamanho e assinatura fixos.
//!
//! Um arquivo trocado na origem é recusado.

#[derive(Clone)]
pub struct Remote {
    pub path: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// O servidor do Voicebox 0.7.3 e o modelo Chatterbox, na pasta em que ele os procura.
pub(super) const VOICEBOX: &[Remote] = &[
    Remote { path: "codigo.zip", url: "https://github.com/jamiepine/voicebox/archive/refs/tags/v0.7.3.zip", size: 36745291, sha256: "b88785f7c588852da9a8dd8fe1e44e470ebb59d07a1282a66d95d7df7da73971" },
    Remote { path: "modelos/models--ResembleAI--chatterbox/snapshots/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/Cangjie5_TC.json", url: "https://huggingface.co/ResembleAI/chatterbox/resolve/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/Cangjie5_TC.json", size: 1920163, sha256: "7073fd9de919443ae88e0bd2449917a65fe54898a4413ed1edcc4b67f28bce8c" },
    Remote { path: "modelos/models--ResembleAI--chatterbox/snapshots/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/conds.pt", url: "https://huggingface.co/ResembleAI/chatterbox/resolve/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/conds.pt", size: 107374, sha256: "6552d70568833628ba019c6b03459e77fe71ca197d5c560cef9411bee9d87f4e" },
    Remote { path: "modelos/models--ResembleAI--chatterbox/snapshots/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/grapheme_mtl_merged_expanded_v1.json", url: "https://huggingface.co/ResembleAI/chatterbox/resolve/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/grapheme_mtl_merged_expanded_v1.json", size: 69989, sha256: "69632f47220a788a52ce2661d096453c5655e9bf25289d89a8d832c46ee07dbf" },
    Remote { path: "modelos/models--ResembleAI--chatterbox/snapshots/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/s3gen.pt", url: "https://huggingface.co/ResembleAI/chatterbox/resolve/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/s3gen.pt", size: 1057165844, sha256: "9b9ff07e60b20c136e2b1b3d7563a24604e8d2c4c267888d1ee929dd0151d2a3" },
    Remote { path: "modelos/models--ResembleAI--chatterbox/snapshots/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/t3_mtl23ls_v2.safetensors", url: "https://huggingface.co/ResembleAI/chatterbox/resolve/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/t3_mtl23ls_v2.safetensors", size: 2143989752, sha256: "b1237586127ce98e7800a68e49938eb5092846862aabcb6e17b2fda7889a6c75" },
    Remote { path: "modelos/models--ResembleAI--chatterbox/snapshots/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/ve.pt", url: "https://huggingface.co/ResembleAI/chatterbox/resolve/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/ve.pt", size: 5698626, sha256: "4b16d836bc598509860f6fa068165a8bb5e9ac84f05582dfcf278a5a372879f1" },
];

/// Vozes brasileiras do Piper, gravadas por voluntários em domínio público (CC0).
pub(super) const PIPER: &[Remote] = &[
    Remote { path: "faber.onnx", url: "https://huggingface.co/rhasspy/piper-voices/resolve/6f75de497640247e030d7607ac2a5fe335b6f8e9/pt/pt_BR/faber/medium/pt_BR-faber-medium.onnx", size: 63221984, sha256: "75e913eb463db0b6ac7ddf68d3e4c9ac19ace36dc3b710a81039b448352b8ffc" },
    Remote { path: "faber.onnx.json", url: "https://huggingface.co/rhasspy/piper-voices/resolve/6f75de497640247e030d7607ac2a5fe335b6f8e9/pt/pt_BR/faber/medium/pt_BR-faber-medium.onnx.json", size: 6257, sha256: "6b6801319e5a70aa4d75c63343515f55d1cd671ecd1ac511586bc16216812261" },
    Remote { path: "cadu.onnx", url: "https://huggingface.co/rhasspy/piper-voices/resolve/6f75de497640247e030d7607ac2a5fe335b6f8e9/pt/pt_BR/cadu/medium/pt_BR-cadu-medium.onnx", size: 63221984, sha256: "d5a662e3f606d5a49dd29ba9ce90c304ae45dd9543f8b0c773bcb0de282499de" },
    Remote { path: "cadu.onnx.json", url: "https://huggingface.co/rhasspy/piper-voices/resolve/6f75de497640247e030d7607ac2a5fe335b6f8e9/pt/pt_BR/cadu/medium/pt_BR-cadu-medium.onnx.json", size: 6256, sha256: "28c27ae86debf5e304176c5be533bbb3a483e456f42272eeb7dbfede48dae741" },
    Remote { path: "jeff.onnx", url: "https://huggingface.co/rhasspy/piper-voices/resolve/6f75de497640247e030d7607ac2a5fe335b6f8e9/pt/pt_BR/jeff/medium/pt_BR-jeff-medium.onnx", size: 63221984, sha256: "82ddcdb01a0342f078bd89ce2815eda27185818d15e15f06fb9a72ac3bce94e1" },
    Remote { path: "jeff.onnx.json", url: "https://huggingface.co/rhasspy/piper-voices/resolve/6f75de497640247e030d7607ac2a5fe335b6f8e9/pt/pt_BR/jeff/medium/pt_BR-jeff-medium.onnx.json", size: 6256, sha256: "8dc6e33760a02bc217ae83f8a8ede973c08b0e46c240f48f7f9fb9f0dbe45e0b" },
];

/// Parakeet v3, o modelo que o Hex usa para ouvir as referências (CC-BY-4.0).
pub(super) const LISTENER: &[Remote] = &[
    Remote { path: "support/models/parakeet-tdt-0.6b-v3-Q8_0.gguf", url: "https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/85ac09ea12fc4b1112fa76810059364bc6adc9de/parakeet-tdt-0.6b-v3-Q8_0.gguf", size: 739508576, sha256: "5859f77944efcd8eafa23a6350731960b2b55b2203df51f319665c807d802cc7" },
];

/// Uma versão do Hex (MIT) por sistema e processador. No macOS, o binário vem dentro do zip.
pub(super) struct Hex {
    pub os: &'static str,
    pub arch: &'static str,
    pub files: &'static [Remote],
}

/// O Hex deste sistema e processador, se houver.
pub(super) fn hex() -> Option<&'static Hex> {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    HEX.iter().find(|hex| hex.os == os && hex.arch == arch)
}

pub(super) const HEX: &[Hex] = &[
    Hex {
        os: "linux",
        arch: "x86_64",
        files: &[Remote { path: "hex", url: "https://github.com/anomalyco/hex/releases/download/v3.9.1/hex-3.9.1-linux-x64", size: 151335264, sha256: "c954afdfa9cc596fe56c4b8cd4f7c48a72544ff62c453c1ab85669a2d8a5889e" }],
    },
    Hex {
        os: "linux",
        arch: "aarch64",
        files: &[Remote { path: "hex", url: "https://github.com/anomalyco/hex/releases/download/v3.9.1/hex-3.9.1-linux-arm64", size: 132674376, sha256: "9fafffd0b1da47dcc01deed822cfe00ee8a965f15560e1e282091ac8fbdb6ff1" }],
    },
    Hex {
        os: "windows",
        arch: "x86_64",
        files: &[
            Remote { path: "hex.com", url: "https://github.com/anomalyco/hex/releases/download/v3.9.1/hex-3.9.1-windows-x64.com", size: 358328, sha256: "95aba60a3acaedb0f4a2f64a52c854c828ea87e5f99b22ca2061b4fb9089f3d9" },
            Remote { path: "hex.exe", url: "https://github.com/anomalyco/hex/releases/download/v3.9.1/hex-3.9.1-windows-x64.exe", size: 136034232, sha256: "846e22792cda7a24328d1e1812030f818f871e695b0f9fac3b6c66f8ed85d1e7" },
        ],
    },
    Hex {
        os: "windows",
        arch: "aarch64",
        files: &[
            Remote { path: "hex.com", url: "https://github.com/anomalyco/hex/releases/download/v3.9.1/hex-3.9.1-windows-arm64.com", size: 343992, sha256: "35f54b0f920a9fec3eb086a6afa102bb4df3933dd13d4601a925020f651da7c9" },
            Remote { path: "hex.exe", url: "https://github.com/anomalyco/hex/releases/download/v3.9.1/hex-3.9.1-windows-arm64.exe", size: 107231160, sha256: "bcd3c809bb4dfc0bad86998b7408ac88396d41c9ddba682c8e2f373051e26fda" },
        ],
    },
    Hex {
        os: "macos",
        arch: "aarch64",
        files: &[Remote { path: "hex.zip", url: "https://github.com/anomalyco/hex/releases/download/v3.9.1/hex-3.9.1-macos-arm64.zip", size: 48921132, sha256: "5ff121c1438710d85830904ccf0c7100b607acbdca07272166e6235ff250e277" }],
    },
];

pub(super) const KOKORO: &[Remote] = &[
    Remote { path: "model.onnx", url: "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/kokoro-v1.0.onnx", size: 325532387, sha256: "7d5df8ecf7d4b1878015a32686053fd0eebe2bc377234608764cc0ef3636a6c5" },
    Remote { path: "voices.bin", url: "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/voices-v1.0.bin", size: 28214398, sha256: "bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d" },
];

pub(super) const QWEN: &[Remote] = &[
    Remote { path: "config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/config.json", size: 4494, sha256: "2e714c787c8edb98b05432685cddb634add2de4d4e645f653d68251ef72ba011" },
    Remote { path: "generation_config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/generation_config.json", size: 245, sha256: "f1b90b4513f3b34c62851049e2492d7b4c5940daf1276f89c82b8ef04127f3aa" },
    Remote { path: "merges.txt", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/merges.txt", size: 1671839, sha256: "599bab54075088774b1733fde865d5bd747cbcc7a547c5bc12610e874e26f5e3" },
    Remote { path: "model.safetensors", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/model.safetensors", size: 1829344272, sha256: "180b3b10eb1c9f1b4db7806d5475bae3071c0243c299d49926bab1da3b6946f6" },
    Remote { path: "preprocessor_config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/preprocessor_config.json", size: 127, sha256: "efdde1022ea9d76928bf7a9cd53139138f5ba2e466e837f08f6105ab1af1c119" },
    Remote { path: "speech_tokenizer/config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/speech_tokenizer/config.json", size: 2336, sha256: "ee65bb901c876664ab8707c487157aa1a6ee57c65969b28fb5ec9dc211e68167" },
    Remote { path: "speech_tokenizer/configuration.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/speech_tokenizer/configuration.json", size: 76, sha256: "6bc26d64eb5024b4d1dab5a52371958b429256d6c9d59787f1f5294a54e0cebd" },
    Remote { path: "speech_tokenizer/model.safetensors", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/speech_tokenizer/model.safetensors", size: 682293092, sha256: "836b7b357f5ea43e889936a3709af68dfe3751881acefe4ecf0dbd30ba571258" },
    Remote { path: "speech_tokenizer/preprocessor_config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/speech_tokenizer/preprocessor_config.json", size: 234, sha256: "fcb3805e597e786d4067706e602f6688524640f8d3396790e2e09b5942fcbdfb" },
    Remote { path: "tokenizer_config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/tokenizer_config.json", size: 7344, sha256: "dc3c31c3bdaedd5016382bb3cbe07323026775ad51f5a4fb564505992ae4a670" },
    Remote { path: "vocab.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-0.6B-Base/resolve/5d83992436eae1d760afd27aff78a71d676296fc/vocab.json", size: 2776833, sha256: "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910" },
];

pub(super) const DESIGNER: &[Remote] = &[
    Remote { path: "config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/config.json", size: 4421, sha256: "aecd2cc4c1fe9edef1cb7ca7c401685a43879ad43f3f9e883f1c6760b61731e0" },
    Remote { path: "generation_config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/generation_config.json", size: 245, sha256: "f1b90b4513f3b34c62851049e2492d7b4c5940daf1276f89c82b8ef04127f3aa" },
    Remote { path: "merges.txt", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/merges.txt", size: 1671839, sha256: "599bab54075088774b1733fde865d5bd747cbcc7a547c5bc12610e874e26f5e3" },
    Remote { path: "model.safetensors", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/model.safetensors", size: 3833402552, sha256: "391e8db219f292c515297cdceeb43e4eae67cdde35fa57e79a6a8a532fca0522" },
    Remote { path: "preprocessor_config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/preprocessor_config.json", size: 127, sha256: "efdde1022ea9d76928bf7a9cd53139138f5ba2e466e837f08f6105ab1af1c119" },
    Remote { path: "speech_tokenizer/config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/speech_tokenizer/config.json", size: 2336, sha256: "ee65bb901c876664ab8707c487157aa1a6ee57c65969b28fb5ec9dc211e68167" },
    Remote { path: "speech_tokenizer/configuration.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/speech_tokenizer/configuration.json", size: 76, sha256: "6bc26d64eb5024b4d1dab5a52371958b429256d6c9d59787f1f5294a54e0cebd" },
    Remote { path: "speech_tokenizer/model.safetensors", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/speech_tokenizer/model.safetensors", size: 682293092, sha256: "836b7b357f5ea43e889936a3709af68dfe3751881acefe4ecf0dbd30ba571258" },
    Remote { path: "speech_tokenizer/preprocessor_config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/speech_tokenizer/preprocessor_config.json", size: 234, sha256: "fcb3805e597e786d4067706e602f6688524640f8d3396790e2e09b5942fcbdfb" },
    Remote { path: "tokenizer_config.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/tokenizer_config.json", size: 7344, sha256: "dc3c31c3bdaedd5016382bb3cbe07323026775ad51f5a4fb564505992ae4a670" },
    Remote { path: "vocab.json", url: "https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/resolve/5ecdb67327fd37bb2e042aab12ff7391903235d3/vocab.json", size: 2776833, sha256: "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910" },
];

/// O uv 0.11.32, que instala o Python e as bibliotecas, por sistema e processador.
pub(super) const UV: &[(&str, &str, Remote)] = &[
    ("linux", "x86_64", Remote { path: "uv.zip", url: "https://files.pythonhosted.org/packages/90/b0/114463d056b6b328d45557001e848b8ab15539bd8f4fa7a457ccb83e2b5d/uv-0.11.32-py3-none-manylinux_2_17_x86_64.manylinux2014_x86_64.whl", size: 27013687, sha256: "3da76cd4e2697de30928b8a8524bd39183ac1e08cb7e72833807c022b7cba6c4" }),
    ("linux", "aarch64", Remote { path: "uv.zip", url: "https://files.pythonhosted.org/packages/5d/61/0d6a8ee5066385fce65a5ef57939b1f63e9ff955afa07fa423c3e7e0abdb/uv-0.11.32-py3-none-manylinux_2_17_aarch64.manylinux2014_aarch64.musllinux_1_1_aarch64.whl", size: 25450318, sha256: "125c142363d0842c8506a057da56bae182e2aa3957344f57dd9ef20ea10f06b0" }),
    ("macos", "x86_64", Remote { path: "uv.zip", url: "https://files.pythonhosted.org/packages/12/85/ef4d0f02f469cfad1d73c11bf31ac0a8f24da3c62d7f3305c50a5e51e814/uv-0.11.32-py3-none-macosx_10_12_x86_64.whl", size: 24918625, sha256: "c82954b1bd507e767b1d996c2865ea3eb7d464a479ec0e4d60f0b8e2e07dee45" }),
    ("macos", "aarch64", Remote { path: "uv.zip", url: "https://files.pythonhosted.org/packages/60/43/ec2de11ef008e76a8d01c34d573c939c565694f72c0d008d200aa3a5eac3/uv-0.11.32-py3-none-macosx_11_0_arm64.whl", size: 23519325, sha256: "2a56d1abf16337350e878b2c869b256b8448ecc4a722b98f8d41e1b3680a587b" }),
    ("windows", "x86_64", Remote { path: "uv.zip", url: "https://files.pythonhosted.org/packages/57/60/a645cca710448004268b7731c4dc6fc7d084a7c620fc73ecc2127cb61661/uv-0.11.32-py3-none-win_amd64.whl", size: 27780686, sha256: "855632ee1d2a8491986efa54c562b806cd32477761889a1e13624b519d98a45e" }),
    ("windows", "aarch64", Remote { path: "uv.zip", url: "https://files.pythonhosted.org/packages/13/68/efb90a3e46c9f93e577b34e82467f232308a0ff3b12f807226caca6f72e2/uv-0.11.32-py3-none-win_arm64.whl", size: 25882589, sha256: "bf988bf510772785eac1edfc7cdedca074e8936b45e755b58f7f3e1e9ca86424" }),
];
