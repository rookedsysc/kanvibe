#!/usr/bin/env python3
"""세션 그래프의 에이전트 카드를 눌러 그 pane의 터미널로 가는지 본다. tmux, zellij, Herdr, KanVibe 자체 터미널을 하나씩 확인한다.

보드 전체 그래프와 작업 상세의 그래프 각각에서, 카드가 나타나는지(실행 중 pane 수집)와 카드를 누르면 가짜 Claude가 도는 터미널이 보이는지(pane 이동)를 확인한다.
사용: python3 tests/desktop/session_graph/open_pane.py --session-type herdr --out <새 폴더> [--app target/release/kanvibe]
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import (  # noqa: E402
    FAKE_READY, SESSION_TARGETS, Scenario, is_visible, open_session_graph, run_scenario, scenario_arguments,
    start_fake_claude, wait_for_bounds,
)

CLAUDE_CARD = {"role": "listitem", "name": "· Claude ·", "exact": False}
CLAUDE_PREVIEW_CONFIRMED = {"role": "status", "name": "Claude preview", "text": "pane confirmed"}


def main() -> int:
    parser = scenario_arguments(__doc__)
    parser.add_argument("--session-type", choices=sorted(SESSION_TARGETS), required=True)
    arguments = parser.parse_args()
    scenario = Scenario(f"session_graph/open_pane[{arguments.session_type}]", arguments.out)

    def open_pane_from(session, scope: str, step: int) -> None:
        open_session_graph(session, scope)
        card = wait_for_bounds(session, CLAUDE_CARD, timeout_s=20)
        scenario.shot(session, f"{step}1-{scope}-graph")
        scenario.check(f"{scope} graph: the running Claude pane shows as a card", card is not None)
        if card is None:
            return
        # 카드는 미리보기가 pane의 대화를 확인한 뒤에야 그 pane을 연다. 확인 전 클릭은 무시된다
        confirmed = wait_for_bounds(session, CLAUDE_PREVIEW_CONFIRMED, timeout_s=20) is not None
        scenario.check(f"{scope} graph: the card preview confirms the pane's conversation", confirmed)
        scenario.check(f"{scope} graph: the terminal is hidden before the card is clicked",
                       not is_visible(session, FAKE_READY, timeout_ms=1000))
        session.send({"cmd": "click", "target": CLAUDE_CARD})
        # zellij·Herdr는 태스크 터미널이 붙은 뒤에야 탭을 고를 수 있어 몇 초 걸린다
        opened = is_visible(session, FAKE_READY, timeout_ms=15000)
        scenario.shot(session, f"{step}2-{scope}-opened-pane")
        scenario.check(f"{scope} graph: clicking the card opens the terminal running that Claude", opened)

    def steps(session) -> None:
        start_fake_claude(session)
        # 보드 그래프는 태스크 터미널이 닫힌 상태에서 여는 길이고, 작업 그래프는 터미널이 붙어 있는 상태에서 여는 길이다
        open_pane_from(session, "board", 1)
        open_pane_from(session, "task", 2)

    return run_scenario(scenario, arguments.app, arguments.session_type, steps)


if __name__ == "__main__":
    sys.exit(main())
