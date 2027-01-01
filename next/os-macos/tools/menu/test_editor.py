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
            self.web.commit(plan, YES)
        self.web.pending.unlink()
        other = self.home / "other"
        self.file.rename(other)
        self.file.symlink_to(other)
        with self.assertRaises(e.b.Refused):
            self.web.commit(plan, YES)
        self.file.unlink()
        os.link(other, self.file)
        with self.assertRaises(e.b.Refused):
            self.web.commit(plan, YES)
        self.assertEqual(other.read_bytes(), self.raw)

    def test_recheck_after_native_confirmation_and_lock(self):
        plan = self.plan()
        with self.web.locked(), self.assertRaises(BlockingIOError):
            self.web.commit(plan, YES)
        def change(*_):
            self.file.write_bytes(self.raw + b"# changed\n")
            return True
        with self.assertRaises(e.b.Refused):
            self.web.commit(plan, change)
        self.assertEqual(self.file.read_bytes(), self.raw + b"# changed\n")

    def test_undo_corruption_between_steps(self):
        self.web.commit(self.plan(), YES)
        current = self.file.read_bytes()
        undo = self.plan("restore")
        record = e.b.decode(self.web.undo.read_bytes())
        (self.web.directory / (record["id"] + ".toml")).write_bytes(b"# corrupt")
        with self.assertRaises(e.b.Refused):
            self.web.commit(undo, YES)
        self.assertEqual(self.file.read_bytes(), current)

    def test_save_and_restore_failure_preserve_previous_recovery(self):
        self.web.commit(self.plan(), YES)
        saved = self.file.read_bytes()
        real = os.replace
        def fail(src, dst):
            if dst == self.file:
                raise OSError("simulated full disk")
            real(src, dst)
        for spec in [[dict(layer="mod10", key="S", tap="Home")], "restore"]:
            with patch("os.replace", fail), self.assertRaisesRegex(OSError, "full disk"):
                self.web.commit(self.plan(spec), YES)
            self.assertEqual(self.file.read_bytes(), saved)
            self.assertEqual(list(self.file.parent.iterdir()), [self.file])
        self.web.commit(self.plan("restore"), YES)
        self.assertEqual(self.raw, self.file.read_bytes())

    def test_rejected_offline_check_and_backup_failure(self):
        plan = self.plan()
        with patch.object(self.web, "check", side_effect=e.b.Refused("invalid")), self.assertRaises(e.b.Refused):
            self.web.commit(plan, YES)
        with patch.object(e.b, "atomic", side_effect=OSError), self.assertRaises(OSError):
            self.web.commit(plan, YES)
        self.assertEqual(self.raw, self.file.read_bytes())

    def test_swap_and_hold(self):
        spec = [dict(layer="base", key="W", tap="O"), dict(layer="base", key="E", tap="A"),
                dict(layer="base", key="F8", hold="mod4")]
        self.web.commit(self.plan(spec), YES)
        result = e.available(self.file.read_bytes())["base"]
        self.assertEqual(result["W"]["tap"], "O")
        self.assertEqual(result["E"]["tap"], "A")
        self.assertEqual(result["F8"]["hold"], "mod4")
        self.web.commit(self.plan("restore"), YES)
        self.assertEqual(self.raw, self.file.read_bytes())


if __name__ == "__main__":
    unittest.main()
