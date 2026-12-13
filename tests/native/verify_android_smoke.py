#!/usr/bin/env python3
"""Exercise a lifecycle transition and wait for the Kyna program to return."""
import argparse
import re
import subprocess
import time


def adb(*arguments):
    try:
        return subprocess.check_output(["adb", *arguments], text=True, timeout=30)
    except subprocess.TimeoutExpired as error:
        raise SystemExit(f"adb {' '.join(arguments)} timed out after {error.timeout}s") from None


def report_focus():
    # Some emulator versions omit focus information from the windows subset.
    for args in (("windows",), ()):
        try:
            dump = adb("shell", "dumpsys", "window", *args)
        except (subprocess.CalledProcessError, SystemExit, OSError) as error:
            print(f"Android focus unavailable: {error}", flush=True)
            return
        lines = [line for line in dump.splitlines()
                 if "mCurrentFocus" in line or "mFocusedApp" in line]
        if lines:
            for line in lines:
                print(line, flush=True)
            return
    print("Android focus unavailable in window dump", flush=True)


def component_from_badging(text):
    package = re.search(r"^package: name='([a-zA-Z0-9_.]+)'", text, re.MULTILINE)
    activity = re.search(r"^launchable-activity: name='([a-zA-Z0-9_.]+)'", text, re.MULTILINE)
    if not package or package[1] != "org.kyna.application" or not activity:
        raise SystemExit("Expected Kyna package and launchable activity in APK badging")
    return f"{package[1]}/{activity[1]}"


def launch(component, *, resume=False):
    # am can print an error but return exit code zero.
    # Bringing an existing task forward may never satisfy am's launch wait.
    # On resume the original process must prove the transition in logcat.
    wait = [] if resume else ["-W"]
    result = adb("shell", "am", "start", *wait, "-a", "android.intent.action.MAIN",
                 "-c", "android.intent.category.LAUNCHER", "-n", component)
    if "Error:" in result or (not resume and "Status: ok" not in result.splitlines()):
        raise SystemExit(f"Could not launch {component}: {result}")


def application_log(log, pid):
    lines = []
    markers = []
    for line in log.splitlines():
        row = line.split(None, 6)
        if len(row) != 7 or not row[2].isdigit():
            continue
        tag = row[5].rstrip(":")
        message = row[6].lstrip(": ").rstrip()
        if tag == "Kyna" and message == "KYNA_ANDROID_STARTED":
            if pid is not None and pid != row[2]:
                raise SystemExit(f"Android application restarted (PID {pid} became {row[2]})")
            pid = row[2]
        if row[2] == pid:
            lines.append(line)
            if tag == "Kyna":
                markers.append(message)
    return pid, "\n".join(lines), markers


def main(component=None):
    if component:
        launch(component)
    pid = None
    before_home = None
    application = ""
    markers = []
    deadline = time.monotonic() + 65
    while time.monotonic() < deadline:
        pid, application, markers = application_log(adb("logcat", "-d", "-v", "threadtime"), pid)
        if any(marker in application for marker in ("KANDROID100", "Fatal signal", "FATAL EXCEPTION")):
            raise SystemExit("Android application failed:\n" + application[-8000:])
        if "KYNA_ANDROID_SMOKE_OK" in markers:
            if before_home is None:
                raise SystemExit("Android application exited before the lifecycle transition")
            # Each logcat dump includes the earlier markers. Ignore any
            # initial focus changes that occurred before we sent Home.
            events = markers[before_home:markers.index("KYNA_ANDROID_SMOKE_OK")]
            try:
                inactive = events.index("KYNA_ANDROID_INACTIVE")
                events.index("KYNA_ANDROID_ACTIVE", inactive + 1)
            except ValueError:
                raise SystemExit(f"Android lifecycle missing inactive then active: {events}") from None
            print("Android application callback/shutdown smoke passed")
            return
        if before_home is None and "KYNA_ANDROID_ACTIVE" in markers:
            before_home = len(markers)
            adb("shell", "input", "keyevent", "KEYCODE_HOME")
            time.sleep(1)
            if component:
                launch(component, resume=True)
            else:
                adb("shell", "monkey", "-p", "org.kyna.application", "1")
        time.sleep(1)
    report_focus()
    waiting = "initial focus" if pid else "startup"
    if before_home is not None:
        events = markers[before_home:]
        waiting = "inactive"
        if "KYNA_ANDROID_INACTIVE" in events:
            resumed = "KYNA_ANDROID_ACTIVE" in events[events.index("KYNA_ANDROID_INACTIVE") + 1:]
            waiting = "shutdown" if resumed else "active after resume"
    raise SystemExit(f"Android application did not complete (waiting for {waiting}):\n"
                     + application[-12000:])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--badging", type=argparse.FileType("r", encoding="utf-8"),
                        help="start and resume the APK described by aapt dump badging")
    args = parser.parse_args()
    main(component_from_badging(args.badging.read()) if args.badging else None)
