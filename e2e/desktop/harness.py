"""Rust 데스크톱 e2e 시나리오가 함께 쓰는 준비 코드.

앱은 `parity/tools/perf/pane_chat_latency.Session`이 만드는 격리 fixture(HOME·XDG·tmux 소켓·Xvfb)에서 QA 제어 소켓을 켜고 뜬다.
시나리오는 이 모듈로 세션 종류별 태스크를 열고, 가짜 Claude를 띄우고, 확인 결과와 화면을 `--out` 폴더에 남긴다.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import sys
import tempfile
import time
import traceback
import uuid
from pathlib import Path
from typing import Callable

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "parity/tools/perf"))
from pane_chat_latency import (  # noqa: E402
    TASK_TARGETS, WINDOW_SIZE, Session, TaskTarget, dismiss_zellij_welcome, quiet_zellij_first_run, task_worktree,
)
import capture  # noqa: E402

DEFAULT_APP = REPO_ROOT / "target/release/kanvibe"
FAKE_READY = "Ready for a prompt"

# fixture의 `push-settings` 태스크는 KanVibe 자체 터미널(terminal 세션)을 쓴다
SESSION_TARGETS: dict[str, TaskTarget] = {
    **TASK_TARGETS,
    "terminal": TaskTarget("/ko/task/22222222-2222-4222-8222-000000000012",
                           "mobile-app__worktrees/feat-push-settings", "feat-push-settings $"),
}


class Scenario:
    """확인 하나하나를 기록하고, 끝에 `result.json`과 종료 코드로 알린다"""

    def __init__(self, name: str, out: Path):
        self.name = name
        self.out = out
        self.checks: list[dict] = []
        out.mkdir(parents=True, exist_ok=True)

    def check(self, label: str, passed: bool, detail: str = "") -> None:
        self.checks.append({"check": label, "passed": passed, "detail": detail})
        print(("PASS " if passed else "FAIL ") + label + (f" ({detail})" if detail else ""), flush=True)

    def shot(self, session: Session, name: str) -> None:
        time.sleep(1.2)
        display = int(session.environment["DISPLAY"].lstrip(":"))
        capture.grab_window(display, *WINDOW_SIZE, self.out / f"{name}.png")

    @property
    def passed(self) -> bool:
        return bool(self.checks) and all(check["passed"] for check in self.checks)

    def finish(self) -> int:
        result = {"scenario": self.name, "passed": self.passed, "checks": self.checks}
        (self.out / "result.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        return 0 if self.passed else 1


def scenario_arguments(description: str) -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--app", type=Path, default=DEFAULT_APP, help="Rust 데스크톱 실행 파일(기본 target/release/kanvibe)")
    parser.add_argument("--out", type=Path, required=True, help="결과와 화면을 남길 새 폴더")
    return parser


def run_scenario(scenario: Scenario, app: Path, session_type: str, steps: Callable[[Session], None]) -> int:
    """세션 종류의 태스크를 열고 단계를 돌린다. 예외가 나면 그 시점 화면을 남기고 실패로 기록한다. 앱과 fixture는 늘 정리한다.

    fixture는 짧은 임시 폴더에 둔다. Herdr·zellij·tmux 소켓은 그 아래에 생기는데, Unix 소켓 경로는 108바이트를 넘지 못해
    `--out`처럼 긴 폴더에 두면 멀티플렉서가 뜨지 않는다. 앱 로그는 끝날 때 `--out`으로 옮긴다"""
    work = Path(tempfile.mkdtemp(prefix="kve2e-", dir="/tmp"))
    session = None
    try:
        session = open_task_session(app, work, session_type)
        steps(session)
    except Exception as error:  # noqa: BLE001 - 어느 단계에서 멈췄는지 결과에 남긴다
        traceback.print_exc()
        scenario.check("scenario finished without an error", False, str(error))
        if session is not None:
            try:
                scenario.shot(session, "99-failure")
            except Exception:  # noqa: BLE001
                pass
    finally:
        if session is not None:
            session.close()
        shutil.copytree(work / "logs", scenario.out / "logs", dirs_exist_ok=True)
        shutil.rmtree(work, ignore_errors=True)
    return scenario.finish()


def open_task_session(app: Path, work: Path, session_type: str) -> Session:
    target = SESSION_TARGETS[session_type]
    prepare_home = quiet_zellij_first_run if session_type == "zellij" else None
    session = Session(app, work, {}, target=target, prepare_home=prepare_home)
    if session_type == "zellij":
        dismiss_zellij_welcome(session)
    return session


def start_fake_claude(session: Session, extra_arguments: str = "") -> Path:
    """pane 셸을 가짜 Claude로 바꾸고, 그래프가 실행 중으로 보도록 그 대화 기록을 고정 시각 직전에 고친 것으로 둔다.
    `extra_arguments`는 가짜 Claude에 그대로 넘긴다(예: 입력란을 그리는 `--composer`)"""
    session_id = str(uuid.uuid4())
    cwd = task_worktree(session)
    transcript = session.home / ".claude" / "projects" / cwd.replace("/", "-").replace("_", "-") / f"{session_id}.jsonl"
    transcript.parent.mkdir(parents=True, exist_ok=True)
    lines = [
        {"type": "user", "message": {"role": "user", "content": "보드 필터를 URL에 남겨 줘"}},
        {"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "text", "text": "필터 상태를 쿼리 문자열로 옮겼습니다."}]}},
    ]
    with transcript.open("w", encoding="utf-8") as output:
        for index, body in enumerate(lines):
            output.write(json.dumps({"sessionId": session_id, "cwd": cwd, "uuid": str(uuid.uuid4()),
                                     "timestamp": f"2026-01-15T02:00:{index:02d}.000Z", **body},
                                    ensure_ascii=False) + "\n")
    session.send({"cmd": "wait_for", "target": {"text": session.target.shell_prompt, "exact": False},
                  "timeout_ms": 30000})
    session.send({"cmd": "click", "target": {"selector": ".xterm-screen"}})
    # 실제 Claude처럼 명령 이름이 claude로 보이도록 argv[0]을 바꾼다. tmux는 pane 명령 이름으로 에이전트를 찾는다
    session.send({"cmd": "type", "text": f"exec -a claude /usr/bin/python3 {session.agent / 'claude'} "
                                         f"--events {session.events_path} --resume {session_id} {extra_arguments}"})
    session.send({"cmd": "key", "keys": "Enter"})
    session.send({"cmd": "wait_for", "target": {"text": FAKE_READY, "exact": False}, "timeout_ms": 30000})
    recent = capture.FIXED_NOW_EPOCH_MS / 1000 - 5
    os.utime(transcript, (recent, recent))
    return transcript


def open_session_graph(session: Session, scope: str) -> None:
    """`board`는 위쪽 막대의 보드 전체 그래프, `task`는 작업 상세 도크의 그 작업 그래프다.
    두 버튼은 이름이 같아(에이전트 세션) 위치로 가른다. 위쪽 막대가 도크보다 위에 있다"""
    buttons = []
    for nth in range(2):
        target = {"role": "button", "name": "에이전트 세션", "nth": nth}
        try:
            buttons.append((session.send({"cmd": "bounds", "target": target})["bounds"]["y"], target))
        except RuntimeError:
            break
    buttons.sort(key=lambda button: button[0])
    if scope == "task" and len(buttons) < 2:
        raise RuntimeError("the task detail dock has no agent sessions button")
    session.send({"cmd": "click", "target": buttons[0 if scope == "board" else 1][1]})


def is_visible(session: Session, text: str, timeout_ms: int) -> bool:
    try:
        session.send({"cmd": "wait_for", "target": {"text": text, "exact": False}, "timeout_ms": timeout_ms})
        return True
    except RuntimeError:
        return False


def wait_for_bounds(session: Session, target: dict, timeout_s: float) -> dict | None:
    """그래프는 5초마다 다시 읽으므로 카드가 그려질 때까지 몇 번 묻는다"""
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        try:
            return session.send({"cmd": "bounds", "target": target})["bounds"]
        except RuntimeError:
            time.sleep(1.0)
    return None


def drag(session: Session, start: tuple[float, float], end: tuple[float, float], steps: int = 8) -> None:
    session.send({"cmd": "mouse_move", "x": start[0], "y": start[1]})
    session.send({"cmd": "mouse_down"})
    for step in range(1, steps + 1):
        session.send({"cmd": "mouse_move", "x": start[0] + (end[0] - start[0]) * step / steps,
                      "y": start[1] + (end[1] - start[1]) * step / steps})
        time.sleep(0.05)
    session.send({"cmd": "mouse_up"})
    session.send({"cmd": "park_pointer"})


def open_new_chat_tab(session: Session) -> None:
    """명령 팔레트의 `new chat`으로 이 작업의 탭 줄 끝에 채팅 탭을 하나 만든다"""
    session.send({"cmd": "key", "keys": "Mod+Shift+P"})
    session.send({"cmd": "type", "text": "new chat"})
    session.send({"cmd": "key", "keys": "Enter"})


def count_targets(session: Session, target: dict) -> int:
    """마지막 프레임에 그려진, `target`과 맞는 대상의 수"""
    count = 0
    while True:
        try:
            session.send({"cmd": "wait_for", "target": {**target, "nth": count}, "timeout_ms": 300})
        except RuntimeError:
            return count
        count += 1
