"""Run a profile APK built from benchmark/session_graph.dart on a named Android device."""

import argparse
import json
import pathlib
import subprocess
import threading
import time


PACKAGE = "com.kanvibe.kanvibe_mobile"
MARKER = "KANVIBE_GRAPH "
KEYS = [122, 22, 22, 20, 20, 123, 19]  # Home, right ×2, down ×2, End, up.


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--apk", required=True, type=pathlib.Path)
    parser.add_argument("--output", required=True, type=pathlib.Path)
    parser.add_argument("--active-seconds", type=int, default=60)
    parser.add_argument("--retention-seconds", type=int, default=300)
    parser.add_argument("--driver", choices=["android", "output"], default="android")
    args = parser.parse_args()
    if args.active_seconds < 1 or args.retention_seconds < 0:
        parser.error("Use a positive active duration and a nonnegative retention duration.")

    def adb(*command, data=None):
        return subprocess.run(
            ["adb", "-s", args.serial, *command],
            input=data, stdout=subprocess.PIPE, check=True, timeout=60,
        ).stdout

    def device_value(*command):
        return adb("shell", *command).decode(errors="replace").strip()

    args.output.parent.mkdir(parents=True, exist_ok=True)
    options = {"activeSeconds": args.active_seconds,
               "retentionSeconds": args.retention_seconds, "driver": args.driver}
    device = {"serial": args.serial,
              "model": device_value("getprop", "ro.product.model"),
              "api": device_value("getprop", "ro.build.version.sdk"),
              "abi": device_value("getprop", "ro.product.cpu.abi"),
              "size": device_value("wm", "size"),
              "density": device_value("wm", "density")}
    adb("install", "-r", "-t", str(args.apk))
    adb("shell", "am", "force-stop", PACKAGE)
    # The profile APK reads the file from its own code-cache directory on launch.
    adb("shell", "run-as", PACKAGE, "sh", "-c",
        "'cat > code_cache/session-graph-profile.json'", data=json.dumps(options).encode())
    # Only this launch is relevant. Filter by its PID instead of clearing device-wide logs.
    adb("shell", "monkey", "-p", PACKAGE, "1")
    pid = device_value("pidof", "-s", PACKAGE)
    if not pid:
        raise RuntimeError("The profile APK did not launch.")

    stop = threading.Event()
    input_errors = []
    keys_sent = []

    def keyboard():
        try:
            end = time.monotonic() + args.active_seconds + args.retention_seconds
            while not stop.is_set() and time.monotonic() < end:
                started = time.monotonic()
                key = KEYS[len(keys_sent) % len(KEYS)]
                adb("shell", "input", "keyevent", str(key))
                keys_sent.append(key)
                stop.wait(max(0, 0.2 - (time.monotonic() - started)))
        except (OSError, subprocess.SubprocessError) as error:
            input_errors.append(str(error))

    worker = None
    started = False
    expected_rss = None
    deadline = time.monotonic() + args.active_seconds + args.retention_seconds + 60
    try:
        while time.monotonic() < deadline:
            log = adb("logcat", "-d", "--pid", pid, "-s", "flutter:I").decode(errors="replace")
            rows = [json.loads(line.split(MARKER, 1)[1]) for line in log.splitlines()
                    if MARKER in line]
            for row in rows:
                if row["phase"] == "start" and not started:
                    if any(row.get(key) != value for key, value in options.items()):
                        raise RuntimeError(f"Profile configuration did not apply: {row}")
                    started = True
                    if args.driver == "android":
                        worker = threading.Thread(target=keyboard, daemon=True)
                        worker.start()
                if row["phase"] == "retention":
                    expected_rss = row["samples"]
                    stop.set()
            received_rss = sum(len(row["bytes"]) for row in rows if row["phase"] == "rss-samples")
            if expected_rss is not None and expected_rss == received_rss:
                if input_errors:
                    raise RuntimeError(input_errors[0])
                args.output.write_text(json.dumps({"device": device, "options": options,
                                                   "keysSent": len(keys_sent), "phases": rows},
                                                  indent=2) + "\n")
                return
            time.sleep(0.5)
        raise TimeoutError("The profile did not report all phases and RSS samples.")
    finally:
        stop.set()
        if worker is not None:
            worker.join(timeout=61)


if __name__ == "__main__":
    main()
