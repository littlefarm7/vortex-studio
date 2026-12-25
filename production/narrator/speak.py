"""Gera fala com o Kokoro, o Qwen3-TTS ou o Piper.

Lê um pedido em JSON e escreve uma linha JSON por item pronto. Não acessa a
internet: os modelos já foram baixados pelo aplicativo.
"""

import json
import os
import sys

os.environ["HF_HUB_OFFLINE"] = "1"
os.environ["TRANSFORMERS_OFFLINE"] = "1"

import numpy as np
import soundfile as sf

PAUSE = 0.25
# Caracteres por segundo em uma narração comum.
RATE = 14.0
ATTEMPTS = 3


def say(**event):
    print(json.dumps(event), flush=True)


def write(path, parts, rate):
    gap = np.zeros(int(PAUSE * rate), dtype=np.float32)
    joined = []
    for part in parts:
        joined += [gap, np.asarray(part, dtype=np.float32).reshape(-1)]
    # O nome final só aparece com o arquivo completo.
    partial = path + ".parcial"
    sf.write(partial, np.concatenate(joined[1:]), rate, format="WAV")
    os.replace(partial, path)


def strange(text, seconds):
    """Quanto a duração foge do esperado. Zero é normal."""
    expected = len(text) / RATE
    if seconds > expected * 2.5 + 2:
        return seconds - expected
    if seconds < expected * 0.35:
        return expected - seconds
    return 0.0


def load_qwen(folder):
    import torch
    from qwen_tts import Qwen3TTSModel

    if torch.cuda.is_available():
        half = torch.bfloat16 if torch.cuda.is_bf16_supported() else torch.float16
        return torch, Qwen3TTSModel.from_pretrained(folder, device_map="cuda:0", dtype=half)
    try:
        fast = torch.ops.mkldnn._is_mkldnn_bf16_supported()
    except Exception:
        fast = False
    kind = torch.bfloat16 if fast else torch.float32
    return torch, Qwen3TTSModel.from_pretrained(folder, device_map="cpu", dtype=kind)


def steady(torch, text, seed, make):
    """O modelo às vezes corta a frase ou continua sem parar: tenta de novo."""
    best = None
    limit = int((len(text) / RATE * 2.5 + 4) * 12.5)
    for attempt in range(ATTEMPTS):
        torch.manual_seed(seed + attempt * 1000)
        audio, rate = make(limit)
        score = strange(text, len(audio) / rate)
        if best is None or score < best[0]:
            best = (score, audio, rate)
        if score == 0:
            break
    return best[1], best[2]


def kokoro(job):
    from kokoro_onnx import Kokoro

    model = Kokoro(os.path.join(job["folder"], "model.onnx"), os.path.join(job["folder"], "voices.bin"))
    for item in job["items"]:
        parts = []
        for text in item["parts"]:
            audio, rate = model.create(text, voice=job["voice"], speed=1.0, lang="pt-br")
            parts.append(audio)
        write(item["output"], parts, rate)
        say(item=item["id"])


def piper(job):
    from piper_tts import PiperVoice

    model = PiperVoice.load(job["model"])
    for item in job["items"]:
        parts = []
        for text in item["parts"]:
            sound = [chunk.audio_float_array for chunk in model.synthesize(text)]
            parts.append(np.concatenate(sound))
        write(item["output"], parts, model.config.sample_rate)
        say(item=item["id"])


def qwen(job):
    torch, model = load_qwen(job["folder"])
    voice = model.create_voice_clone_prompt(ref_audio=job["sample"], ref_text=job["sample_text"])
    for item in job["items"]:
        parts = []
        for text in item["parts"]:

            def make(limit):
                audio, rate = model.generate_voice_clone(
                    text=text, language="Portuguese", voice_clone_prompt=voice, max_new_tokens=limit
                )
                return audio[0], rate

            audio, rate = steady(torch, text, item["seed"], make)
            parts.append(audio)
        write(item["output"], parts, rate)
        say(item=item["id"])


def design(job):
    torch, model = load_qwen(job["folder"])

    def make(limit):
        audio, rate = model.generate_voice_design(
            text=job["text"], language="Portuguese", instruct=job["description"], max_new_tokens=limit
        )
        return audio[0], rate

    audio, rate = steady(torch, job["text"], job["seed"], make)
    write(job["output"], [audio], rate)
    say(item=0)


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8") as request:
        job = json.load(request)
    {"kokoro": kokoro, "piper": piper, "qwen": qwen, "design": design}[job["action"]](job)
    say(done=True)
