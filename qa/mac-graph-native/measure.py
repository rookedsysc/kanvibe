"""Wrap the PR's unmodified GPUI release benchmark on the hosted macOS desktop."""
import json
import os
import subprocess
import time
from pathlib import Path

out = Path(os.environ["RUNNER_TEMP"]) / "graph-evidence"
out.mkdir(exist_ok=True)
binary = Path("target/release/examples/session_graph_profile").resolve()
product = "badc8c5c965c370cc1c54f9ecab1a482e76d0835"
(out / "product.sha").write_text(product + "\n")
display = subprocess.check_output(["system_profiler", "SPDisplaysDataType"], text=True)
display = [x.strip() for x in display.splitlines() if any(k in x for k in ("Chipset Model", "Metal Support", "Resolution", "Refresh Rate", "UI Looks like", "Main Display"))]
system = subprocess.check_output(["sw_vers"], text=True)
(out / "environment.txt").write_text(system + "\n" + "\n".join(display) + "\n")

for driver, retention in [("keyboard", 300), ("output", 0)]:
    samples = []
    env = dict(os.environ, GRAPH_DRIVER=driver, GRAPH_ACTIVE_SECONDS="60", GRAPH_RETENTION_SECONDS=str(retention))
    log_path = out / (driver + ".log")
    with log_path.open("w") as log:
        proc = subprocess.Popen([str(binary)], env=env, stdout=log, stderr=log)
        start = time.monotonic()
        shot = False
        try:
            while proc.poll() is None:
                elapsed = time.monotonic() - start
                if elapsed > retention + 120:
                    raise RuntimeError(driver + " benchmark timed out")
                rss = subprocess.run(["ps", "-o", "rss=", "-p", str(proc.pid)], text=True, capture_output=True)
                if rss.stdout.strip().isdigit():
                    samples.append({"elapsedSeconds":round(elapsed, 3), "rssBytes":int(rss.stdout) * 1024})
                if not shot and elapsed >= 25:
                    subprocess.run(["screencapture","-x",str(out / (driver + ".png"))], check=True)
                    shot = True
                time.sleep(1)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            (out / (driver + "-rss.json")).write_text(json.dumps(samples))
    assert proc.returncode == 0, log_path.read_text()[-1800:]
    phases = [json.loads(line.split("KANVIBE_GRAPH ",1)[1]) for line in log_path.read_text().splitlines() if line.startswith("KANVIBE_GRAPH ")]
    (out / (driver + ".json")).write_text(json.dumps(phases, indent=2))
    assert [p["phase"] for p in phases] == ["start","active","retention"], phases
    assert phases[0]["indexedNodes"] == 1000
    if driver == "keyboard":
        assert phases[1]["inputSamples"] > 0
