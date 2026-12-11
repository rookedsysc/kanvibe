#!/usr/bin/env python3
"""새 채팅 탭의 입력창을 본다. 터미널 없는 대화에 맞는 문구를 쓰고 쉬는 동안에는 "중단"을 숨기는지,
입력창 위 테두리를 끌면 포인터가 입력창 위로 벗어나도 높이가 따라오고 최대 높이에서 멈추는지, 어디서 놓아도 끌기가 끝나는지 확인한다.

사용: python3 tests/desktop/chat_tab/composer.py --out <새 폴더> [--app target/release/kanvibe]
"""
from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import (  # noqa: E402
    WINDOW_SIZE, Scenario, drag, run_scenario, scenario_arguments, wait_for_bounds,
)

# 채팅 탭 입력란의 이름은 그 안내 글(`chatTabPlaceholder`, "{provider}에게 메시지 보내기…")이다
CHAT_TAB_INPUT = {"role": "textbox", "name": "에게 메시지 보내기…", "exact": False}
RESIZE_HANDLE = {"role": "separator", "name": "입력창 크기 조절"}
INTERRUPT_BUTTON = {"role": "button", "name": "중단"}
PANE_INPUT = {"role": "textbox", "name": "현재 CLI에 메시지 보내기…"}
PANE_WELCOME_HINT = {"role": "text", "name": "이 pane의 CLI로 바로 전달됩니다", "exact": False}
CHAT_TAB_WELCOME_HINT = {"role": "text", "name": "에게 바로 보냅니다.", "exact": False}
# 끌기 거리와 비교할 때 허용하는 오차(px). 마지막 이동 이벤트 하나쯤의 차이다
TOLERANCE = 12
# 한 번에 옮기는 거리(px)가 입력창 위 테두리의 잡는 폭(12px)보다 훨씬 커서, 포인터가 곧바로 입력창 바깥(대화 영역)에 놓인다
GROW_BY = 160
FAST_STEPS = 2


def open_new_chat_tab(session) -> None:
    session.send({"cmd": "key", "keys": "Mod+Shift+P"})
    session.send({"cmd": "wait_for", "target": {"role": "textbox", "name": "명령을 입력하세요…"}, "timeout_ms": 10000})
    session.send({"cmd": "type", "text": "new chat"})
    session.send({"cmd": "key", "keys": "Enter"})


def composer_height(session) -> float:
    """입력란 높이. 문구가 틀린 빌드에서도 끌기를 확인하도록 pane 안내 글로 이름 붙은 입력란도 받는다"""
    target = CHAT_TAB_INPUT if has_target(session, CHAT_TAB_INPUT) else PANE_INPUT
    return wait_for_bounds(session, target, timeout_s=5)["height"]


def handle_center(session) -> tuple[float, float]:
    handle = wait_for_bounds(session, RESIZE_HANDLE, timeout_s=5)
    return handle["x"] + handle["width"] / 2, handle["y"] + handle["height"] / 2


def has_target(session, target: dict) -> bool:
    try:
        session.send({"cmd": "bounds", "target": target})
        return True
    except RuntimeError:
        return False


def main() -> int:
    arguments = scenario_arguments(__doc__).parse_args()
    scenario = Scenario("chat_tab/composer", arguments.out)

    def check_copy(session) -> None:
        scenario.check("the chat tab input is named with the chat placeholder", has_target(session, CHAT_TAB_INPUT))
        scenario.check("the chat tab composer uses chat copy instead of the pane placeholder",
                       not has_target(session, PANE_INPUT))
        scenario.check("the empty chat tab explains sending to the agent, not to a pane CLI",
                       has_target(session, CHAT_TAB_WELCOME_HINT) and not has_target(session, PANE_WELCOME_HINT))
        scenario.check("an idle chat tab hides Interrupt", not has_target(session, INTERRUPT_BUTTON))

    def check_resize(session) -> None:
        start_height = composer_height(session)
        x, y = handle_center(session)
        drag(session, (x, y), (x, y - GROW_BY), steps=FAST_STEPS)
        grown = composer_height(session)
        scenario.shot(session, "02-grown")
        scenario.check(f"a fast {GROW_BY}px upward drag that leaves the composer grows it by {GROW_BY}px",
                       abs(grown - start_height - GROW_BY) <= TOLERANCE, f"{start_height:.0f} -> {grown:.0f}")
        scenario.check("releasing the button ends the drag, so moving the pointer afterwards keeps the height",
                       composer_height(session) == grown, f"{grown:.0f}")

        x, y = handle_center(session)
        drag(session, (x, y), (x, 20), steps=FAST_STEPS)
        tallest = composer_height(session)
        x, y = handle_center(session)
        drag(session, (x, y), (x, 5), steps=FAST_STEPS)
        still_tallest = composer_height(session)
        scenario.shot(session, "03-maximum")
        scenario.check("dragging to the top of the window grows the composer past the first drag",
                       tallest > grown, f"{grown:.0f} -> {tallest:.0f}")
        scenario.check("the composer stops at its maximum height when dragged further up",
                       still_tallest == tallest, f"{tallest:.0f} -> {still_tallest:.0f}")

        x, y = handle_center(session)
        drag(session, (x, y), (x, WINDOW_SIZE[1] - 5), steps=FAST_STEPS)
        shortest = composer_height(session)
        scenario.check("dragging down to the bottom of the window shrinks the composer back to its start height",
                       abs(shortest - start_height) <= 1, f"{tallest:.0f} -> {shortest:.0f}")

    def steps(session) -> None:
        open_new_chat_tab(session)
        if wait_for_bounds(session, RESIZE_HANDLE, timeout_s=15) is None:
            scenario.check("the command palette opens a New chat tab", False)
            return
        time.sleep(0.5)
        scenario.shot(session, "01-new-chat-tab")
        check_copy(session)
        check_resize(session)

    return run_scenario(scenario, arguments.app, "tmux", steps)


if __name__ == "__main__":
    sys.exit(main())
