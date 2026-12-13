"""Exercise the hosted lifecycle verifier with representative logcat snapshots."""
import unittest
from unittest.mock import patch

import verify_android_smoke as smoke


def row(message, pid=42, tag="Kyna"):
    return f"12-01 20:00:00.100 {pid:5} 123 I {tag:<8}: {message}\n"


START = row("KYNA_ANDROID_STARTED")
ACTIVE = row("KYNA_ANDROID_ACTIVE")
INACTIVE = row("KYNA_ANDROID_INACTIVE")
DONE = row("KYNA_ANDROID_SMOKE_OK")


class AndroidSmokeTests(unittest.TestCase):
    def test_returns_after_home_relaunch_and_completion_from_original_process(self):
        snapshots = iter([START + ACTIVE, START + ACTIVE + INACTIVE + ACTIVE + DONE])
        actions = []

        def adb(*args):
            if args[0] == "logcat":
                return next(snapshots)
            actions.append(args)

        with patch.object(smoke, "adb", adb), patch.object(smoke.time, "sleep"):
            smoke.main()
        self.assertEqual(actions, [
            ("shell", "input", "keyevent", "KEYCODE_HOME"),
            ("shell", "monkey", "-p", "org.kyna.application", "1"),
        ])

    def test_apk_activity_is_used_for_both_launches(self):
        metadata = ("package: name='org.kyna.application' versionCode='1'\n"
                    "launchable-activity: name='android.app.NativeActivity' label='Demo'")
        component = smoke.component_from_badging(metadata)
        self.assertEqual(component, "org.kyna.application/android.app.NativeActivity")
        statuses = ["Status: ok", START + ACTIVE, "",
                    "Warning: Activity not started, its current task has been brought to the front",
                    START + ACTIVE + INACTIVE + ACTIVE + DONE]
        with patch.object(smoke, "adb", side_effect=statuses) as adb, patch.object(smoke.time, "sleep"):
            smoke.main(component)
        launches = [c.args for c in adb.call_args_list if "start" in c.args]
        self.assertEqual(len(launches), 2)
        self.assertIn("-W", launches[0])
        self.assertNotIn("-W", launches[1])
        for args in launches:
            self.assertEqual(args[-2:], ("-n", component))

    def test_resume_requires_new_ordered_markers_before_shutdown(self):
        initial = START + ACTIVE + INACTIVE + ACTIVE
        for suffix in [DONE, ACTIVE + INACTIVE + DONE, INACTIVE + DONE + ACTIVE,
                       INACTIVE + row("KYNA_ANDROID_ACTIVE", pid=99) + DONE]:
            with self.subTest(suffix=suffix), patch.object(smoke.time, "sleep"), patch.object(
                    smoke, "adb", side_effect=[initial, "", "", initial + suffix]):
                with self.assertRaisesRegex(SystemExit, "missing"):
                    smoke.main()

    def test_cold_start_timeout_and_resume_errors_still_fail(self):
        for resume, result in [(False, "Status: timeout"), (True, "Error: Activity not started")]:
            with patch.object(smoke, "adb", return_value=result):
                with self.assertRaisesRegex(SystemExit, "Could not launch"):
                    smoke.launch("org.kyna.application/android.app.NativeActivity", resume=resume)

    def test_missing_activity_and_resolution_errors_fail_immediately(self):
        with self.assertRaisesRegex(SystemExit, "launchable"):
            smoke.component_from_badging("package: name='org.kyna.application'")
        with patch.object(smoke, "adb", return_value="Error: Activity not started") as adb:
            with self.assertRaisesRegex(SystemExit, "Could not launch"):
                smoke.main("org.kyna.application/android.app.NativeActivity")
            adb.assert_called_once()

    def test_start_without_focus_is_a_failure(self):
        with patch.object(smoke.time, "monotonic", side_effect=[0, 1, 66]), \
                patch.object(smoke.time, "sleep"), \
                patch.object(smoke, "adb", side_effect=[START, "mCurrentFocus=Launcher"]) as adb, \
                patch("builtins.print") as output:
            with self.assertRaisesRegex(SystemExit, "did not complete"):
                smoke.main()
            adb.assert_called_with("shell", "dumpsys", "window", "windows")
            output.assert_called_once_with("mCurrentFocus=Launcher", flush=True)

    def test_foreign_processes_and_lookalike_messages_are_ignored(self):
        log = START + row("FATAL EXCEPTION", pid=99) + row("KYNA_ANDROID_SMOKE_OK", tag="Other")
        pid, output, markers = smoke.application_log(log, None)
        self.assertEqual(pid, "42")
        self.assertNotIn("FATAL EXCEPTION", output)
        self.assertEqual(markers, ["KYNA_ANDROID_STARTED"])

    def test_process_restart_fails_even_if_new_process_completes(self):
        with self.assertRaisesRegex(SystemExit, "restarted"):
            smoke.application_log(row("KYNA_ANDROID_STARTED", pid=99) + row("KYNA_ANDROID_SMOKE_OK", pid=99), "42")

    def test_crash_and_premature_completion_fail(self):
        for log, reason in [(START + ACTIVE + DONE, "before"), (START + row("Fatal signal 6"), "failed")]:
            with self.subTest(reason=reason), patch.object(smoke, "adb", return_value=log):
                with self.assertRaisesRegex(SystemExit, reason):
                    smoke.main()


if __name__ == "__main__":
    unittest.main()
