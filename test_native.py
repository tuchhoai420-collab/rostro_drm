import unittest
from rostro_client import NativeBrain
from voz import Lips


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



if __name__ == "__main__":
    unittest.main()
