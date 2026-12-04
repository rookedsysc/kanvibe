# macOS 네이티브 1,000노드 재측정

macOS 15.8.2 가상 Apple M1의 전면 GPUI 창에서 1,000개 노드에 60초간 출력 12,000건과 키 입력 300건을 가했습니다. 포커스 표시와 연결된 189건(63%)의 p95는 17.509ms, 두 축의 중심 오차는 각각 최대 0.5 논리 픽셀이었습니다. 111건은 대응하는 paint가 없어 전체 입력의 p95는 확정할 수 없습니다.

감지된 주기는 60Hz였습니다. 프레임 콜백 p95는 18.577ms(출력만 19.237ms)여서 목표 16.7ms를 넘었습니다. draw p95는 7.823ms, dirty→present는 24.870ms였습니다. 실제 present 간격 p95는 116개 표본에서 170.655ms였으며, 새 프레임이 필요 없는 구간도 포함합니다. 5분 유지 구간의 외부 프로세스 RSS는 119.64MiB 증가했습니다. 재실행에서 메모리 안정화도 확인되지 않았습니다.

구현 `a5684b6f2d` · [macOS 실행 기록](https://github.com/rookedsysc/kanvibe/actions/runs/47249013746).

![전면 화면](comparison.jpg)

| 시나리오 | 원본 화면 | 측정 | 전면 PID | 외부 RSS |
|---|---|---|---|---|
| keyboard | [PNG](keyboard.png) | [JSON](keyboard.json) | [PID](keyboard-foreground.json) | [RSS](keyboard-rss.json) |
| output | [PNG](output.png) | [JSON](output.json) | [PID](output-foreground.json) | [RSS](output-rss.json) |
