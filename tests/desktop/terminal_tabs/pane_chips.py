#!/usr/bin/env python3
"""터미널 탭 바의 pane 칩과 탭 분할 미리보기를 확인한다. tmux, zellij, Herdr를 하나씩 확인한다.

태스크 터미널을 좌우로 나누고 오른쪽 pane에만 이름(work)을 붙인 뒤, 탭 바에 그 이름과 `Pane 1` 칩이 지금 탭의 박스 안에 보이는지,
칩 위에 마우스를 올려도 그 탭의 미리보기가 칩을 덮지 않는지 본다.
`Pane 1` 칩을 두 번 눌러도 탭 이름 바꾸기가 열리지 않고 입력이 왼쪽 pane으로 가는지, 새 탭을 연 뒤 첫 탭 위에 마우스를 올려 미리보기의 work 칸을 누르면
첫 탭으로 돌아와 오른쪽 pane으로 입력이 가는지를 본다. 터미널 글은 화면 한 줄 단위로만 찾을 수 있어, 두 pane의 셸에 서로 다른
`SIDE` 값을 두고 입력이 간 셸이 찍는 값으로 판정한다.
지금 탭 묶음 상자와 닫기 버튼도 본다. 탭이 하나일 때는 탭 닫기가 없고, 선택한 pane 헤더에 `탭 › work`가 보이며,
탭이 둘이 되면 지금 탭의 닫기가 상자 안에 있고 다른 탭의 닫기는 그 탭 이름 뒤 자리에 있다. 마지막으로 `Pane 1` 칩의 닫기를 누르면
왼쪽 pane이 닫혀 칩이 사라지고 입력이 남은 오른쪽 pane으로 가는지 본다.
KanVibe 자체 터미널은 탭 하나가 pane 하나라 칩이 없어 다루지 않는다.
사용: python3 tests/desktop/terminal_tabs/pane_chips.py --session-type tmux --out <새 폴더> [--app target/release/kanvibe]
"""
from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import Scenario, is_visible, run_scenario, scenario_arguments, wait_for_bounds  # noqa: E402

PANE_NAME = "work"
TERMINAL = {"selector": ".xterm-screen"}

# 오른쪽 pane을 만들고 이름을 붙이는 명령. 새 pane에 입력이 가 있어야 다음 명령이 그 pane에서 돈다
SPLIT_AND_NAME = {
    "tmux": f"tmux split-window -h && tmux select-pane -T {PANE_NAME}",
    "zellij": f"zellij action new-pane --direction right && zellij action rename-pane {PANE_NAME}",
    "herdr": ("p=$(herdr pane split --current --direction right --focus | python3 -c "
              "'import json,sys;print(json.load(sys.stdin)[\"result\"][\"pane\"][\"pane_id\"])') "
              f"&& herdr pane rename \"$p\" {PANE_NAME}"),
}
NEW_TAB = {
    "tmux": "tmux new-window",
    "zellij": "zellij action new-tab",
    "herdr": "herdr tab create --focus",
}


def type_line(session, text: str) -> None:
    session.send({"cmd": "type", "text": text})
    session.send({"cmd": "key", "keys": "Enter"})


def button(name: str) -> dict:
    return {"role": "button", "name": name, "exact": True}


def lies_within(inner: dict, outer: dict) -> bool:
    return (outer["x"] <= inner["x"] and inner["x"] + inner["width"] <= outer["x"] + outer["width"]
            and outer["y"] <= inner["y"] and inner["y"] + inner["height"] <= outer["y"] + outer["height"])


def tab_close_buttons() -> dict:
    """탭 닫기 버튼. 나뉜 지금 탭은 이름 뒤에 함께 닫히는 pane 수가 붙는다"""
    return {"role": "button", "name": "탭 닫기"}


def wait_until_gone(session, target: dict, timeout_s: float) -> bool:
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        if wait_for_bounds(session, target, timeout_s=0.3) is None:
            return True
        time.sleep(0.5)
    return False


def input_reaches(session, side: str) -> bool:
    """입력을 받은 셸이 자기 `SIDE`를 찍는다. 친 명령 줄에는 값이 없어, 찍힌 값이 보이면 그 셸이 입력을 받은 것이다"""
    type_line(session, 'echo "side-$SIDE"')
    return is_visible(session, f"side-{side}", timeout_ms=10000)


def main() -> int:
    parser = scenario_arguments(__doc__)
    parser.add_argument("--session-type", choices=sorted(SPLIT_AND_NAME), required=True)
    arguments = parser.parse_args()
    session_type = arguments.session_type
    scenario = Scenario(f"terminal_tabs/pane_chips[{session_type}]", arguments.out)

    def steps(session) -> None:
        session.send({"cmd": "wait_for", "target": {"text": session.target.shell_prompt, "exact": False},
                      "timeout_ms": 30000})
        session.send({"cmd": "click", "target": TERMINAL})
        # 새 pane의 셸은 멀티플렉서가 띄워 이 셸의 export를 물려받지 않는다
        type_line(session, "export SIDE=left")
        type_line(session, SPLIT_AND_NAME[session_type])
        time.sleep(1.0)
        type_line(session, "export SIDE=right")

        named = wait_for_bounds(session, button(PANE_NAME), timeout_s=20)
        unnamed = wait_for_bounds(session, button("Pane 1"), timeout_s=5)
        scenario.shot(session, "1-pane-chips")
        scenario.check("the current tab shows a chip with the pane's given name", named is not None)
        scenario.check("an unnamed pane shows as Pane N instead of its command", unnamed is not None)
        if named is None or unnamed is None:
            return
        current_tab = wait_for_bounds(session, {"role": "tab", "nth": 0}, timeout_s=5)
        scenario.check("the pane chips sit inside the current tab's box",
                       current_tab is not None and all(lies_within(chip, current_tab) for chip in (named, unnamed)))
        scenario.check("a lone tab offers no tab close button",
                       wait_for_bounds(session, tab_close_buttons(), timeout_s=0.5) is None)
        scenario.check("each pane chip carries its own close button",
                       all(wait_for_bounds(session, button(f"{name} pane 닫기"), timeout_s=5) is not None
                           for name in (PANE_NAME, "Pane 1")))
        header = wait_for_bounds(session, {"role": "text", "name": f"› {PANE_NAME}"}, timeout_s=10)
        scenario.check("the selected pane header names its tab before the pane", header is not None)
        session.send({"cmd": "mouse_move", "x": named["x"] + named["width"] / 2,
                      "y": named["y"] + named["height"] / 2})
        covered = wait_for_bounds(session, button(f"preview {PANE_NAME}"), timeout_s=1.5) is not None
        scenario.check("hovering a chip on the current tab opens no preview over the chips", not covered)

        # 칩은 탭 안에 있어, 두 번 눌러도 탭 이름 바꾸기가 열리지 않고 입력이 셸로 가야 한다
        session.send({"cmd": "click", "target": button("Pane 1"), "click_count": 2})
        time.sleep(1.0)
        reached_left = input_reaches(session, "left")
        scenario.shot(session, "2-chip-selected-left-pane")
        scenario.check("clicking the Pane 1 chip sends input to the left pane", reached_left)
        renamed = wait_for_bounds(session, {"role": "tab", "name": 'echo "side-$SIDE"'}, timeout_s=0.5)
        scenario.check("double-clicking a chip does not start renaming its tab", renamed is None)

        type_line(session, NEW_TAB[session_type])
        # 탭 목록은 1초마다 다시 읽으므로 새 탭이 지금 탭이 될 때까지 기다린다
        time.sleep(2.0)
        chips_gone = wait_for_bounds(session, button(PANE_NAME), timeout_s=0.5) is None
        scenario.check("chips follow the current tab, so the new unsplit tab shows none", chips_gone)
        # 칩을 접은 뒤에 읽어야 첫 탭의 줄어든 자리를 가리킨다
        first_tab = wait_for_bounds(session, {"role": "tab", "nth": 0}, timeout_s=10)
        if first_tab is None:
            scenario.check("the first tab is on the tab bar", False)
            return
        session.send({"cmd": "mouse_move", "x": first_tab["x"] + first_tab["width"] / 2,
                      "y": first_tab["y"] + first_tab["height"] / 2})
        preview_cell = wait_for_bounds(session, button(f"preview {PANE_NAME}"), timeout_s=5)
        scenario.shot(session, "3-tab-split-preview")
        scenario.check("hovering another tab shows its split preview with pane names", preview_cell is not None)
        if preview_cell is None:
            return

        session.send({"cmd": "click", "target": button(f"preview {PANE_NAME}")})
        back = wait_for_bounds(session, button(PANE_NAME), timeout_s=10)
        scenario.check("clicking a preview cell returns to that tab", back is not None)
        time.sleep(1.0)
        reached_right = input_reaches(session, "right")
        scenario.shot(session, "4-preview-selected-right-pane")
        scenario.check("clicking the work cell sends input to the right pane", reached_right)

        current_tab = wait_for_bounds(session, {"role": "tab", "nth": 0}, timeout_s=5)
        group_close = wait_for_bounds(session, {"role": "button", "name": "(pane 2개 함께 닫힘)"}, timeout_s=5)
        scenario.check("the current tab's close sits inside its group box and counts its panes",
                       None not in (current_tab, group_close) and lies_within(group_close, current_tab))
        other_tab = wait_for_bounds(session, {"role": "tab", "nth": 1}, timeout_s=5)
        if other_tab is None:
            scenario.check("the new tab is on the tab bar", False)
            return
        session.send({"cmd": "mouse_move", "x": other_tab["x"] + other_tab["width"] / 2,
                      "y": other_tab["y"] + other_tab["height"] / 2})
        hover_close = wait_for_bounds(session, {**tab_close_buttons(), "nth": 1}, timeout_s=5)
        scenario.shot(session, "5-hover-close-on-other-tab")
        scenario.check("another tab's close appears after its name inside that tab",
                       hover_close is not None and lies_within(hover_close, other_tab)
                       and hover_close["x"] > other_tab["x"] + other_tab["width"] / 2)

        session.send({"cmd": "click", "target": button("Pane 1 pane 닫기")})
        closed = wait_until_gone(session, button(PANE_NAME), timeout_s=15)
        scenario.shot(session, "6-left-pane-closed")
        scenario.check("closing the Pane 1 chip closes that pane, so the tab is no longer split", closed)
        # 앞에서 찍은 `side-right`가 화면에 남아 있으므로 닫은 뒤에는 다른 표지로 확인한다
        type_line(session, 'echo "after-close-$SIDE"')
        scenario.check("input goes to the remaining right pane after the close",
                       is_visible(session, "after-close-right", timeout_ms=10000))

    return run_scenario(scenario, arguments.app, session_type, steps)


if __name__ == "__main__":
    sys.exit(main())
