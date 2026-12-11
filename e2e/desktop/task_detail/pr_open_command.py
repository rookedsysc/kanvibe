#!/usr/bin/env python3
"""PR 링크가 있는 작업에서도 작업 상세 도크에는 풀 리퀘스트 탭이 없고, PR은 명령 팔레트의 `open pr`로만 여는지 본다.
도크 5번 자리(`Mod+Alt+5`)는 PR이 아니라 변경 사항을 연다.

사용: python3 e2e/desktop/task_detail/pr_open_command.py --out <새 폴더> [--app target/release/kanvibe]
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import Scenario, run_scenario, scenario_arguments  # noqa: E402

# fixture의 tmux 작업(`board-filters`)은 PR 링크(pull/42)를 가진다
CHANGES_DOCK_ITEM = {"role": "button", "name": "변경 사항"}
PULL_REQUEST_DOCK_ITEM = {"role": "button", "name": "풀 리퀘스트"}
OPEN_PR_PALETTE_ROW = {"role": "button", "name": "open pr", "exact": False}
PALETTE_INPUT = {"role": "textbox", "name": "명령을 입력하세요…"}
# 변경 사항 화면 머리글의 링크. 터미널 화면에는 없다
CHANGES_BACK_LINK = {"role": "link", "name": "작업으로 돌아가기"}


def has_target(session, target: dict, timeout_ms: int) -> bool:
    try:
        session.send({"cmd": "wait_for", "target": target, "timeout_ms": timeout_ms})
        return True
    except RuntimeError:
        return False


def main() -> int:
    arguments = scenario_arguments(__doc__).parse_args()
    scenario = Scenario("task_detail/pr_open_command", arguments.out)

    def steps(session) -> None:
        scenario.check("the task detail dock is drawn", has_target(session, CHANGES_DOCK_ITEM, 20000))
        scenario.shot(session, "01-dock")
        scenario.check("a task with a PR link has no pull request dock item",
                       not has_target(session, PULL_REQUEST_DOCK_ITEM, 1000))

        scenario.check("the terminal screen has no changes header yet", not has_target(session, CHANGES_BACK_LINK, 1000))
        session.send({"cmd": "key", "keys": "Mod+Alt+5"})
        opened_changes = has_target(session, CHANGES_BACK_LINK, 10000)
        scenario.shot(session, "02-dock-slot-five")
        scenario.check("dock slot five (Mod+Alt+5) opens the changes", opened_changes)

        session.send({"cmd": "key", "keys": "Mod+Shift+P"})
        session.send({"cmd": "wait_for", "target": PALETTE_INPUT, "timeout_ms": 10000})
        session.send({"cmd": "type", "text": "open pr"})
        scenario.check("the command palette still offers open pr", has_target(session, OPEN_PR_PALETTE_ROW, 5000))
        scenario.shot(session, "03-palette-open-pr")
        session.send({"cmd": "key", "keys": "Escape"})

    return run_scenario(scenario, arguments.app, "tmux", steps)


if __name__ == "__main__":
    sys.exit(main())
