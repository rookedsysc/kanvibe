#!/usr/bin/env python3
"""pane chat에서 보낸 메시지가 CLI에 닿는지, 그리고 전송 한 번이 외부 명령을 몇 번 실행하고 얼마나 걸리는지 잰다(#610).

가짜 Claude(`--composer`)가 실제 Claude Code처럼 빈 입력란을 그리고 붙여넣은 글을 보여 준다. 채팅 입력창에서 메시지를 여러 번
보내고, 전송마다 앱 표식 `pane_chat:submit`→`pane_chat:send_done` 시간과 `pane_chat:send_commands:<수>`(그 전송이 실행한
tmux·zellij·herdr·ps 같은 외부 명령 수)를 모은다. 가짜 Claude가 남긴 `submitted` 기록으로 글이 그대로 제출됐는지 확인한다.
전송 뒤 1.5초 동안의 화면 조회 수(`read_start`)와 앞 조회가 끝나기 전에 시작한 조회 수도 남긴다. 직전 전송 뒤 입력창이
보낼 수 없는 상태로 남아 첫 Enter가 무시되면 실패로 본다.

`--max-commands`·`--max-send-ms`를 주면 모든 전송이 그 상한 안이어야 통과한다. 상한 없이 돌리면 숫자만 남긴다(기준선 측정).
첫 전송은 표에 남기되 상한 판정에서 빼고, 둘째부터 본다. 첫 전송은 열린 직후 폴링 조회와 겹쳐 앱 기동 비용이 섞인다.

예:
  python3 tests/desktop/pane_chat/send_rounds.py --session-type tmux --out /tmp/send-tmux --sends 4
결과: `--out`의 result.json(확인 항목), metrics.json(전송별 명령 수·시간), 화면, 로그
"""
from __future__ import annotations

import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness  # noqa: E402

SEND_COMMANDS_MARKER = "pane_chat:send_commands:"
MARKER_TIMEOUT_S = 20.0
# 전송 뒤 화면 조회를 지켜보는 시간. 이슈 측정에서 신호가 +469 ms까지 왔다
READ_WATCH_S = 1.5
ENTER_RETRY_S = 5.0
# 채팅 입력창의 안내 글(messages/ko.json). 왼쪽 작업 검색란도 textbox라 이름으로 고른다
COMPOSER_PLACEHOLDER = "현재 CLI에 메시지 보내기…"


def send_commands_after(session: harness.Session, after_ns: int) -> int:
    """`after_ns` 뒤 처음 나온 `pane_chat:send_commands:<수>`의 수"""
    deadline = time.monotonic() + MARKER_TIMEOUT_S
    with session.markers.condition:
        while True:
            for name, at in session.markers.markers:
                if name.startswith(SEND_COMMANDS_MARKER) and at >= after_ns:
                    return int(name[len(SEND_COMMANDS_MARKER):])
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("pane_chat:send_commands marker not seen")
            session.markers.condition.wait(remaining)


def submitted_text(session: harness.Session, after_ns: int, timeout_s: float = 10.0) -> str | None:
    try:
        return session.agent_event("submitted", after_ns, timeout_s)["text"]
    except Exception:  # noqa: BLE001 - 제출되지 않았으면 None으로 판정한다
        return None


def reads_between(session: harness.Session, start_ns: int, end_ns: int) -> dict:
    """구간 안 화면 조회 수와, 앞 조회가 끝나기 전에 시작한 조회 수"""
    with session.markers.condition:
        markers = [(name, at) for name, at in session.markers.markers if start_ns <= at <= end_ns]
    started, overlapping, in_flight = 0, 0, 0
    for name, _ in markers:
        if name == "pane_chat:read_start":
            started += 1
            overlapping += in_flight > 0
            in_flight += 1
        elif name == "pane_chat:read_done" and in_flight > 0:
            in_flight -= 1
    return {"reads": started, "overlapping_reads": overlapping}


def send_once(session: harness.Session, text: str) -> dict:
    session.send({"cmd": "click", "target": {"role": "textbox", "name": COMPOSER_PLACEHOLDER}})
    session.send({"cmd": "type", "text": text})
    started = time.time_ns()
    session.send({"cmd": "key", "keys": "Enter"})
    is_first_enter_accepted = True
    try:
        submit = session.marker("pane_chat:submit", started, timeout_s=ENTER_RETRY_S)
    except TimeoutError:
        # 직전 전송 뒤 다시 읽기가 빠지면 입력창이 보낼 수 없는 상태로 남아 Enter가 무시된다. 그 실패를 기록하고,
        # 나머지 수치를 재려고 한 번만 다시 누른다
        is_first_enter_accepted = False
        session.send({"cmd": "key", "keys": "Enter"})
        submit = session.marker("pane_chat:submit", started)
    done = session.marker("pane_chat:send_done", submit)
    commands = send_commands_after(session, submit)
    submitted = submitted_text(session, started)
    time.sleep(READ_WATCH_S)
    return {"text": text, "send_ms": round((done - submit) / 1e6, 1), "commands": commands,
            "submitted": submitted, "is_first_enter_accepted": is_first_enter_accepted, **reads_between(session, submit, submit + int(READ_WATCH_S * 1e9))}


def main() -> int:
    parser = harness.scenario_arguments(__doc__.splitlines()[0])
    parser.add_argument("--session-type", choices=sorted(harness.SESSION_TARGETS), default="tmux")
    parser.add_argument("--sends", type=int, default=4, help="보낼 메시지 수(기본 4)")
    parser.add_argument("--max-commands", type=int, help="둘째 전송부터 전송 한 번의 외부 명령 수 상한")
    parser.add_argument("--max-send-ms", type=float, help="둘째 전송부터 전송 한 번의 시간 상한(ms)")
    args = parser.parse_args()
    scenario = harness.Scenario(f"pane_chat/send_rounds[{args.session_type}]", args.out)

    def steps(session: harness.Session) -> None:
        harness.start_fake_claude(session, "--composer")
        time.sleep(1.0)
        opened = session.key("Mod+Shift+J")
        session.marker("pane_chat:ready", opened)
        sends = [send_once(session, f"send round {index + 1}") for index in range(args.sends)]
        (args.out / "metrics.json").write_text(json.dumps(
            {"session_type": args.session_type, "sends": sends}, indent=2) + "\n", encoding="utf-8")
        for send in sends:
            print(f"{send['text']}: {send['commands']} commands, {send['send_ms']} ms, "
                  f"{send['reads']} reads ({send['overlapping_reads']} overlapping)", flush=True)
            scenario.check(f"'{send['text']}' was sent by the first Enter", send["is_first_enter_accepted"])
            scenario.check(f"'{send['text']}' reached the CLI unchanged", send["submitted"] == send["text"],
                           f"submitted={send['submitted']!r}")
        measured = sends[1:]
        if args.max_commands is not None:
            worst = max(send["commands"] for send in measured)
            scenario.check(f"each send runs at most {args.max_commands} commands", worst <= args.max_commands,
                           f"commands={[send['commands'] for send in sends]}")
        if args.max_send_ms is not None:
            worst = max(send["send_ms"] for send in measured)
            scenario.check(f"each send takes at most {args.max_send_ms} ms", worst <= args.max_send_ms,
                           f"send_ms={[send['send_ms'] for send in sends]}")
        scenario.shot(session, "01-sent")

    return harness.run_scenario(scenario, args.app, args.session_type, steps)


if __name__ == "__main__":
    sys.exit(main())
