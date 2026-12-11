# tests

이 폴더는 실행 중인 앱을 조작해 확인하는 시나리오와, 그 시나리오·Rust 테스트가 함께 쓰는 fixture와 기준 데이터를 모은다. QA에서 확인한 동작은 모두 여기에 남겨, 다음 변경 때도 같은 확인을 다시 돌린다(규칙은 저장소 `CLAUDE.md`의 "QA and Regression Tests").

| 폴더 | 내용 |
| --- | --- |
| `desktop/` | Rust 데스크톱 시나리오. 격리 fixture에서 앱을 띄우고 QA 제어 소켓으로 누르고 끌고 확인한다. `harness.py`가 공통 준비 코드다 |
| `mobile/flows`, `mobile/subflows`, `mobile/scripts` | Maestro 흐름과 그 흐름이 부르는 하위 흐름·스크립트 |
| `fixtures/` | 시나리오가 띄울 격리 데스크톱(`capture.py`, `build_fixture.py`)과 모바일 흐름용 준비 스크립트, 바깥 HTTP 응답 표(`network/`). 모두 Python 표준 라이브러리만 쓴다. 쓰는 법은 `mobile/README.md`의 "기기 E2E용 데스크톱 fixture" |
| `golden/` | Rust 단위 테스트의 기준값. `diagrams/`는 Mermaid 렌더러, `locale/`은 날짜·시간 표기를 비교한다. 만든 도구는 지워져 다시 만들 수 없으니 고치지 않는다 |
| `perf/` | 성능 하네스(`run_perf.py`, `pane_chat_latency.py`). 측정법은 `run_perf.py` 머리말 |
| `release/` | 릴리스 산출물이 실제로 뜨는지 보는 스모크 검사. `packaging/linux/build-linux.sh --verify`가 쓴다 |
| `suites.json` | 돌릴 시나리오 목록. 모바일 흐름마다 필요한 fixture를 적는다. 준비가 아직 스크립트로 없는 흐름은 `manual`로 둔다 |
| `run.py` | 시나리오를 모두 또는 골라 돌리고 결과를 한 표로 모은다 |

## 돌리기

```bash
cargo build --release -p kanvibe-app
python3 tests/run.py --list                       # 시나리오 이름
python3 tests/run.py desktop                      # 데스크톱 시나리오 전부
python3 tests/run.py 'session_graph/*'            # 이름 glob으로 고르기
python3 tests/run.py mobile                       # 모바일 흐름 전부(adb 기기·에뮬레이터와 maestro 필요)
```

결과는 `qa-output/e2e/<시각>/`(다른 곳은 `--out`)에 남는다. `summary.json`이 전체 결과이고, 시나리오마다 `result.json`(확인 항목별 통과 여부), 화면, 로그가 있다. 하나라도 실패하면 종료 코드가 1이다.

데스크톱 시나리오는 Linux에서 Xvfb, ffmpeg, tmux, zellij, herdr를 쓴다. HOME·XDG·tmux 소켓을 fixture 폴더 안에 따로 두므로 사용자의 tmux 서버나 `~/.kanvibe`는 건드리지 않는다.

## 시나리오 더하기

- 데스크톱: `desktop/<영역>/<시나리오>.py`에 `harness.Scenario`로 확인 항목을 적고 `run_scenario`로 돌린다. 화면의 요소는 QA 대상(`qa_target_layer`)의 역할·이름·글자로 찾는다. 찾을 대상이 없으면 앱 코드에 QA 대상을 더한다.
- 모바일: `mobile/flows/<흐름>.yaml`을 쓰고, 머리말에 준비 명령을 적고, `suites.json`에 fixture와 함께 등록한다.
- 세션 종류(tmux, zellij, Herdr, KanVibe 자체 터미널)마다 다른 동작은 종류마다 시나리오를 둔다. `session_graph/open_pane.py --session-type`처럼 인자로 나눠도 된다.
