# macOS 네이티브 에이전트 그래프 성능 검수

macOS 15.8.2 가상 Apple M1에서 `badc8c5c96`의 release GPUI 창을 전면으로 올리고 두 시나리오에서 실제 스크린샷과 PID를 확인했습니다. 감지 주기는 60Hz입니다. 네이티브 창에서 1,000노드를 열고 60초 동안 출력 11,990건과 키 300건을 발생시켰습니다. 키와 포커스 paint가 대응한 표본은 197건이고, 가로·세로 최대 중심 오차는 각각 **0.5 논리 픽셀**이었습니다.

| macOS GPUI | 동시 탐색 p95 / p99 | 출력만 p95 / p99 |
|---|---:|---:|
| 키 입력 → 포커스 paint | 17.611 / 222.585ms | — |
| 프레임 콜백 간격 | 19.803 / 52.101ms | 19.548 / 20.669ms |
| draw | 6.852 / 10.436ms | 3.848 / 8.921ms |
| 변경 감지 → present | 25.247 / 216.268ms | 21.807 / 1,763.704ms |

입력 p95는 100ms 목표 안입니다. 프레임 콜백과 변경 감지→present의 p95는 16.7ms를 넘었습니다. 드물게 그리는 장면의 콜백과 present 간격에는 새 화면을 그릴 필요가 없던 시간도 들어갑니다. 동시 부하의 present 간격은 124개 표본에서 p95 184.156ms였습니다.

5분 유지 구간을 비교한 프로세스 RSS는 약 65.4초의 99.02MiB에서 364.8초의 217.22MiB로 118.20MiB 늘었습니다. 이 측정에서 RSS 안정화를 확인하지 못했습니다.

[macOS 실행](https://github.com/rookedsysc/kanvibe/actions/runs/47234106498) · [Linux GPUI 원본](https://github.com/rookedsysc/kanvibe/tree/8cc356bc/qa-results/issue-533/desktop-parity) · [Android 프레임 및 래스터 측정](https://github.com/rookedsysc/kanvibe/pull/549#issuecomment-7396178144)

![전면 앱 창](comparison.jpg)

[동시 시나리오](keyboard.json) · [출력 대조군](output.json) · [RSS 원본](keyboard-rss.json) · [동시 시나리오 캡처](keyboard.png) · [출력 대조군 캡처](output.png)

측정은 인앱 키 디스패치부터 선택 카드 paint까지입니다. 앱 활성화 직후와 캡처 직전에 프로세스 ID를 대조했습니다. RSS는 별도 프로세스가 ps로 약 1초마다 수집했습니다. 닫기·다시 열기 카운터가 모두 0인 이번 Mac 표본으로 재구독을 판정할 수 없습니다.
