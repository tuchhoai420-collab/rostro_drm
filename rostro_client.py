"""Native-engine adapter: Python sends semantic events and audio features only."""
from __future__ import annotations

import argparse
import errno
import json
import math
import os
import select
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import threading
import time

from gestos import INTENTIONS
from ipc_path import socket_path
from voz import DEFAULT_MODEL, play, synthesize, synthesize_auto, synthesize_espeak

PHASES = {
    "idle": "idle",
    "reposo": "resting",
    "escuchando": "listening",
    "pensando": "thinking",
    "hablando": "speaking",
}


class EventSocket:
    """Ordered local datagrams, bounded control wait, lossy audio samples."""
    def __init__(self, path=None):
        self.path = os.fspath(path) if path is not None else socket_path()
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        try:
            # The original controller uses the same abstract writer reservation.
            self.sock.bind(b"\0motion_brain:" + os.fsencode(self.path))
            self.sock.connect(self.path)
        except OSError as exc:
            self.sock.close()
            if exc.errno == errno.EADDRINUSE:
                raise RuntimeError("Ya hay un controlador activo para este rostro.") from exc
            raise RuntimeError(f"No se pudo conectar a {self.path}") from exc
        self.sock.setblocking(False)

    def send(self, event, *, transient=False):
        data = json.dumps({"version": 1, **event}, allow_nan=False, separators=(",", ":")).encode()
        if len(data) > 4096:
            raise ValueError("Evento demasiado grande.")
        deadline = time.monotonic() + 0.5
        while True:
            try:
                self.sock.send(data)
                return
            except BlockingIOError:
                if transient:
                    return
                remaining = deadline - time.monotonic()
                if remaining <= 0 or not select.select([], [self.sock], [], remaining)[1]:
                    raise TimeoutError("El receptor del rostro no consume eventos.")

    def close(self):
        self.sock.close()


class NativeBrain:
    """Compatible with ia_local.Conversation; no Python pose/physics thread."""
    def __init__(self, *, path=None, tts=synthesize, player=play, transport=None):
        self.transport = transport if transport is not None else EventSocket(path)
        self.tts = tts
        self.player = player
        self.turn = threading.RLock()
        self.closed = False
        self.fade_out_delay = 0.0

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def _send(self, event, *, transient=False):
        if self.closed:
            raise RuntimeError("Controlador cerrado.")
        self.transport.send(event, transient=transient)

    def _state(self, state, intention=None):
        if state not in PHASES:
            raise ValueError(f"Estado desconocido: {state}")
        if intention is not None and intention not in INTENTIONS:
            raise ValueError(f"Intención desconocida: {intention}")
        self._send({"type": "state", "phase": PHASES[state], "intention": intention})

    def set_state(self, state, intention=None):
        if state == "hablando":
            raise ValueError("Para hablar usá speak o say_wav.")
        with self.turn:
            self._state(state, intention)

    def stimulate(self, valence, activation, dominance):
        values = (valence, activation, dominance)
        if not all(isinstance(v, (int, float)) and math.isfinite(v) for v in values):
            raise ValueError("Estímulo no numérico.")
        if not (-1 <= valence <= 1 and 0 <= activation <= 1 and -1 <= dominance <= 1):
            raise ValueError("Estímulo fuera de rango.")
        with self.turn:
            self._send(dict(type="stimulus", valence=valence, activation=activation, dominance=dominance))

    def _audio_frame(self, lips):
        def clamp(value):
            return max(0.0, min(1.0, float(value)))
        self._send(dict(type="audio", opening=clamp(lips.opening),
                        width=clamp(lips.width), onset=clamp(lips.onset)), transient=True)

    def speak(self, text, model=DEFAULT_MODEL, voice=None, *, intention=None):
        if not isinstance(text, str) or not text.strip():
            raise ValueError("Falta el texto para hablar.")
        with self.turn:
            self._state("pensando", intention)
            try:
                with tempfile.TemporaryDirectory(prefix="rostro-native-") as folder:
                    wav = Path(folder) / "voz.wav"
                    self.tts(text, wav, model, voice)
                    self._state("hablando", intention)
                    self.player(wav, self._audio_frame)
            finally:
                self._state("reposo")

    def say_wav(self, wav, text="", intention=None):
        with self.turn:
            self._state("hablando", intention)
            try:
                self.player(wav, self._audio_frame)
            finally:
                self._state("reposo")

    def handle(self, event):
        if not isinstance(event, dict) or ("texto" in event) == ("estado" in event):
            raise ValueError("Enviá texto o estado, uno por evento.")
        if "texto" in event:
            self.speak(event["texto"], intention=event.get("intencion"))
        else:
            self.set_state(event["estado"], event.get("intencion"))

    def demo_emotions(self):
        """Seven silent interpretations; native engine owns all timing/poses."""
        for intent in ("curiosidad", "orgullo", "confusion", "nervios",
                       "cariño", "enojo", "tristeza"):
            print(f"Emoción: {intent}", flush=True)
            self.set_state("reposo", intent)
            self.wait(6.0 if intent == "tristeza" else 3.0)
            self.set_state("reposo", "neutral")
            self.wait(2.0)

    def wait(self, seconds):
        time.sleep(seconds)

    def close(self):
        with self.turn:
            if self.closed:
                return
            try:
                self._state("reposo")
            except (OSError, RuntimeError):
                pass
            finally:
                self.closed = True
                self.transport.close()


def main():
    parser = argparse.ArgumentParser(description="Cliente semántico del rostro autónomo")
    parser.add_argument("--ia", action="store_true")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--demo", action="store_true")
    parser.add_argument("--demo-emociones", action="store_true", help="Prueba expresiones sin TTS ni IA")
    parser.add_argument("--demo-voz", action="store_true", help="Prueba de sincronización con voz audible")
    parser.add_argument("--wav", type=Path, help="Reproducir un WAV PCM de 16 bits sin sintetizador")
    parser.add_argument("--tts", choices=("auto", "ptts", "espeak-ng"), default="auto",
                        help="Auto conserva ptts si está disponible, si no usa eSpeak")
    parser.add_argument("--intencion", choices=INTENTIONS)
    parser.add_argument("texto", nargs="*")
    args = parser.parse_args()
    if sum((args.ia, args.json, args.demo, args.demo_emociones, args.demo_voz, args.wav is not None)) > 1:
        parser.error("Elegí un único modo.")
    if (args.json or args.demo or args.demo_emociones or args.demo_voz or args.wav is not None) and args.texto:
        parser.error("El modo elegido no admite texto posicional.")
    try:
        tts = {"auto": synthesize_auto, "ptts": synthesize, "espeak-ng": synthesize_espeak}[args.tts]
        with NativeBrain(tts=tts) as brain:
            if args.ia:
                from ia_local import chat
                chat(brain, args.texto)
            elif args.demo_emociones:
                brain.demo_emotions()
            elif args.wav is not None:
                brain.say_wav(args.wav, intention=args.intencion)
            elif args.demo_voz:
                brain.speak("Hola, Diegui. Estoy probando mi voz. "
                            "Uno, dos, tres. Ahora hago una pausa. "
                            "Mirá cómo se mueve mi boca mientras hablo.",
                            intention=args.intencion or "neutral")
            elif args.demo:
                for intent, phrase in (
                    ("curiosidad", "¿Cómo estás?"),
                    ("entusiasmo", "¡Estoy funcionando sin controlar cada gesto desde Python!"),
                    ("neutral", "Hasta pronto."),
                ):
                    brain.speak(phrase, intention=intent)
                    brain.wait(.7)
            elif args.texto:
                brain.speak(" ".join(args.texto), intention=args.intencion)
            else:
                for line in sys.stdin:
                    if not line.strip():
                        continue
                    if args.json:
                        try:
                            brain.handle(json.loads(line))
                            print('{"ok":true}', flush=True)
                        except ValueError as e:
                            print(json.dumps({"error": str(e)}), flush=True)
                    else:
                        brain.speak(line.strip(), intention=args.intencion)
    except KeyboardInterrupt:
        return 130
    except (OSError, RuntimeError, ValueError, ImportError, subprocess.CalledProcessError) as error:
        print(f"Error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
