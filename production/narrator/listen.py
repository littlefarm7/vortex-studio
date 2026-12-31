"""Ouve uma referência com o Hex (Parakeet v3) e grava as falas com tempo.

Uso: listen.py <pasta do ouvinte> <fala.wav, mono, 16 kHz> <saída.json> <limite em segundos>
Não acessa a internet: o Hex e o modelo já foram baixados pelo aplicativo.
"""

import io
import json
import os
import queue
import subprocess
import sys
import threading
import urllib.error
import urllib.request
import wave

MODEL = "parakeet_v3"
MODEL_FILE = "parakeet-tdt-0.6b-v3-Q8_0.gguf"
MODEL_BYTES = 739508576
# O Hex aceita até 64 MiB de áudio normalizado por pedido; 900 s cabem com folga.
CHUNK_SECONDS = 900
READY_SECONDS = 30


def fail(message):
    raise RuntimeError(message)


def ensure_timestamps(hex_bin, env, support):
    """Liga a opção de laboratório que devolve os tempos medidos pelo modelo."""
    settings = os.path.join(support, "settings.json")
    try:
        with open(settings, encoding="utf-8") as file:
            saved = json.load(file)
        if saved.get("labs", {}).get("api_timestamps") is True:
            return
    except (OSError, ValueError):
        pass
    done = subprocess.run(
        [hex_bin, "labs", "on", "api-timestamps"],
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        timeout=120,
    )
    if done.returncode != 0:
        reason = done.stderr.decode("utf-8", "replace").strip().splitlines()
        fail("O Hex não ativou os tempos da transcrição. " + (reason[-1] if reason else ""))


def start_service(hex_bin, env):
    """Abre o serviço embutido do Hex. O stdin aberto é a licença: fechá-lo o encerra."""
    process = subprocess.Popen(
        [hex_bin, "service", "--embedded"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        env=env,
    )
    lines = queue.Queue()

    def read_ready():
        try:
            lines.put(process.stdout.readline())
        except (OSError, ValueError):
            lines.put(b"")

    threading.Thread(target=read_ready, daemon=True).start()
    try:
        line = lines.get(timeout=READY_SECONDS)
    except queue.Empty:
        stop_service(process)
        fail("O serviço do Hex não respondeu a tempo.")
    if not line:
        code = process.poll()
        stop_service(process)
        fail(f"O serviço do Hex não iniciou (código {code}).")
    try:
        ready = json.loads(line.decode("utf-8"))
    except ValueError:
        stop_service(process)
        fail("O Hex respondeu em um formato inesperado.")
    if ready.get("type") != "ready" or not ready.get("url") or not ready.get("token"):
        stop_service(process)
        fail("O Hex não avisou que estava pronto.")
    return process, ready["url"], ready["token"]


def stop_service(process):
    try:
        if process.stdin:
            process.stdin.close()
    except OSError:
        pass
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.terminate()
        try:
            process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def post(url, token, path, data=b"", content_type=None, timeout=4 * 3600):
    headers = {"Authorization": f"Bearer {token}"}
    if content_type:
        headers["Content-Type"] = content_type
    request = urllib.request.Request(url + path, data=data, headers=headers, method="POST")
    return urllib.request.urlopen(request, timeout=timeout)


def describe(error):
    body = error.read().decode("utf-8", "replace")
    try:
        saved = json.loads(body)
        code = saved.get("code", "")
        if code:
            return f"{code}: {saved.get('message', body)}"
    except ValueError:
        pass
    return body.strip()[:200] or f"HTTP {error.code}"


def prepare_model(url, token):
    request = urllib.request.Request(
        url + f"/models/{MODEL}/prepare?language=auto",
        data=b"",
        headers={"Authorization": f"Bearer {token}"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=1800) as response:
            for raw in response:
                line = raw.decode("utf-8", "replace").strip()
                if not line.startswith("data:"):
                    continue
                try:
                    event = json.loads(line[5:].strip())
                except ValueError:
                    continue
                kind = event.get("type")
                if kind == "ok":
                    return
                if kind == "error":
                    code = event.get("error", {}).get("code", "")
                    fail(f"O Hex não carregou o modelo do ouvinte ({code or 'erro'}).")
            fail("O Hex encerrou o preparo do modelo antes de terminar.")
    except urllib.error.HTTPError as error:
        fail(f"O Hex não preparou o modelo ({describe(error)}).")
    except TimeoutError:
        fail("O Hex demorou demais para carregar o modelo.")


def transcribe(url, token, wav_bytes, seconds):
    try:
        with post(
            url,
            token,
            f"/transcriptions?model={MODEL}&language=auto&timestamps=word",
            wav_bytes,
            "audio/wav",
            timeout=max(600, int(seconds * 4)),
        ) as response:
            return json.loads(response.read().decode("utf-8"))
    except urllib.error.HTTPError as error:
        fail(f"O Hex não transcreveu o áudio ({describe(error)}).")


def group_words(words, offset):
    """Junta as palavras em falas curtas: corta em pausas, pontuação ou 8 segundos."""
    segments = []
    current = []
    start = end = None

    def flush():
        nonlocal current, start, end
        if current:
            segments.append({"start": round(start, 3), "end": round(max(end, start + 0.01), 3), "text": " ".join(current)})
            current, start, end = [], None, None

    for word in words:
        text = (word.get("text") or "").strip()
        if not text:
            continue
        word_start = round(word["startMs"] / 1000 + offset, 3)
        word_end = round(word["endMs"] / 1000 + offset, 3)
        if current and (word_start - end > 0.45 or end - start > 8.0 or len(current) >= 14):
            flush()
        if start is None:
            start = word_start
        end = max(end if end is not None else word_start, word_end)
        current.append(text)
        if text[-1:] in ".?!…":
            flush()
    flush()
    return segments


def response_segments(answer, offset):
    words = answer.get("words") or []
    if words:
        return group_words(words, offset)
    segments = answer.get("segments") or []
    out = []
    for segment in segments:
        text = (segment.get("text") or "").strip()
        if not text:
            continue
        start = round(segment["startMs"] / 1000 + offset, 3)
        end = round(segment["endMs"] / 1000 + offset, 3)
        out.append({"start": start, "end": max(end, start + 0.01), "text": text})
    if out:
        return out
    text = (answer.get("transcript") or "").strip()
    if text:
        end = round(offset + answer.get("durationMs", 0) / 1000, 3)
        return [{"start": round(offset, 3), "end": end, "text": text}]
    return []


def main():
    folder, source, output, limit = sys.argv[1:5]
    hex_bin = os.path.join(folder, "hex.com" if os.name == "nt" else "hex")
    support = os.path.join(folder, "support")
    if not os.path.isfile(hex_bin):
        fail("O Hex do ouvinte não está instalado.")
    model = os.path.join(support, "models", MODEL_FILE)
    if not os.path.isfile(model) or os.path.getsize(model) != MODEL_BYTES:
        fail("O modelo do ouvinte não está instalado.")
    env = dict(os.environ, HEX_APPLICATION_SUPPORT_DIR=support)
    ensure_timestamps(hex_bin, env, support)

    with wave.open(source, "rb") as sound:
        channels, width, rate = sound.getnchannels(), sound.getsampwidth(), sound.getframerate()
        frames = sound.readframes(min(sound.getnframes(), int(float(limit) * rate)))
    frame_size = channels * width
    total_frames = len(frames) // frame_size
    chunk_frames = CHUNK_SECONDS * rate
    if total_frames == 0:
        with open(output, "w", encoding="utf-8") as file:
            json.dump({"segments": []}, file)
        return

    process, url, token = start_service(hex_bin, env)
    try:
        prepare_model(url, token)
        segments = []
        for first in range(0, total_frames, chunk_frames):
            count = min(chunk_frames, total_frames - first)
            buffer = io.BytesIO()
            with wave.open(buffer, "wb") as chunk:
                chunk.setnchannels(channels)
                chunk.setsampwidth(width)
                chunk.setframerate(rate)
                chunk.writeframes(frames[first * frame_size:(first + count) * frame_size])
            seconds = count / rate
            answer = transcribe(url, token, buffer.getvalue(), seconds)
            segments.extend(response_segments(answer, first / rate))
    finally:
        stop_service(process)

    with open(output, "w", encoding="utf-8") as file:
        json.dump({"segments": segments}, file, ensure_ascii=False)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:  # noqa: BLE001 - a última linha do erro chega ao aplicativo
        print(str(error), file=sys.stderr)
        sys.exit(1)
