"""On a Mac with Python 3.11. Only profiles check uses the CLI, with a temporary folder and socket."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "desktop"))
import editor as e

ROOT = Path(__file__).resolve().parents[4]
EXAMPLE = ROOT / "examples" / (e.b.NAME + ".toml")
OPS = [dict(layer="mod10", key="S", tap="LShift+LMeta+Home")]
YES = lambda *_: True


class FileTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name).resolve()
        profile = self.home / ".config/keyrx-next/profiles" / EXAMPLE.name
        profile.parent.mkdir(parents=True)
        self.raw = EXAMPLE.read_bytes()
        profile.write_bytes(self.raw)
        self.web = e.Editor(self.home)
        installed = Path.home() / "Applications/keyrx service.app/Contents/MacOS/keyrx"
        self.web.exe = Path(os.environ.get("KEYRX_TEST_CLI", installed))
        self.file = self.web.file
        self.assertEqual(profile, self.file)

    def plan(self, changes=OPS):
        request = dict(revision=e.b.digest(self.web.current()), changes=changes)
        return self.web.draft(request)[0]["plan"]

    def test_single_save_and_undo_apply_only_the_exact_file(self):
        requests = []
        def service(action, **args):
            if action == "status":
                return dict(mode="remapping", recording=False, session="present",
                            trial_seconds_left=None, running=dict(fingerprint="test"))
            if action == "inspect":
                return dict(live=dict(profile=e.b.NAME, loaded_ms=21, fingerprint="test",
                                      text=self.file.read_text(), path=str(self.file), from_backup=False))
            self.assertEqual(action, "apply_edit")
            self.assertEqual(args, dict(expected=e.b.NAME, file=self.file.name,
                                       sha256=e.b.digest(self.file.read_bytes()), loaded_ms=21))
            requests.append(args)
            return {"is": "done"}
        with patch.object(self.web, "ask", side_effect=service):
            self.assertTrue(self.web.commit(self.plan())["applied"])
            self.assertTrue(self.web.commit(self.plan("restore"))["applied"])
        self.assertEqual(len(requests), 2)
        self.assertEqual(self.raw, self.file.read_bytes())

    def test_stopped_or_unreachable_does_not_write_and_lost_reply_does_not_repeat(self):
        plan = self.plan()
        with patch.object(self.web, "ask", side_effect=OSError), self.assertRaises(e.b.Refused):
            self.web.commit(plan)
        with patch.object(self.web, "ask", return_value=dict(mode="paused", live=None)), self.assertRaises(e.b.Refused):
            self.web.commit(plan)
        self.assertEqual(self.raw, self.file.read_bytes())
        with patch.object(self.web, "running", return_value=9), patch.object(self.web, "ask", side_effect=TimeoutError) as sent:
            result = self.web.commit(plan)
            self.assertIn("不明", result["warning"])
            self.assertTrue(result["restore"])
            self.assertNotIn("applied", result)
            self.assertEqual(sent.call_count, 1)

    def test_undo_accepts_the_exact_still_running_rules_after_a_failed_apply(self):
        self.web.commit(self.plan(), YES, apply=False)
        running = dict(mode="remapping", recording=False, session="present",
                       trial_seconds_left=None, running=dict(fingerprint="test"))
        initial = dict(live=dict(profile=e.b.NAME, loaded_ms=11, fingerprint="test",
                                 text=self.raw.decode(), path=str(self.file), from_backup=False))
        with patch.object(self.web, "ask", side_effect=[running, initial, {"is": "done"}]):
            self.assertTrue(self.web.commit(self.plan("restore"))["applied"])
        self.assertEqual(self.file.read_bytes(), self.raw)

    def test_invalid_changes_do_not_write(self):
        for change in [
            dict(layer="base", key="LMeta", tap="Home"),
            dict(layer="mod10", key="S", tap="Unknown"),
            dict(layer="mod10", key="S", tap="LShift+LShift+Home"),
            dict(layer="mod10", key="S", tap="LMeta"),
            dict(layer="mod10", key="S", tap="Num0"),
            dict(layer="mod10", key="S", hold="mod10"),
            dict(layer="base", key="W", tap="Home"),
            dict(layer="mod10", key="S", tap="Home", path="../x"),
        ]:
            with self.subTest(change=change), self.assertRaises(e.b.Refused):
                self.plan([change])
        with self.assertRaises(e.b.Refused):
            self.plan(OPS + OPS)
        self.assertEqual(self.file.read_bytes(), self.raw)
        self.assertFalse(list(self.web.directory.glob("web-*")))

    def test_no_substitute_file_or_pending_desktop(self):
        plan = self.plan()
        self.web.pending.write_bytes(b"{}")
        with self.assertRaises(e.b.Refused):
            self.web.commit(plan, YES, apply=False)
        self.web.pending.unlink()
        other = self.home / "other"
        self.file.rename(other)
        self.file.symlink_to(other)
        with self.assertRaises(e.b.Refused):
            self.web.commit(plan, YES, apply=False)
        self.file.unlink()
        os.link(other, self.file)
        with self.assertRaises(e.b.Refused):
            self.web.commit(plan, YES, apply=False)
        self.assertEqual(other.read_bytes(), self.raw)

    def test_recheck_after_native_confirmation_and_lock(self):
        plan = self.plan()
        with self.web.locked(), self.assertRaises(BlockingIOError):
            self.web.commit(plan, YES, apply=False)
        def change(*_):
            self.file.write_bytes(self.raw + b"# changed\n")
            return True
        with self.assertRaises(e.b.Refused):
            self.web.commit(plan, change, apply=False)
        self.assertEqual(self.file.read_bytes(), self.raw + b"# changed\n")

    def test_undo_corruption_between_steps(self):
        self.web.commit(self.plan(), YES, apply=False)
        current = self.file.read_bytes()
        undo = self.plan("restore")
        record = e.b.decode(self.web.undo.read_bytes())
        (self.web.directory / (record["id"] + ".toml")).write_bytes(b"# corrupt")
        with self.assertRaises(e.b.Refused):
            self.web.commit(undo, YES, apply=False)
        self.assertEqual(self.file.read_bytes(), current)

    def test_save_and_restore_failure_preserve_previous_recovery(self):
        self.web.commit(self.plan(), YES, apply=False)
        saved = self.file.read_bytes()
        real = os.replace
        def fail(src, dst):
            if dst == self.file:
                raise OSError("simulated full disk")
            real(src, dst)
        for spec in [[dict(layer="mod10", key="S", tap="Home")], "restore"]:
            with patch("os.replace", fail), self.assertRaisesRegex(OSError, "full disk"):
                self.web.commit(self.plan(spec), YES, apply=False)
            self.assertEqual(self.file.read_bytes(), saved)
            self.assertEqual(list(self.file.parent.iterdir()), [self.file])
        self.web.commit(self.plan("restore"), YES, apply=False)
        self.assertEqual(self.raw, self.file.read_bytes())

    def test_rejected_offline_check_and_backup_failure(self):
        plan = self.plan()
        with patch.object(self.web, "check", side_effect=e.b.Refused("invalid")), self.assertRaises(e.b.Refused):
            self.web.commit(plan, YES, apply=False)
        with patch.object(e.b, "atomic", side_effect=OSError), self.assertRaises(OSError):
            self.web.commit(plan, YES, apply=False)
        self.assertEqual(self.raw, self.file.read_bytes())

    def test_swap_and_hold(self):
        spec = [dict(layer="base", key="W", tap="O"), dict(layer="base", key="E", tap="A"),
                dict(layer="base", key="F8", hold="mod4")]
        self.web.commit(self.plan(spec), YES, apply=False)
        result = e.available(self.file.read_bytes())["base"]
        self.assertEqual(result["W"]["tap"], "O")
        self.assertEqual(result["E"]["tap"], "A")
        self.assertEqual(result["F8"]["hold"], "mod4")
        self.web.commit(self.plan("restore"), YES, apply=False)
        self.assertEqual(self.raw, self.file.read_bytes())


if __name__ == "__main__":
    unittest.main()
