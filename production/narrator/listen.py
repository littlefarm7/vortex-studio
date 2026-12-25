"""Transcreve um áudio com o Whisper e grava as falas com tempo.

Uso: listen.py <pasta do modelo> <fala.wav, mono, 16 kHz> <saída.json> <limite em segundos>
Não acessa a internet: o modelo já foi baixado pelo aplicativo.
"""

import json
import os
import sys
import wave

os.environ["HF_HUB_OFFLINE"] = "1"

import numpy as np
from faster_whisper import WhisperModel

folder, source, output, limit = sys.argv[1:5]
with wave.open(source) as sound:
    frames = sound.readframes(min(sound.getnframes(), int(float(limit) * sound.getframerate())))
audio = np.frombuffer(frames, np.int16).astype(np.float32) / 32768
model = WhisperModel(folder, device="cpu", compute_type="int8")
found, info = model.transcribe(audio, beam_size=1, vad_filter=True, condition_on_previous_text=False)
segments = [{"start": s.start, "end": s.end, "text": s.text} for s in found]
with open(output, "w", encoding="utf-8") as file:
    json.dump({"language": info.language, "segments": segments}, file)
