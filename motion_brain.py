"""Controlador del avatar. Único productor de cuadros para el proceso Rust."""
import errno
import json
import os
import socket
import sys
import tempfile
import threading
import time
from pathlib import Path

from gestos import Gestures, INTENTIONS
from voz import DEFAULT_MODEL, Lips, play, synthesize

from ipc_path import socket_path

SOCK_PATH = socket_path()


class MotionBrain:
    def __init__(self, *, path=SOCK_PATH, tts=synthesize, player=play):
        self.tts = tts
        self.player = player
        self.path = os.fspath(path)
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        try:
            # Reserva local de Linux: se libera incluso al terminar abruptamente.
            self.sock.bind(b"\0motion_brain:" + os.fsencode(self.path))
            self.sock.connect(self.path)
        except OSError as exc:
            self.sock.close()
            if exc.errno == errno.EADDRINUSE:
                raise RuntimeError("Ya hay un controlador activo para este rostro.") from exc
            raise RuntimeError(f"No se pudo conectar a {self.path}. Iniciá primero rostro_drm.") from exc
        self.sock.setblocking(False)
        self.gestures = Gestures()
        self.state = "idle"
        self.intention = "neutral"
        self.lips = Lips()
        self._audio_at = 0.0
        self.fade_out_delay = 5.0
        self._fade_at = None
        self._lock = threading.Lock()
        self._turn = threading.Lock()
        self._stop = threading.Event()
        self._error = None
        self._thread = threading.Thread(target=self._physics_loop, daemon=True)
        self._thread.start()

    def _send(self, frame):
        try:
            self.sock.send(json.dumps(frame, allow_nan=False).encode())
        except BlockingIOError:
            # Si el receptor se atrasa importa el cuadro actual, no la cola anterior.
            return
        except OSError as exc:
            self._error = exc
            self._stop.set()

    def _physics_loop(self):
        previous = time.monotonic()
        while not self._stop.is_set():
            now = time.monotonic()
            with self._lock:
                if self._fade_at is not None and now >= self._fade_at:
                    self.state = "idle"
                    self._fade_at = None
                if now - self._audio_at > 0.1:
                    self.lips = Lips()
                frame = self.gestures.frame(now, now - previous, self.state, self.intention, self.lips)
                self.lips = self.lips._replace(onset=0.0)
            previous = now
            self._send(frame)
            self._stop.wait(max(0, 1 / 60 - (time.monotonic() - now)))

    def _check(self):
        if self._error:
            raise RuntimeError(f"Se perdió la conexión al rostro: {self._error}")
        if self._stop.is_set():
            raise RuntimeError("El controlador está cerrado.")

    def _set_state(self, state, intention, text=""):
        if not isinstance(intention, str) or intention not in INTENTIONS:
            raise ValueError(f"Intención desconocida: {intention}")
        if state not in ("idle", "escuchando", "pensando", "hablando"):
            raise ValueError(f"Estado desconocido: {state}")
        with self._lock:
            self._check()
            if state == "pensando":
                self.gestures.prepare(text)
            self.state = state
            self.intention = intention
            self.lips = Lips()
            self._fade_at = None

    def set_state(self, state, intention="neutral"):
        if state == "hablando":
            raise ValueError("Para hablar usá speak con texto.")
        with self._turn:
            self._set_state(state, intention)

    def _audio_frame(self, lips):
        with self._lock:
            self._check()
            self._audio_at = time.monotonic()
            self.lips = lips._replace(onset=max(lips.onset, self.lips.onset)) if lips.opening else lips

    def speak(self, text, model=DEFAULT_MODEL, voice=None, *, intention="neutral"):
        if not isinstance(text, str) or not text.strip():
            raise ValueError("Falta el texto para hablar.")
        with self._turn:
            self._set_state("pensando", intention, text)
            try:
                with tempfile.TemporaryDirectory(prefix="rostro-") as folder:
                    wav = Path(folder) / "voz.wav"
                    self.tts(text, wav, model, voice)
                    self._play_wav(wav, intention)
            finally:
                self._rest()

    def say_wav(self, wav, text, intention):
        with self._turn:
            self._set_state("pensando", intention, text)
            try:
                self.wait(1.0)
                self._play_wav(wav, intention)
            finally:
                self._rest()

    def _play_wav(self, wav, intention):
        self._set_state("hablando", intention)
        self.player(wav, self._audio_frame)
        self._check()

    def _rest(self):
        with self._lock:
            self.state = "reposo"
            self.lips = Lips()
            self._fade_at = time.monotonic() + self.fade_out_delay

    def handle(self, event):
        """Un turno del modelo: texto e intención, o un cambio de estado sin voz."""
        if not isinstance(event, dict):
            raise ValueError("Se esperaba un objeto JSON.")
        intention = event.get("intencion", "neutral")
        if ("texto" in event) == ("estado" in event):
            raise ValueError("Enviá texto o estado, uno por evento.")
        if "texto" in event:
            self.speak(event["texto"], intention=intention)
        else:
            self.set_state(event.get("estado"), intention)

    def wait(self, seconds):
        """Pausa entre turnos que se interrumpe si se cierra la ventana."""
        self._stop.wait(seconds)
        self._check()

    def close(self):
        if self.sock.fileno() == -1:
            return
        self._stop.set()
        self._thread.join()
        self._send(dict(state="idle", mouth_open=0.0, mouth_width=0.0, visibility=0.0))
        self.sock.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


def demo(brain):
    turns = [
        ("neutral", "Hola, soy tu avatar. Vamos a probar mi voz y mis gestos."),
        ("curiosidad", "¿Viste cómo inclino la cabeza cuando algo me da curiosidad?"),
        ("duda", "Mmm... ¿y si lo probamos de otra manera?"),
        ("entusiasmo", "¡Ahora sí! ¡Qué bueno verte por acá!"),
    ]
    for intention, text in turns:
        print(f"{intention.capitalize()} · {text}", flush=True)
        brain.speak(text, intention=intention)
        brain.wait(0.5)
    brain.set_state("idle")
    brain.wait(1.8)


def reference_demo(brain):
    # Desafío del video: una sola línea, siete actuaciones. Misma grabación.
    with tempfile.TemporaryDirectory(prefix="rostro-expresiones-") as folder:
        wav = Path(folder) / "frase.wav"
        phrase = "Yo."
        brain.set_state("pensando")
        brain.tts(phrase, wav, DEFAULT_MODEL, None)
        for intention in ("curiosidad", "orgullo", "confusion", "nervios", "cariño", "enojo", "tristeza"):
            print(intention.capitalize(), flush=True)
            brain.set_state("escuchando")
            brain.wait(0.55)
            brain.say_wav(wav, phrase, intention)
            brain.wait(1.65)


def main():
    import argparse
    import subprocess

    parser = argparse.ArgumentParser(description="Control de voz y gestos del rostro")
    parser.add_argument("--intencion", choices=INTENTIONS, default="neutral")
    parser.add_argument("--gestos", action="store_true", help="Una palabra con siete actitudes")
    parser.add_argument("--ia", action="store_true", help="Conversación con un modelo local")
    parser.add_argument("--demo", action="store_true", help="Probar cuatro expresiones con voz")
    parser.add_argument("--json", action="store_true", help="Un evento JSON por línea de stdin")
    parser.add_argument("texto", nargs="*")
    args = parser.parse_args()
    if sum((args.demo, args.gestos, args.ia, args.json)) > 1:
        parser.error("Elegí un único modo.")
    if (args.demo or args.gestos) and args.texto:
        parser.error("La demo ya incluye sus propias frases.")
    if args.json and args.texto:
        parser.error("Elegí texto o --json.")
    try:
        with MotionBrain() as brain:
            if args.ia:
                from ia_local import chat
                chat(brain, args.texto)
            elif args.gestos:
                reference_demo(brain)
            elif args.demo:
                demo(brain)
            elif args.texto:
                brain.speak(" ".join(args.texto), intention=args.intencion)
                brain.wait(brain.fade_out_delay + 2.5)
            else:
                if sys.stdin.isatty() and not args.json:
                    print("Escribí texto y Enter. Ctrl+C para salir.")
                for line in sys.stdin:
                    if not line.strip():
                        continue
                    if args.json:
                        try:
                            brain.handle(json.loads(line))
                            print('{"ok":true}', flush=True)
                        except ValueError as error:
                            print(json.dumps({"error": str(error)}), flush=True)
                    else:
                        brain.speak(line.strip(), intention=args.intencion)
    except KeyboardInterrupt:
        return 130
    except (RuntimeError, OSError, ValueError, subprocess.CalledProcessError, ImportError) as error:
        print(f"Error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
