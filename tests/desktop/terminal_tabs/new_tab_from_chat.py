#!/usr/bin/env python3
"""채팅 탭을 보는 중에 탭 줄의 `+`를 누르면 새 터미널 탭이 골라지고 그 터미널이 보이는지 본다(#602).

새 탭은 기존 터미널 탭 뒤, 채팅 탭 앞에 놓이고 채팅 탭은 그대로 남아야 한다. 탭을 만드는 길이 세션 종류마다 달라
tmux, zellij, Herdr, KanVibe 자체 터미널을 하나씩 확인한다.
사용: python3 tests/desktop/terminal_tabs/new_tab_from_chat.py --session-type tmux --out <새 폴더> [--app target/release/kanvibe]
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import (  # noqa: E402
    SESSION_TARGETS, Scenario, count_targets, is_visible, open_new_chat_tab, run_scenario, scenario_arguments,
)

ANY_TAB = {"role": "tab"}
NEW_CHAT_TAB = {"role": "tab", "name": "새 채팅", "exact": True}
NEW_TERMINAL_TAB_BUTTON = {"role": "button", "name": "새 탭", "exact": True}


def main() -> int:
    parser = scenario_arguments(__doc__)
    parser.add_argument("--session-type", choices=sorted(SESSION_TARGETS), required=True)
    arguments = parser.parse_args()
    scenario = Scenario(f"terminal_tabs/new_tab_from_chat[{arguments.session_type}]", arguments.out)

    def steps(session) -> None:
        prompt = session.target.shell_prompt
        session.send({"cmd": "wait_for", "target": {"text": prompt, "exact": False}, "timeout_ms": 30000})
        terminal_tab_count = count_targets(session, ANY_TAB)
        open_new_chat_tab(session)
        session.send({"cmd": "wait_for", "target": NEW_CHAT_TAB, "timeout_ms": 10000})
        scenario.shot(session, "1-chat-tab-selected")
        scenario.check("the terminal is hidden while the chat tab is selected",
                       not is_visible(session, prompt, timeout_ms=1000))

        session.send({"cmd": "click", "target": NEW_TERMINAL_TAB_BUTTON})
        shown = is_visible(session, prompt, timeout_ms=15000)
        scenario.shot(session, "2-after-plus")
        scenario.check("+ selects the new terminal tab and shows its terminal", shown)

        tab_count = count_targets(session, ANY_TAB)
        scenario.check("+ adds exactly one terminal tab and keeps the chat tab",
                       tab_count == terminal_tab_count + 2, f"{terminal_tab_count} terminal tabs -> {tab_count} tabs")
        new_terminal_tab = session.send({"cmd": "bounds", "target": {**ANY_TAB, "nth": terminal_tab_count}})["bounds"]
        previous_terminal_tab = session.send(
            {"cmd": "bounds", "target": {**ANY_TAB, "nth": terminal_tab_count - 1}})["bounds"]
        chat_tab = session.send({"cmd": "bounds", "target": NEW_CHAT_TAB})["bounds"]
        scenario.check("the new terminal tab sits after the existing terminal tabs and before the chat tab",
                       previous_terminal_tab["x"] < new_terminal_tab["x"] < chat_tab["x"],
                       f"previous x={previous_terminal_tab['x']}, new x={new_terminal_tab['x']}, chat x={chat_tab['x']}")

    return run_scenario(scenario, arguments.app, arguments.session_type, steps)


if __name__ == "__main__":
    sys.exit(main())
