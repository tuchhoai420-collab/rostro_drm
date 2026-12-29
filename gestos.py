"""La IA elige la actitud; el reloj, el texto y el audio determinan el movimiento."""
from dataclasses import dataclass
import math
import re

from voz import Lips


@dataclass(frozen=True)
class Expression:
    pitch: float
    roll: float
    smile: float
    emphasis: float
    brow: float = 0.0      # Elevar o fruncir el entrecejo
    lids: float = 0.0      # Positivo abre, negativo entrecierra
    asymmetry: float = 0.0
    energy: float = 1.0    # Velocidad de reacción, independiente del volumen


INTENTIONS = {
    "neutral": Expression(0.0, 0.0, 0.06, 0.45),
    "curiosidad": Expression(0.08, 0.18, 0.23, 0.55, 0.78, 0.80, 0.35),
    "duda": Expression(-0.04, -0.21, 0.01, 0.25, -0.48, -0.38, 0.82),
    "entusiasmo": Expression(0.06, 0.04, 0.83, 1.0, 0.55, 0.42, 0.12, 1.2),
    "orgullo": Expression(0.32, 0.07, 0.32, 0.25, 0.06, -0.36, 0.22, 0.8),
    "confusion": Expression(-0.03, -0.25, 0.01, 0.37, -0.74, -0.46, 0.68),
    "nervios": Expression(-0.10, 0.08, 0.12, 0.82, 0.34, 0.38, -0.35, 1.3),
    "cariño": Expression(-0.075, 0.15, 0.74, 0.24, 0.19, -0.34, -0.13, 0.78),
    "enojo": Expression(-0.13, -0.025, 0.0, 0.99, -0.91, -0.39, 0.02, 1.22),
    "tristeza": Expression(-0.28, 0.055, 0.0, 0.13, 0.56, -0.57, 0.13, 0.62),
}


def smooth(t):
    t = min(1.0, max(0.0, t))
    return t * t * (3 - 2 * t)


class Gestures:
    def __init__(self):
        self.pose = dict(yaw=0.0, pitch=0.0, roll=0.0)
        self.velocity = dict.fromkeys(self.pose, 0.0)
        self.visibility = 0.0
        self.offset_y = 0.25
        self.smile = self.brow = self.lids = self.asymmetry = 0.0
        self.gaze_x = self.gaze_y = 0.0
        self.state = None
        self.since = 0.0
        self.turns = 0
        self.last_nod = -1.0
        self.next_blink = 0.0
        self.blink_at = -1.0
        self.prepare("")

    def prepare(self, text):
        """Señales de la frase. No se le piden ángulos ni tiempos al modelo."""
        self.question = "?" in text or "¿" in text
        self.negation = bool(re.match(r"^(no\b|nunca\b|tampoco\b)", text.strip(" ¡¿").lower()))
        self.accent_at = None
        self.last_sound = None

    def _blink(self, now, pause, state, intention):
        if not self.next_blink:
            self.next_blink = now + 2.1
        # Preferir una pausa de la voz o el cambio de mirada antes de contestar.
        if now >= self.next_blink or (pause and now >= self.next_blink - 0.65):
            self.blink_at = now
            self.next_blink = now + (1.75 if intention == "nervios" else 3.2) + 0.55*math.sin(now)
        if state == "idle":
            return 0.0
        elapsed = now - self.blink_at
        return smooth(elapsed / 0.07) * (1 - smooth((elapsed - 0.08) / 0.12))

    def frame(self, now, dt, state, intention, lips=Lips()):
        profile = INTENTIONS[intention]
        if self.state != state:
            self.state, self.since = state, now
            if state == "hablando":
                self.turns += 1
                self.last_sound = self.accent_at = None
            elif state == "pensando" and now - self.blink_at > 1.2:
                self.next_blink = now + 0.16
        if state != "hablando":
            lips = Lips()
        if lips.opening > 0.08:
            self.last_sound = now
            if self.accent_at is None:
                self.accent_at = now

        visible = state != "idle"
        elapsed = now - self.since
        silence = now - self.last_sound if self.last_sound is not None else 0
        pause = state == "hablando" and silence > 0.15
        # Primero se desplaza la mirada, después la cabeza. El siguiente turno
        # alterna el lado de búsqueda para que no repita siempre la misma pose.
        side = 1 if self.turns % 2 == 0 else -1
        gaze_x, gaze_y = 0.0, 0.0
        yaw = 0.028 * math.sin(now * 1.27)
        pitch = profile.pitch + 0.012 * math.sin(now * 2.1)
        roll = profile.roll + 0.012 * math.sin(now * 1.7)
        smile, brow, lids = profile.smile, profile.brow, profile.lids
        tension = 0.0
        if state == "pensando":
            # Anticipación. La curiosidad fija la vista; los nervios buscan a los lados.
            gaze_x, gaze_y = side * 0.68, -0.54
            if intention == "curiosidad":
                gaze_x, gaze_y = 0.0, 0.28
            elif intention in ("confusion", "duda"):
                smile = 0.0
                roll *= smooth((elapsed - 0.28) / 0.5)
            elif intention == "nervios":
                gaze_x = 0.82 * math.sin(elapsed * 5.8)
                yaw += 0.12 * math.sin(elapsed * 4.3)
            elif intention == "orgullo":
                gaze_x, gaze_y = 0.0, 0.34
            elif intention == "cariño":
                gaze_x, gaze_y = -0.28, -0.74
                smile *= smooth((elapsed - 0.16) / 0.55)
            elif intention in ("enojo", "tristeza"):
                gaze_x, gaze_y = 0.0, -0.84
                pitch -= 0.11
                tension = 0.95
            yaw += gaze_x * 0.30 * smooth((elapsed - 0.14) / 0.42)
            pitch += gaze_y * 0.20
        elif state == "escuchando":
            pitch -= 0.045
            roll += 0.055
            # Pequeña señal de atención después de recibir el turno.
            pitch -= 0.079 * math.sin(math.pi * min(1, elapsed / 0.65)) ** 2
        elif state == "hablando":
            if self.accent_at is None:
                gaze_y = -0.3
            else:
                age = now - self.accent_at
                # Un solo movimiento por frase; los acentos menores se suman debajo.
                if self.negation:
                    yaw += 0.18 * math.sin(min(1.0, age/0.87) * math.tau)
                elif self.question:
                    brow += 0.23
                    pitch += 0.072 * smooth(age/0.38)
                if intention == "nervios":
                    gaze_x = 0.72 * math.sin(age * 5.0) * (1 - smooth(age/1.4))
                    yaw += 0.10 * math.sin(age * 3.7)
                elif intention == "confusion":
                    gaze_x = -0.58 * (1.0 - smooth(age / 0.29))
                    roll *= 0.6 + 0.48 * smooth(age / 0.53)
                elif intention == "cariño":
                    gaze_y = -0.58 * (1.0 - smooth(age / 0.42))
                    pitch -= 0.10 * smooth(age / 0.52)
                elif intention == "orgullo":
                    pitch += 0.075 * smooth(age / 0.47)
                elif intention == "tristeza":
                    gaze_y = -0.72 + 0.59 * smooth((age - 0.5) / 1.4)
                    brow += 0.2
                elif intention == "enojo":
                    pitch += 0.13 * smooth(age / 0.18)
                    tension = 0.65
                if pause:
                    pitch -= 0.05 * smooth((silence - 0.15) / 0.35)
                    tension = max(tension, 0.38)
        elif state == "reposo":
            # Dejar una reacción visible después de terminar la voz.
            release = smooth((elapsed - 0.6) / 1.4)
            if intention == "tristeza":
                gaze_y = -0.65 * (1 - release)
                pitch -= 0.08
            if intention == "enojo":
                tension = 0.8 * (1 - release)
            pitch *= 1 - release
            roll *= 1 - release
            brow *= 1 - release
            smile *= 1 - 0.9 * release
            lids *= 1 - release
        else:
            yaw, pitch, roll, smile, brow, lids = 0.0, -0.18, 0.0, 0.0, 0.0, 0.0

        if lips.onset > 0.035 and now - self.last_nod >= 0.37:
            self.velocity["pitch"] -= min(1.65, lips.onset * 11) * profile.emphasis
            self.last_nod = now
        # La masa de la cabeza tarda más que la mirada y las cejas en reaccionar.
        step = min(dt, 0.05)
        speed = profile.energy
        for axis, target in (("yaw", yaw), ("pitch", pitch), ("roll", roll)):
            acceleration = 35 * speed**2 * (target - self.pose[axis]) - 10 * speed * self.velocity[axis]
            self.velocity[axis] += acceleration * step
            self.pose[axis] += self.velocity[axis] * step
        for attr, target, rate in (("visibility", float(visible), 6 if visible else 2.5),
                                   ("offset_y", 0.0 if visible else 0.30, 5),
                                   ("smile", smile, 5), ("brow", min(1.0, brow), 11),
                                   ("asymmetry", profile.asymmetry if visible else 0.0, 9),
                                   ("lids", lids, 11), ("gaze_x", gaze_x, 21), ("gaze_y", gaze_y, 21)):
            value = getattr(self, attr)
            setattr(self, attr, value + (target - value) * (1 - math.exp(-rate * dt)))
        return dict(self.pose, state=state, mouth_open=lips.opening, mouth_width=lips.width,
                    pulse=0.92 + lips.opening * 0.4 + 0.05 * math.sin(now * 2),
                    smile=self.smile, visibility=self.visibility, offset_y=self.offset_y,
                    gaze_x=self.gaze_x, gaze_y=self.gaze_y, brow=self.brow, lids=self.lids,
                    blink=self._blink(now, pause, state, intention), asymmetry=self.asymmetry,
                    tension=tension * (1.0 - lips.opening))
