#!/usr/bin/env python3
"""New chat 탭이 띄우는 `claude -p --input-format stream-json --output-format stream-json`을 흉내 내는 가짜 CLI.

외부 모델 API를 부르지 않는다. 제어 요청에는 성공으로 답하고, 사용자 메시지를 받으면 잠깐 작업 중으로 머문 뒤
정해진 답 한 줄과 turn 끝(`result`)을 보낸다. 작업 중 표시와 답이 기기에 나타나는 순서를 흐름이 확인할 수 있게
답을 늦게 보낸다. 실행 인자는 데스크톱이 붙이는 그대로 받고 읽지 않는다.
"""
import json
import sys
import time
import uuid

REPLY_TEXT = "pong-from-fixture"
# 답을 보내기 전 작업 중으로 머무는 시간. 데스크톱 push가 오면 이 직후 기기에 답이 보인다
REPLY_DELAY_S = 1.0
session_id = str(uuid.uuid4())


def emit(message: dict) -> None:
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


for line in sys.stdin:
    if not line.strip():
        continue
    message = json.loads(line)
    if message.get("type") == "control_request":
        emit({
            "type": "control_response",
            "response": {"subtype": "success", "request_id": message.get("request_id"), "response": {}},
        })
        continue
    if message.get("type") != "user":
        continue
    emit({"type": "system", "subtype": "init", "session_id": session_id})
    time.sleep(REPLY_DELAY_S)
    emit({
        "type": "assistant",
        "session_id": session_id,
        "message": {"role": "assistant", "content": [{"type": "text", "text": REPLY_TEXT}]},
    })
    emit({"type": "result", "subtype": "success", "is_error": False, "result": REPLY_TEXT, "session_id": session_id})
