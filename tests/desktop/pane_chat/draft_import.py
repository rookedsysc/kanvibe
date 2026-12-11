#!/usr/bin/env python3
"""터미널 CLI 입력줄에 쓰다 만 초안을 pane chat 입력창이 가져오고, 보낼 때 그 초안을 지운 뒤 채팅 글만 보내는지 확인한다(#609).

가짜 Claude(`--composer`)는 실제 Claude Code 2.1.341처럼 입력 줄 위아래에 경계선을 긋고 `Ctrl+U`로 줄을 지운다. 터미널에서
초안을 친 뒤 채팅을 열어, 입력창에 그 초안과 "터미널에서 가져왔다"는 안내가 보이는지 본다. 입력창 글을 이어 써서 보내고,
가짜 Claude가 남긴 `submitted` 기록이 채팅 글 그대로인지(초안이 앞에 붙지 않았는지) 확인한다. 보낸 뒤 입력창에는 다시
초안이 들어오지 않아야 한다.

zellij는 pane chat이 입력을 받지 않으므로(#612, `surface.rs`: 커서와 화면을 읽지 않는다) 이 시나리오가 없다.

예:
  python3 tests/desktop/pane_chat/draft_import.py --session-type tmux --out /tmp/draft-import-tmux
결과: `--out`의 result.json(확인 항목), 화면, 로그
"""
from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness  # noqa: E402

# 채팅 입력창의 안내 글과 초안을 가져왔다는 안내(messages/ko.json). 왼쪽 작업 검색란도 textbox라 이름으로 고른다
COMPOSER_PLACEHOLDER = "현재 CLI에 메시지 보내기…"
IMPORTED_NOTE = "터미널 입력줄의 초안을 가져왔습니다. 보내면 터미널의 초안은 지워집니다."
TERMINAL_DRAFT = "fix the flaky"
ADDED_IN_CHAT = " login test"
WAIT_MS = 15000


def composer(text: str) -> dict:
    return {"role": "textbox", "name": COMPOSER_PLACEHOLDER, "text": text}


def main() -> int:
    parser = harness.scenario_arguments(__doc__.splitlines()[0])
    parser.add_argument("--session-type", choices=sorted(set(harness.SESSION_TARGETS) - {"zellij"}), default="tmux")
    args = parser.parse_args()
    scenario = harness.Scenario(f"pane_chat/draft_import[{args.session_type}]", args.out)

    def steps(session: harness.Session) -> None:
        harness.start_fake_claude(session, "--composer")
        time.sleep(1.0)
        session.send({"cmd": "type", "text": TERMINAL_DRAFT})
        time.sleep(0.5)
        opened = session.key("Mod+Shift+J")
        session.marker("pane_chat:ready", opened)
        session.send({"cmd": "wait_for", "target": composer(TERMINAL_DRAFT), "timeout_ms": WAIT_MS})
        scenario.check("the terminal draft fills the empty chat composer", True)
        scenario.check("the composer says the draft came from the terminal",
                       harness.is_visible(session, IMPORTED_NOTE, WAIT_MS))
        scenario.shot(session, "01-draft-imported")

        session.send({"cmd": "click", "target": {"role": "textbox", "name": COMPOSER_PLACEHOLDER}})
        session.send({"cmd": "key", "keys": "End"})
        session.send({"cmd": "type", "text": ADDED_IN_CHAT})
        started = time.time_ns()
        session.send({"cmd": "key", "keys": "Enter"})
        submitted = session.agent_event("submitted", started, 15.0)["text"]
        expected = TERMINAL_DRAFT + ADDED_IN_CHAT
        scenario.check("the CLI received only the chat text", submitted == expected, f"submitted={submitted!r}")
        time.sleep(2.0)
        scenario.check("the sent draft is not imported again",
                       not harness.is_visible(session, IMPORTED_NOTE, 1500))
        scenario.shot(session, "02-sent")

    return harness.run_scenario(scenario, args.app, args.session_type, steps)


if __name__ == "__main__":
    sys.exit(main())
