#!/usr/bin/env python3
"""Exercise a lifecycle transition and wait for the Kyna program to return."""
import subprocess
import time


def adb(*arguments):
    return subprocess.check_output(["adb", *arguments], text=True)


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


def main():
    pid = None
    transitioned = False
    deadline = time.monotonic() + 65
    while time.monotonic() < deadline:
        pid, application, markers = application_log(adb("logcat", "-d", "-v", "threadtime"), pid)
        if any(marker in application for marker in ("KANDROID100", "Fatal signal", "FATAL EXCEPTION")):
            raise SystemExit("Android application failed:\n" + application[-8000:])
        if "KYNA_ANDROID_SMOKE_OK" in markers:
            if not transitioned:
                raise SystemExit("Android application exited before the lifecycle transition")
            print("Android application callback/shutdown smoke passed")
            return
        if not transitioned and "KYNA_ANDROID_ACTIVE" in markers:
            adb("shell", "input", "keyevent", "KEYCODE_HOME")
            time.sleep(1)
            adb("shell", "monkey", "-p", "org.kyna.application", "1")
            transitioned = True
        time.sleep(1)
    # A started process may never receive window focus. Preserve the actual
    # foreground activity on timeout without changing the success criteria.
    focus = adb("shell", "dumpsys", "window", "windows")
    for line in focus.splitlines():
        if "mCurrentFocus" in line or "mFocusedApp" in line:
            print(line, flush=True)
    raise SystemExit("Android application did not complete:\n" + application[-12000:])


if __name__ == "__main__":
    main()
