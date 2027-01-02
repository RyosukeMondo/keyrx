"""On a Mac: /usr/bin/python3 -B -m unittest -v test_setup (no live service)."""
import json
import os
import subprocess
from pathlib import Path
import plistlib
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import control
import setup


def waiting():
    return dict(profile=control.PROFILE, mode="remapping", session="present", keyboards_held=0,
                keyboards=[dict(name="Test", state="failed", problem="Accessibility")],
                running=dict(on_trial=False, fingerprint="a"), recording=False, crashes_in_a_row=0)


class ControlTests(unittest.TestCase):
    def setUp(self):
        for name in ("cli", "status", "launch", "processes", "idle", "cancellation"):
            mock = patch.object(control, name)
            setattr(self, name, mock.start())
            self.addCleanup(mock.stop)
        self.cancellation.return_value = None
        self.idle.return_value = True
        self.processes.return_value = {1, 2}
        self.status.side_effect = None
        self.status.return_value = waiting()
        mock = patch("control.time.sleep")
        mock.start()
        self.addCleanup(mock.stop)

    def test_login_respects_stop_pause_and_existing_service(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(control, "TOOLS", Path(tmp)):
            control.control("login", "Test")
            self.launch.assert_not_called()
            for mode in ("paused", "emergency"):
                self.status.return_value = dict(waiting(), mode=mode)
                control.control("remember", "Test")
                self.processes.return_value = set()
                self.status.return_value = None
                control.control("login", "Test")
                self.launch.assert_not_called()
                control.remember(True)
            control.control("login", "Test")
            self.launch.assert_called_once_with("Test")

    @patch("control.freshly_allowed")
    @patch("control.subprocess.run")
    def test_request_only_from_service_and_only_while_denied(self, run, allowed):
        allowed.return_value = True
        control.control("request", "Test")
        allowed.return_value = False
        control.control("request", "Other")
        run.assert_not_called()
        control.control("request", "Test")
        self.assertEqual(run.call_args.args[0][-3:], [control.APP, "--args", "--request-accessibility"])
        self.cli.assert_not_called()

    def test_new_service_probe_does_not_need_a_service_or_a_keyboard(self):
        cli = os.environ.get("KEYRX_TEST_CLI")
        if not cli:
            self.skipTest("set KEYRX_TEST_CLI to the build under test")
        reply = subprocess.run([cli, "--accessibility-status"], capture_output=True,
                               timeout=5, check=True)
        self.assertIn(reply.stdout, (b"allowed\n", b"denied\n"))

    def test_permission_observation_is_noninteractive_and_fails_closed(self):
        def open_app(args, **kwargs):
            self.assertEqual(args[:4], ["/usr/bin/open", "-n", "-g", "-W"])
            self.assertEqual(args[-3:], [control.APP, "--args", "--accessibility-status"])
            args[args.index("--stdout") + 1].write_bytes(response)
            return subprocess.CompletedProcess(args, code)
        with patch.object(control.subprocess, "run", open_app):
            for response, code in [(b"", 0), (b"allowed\n", 1), (b"denied\n", 0),
                                   (b"allowed\nextra", 0), (b"allowed\n", 0)]:
                self.assertEqual(control.freshly_allowed(), response == b"allowed\n" and code == 0)

    @patch("control.freshly_allowed")
    def test_cached_denial_and_new_grant_restart_once(self, probe):
        self.status.return_value = dict(waiting(), profile=control.PROFILE)
        probe.return_value = False
        control.control("after-grant", "Test")
        self.cli.assert_not_called()
        self.launch.assert_not_called()
        self.processes.side_effect = [{1, 2}, {1, 2}, set()]
        probe.return_value = True
        with patch("builtins.print") as response:
            control.control("after-grant", "Test")
            response.assert_called_once_with("attempted", flush=True)
        self.cli.assert_called_once_with("stop")
        self.launch.assert_called_once_with("Test")

    @patch("control.freshly_allowed", return_value=True)
    def test_automatic_retry_never_replaces_another_session_or_a_stop(self, probe):
        before = dict(waiting(), profile=control.PROFILE)
        self.status.return_value = before
        self.idle.return_value = False
        control.retry("Test")
        self.idle.return_value = True
        self.processes.return_value = {1, 2, 3}
        control.retry("Test")
        probe.assert_not_called()
        self.processes.return_value = {1, 2}
        self.status.side_effect = [before, dict(before, profile="other")]
        control.retry("Test")
        for change in (dict(keyboards_held=1), dict(recording=True), dict(mode="emergency"),
                       dict(session="away"), dict(mode="paused"), dict(stuck_keys=["held"])):
            self.status.side_effect = [before, dict(before, **change)]
            with self.assertRaises(RuntimeError):
                control.retry("Test")
        self.status.side_effect = None
        self.cancellation.side_effect = [None, b"stop"]
        with self.assertRaises(RuntimeError):
            control.retry("Test")
        self.cli.assert_not_called()
        self.launch.assert_not_called()

    @patch("control.freshly_allowed", return_value=True)
    def test_no_restart_for_active_busy_changed_or_stopped(self, probe):
        for delta in (dict(keyboards_held=1), dict(mode="paused"), dict(mode="emergency"),
                      dict(mode="plain_keys"), dict(session="away"), dict(recording=True),
                      dict(other_remappers=["other"]), dict(stuck_keys=["example"]),
                      dict(running=dict(on_trial=True)), dict(crashes_in_a_row=1),
                      dict(running=dict(on_trial=False, fingerprint="changed")),
                      dict(keyboards=[dict(name="Test", state="failed", problem="I/O")])):
            self.status.side_effect = [waiting(), dict(waiting(), **delta)]
            with self.assertRaises(RuntimeError):
                control.retry("Test")
        self.status.side_effect = [waiting(), None]
        with self.assertRaises(RuntimeError):
            control.retry("Test")
        self.status.side_effect = None
        self.idle.return_value = False
        control.retry("Test")
        self.idle.return_value = True
        self.cancellation.side_effect = [None, b"cancel"]
        with self.assertRaises(RuntimeError):
            control.retry("Test")
        self.cli.assert_not_called()
        self.launch.assert_not_called()

    @patch("control.freshly_allowed", return_value=True)
    def test_failed_stop_never_duplicates_and_stop_during_restart_wins(self, probe):
        with self.assertRaises(RuntimeError):
            control.retry("Test")
        self.processes.side_effect = [{1, 2}, {1, 2}, set()]
        self.cancellation.side_effect = [None, None, b"stop"]
        control.retry("Test")
        self.launch.assert_not_called()

    def test_pause_resume_and_stale_actions(self):
        control.control("pause", "Test")
        self.cli.assert_called_once_with("pause")
        self.status.return_value["mode"] = "paused"
        control.control("resume", "Test")
        self.cli.assert_called_with("resume")
        self.status.return_value["other_remappers"] = ["other"]
        with self.assertRaises(RuntimeError):
            control.control("resume", "Test")
        with self.assertRaises(RuntimeError):
            control.control("pause", "Test")
        self.status.return_value["mode"] = "emergency"
        with self.assertRaises(RuntimeError):
            control.control("resume", "Test")
        self.assertEqual(self.cli.call_count, 2)


class InstallTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name) / "isolated home"
        self.home.mkdir()
        for name in ("pids", "close_menu", "show_menu"):
            mock = patch.object(setup, name)
            setattr(self, name, mock.start())
            self.addCleanup(mock.stop)
        self.pids.return_value = set()
        # Two disposable app fixtures; neither is run.
        self.apps = []
        for n in ("first", "second"):
            app = self.home / n / setup.SERVICE
            binary = app / "Contents/MacOS/keyrx"
            binary.parent.mkdir(parents=True)
            (app / "Contents/Info.plist").write_bytes(plistlib.dumps(dict(
                CFBundleIdentifier=setup.SERVICE_ID, CFBundleExecutable="keyrx",
                CFBundlePackageType="APPL", CFBundleVersion=n)))
            source = self.home / "fixture.c"
            source.write_text("int main(void) {return 0;}")
            setup.checked("/usr/bin/clang", source, "-o", binary)
            setup.checked("/usr/bin/codesign", "--force", "--sign", "-", "--identifier",
                          setup.SERVICE_ID, app)
            self.apps.append(app)
        self.helper = self.home / "keyrx-view"
        setup.checked("/usr/bin/clang", source, "-o", self.helper)
        setup.checked("/usr/bin/codesign", "--force", "--sign", "-", "--identifier",
                      "local.keyrx.fixture", self.helper)
        source = patch.object(setup, "BUILT", self.helper)
        source.start()
        self.addCleanup(source.stop)
        self.tools = self.home / "Applications/KeyRx JIS"
        self.service = self.home / "Applications" / setup.SERVICE
        self.profile = self.home / ".config/keyrx-next/profiles" / setup.PROFILE

    def install(self, source=None, replace=False):
        with tempfile.TemporaryDirectory(dir=self.home) as stage:
            return setup.install(self.home, Path(stage), "Test", source, replace)

    def test_viewer_is_bundled_verified_updated_and_reusable(self):
        self.install(self.apps[0])
        bundled = self.tools / setup.MENU / setup.VIEWER
        original = self.helper.read_bytes()
        self.assertEqual(bundled.read_bytes(), original)
        self.helper.write_bytes(b"bad build")
        with self.assertRaises(setup.subprocess.CalledProcessError):
            self.install()
        self.assertEqual(bundled.read_bytes(), original)
        self.helper.write_bytes(original)
        setup.checked("/usr/bin/codesign", "--force", "--sign", "-", "--identifier",
                      "local.keyrx.fixture.v2", self.helper)
        self.install()
        self.assertEqual(bundled.read_bytes(), self.helper.read_bytes())
        self.helper.unlink()
        self.assertIsNone(self.install())

    def test_first_install_never_selects_a_changed_or_kept_profile(self):
        self.profile.parent.mkdir(parents=True)
        self.profile.write_bytes(b"changed")
        with self.assertRaises(RuntimeError):
            setup.first_profile(self.home, b"example")
        state = self.home / ".local/state/keyrx-next"
        state.mkdir(parents=True)
        (state / "kept.json").write_bytes(b"saved")
        with self.assertRaises(RuntimeError):
            setup.first_profile(self.home, b"changed")

    def test_setup_update_rerun_and_rollback(self):
        first, second = self.apps
        self.install(first)
        signed = setup.signature(self.service, setup.SERVICE_ID)
        self.assertEqual(self.profile.read_bytes(),
                         (setup.HERE.parents[3] / "examples" / setup.PROFILE).read_bytes())
        self.profile.write_text("existing settings")
        login = self.home / "Library/LaunchAgents" / (setup.MENU_ID + ".plist")
        plist = plistlib.loads(login.read_bytes())
        self.assertEqual(plist["ProgramArguments"], ["/usr/bin/open", "-g", str(self.tools / setup.MENU), "--args", "--login"])
        self.assertTrue(plist["RunAtLoad"])
        self.assertNotIn("KeepAlive", plist)
        with patch.object(setup, "build_menu", side_effect=AssertionError("rebuilt")):
            self.assertIsNone(self.install(first))
            self.assertIsNone(self.install())
        self.assertEqual(setup.signature(self.service, setup.SERVICE_ID), signed)
        with self.assertRaises(ValueError):
            self.install(second)
        self.pids.return_value = {12}
        with self.assertRaises(ValueError):
            self.install(second, True)
        self.pids.return_value = set()
        self.show_menu.side_effect = RuntimeError("simulated failure")
        with self.assertRaises(RuntimeError):
            self.install(second, True)
        self.assertEqual(setup.signature(self.service, setup.SERVICE_ID), signed)
        self.show_menu.side_effect = None
        backup = self.install(second, True)
        self.assertTrue(zipfile.is_zipfile(backup / "0.zip"))
        self.assertEqual(setup.signature(self.service, setup.SERVICE_ID),
                         setup.signature(second, setup.SERVICE_ID))
        self.assertEqual(self.profile.read_text(), "existing settings")
        (self.tools / ".menu-build").write_text("previous build")
        (self.tools / "Start.command").write_text("old launcher")
        self.pids.return_value = {9}
        backup = self.install()
        self.close_menu.assert_called_once_with(self.tools / setup.MENU)
        manifest = json.loads((backup / "manifest.json").read_text())
        i = next(i for i, x in enumerate(manifest) if x["path"].endswith("Start.command"))
        with zipfile.ZipFile(backup / f"{i}.zip") as z:
            self.assertEqual(z.read("Start.command"), b"old launcher")
        self.assertIsNone(self.install())
        self.assertEqual(self.profile.read_text(), "existing settings")
