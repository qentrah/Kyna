"""Timeout diagnostics must preserve the original Android lifecycle failure."""
import subprocess
import unittest
from unittest.mock import patch

import verify_android_smoke as smoke

START = "12-01 20:00:00.100 42 123 I Kyna : KYNA_ANDROID_STARTED\n"
ACTIVE = "12-01 20:00:00.101 42 123 I Kyna : KYNA_ANDROID_ACTIVE\n"


class AndroidTimeoutTests(unittest.TestCase):
    def test_adb_has_a_finite_timeout_and_names_the_stalled_operation(self):
        def stall(command, *, text, timeout):
            self.assertGreater(timeout, 0)
            self.assertLessEqual(timeout, 65)
            raise subprocess.TimeoutExpired(command, timeout)

        with patch.object(smoke.subprocess, "check_output", side_effect=stall):
            with self.assertRaisesRegex(SystemExit, "logcat.*timed out"):
                smoke.adb("logcat", "-d")

    def test_empty_window_subset_falls_back_to_full_dump_and_filters_output(self):
        with patch.object(smoke.time, "monotonic", side_effect=[0, 1, 66]), \
                patch.object(smoke.time, "sleep"), \
                patch.object(smoke, "adb", side_effect=[
                    START + ACTIVE, "", "", "Window list", "other data\nmFocusedApp=Launcher"
                ]) as adb, patch("builtins.print") as output:
            with self.assertRaisesRegex(SystemExit, "inactive"):
                smoke.main()
            adb.assert_called_with("shell", "dumpsys", "window")
            output.assert_called_once_with("mFocusedApp=Launcher", flush=True)

    def test_timeout_identifies_the_missing_lifecycle_step(self):
        inactive = ACTIVE.replace("ANDROID_ACTIVE", "ANDROID_INACTIVE")
        initial = START + ACTIVE
        for suffix, waiting in [(ACTIVE + inactive, "active after resume"),
                                (inactive + ACTIVE, "shutdown")]:
            with self.subTest(waiting=waiting), \
                    patch.object(smoke.time, "monotonic", side_effect=[0, 1, 2, 66]), \
                    patch.object(smoke.time, "sleep"), patch("builtins.print"), \
                    patch.object(smoke, "adb", side_effect=[
                        initial, "", "", initial + suffix, "mCurrentFocus=Launcher"
                    ]):
                with self.assertRaisesRegex(SystemExit, f"waiting for {waiting}"):
                    smoke.main()

    def test_unavailable_focus_does_not_hide_the_application_log(self):
        for error in (subprocess.CalledProcessError(1, ["adb"]), SystemExit("adb timed out")):
            with self.subTest(error=error), \
                    patch.object(smoke.time, "monotonic", side_effect=[0, 1, 66]), \
                    patch.object(smoke.time, "sleep"), \
                    patch.object(smoke, "adb", side_effect=[START, error]), patch("builtins.print"):
                with self.assertRaisesRegex(SystemExit, "KYNA_ANDROID_STARTED"):
                    smoke.main()


if __name__ == "__main__":
    unittest.main()
