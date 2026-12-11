#!/usr/bin/env python3
"""e2e 시나리오를 모두 또는 골라 돌리고 결과를 한 표로 모은다.

데스크톱 시나리오(`tests/desktop/`)는 격리 fixture에서 Rust 앱을 띄워 QA 제어 소켓으로 조작한다.
모바일 흐름(`tests/mobile/flows/`)은 `tests/fixtures/`의 격리 데스크톱을 띄운 뒤 연결된 Android 기기·에뮬레이터에서 Maestro로 돈다.
돌릴 목록과 흐름마다 필요한 fixture는 `tests/suites.json`에 있다.

  python3 tests/run.py --list
  python3 tests/run.py desktop                     # 데스크톱 시나리오 전부
  python3 tests/run.py mobile                      # 자동으로 돌 수 있는 모바일 흐름 전부
  python3 tests/run.py 'session_graph/*' session-graph-open-pane
  python3 tests/run.py all --out qa-output/e2e/<이름>

이름은 shell glob으로 고른다. 결과는 `--out`(기본 `qa-output/e2e/<시각>`)의 `summary.json`과 시나리오별 폴더에 남는다.
"""
from __future__ import annotations

import argparse
import fnmatch
import json
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

E2E_ROOT = Path(__file__).resolve().parent
REPO_ROOT = E2E_ROOT.parent
SUITES = json.loads((E2E_ROOT / "suites.json").read_text(encoding="utf-8"))
APP_ID = "com.kanvibe.kanvibe_mobile"
FIXTURE_READY_TIMEOUT_S = 600
FIXTURE_STOP_TIMEOUT_S = 60


def select_suites(patterns: list[str]) -> list[tuple[str, dict]]:
    everything = [("desktop", suite) for suite in SUITES["desktop"]] + [("mobile", suite) for suite in SUITES["mobile"]]
    if not patterns or patterns == ["all"]:
        return everything
    selected = []
    for kind, suite in everything:
        # 이름의 `[tmux]` 같은 대괄호는 glob 문자 묶음으로 읽히므로 이름 그대로 준 것을 먼저 맞춘다
        if any(pattern in (kind, suite["name"]) or fnmatch.fnmatchcase(suite["name"], pattern) for pattern in patterns):
            selected.append((kind, suite))
    return selected


def run_desktop(suite: dict, app: Path, out: Path) -> tuple[str, str]:
    command = [sys.executable, str(E2E_ROOT / suite["script"]), "--app", str(app), "--out", str(out), *suite["args"]]
    with (out.parent / f"{out.name}.log").open("w", encoding="utf-8") as log:
        status = subprocess.run(command, cwd=REPO_ROOT, stdout=log, stderr=subprocess.STDOUT).returncode
    result_path = out / "result.json"
    if not result_path.exists():
        return "failed", f"no result.json (exit {status})"
    failed = [check["check"] for check in json.loads(result_path.read_text())["checks"] if not check["passed"]]
    return ("passed", "") if status == 0 and not failed else ("failed", "; ".join(failed) or f"exit {status}")


def wait_for_fixture(process: subprocess.Popen, fixture_json: Path) -> dict:
    deadline = time.monotonic() + FIXTURE_READY_TIMEOUT_S
    while time.monotonic() < deadline:
        if fixture_json.exists():
            return json.loads(fixture_json.read_text(encoding="utf-8"))
        if process.poll() is not None:
            raise RuntimeError(f"fixture exited with {process.returncode} before it was ready")
        time.sleep(1.0)
    raise RuntimeError("fixture was not ready in time")


def stop_fixture(process: subprocess.Popen) -> None:
    if process.poll() is not None:
        return
    process.send_signal(signal.SIGINT)
    try:
        process.wait(timeout=FIXTURE_STOP_TIMEOUT_S)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def run_mobile(suite: dict, app: Path, out: Path, maestro: str) -> tuple[str, str]:
    if "manual" in suite:
        return "manual", suite["manual"]
    out.mkdir(parents=True, exist_ok=True)
    run_dir = out / "fixture"
    script, *fixture_args = suite["fixture"]
    command = [sys.executable, str(E2E_ROOT / "fixtures" / script), "--run-dir", str(run_dir), "--app", str(app),
               *fixture_args]
    with (out / "fixture.log").open("w", encoding="utf-8") as fixture_log:
        process = subprocess.Popen(command, cwd=REPO_ROOT, stdout=fixture_log, stderr=subprocess.STDOUT)
        try:
            fixture = wait_for_fixture(process, run_dir / "fixture.json")
            flow = run_dir / suite["flow_in_run_dir"] if "flow_in_run_dir" in suite else E2E_ROOT / suite["flow"]
            environment = [f"APP_ID={APP_ID}", *(f"{key}={value}" for key, value in fixture.get("maestroEnv", {}).items())]
            maestro_command = [maestro, "test", *[part for item in environment for part in ("-e", item)],
                               "--test-output-dir", str(out / "maestro"), str(flow)]
            with (out / "maestro.log").open("w", encoding="utf-8") as maestro_log:
                status = subprocess.run(maestro_command, cwd=out, stdout=maestro_log,
                                        stderr=subprocess.STDOUT).returncode
        except RuntimeError as error:
            return "failed", str(error)
        finally:
            stop_fixture(process)
    return ("passed", "") if status == 0 else ("failed", f"maestro exit {status}, see {out / 'maestro.log'}")


def find_maestro() -> str | None:
    return shutil.which("maestro") or next(
        (str(path) for path in [Path.home() / ".maestro/bin/maestro"] if path.exists()), None)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("patterns", nargs="*", help="desktop, mobile, all, 또는 시나리오 이름 glob (기본 all)")
    parser.add_argument("--list", action="store_true", help="시나리오 이름만 출력한다")
    parser.add_argument("--app", type=Path, default=REPO_ROOT / "target/release/kanvibe")
    parser.add_argument("--out", type=Path, default=REPO_ROOT / "qa-output/e2e" / time.strftime("%Y%m%d-%H%M%S"))
    arguments = parser.parse_args()
    selected = select_suites(arguments.patterns)
    if arguments.list:
        for kind, suite in selected:
            print(f"{kind:8} {suite['name']}" + ("  (manual)" if "manual" in suite else ""))
        return 0
    if not selected:
        parser.error("no scenario matches")
    if not arguments.app.exists():
        parser.error(f"{arguments.app} not found. Build it with: cargo build --release -p kanvibe-app")
    maestro = find_maestro()
    arguments.out.mkdir(parents=True, exist_ok=False)
    results = []
    for kind, suite in selected:
        out = arguments.out / kind / suite["name"].replace("/", "__")
        out.parent.mkdir(parents=True, exist_ok=True)
        started = time.monotonic()
        print(f"▶ {kind} {suite['name']}", flush=True)
        if kind == "desktop":
            status, detail = run_desktop(suite, arguments.app, out)
        elif maestro is None and "manual" not in suite:
            status, detail = "skipped", "maestro CLI not found"
        else:
            status, detail = run_mobile(suite, arguments.app, out, maestro or "maestro")
        results.append({"kind": kind, "name": suite["name"], "status": status, "detail": detail,
                        "seconds": round(time.monotonic() - started, 1), "output": str(out)})
        print(f"  {status}{': ' + detail if detail else ''}", flush=True)
    (arguments.out / "summary.json").write_text(json.dumps(results, ensure_ascii=False, indent=2) + "\n",
                                                encoding="utf-8")
    print("\n" + "\n".join(f"{result['status']:8} {result['kind']:8} {result['name']}" for result in results))
    counts = {status: sum(result["status"] == status for result in results)
              for status in ("passed", "failed", "skipped", "manual")}
    print(" · ".join(f"{status} {count}" for status, count in counts.items()) + f"  →  {arguments.out}")
    return 1 if counts["failed"] else 0


if __name__ == "__main__":
    sys.exit(main())
