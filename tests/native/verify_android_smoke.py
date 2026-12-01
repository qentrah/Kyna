#!/usr/bin/env python3
"""Exercise a lifecycle transition and wait for the Kyna program to return."""
import subprocess
import time


def adb(*arguments):
    return subprocess.check_output(["adb", *arguments], text=True)


def application_log():
    log = adb("logcat", "-d", "-v", "threadtime").splitlines()
    # Keep the startup PID after the application has exited. The runner clears
    # logcat before launch, so markers from an earlier invocation are absent.
    rows = [line.split(None, 6) for line in log]
    pids = {
        row[2] for row in rows
        if len(row) == 7 and row[2].isdigit()
        and row[5].rstrip(":") == "Kyna" and row[6].strip(": ") == "KYNA_ANDROID_STARTED"
    }
    return "\n".join(line for line, row in zip(log, rows) if len(row) > 2 and row[2] in pids)


def main():
    transitioned = False
    deadline = time.monotonic() + 65
    while time.monotonic() < deadline:
        application = application_log()
        if any(marker in application for marker in ("KANDROID100", "Fatal signal", "FATAL EXCEPTION")):
            raise SystemExit("Android application failed:\n" + application[-8000:])
        if not transitioned and "KYNA_ANDROID_ACTIVE" in application:
            adb("shell", "input", "keyevent", "KEYCODE_HOME")
            time.sleep(1)
            adb("shell", "monkey", "-p", "org.kyna.application", "1")
            transitioned = True
        if transitioned and "KYNA_ANDROID_SMOKE_OK" in application:
            print("Android application callback/shutdown smoke passed")
            return
        time.sleep(1)
    raise SystemExit("Android application did not complete:\n" + application[-12000:])


if __name__ == "__main__":
    main()
