"""Voz local: el reloj del reproductor selecciona el gesto de cada instante."""
import glob
import math
import os
import shutil
from pathlib import Path
import struct
import subprocess
import wave
from typing import NamedTuple

DEFAULT_MODEL = next(iter(glob.glob(os.path.expanduser(
    "~/.cache/huggingface/hub/models--gradium--phonon-40m-es/snapshots/*"
))), None)


def synthesize(text, path, model=DEFAULT_MODEL, voice=None):
    if not model:
        raise RuntimeError("Falta el modelo local de voz en español.")
    cmd = ["ptts", "--lang", "es", "-m", model, "-o", str(path)]
    if voice:
        cmd.extend(["-v", voice])
    subprocess.run([*cmd, "--", text], check=True)


def synthesize_espeak(text, path, model=None, voice=None):
    """Lightweight local fallback that produces WAV for the same audio clock."""
    executable = shutil.which("espeak-ng") or shutil.which("espeak")
    if not executable:
        raise RuntimeError("Falta espeak-ng. En Arch: sudo pacman -S --needed espeak-ng")
    subprocess.run(
        [executable, "-v", voice or "es", "-s", "155", "-w", str(path), "--stdin"],
        input=text, text=True, check=True,
    )


def synthesize_auto(text, path, model=DEFAULT_MODEL, voice=None):
    """Prefer the existing local neural voice; fall back only when unavailable."""
    if model and shutil.which("ptts"):
        synthesize(text, path, model, voice)
    else:
        synthesize_espeak(text, path, voice=voice)



class Lips(NamedTuple):
    opening: float = 0.0
    width: float = 0.0
    onset: float = 0.0


class LipTrack:
    """Una muestra de movimiento por cuadro, calculada sobre el WAV reproducido."""
    FPS = 60

    def __init__(self, path):
        self.frames = []
        previous = 0.0
        with wave.open(os.fspath(path), "rb") as wav:
            if wav.getsampwidth() != 2:
                raise ValueError("Se requiere WAV PCM de 16 bits.")
            channels = wav.getnchannels()
            rate = wav.getframerate()
            total = wav.getnframes()
            self.duration = total / rate
            if not total or rate < self.FPS:
                raise ValueError("Audio vacío o frecuencia de muestreo inválida.")
            while wav.tell() < total:
                # Límites absolutos para no acumular error a 22050 Hz, por ejemplo.
                end = min(total, (len(self.frames) + 1) * rate // self.FPS)
                count = end - wav.tell()
                raw = wav.readframes(count)
                if len(raw) != count * channels * 2:
                    raise ValueError("WAV incompleto.")
                samples = struct.unpack(f"<{count * channels}h", raw)
                if channels > 1:
                    samples = [sum(samples[i:i+channels]) / channels
                               for i in range(0, len(samples), channels)]
                rms = math.sqrt(sum(x*x for x in samples) / count) / 32768
                # La energía abre la mandíbula. El brillo relativo ensancha los labios.
                change = sum(abs(a-b) for a, b in zip(samples, samples[1:]))
                brightness = change / (count * 32768 * max(rms, 0.001))
                opening = min(1.0, math.sqrt(max(0.0, rms - 0.004) * 5.0))
                width = min(1.0, brightness * rate / 8000) * min(1.0, opening * 3)
                self.frames.append(Lips(opening, width, max(0.0, rms - previous)))
                previous = rms

    def at(self, seconds):
        if not 0 <= seconds < self.duration:
            return Lips()
        return self.frames[int(seconds * self.FPS)]


def play(path, emit, *, sink=None):
    """GStreamer consulta el avance real, incluyendo arranque y pausas de la salida."""
    import gi
    gi.require_version("Gst", "1.0")
    from gi.repository import Gst

    track = LipTrack(path)
    Gst.init(None)
    player = Gst.ElementFactory.make("playbin")
    if not player:
        raise RuntimeError("Falta playbin de GStreamer.")
    if sink:
        output = Gst.ElementFactory.make(sink)
        if not output:
            raise RuntimeError(f"Salida de audio no disponible: {sink}")
        output.set_property("sync", True)
        player.set_property("audio-sink", output)
    player.set_property("uri", Path(path).resolve().as_uri())
    bus = player.get_bus()
    try:
        player.set_state(Gst.State.PLAYING)
        previous = -1
        while True:
            msg = bus.timed_pop_filtered(Gst.SECOND // 120, Gst.MessageType.ERROR | Gst.MessageType.EOS)
            if msg:
                if msg.type == Gst.MessageType.ERROR:
                    error, _ = msg.parse_error()
                    raise RuntimeError(f"Error reproduciendo la voz: {error.message}")
                break
            ok, pos = player.query_position(Gst.Format.TIME)
            if ok and pos >= 0 and pos * track.FPS // Gst.SECOND != previous:
                previous = pos * track.FPS // Gst.SECOND
                emit(track.at(pos / Gst.SECOND))
    finally:
        player.set_state(Gst.State.NULL)
        emit(Lips())
