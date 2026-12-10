#!/usr/bin/env python3
"""탭이 탭 줄 폭을 넘쳐도 `+`가 보이고, 탭이 오른쪽 세션 표시(`tmux` 브랜치)를 덮지 않는지 본다(#603).

1600px 창에서도 탭 줄을 넘치도록 채팅 탭 16개를 만든 뒤 `+`, 세션 표시, 마지막 탭의 위치를 잰다. 마지막 탭은 탭 줄을 굴려 보이게 한 뒤 `+` 왼쪽에 있어야 한다.
탭 줄 배치는 세션 종류와 상관없이 같은 코드라 tmux 태스크로만 확인한다.
사용: python3 tests/desktop/terminal_tabs/strip_overflow.py --out <새 폴더> [--app target/release/kanvibe]
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import (  # noqa: E402
    Scenario, count_targets, open_new_chat_tab, run_scenario, scenario_arguments,
)
from pane_chat_latency import WINDOW_SIZE  # noqa: E402

CHAT_TAB_COUNT = 16
ANY_TAB = {"role": "tab"}
NEW_CHAT_TAB = {"role": "tab", "name": "새 채팅", "exact": True}
NEW_TERMINAL_TAB_BUTTON = {"role": "button", "name": "새 탭", "exact": True}
# fixture의 tmux 태스크 제목. 세션 표시는 이 이름의 group이다
SESSION_LABEL = {"role": "group", "name": "보드 필터 추가", "exact": True}


def right(bounds: dict) -> float:
    return bounds["x"] + bounds["width"]


def main() -> int:
    arguments = scenario_arguments(__doc__).parse_args()
    scenario = Scenario("terminal_tabs/strip_overflow", arguments.out)

    def steps(session) -> None:
        session.send({"cmd": "wait_for", "target": {"text": session.target.shell_prompt, "exact": False},
                      "timeout_ms": 30000})
        for index in range(CHAT_TAB_COUNT):
            open_new_chat_tab(session)
            session.send({"cmd": "wait_for", "target": {**NEW_CHAT_TAB, "nth": index}, "timeout_ms": 10000})
        session.send({"cmd": "park_pointer"})
        scenario.shot(session, "1-overflowing-chat-tabs")

        plus = session.send({"cmd": "bounds", "target": NEW_TERMINAL_TAB_BUTTON})["bounds"]
        label = session.send({"cmd": "bounds", "target": SESSION_LABEL})["bounds"]
        scenario.check("+ stays inside the window", 0 <= plus["x"] and right(plus) <= WINDOW_SIZE[0],
                       f"+ x={plus['x']}..{right(plus)}")
        scenario.check("+ stays left of the session label", right(plus) <= label["x"],
                       f"+ right={right(plus)}, label x={label['x']}")

        last_tab = {**ANY_TAB, "nth": count_targets(session, ANY_TAB) - 1}
        session.send({"cmd": "scroll_into_view", "target": last_tab})
        session.send({"cmd": "park_pointer"})
        last = session.send({"cmd": "bounds", "target": last_tab})["bounds"]
        scenario.shot(session, "2-scrolled-to-last-tab")
        scenario.check("the last tab scrolls into view left of +, so it never overlaps the session label",
                       right(last) <= plus["x"] and right(last) <= label["x"],
                       f"last tab right={right(last)}, + x={plus['x']}, label x={label['x']}")

    return run_scenario(scenario, arguments.app, "tmux", steps)


if __name__ == "__main__":
    sys.exit(main())
