#!/usr/bin/env python3
"""세션 그래프 에이전트 카드의 아래 모서리를 끌어 높이를 늘이고 줄이며, 카드 몸통을 끌면 높이는 그대로인지 본다.

사용: python3 e2e/desktop/session_graph/card_resize.py --out <새 폴더> [--app target/release/kanvibe]
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import (  # noqa: E402
    Scenario, drag, open_session_graph, run_scenario, scenario_arguments, start_fake_claude, wait_for_bounds,
)

CLAUDE_CARD = {"role": "listitem", "name": "· Claude ·", "exact": False}
RESIZE_HANDLE = {"role": "separator", "name": "카드 높이 조절"}
# 끌기 거리와 비교할 때 허용하는 오차(px). 마지막 이동 이벤트 하나쯤의 차이다
TOLERANCE = 12


def card_height(session) -> float:
    header = wait_for_bounds(session, CLAUDE_CARD, timeout_s=5)
    handle = wait_for_bounds(session, RESIZE_HANDLE, timeout_s=5)
    return handle["y"] + handle["height"] - header["y"]


def handle_center(session) -> tuple[float, float]:
    handle = wait_for_bounds(session, RESIZE_HANDLE, timeout_s=5)
    return handle["x"] + handle["width"] / 2, handle["y"] + handle["height"] / 2


def main() -> int:
    arguments = scenario_arguments(__doc__).parse_args()
    scenario = Scenario("session_graph/card_resize", arguments.out)

    def steps(session) -> None:
        start_fake_claude(session)
        open_session_graph(session, "task")
        if wait_for_bounds(session, CLAUDE_CARD, timeout_s=20) is None:
            scenario.check("the running Claude pane shows as a graph card", False)
            return
        scenario.shot(session, "01-default")
        default_height = card_height(session)

        x, y = handle_center(session)
        drag(session, (x, y), (x, y + 200))
        taller = card_height(session)
        scenario.shot(session, "02-taller")
        scenario.check("dragging the bottom edge down by 200px makes the card taller by 200px",
                       abs(taller - default_height - 200) <= TOLERANCE, f"{default_height:.0f} -> {taller:.0f}")

        x, y = handle_center(session)
        drag(session, (x, y), (x, y - 300))
        shorter = card_height(session)
        scenario.shot(session, "03-shorter")
        scenario.check("dragging the bottom edge up by 300px makes the card shorter by 300px",
                       abs(taller - shorter - 300) <= TOLERANCE, f"{taller:.0f} -> {shorter:.0f}")

        header = wait_for_bounds(session, CLAUDE_CARD, timeout_s=5)
        body = (header["x"] + header["width"] / 2, header["y"] + header["height"] + 60)
        drag(session, body, (body[0], body[1] + 80))
        panned = card_height(session)
        scenario.shot(session, "04-body-drag")
        scenario.check("dragging the card body pans the graph and keeps the card height",
                       abs(panned - shorter) <= 1, f"{shorter:.0f} -> {panned:.0f}")

    return run_scenario(scenario, arguments.app, "tmux", steps)


if __name__ == "__main__":
    sys.exit(main())
