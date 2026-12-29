import unittest
from unittest.mock import patch
from rostro_client import NativeBrain
from voz import Lips, synthesize_auto, synthesize_espeak


class Transport:
    def __init__(self):
        self.events = []
        self.closed = False

    def send(self, event, *, transient=False):
        self.events.append((event, transient))

    def close(self):
        self.closed = True


class NativeTests(unittest.TestCase):
    def test_semantic_only_and_optional_intention(self):
        transport = Transport()

        def tts(text, path, model, voice):
            self.assertEqual(text, "Hola")
            path.touch()

        def player(path, emit):
            self.assertTrue(path.exists())
            emit(Lips(.6, .4, .1))
            emit(Lips())

        with NativeBrain(transport=transport, tts=tts, player=player) as brain:
            brain.speak("Hola")
        self.assertEqual([e["type"] for e, _ in transport.events],
                         ["state", "state", "audio", "audio", "state", "state"])
        self.assertIsNone(transport.events[0][0]["intention"])
        self.assertTrue(transport.events[2][1])
        self.assertEqual(transport.events[-1][0]["phase"], "resting")
        self.assertTrue(transport.closed)

    def test_failed_speech_restores_state(self):
        t = Transport()

        def broken(*_):
            raise RuntimeError("TTS unavailable")

        with NativeBrain(transport=t, tts=broken) as brain:
            with self.assertRaisesRegex(RuntimeError, "unavailable"):
                brain.speak("Hola")
            self.assertEqual(t.events[-1][0]["phase"], "resting")

    def test_invalid_input_never_transmitted(self):
        t = Transport()
        with NativeBrain(transport=t) as brain:
            with self.assertRaises(ValueError):
                brain.stimulate(0, float("nan"), 0)
            with self.assertRaises(ValueError):
                brain.set_state("invalid")
            with self.assertRaises(ValueError):
                brain.handle({"estado": "idle", "texto": "Hola"})
            self.assertEqual(t.events, [])

    def test_stimulus_has_no_pose(self):
        t = Transport()
        with NativeBrain(transport=t) as brain:
            brain.stimulate(.6, .3, -.2)
            self.assertEqual(t.events[0], (
                {"type": "stimulus", "valence": .6, "activation": .3, "dominance": -.2}, False))

    def test_silent_demo_sends_only_semantic_states(self):
        t = Transport()
        with NativeBrain(transport=t) as brain:
            brain.wait = lambda _: None
            brain.demo_emotions()
            events = [event for event, _ in t.events]
        self.assertEqual([e["intention"] for e in events[::2]],
                         ["curiosidad", "orgullo", "confusion", "nervios",
                          "cariño", "enojo", "tristeza"])
        self.assertTrue(all(e["type"] == "state" for e in events))


    def test_auto_voice_preserves_installed_ptts(self):
        with patch("voz.shutil.which", return_value="/usr/bin/ptts"), patch("voz.synthesize") as neural:
            synthesize_auto("Hola", "/tmp/test.wav", model="/model")
        neural.assert_called_once_with("Hola", "/tmp/test.wav", "/model", None)

    def test_auto_voice_falls_back_when_neural_unavailable(self):
        with patch("voz.synthesize_espeak") as fallback:
            synthesize_auto("Hola", "/tmp/test.wav", model=None)
        fallback.assert_called_once_with("Hola", "/tmp/test.wav", voice=None)

    def test_espeak_passes_text_via_stdin(self):
        with patch("voz.shutil.which", return_value="/usr/bin/espeak-ng"), patch("voz.subprocess.run") as run:
            synthesize_espeak("Hola --opcion", "/tmp/test.wav")
        run.assert_called_once_with(
            ["/usr/bin/espeak-ng", "-v", "es", "-s", "155", "-w", "/tmp/test.wav", "--stdin"],
            input="Hola --opcion", text=True, check=True)

    def test_wav_control_sends_audio_and_restores_state(self):
        t = Transport()
        def player(path, emit):
            self.assertEqual(path, "test.wav")
            emit(Lips(.8, .25, .1))
            emit(Lips())
        with NativeBrain(transport=t, player=player) as brain:
            brain.say_wav("test.wav")
        self.assertEqual([e["type"] for e, _ in t.events], ["state", "audio", "audio", "state", "state"])
        self.assertEqual(t.events[1][0]["opening"], .8)
        self.assertEqual(t.events[2][0]["opening"], 0.)



if __name__ == "__main__":
    unittest.main()
