"""Wrap the PR's unmodified GPUI release benchmark on the hosted macOS desktop."""
import json
import os
import plistlib
import shutil
import subprocess
import time
from pathlib import Path

out = Path(os.environ["RUNNER_TEMP"]) / "graph-evidence"
out.mkdir(exist_ok=True)
binary = Path("target/release/examples/session_graph_profile").resolve()
bundle = Path(os.environ["RUNNER_TEMP"]) / "KanVibe Graph QA.app" / "Contents"
(bundle / "MacOS").mkdir(parents=True, exist_ok=True)
gui = bundle / "MacOS" / "session_graph_profile"
shutil.copy2(binary, gui)
with (bundle / "Info.plist").open("wb") as f:
    plistlib.dump({
        "CFBundleExecutable": gui.name,
        "CFBundleIdentifier": "dev.kanvibe.qa.graph",
        "CFBundleName": "KanVibe Graph QA",
        "CFBundleVersion": "1",
        "CFBundlePackageType": "APPL",
        "LSUIElement": False,
        "NSHighResolutionCapable": True,
    }, f)
product = "a5684b6f2d88dae6cf653b6bfc6532766eb543f2"
(out / "product.sha").write_text(product + "\n")
display = subprocess.check_output(["system_profiler", "SPDisplaysDataType"], text=True)
display = [x.strip() for x in display.splitlines() if any(k in x for k in ("Chipset Model", "Metal Support", "Resolution", "Refresh Rate", "UI Looks like", "Main Display"))]
system = subprocess.check_output(["sw_vers"], text=True)
chip = subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip()
(out / "environment.txt").write_text(system + "\n" + chip + "\n" + "\n".join(display) + "\n")

def foreground_pid():
    return int(subprocess.check_output(["osascript","-e",
        'tell application "System Events" to get unix id of first application process whose frontmost is true'
    ], text=True, timeout=5).strip())

for driver, retention in [("keyboard", 300), ("output", 0)]:
    samples = []
    env = dict(os.environ, GRAPH_DRIVER=driver, GRAPH_ACTIVE_SECONDS="60", GRAPH_RETENTION_SECONDS=str(retention))
    log_path = out / (driver + ".log")
    with log_path.open("w") as log:
        proc = subprocess.Popen([str(gui)], env=env, stdout=log, stderr=log)
        wake = subprocess.Popen(["caffeinate", "-di", "-w", str(proc.pid)])
        start = time.monotonic()
        shot = False
        state = {"pid":proc.pid}
        try:
            for _ in range(20):
                activate = subprocess.run(["osascript", "-e", 'tell application "System Events" to set frontmost of (first application process whose unix id is '+str(proc.pid)+') to true'], capture_output=True, timeout=5)
                if activate.returncode == 0 and foreground_pid() == proc.pid:
                    break
                time.sleep(.1)
            state["initialForegroundPID"] = foreground_pid()
            assert state["initialForegroundPID"] == proc.pid, "Benchmark window did not become frontmost"
            while proc.poll() is None:
                elapsed = time.monotonic() - start
                if elapsed > retention + 120:
                    raise RuntimeError(driver + " benchmark timed out")
                rss = subprocess.run(["ps", "-o", "rss=", "-p", str(proc.pid)], text=True, capture_output=True)
                if rss.stdout.strip().isdigit():
                    samples.append({"elapsedSeconds":round(elapsed, 3), "rssBytes":int(rss.stdout) * 1024})
                if not shot and elapsed >= 25:
                    state["captureForegroundPID"] = foreground_pid()
                    assert state["captureForegroundPID"] == proc.pid, "Benchmark app lost foreground"
                    subprocess.run(["screencapture","-x",str(out / (driver + ".png"))], check=True)
                    shot = True
                time.sleep(1)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            if wake.poll() is None:
                wake.terminate()
                wake.wait()
            (out / (driver + "-foreground.json")).write_text(json.dumps(state))
            (out / (driver + "-rss.json")).write_text(json.dumps(samples))
    assert proc.returncode == 0, log_path.read_text()[-1800:]
    phases = [json.loads(line.split("KANVIBE_GRAPH ",1)[1]) for line in log_path.read_text().splitlines() if line.startswith("KANVIBE_GRAPH ")]
    (out / (driver + ".json")).write_text(json.dumps(phases, indent=2))
    assert [p["phase"] for p in phases] == ["start","active","retention"], phases
    assert phases[0]["indexedNodes"] == 1000
    if driver == "keyboard":
        assert phases[1]["inputSamples"] > 0
