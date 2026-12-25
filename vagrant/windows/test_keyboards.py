"""python3 vagrant/windows/test_keyboards.py: what is sent to QEMU, without a QEMU."""
import unittest

import keyboards


class Recorder:
    def __init__(self, plugged=("kbd1", "kbd2", "kbd3")):
        self.sent = []
        self.plugged = plugged

    def call(self, command, **arguments):
        if command == "qom-list":
            return [{"name": name} for name in self.plugged]
        key = arguments["events"][0]["data"]
        self.sent.append((command, arguments.get("device"), key["key"]["data"], key["down"]))


class Keyboards(unittest.TestCase):
    def sent(self, keyboard, chord):
        qemu = Recorder()
        keyboards.send(qemu, keyboard, keyboards.chord_steps(chord), 0)
        return qemu.sent

    def test_a_usb_keyboard_is_named_by_its_own_display(self):
        self.assertEqual(self.sent("kbd2", "a"), [("input-send-event", "route-kbd2", "a", True),
                                                  ("input-send-event", "route-kbd2", "a", False)])

    def test_ps2_is_the_one_without_a_display(self):
        self.assertEqual({device for _, device, _, _ in self.sent("ps2", "a")}, {None})

    def test_every_usb_keyboard_is_bound_to_a_display_made_before_it(self):
        words = [word for word in keyboards.qemu_args() if word != "-device"]
        for name in keyboards.USB:
            display = next(i for i, word in enumerate(words) if f"id=route-{name}," in word)
            keyboard = next(i for i, word in enumerate(words) if f"display=route-{name}," in word)
            self.assertLess(display, keyboard)

    def test_a_key_for_an_unplugged_keyboard_is_not_given_to_another(self):
        qemu = Recorder(plugged=("kbd2",))
        with self.assertRaises(ValueError):
            keyboards.send(qemu, "kbd1", keyboards.chord_steps("a"), 0)
        self.assertEqual(qemu.sent, [])

    def test_a_chord_is_released_in_reverse(self):
        self.assertEqual([step[2:] for step in self.sent("kbd1", "shift+a")],
                         [("shift", True), ("a", True), ("a", False), ("shift", False)])

    def test_letters_that_depend_on_the_layout_are_refused(self):
        for text in ("A", "@", "é"):
            with self.assertRaises(ValueError):
                keyboards.text_chords(text)

    def test_plugging_into_another_port_keeps_the_rest(self):
        self.assertEqual(keyboards.usb_device("kbd1", 8), {**keyboards.usb_device("kbd1"), "port": "8"})


if __name__ == "__main__":
    unittest.main()
