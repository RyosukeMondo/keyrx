"""No Mac service, UI or input permissions. Simulate only the CLI boundary."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "desktop"))
import bridge as b

RAW = b'version = 1\n[[keyboard]]\n[keyboard.keys]\nW = "A"\n'
NEW = RAW.replace(b'"A"', b'"O"')


class ReviewTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.layout = layout = b.Layout(Path(tmp.name))
        layout.profiles.mkdir(parents=True)
        layout.state.mkdir(parents=True)
        layout.file.write_bytes(RAW)
        layout.prepare = Mock(return_value=(NEW, [], dict(rules=1, layers=0)))
        self.running = RAW
        self.trial = False
        self.effect = "accepted"
        self.kept = 0
        layout.cli = self.cli
        layout.preview(dict(kind="edit", changes=[]))
        self.process = Mock()
        self.process.poll.return_value = None
        self.process.terminate.side_effect = self.drop

    def drop(self):
        self.trial = False

    def cli(self, *args):
        if args == ("profiles", "keep"):
            self.kept += 1
            if self.effect != "rejected":
                self.running = NEW
                self.trial = False
                if self.effect != "volatile":
                    (self.layout.state / "kept.json").write_text(json.dumps(
                        dict(profile=b.NAME, plain=NEW.decode())))
            if self.effect == "external":
                self.layout.file.write_bytes(b"external")
            if self.effect != "cleanup":
                raise subprocess.TimeoutExpired("keep", 7)
            return {}
        if self.effect == "unavailable" and self.kept:
            raise subprocess.TimeoutExpired("status", 7)
        raw = NEW if self.trial else self.running
        fingerprint = b.digest(raw)
        if args == ("rules",):
            return dict(text=raw.decode(), fingerprint=fingerprint)
        self.assertEqual(args, ("status",))
        return dict(mode="remapping", profile=b.NAME, keyboards_held=1, recording=False,
                    session="present", trial_seconds_left=5 if self.trial else None,
                    running=dict(on_trial=self.trial, fingerprint=fingerprint))

    def review(self, allow=True):
        def launch(*args, **kwargs):
            self.trial = True
            return self.process
        with patch.object(subprocess, "Popen", launch):
            return self.layout.review(lambda _, saving: not saving or allow)

    def test_keep_reply_lost(self):
        self.review()
        self.assertEqual(self.kept, 1)
        self.assertEqual(self.layout.file.read_bytes(), self.running)
        self.assertEqual(self.running, NEW)
        undo = json.loads(self.layout.undo.read_bytes())
        self.assertEqual((self.layout.directory / (undo["id"] + ".toml")).read_bytes(), RAW)

    def test_cleanup_timeout_after_keep(self):
        self.effect = "cleanup"
        self.process.wait.side_effect = subprocess.TimeoutExpired("wait", 5)
        self.review()
        self.assertEqual(self.layout.file.read_bytes(), NEW)

    def test_keep_not_accepted(self):
        self.effect = "rejected"
        self.review()
        self.assertEqual(self.layout.file.read_bytes(), RAW)
        self.assertFalse(self.layout.undo.exists())

    def test_cancel_before_keep(self):
        self.review(False)
        self.assertEqual(self.kept, 0)
        self.assertEqual(self.layout.file.read_bytes(), RAW)

    def test_unavailable_status_does_not_blindly_revert(self):
        self.effect = "unavailable"
        with self.assertRaises(b.Refused):
            self.review()
        self.assertEqual(self.layout.file.read_bytes(), NEW)
        self.assertTrue(self.layout.undo.exists())

    def test_keep_failed_to_persist(self):
        self.effect = "volatile"
        with self.assertRaises(b.Refused):
            self.review()
        self.assertEqual(self.layout.file.read_bytes(), NEW)
        self.assertTrue(self.layout.undo.exists())

    def test_external_edit_survives(self):
        self.effect = "external"
        with self.assertRaises(b.Refused):
            self.review()
        self.assertEqual(self.layout.file.read_bytes(), b"external")
