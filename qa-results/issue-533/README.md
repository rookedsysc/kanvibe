# 1,000개 노드의 네이티브 세션 그래프 검증

프로젝트 10개, 작업 90개, 활성 pane 900개로 트리를 구성했다. 매 50ms에 화면에 보이는 소스를 포함해 서로 다른 10개 feed의 실제 프리뷰 이벤트를 보냈다. 키 입력은 200ms, 이동과 확대·축소는 500ms 간격이다. 3초 예열 후 60초를 측정하고 같은 프로세스에서 5분을 더 실행한 뒤 화면을 닫고 다시 열고 닫았다.

## Android

Android 15 / API 35 x86_64 KVM AVD, SwiftShader OpenGL ES Impeller, Flutter profile, 60Hz, 세로 390×844 논리 픽셀, DPR 1이다. 호스트는 Linux x86_64 VM, AMD Ryzen 9 5950X 16 vCPU다. 기준은 b45dbbdd, 후보는 ff45caab다. 매칭된 키 지연은 실제 Android 입력 서비스에서 전달한 키가 Flutter에 도착한 때부터 해당 포커스 프레임의 래스터가 끝난 때까지다. OS에 키를 주입하기 전의 ADB 실행 시간은 이 값에 포함되지 않는다.

| 조건 | 프레임 p95 / p99 (ms) | 빌드 / 래스터 p95 (ms) | 키→래스터 p95 / p99 (ms) |
| --- | --- | --- | --- |
| 기준, 동일 키·포인터 입력 | 18.181 / 21.004 | 2.780 / 14.792 | 기준 구현에서 키 중심 이동 미지원 |
| 후보, 키·포인터 입력 | 27.390 / 32.585 | 4.525 / 21.738 | 54.916 / 61.051 |
| 기준, 출력만 | 18.042 / 20.582 | 2.915 / 14.919 | 입력 없음 |
| 후보, 출력만 | 18.094 / 22.076 | 2.652 / 15.086 | 입력 없음 |

후보에서 출력 11,990건, 키 291건, 포커스 그리기 289건, 래스터 매칭 247건을 기록했다. 후속 포인터 입력으로 대체된 3건을 따로 기록했다. 중심 오차는 가로·세로 모두 0px였다. 60초 동안 최대 6개 노드와 3개 스트림을 유지했다. 프레임 16.7ms 예산을 초과했고 키 응답 100ms 예산 안에 들었다. 기준은 동일 입력을 받았지만 키 탐색을 구현하기 전이어서 후보와 렌더링한 장면은 다르다. 출력 전용 두 행은 같은 초기 장면을 측정했다.

Android 5분 RSS는 250,408,960 → 251,404,288 bytes, 최댓값 255,045,632 bytes였다. 처음 30초와 마지막 30초 중앙값은 250,890,240 / 252,938,240 bytes였다. 6분 전체 출력은 72,000건, 닫기·재열기·다시 닫기 순서로 실시간 구독은 0 → 2 → 0이었다. 초 단위 RSS 표본 301개는 `android-bounded-paint.json`에 있다. `android-before-card-preview.json`은 역할·도구 프리뷰 시각 수정 전의 중간 시도로, 최종 후보와 구분한다.

## Linux GPUI

Linux x86_64 VM, release, 1440×900 논리 픽셀과 DPR 1이다. Xvfb의 xrandr는 0.00Hz를 보고했다. 콜백 간격은 출력으로 다시 그려진 프레임 사이의 대기까지 포함한다.

| 조건 | 프레임 콜백 간격 p95 / p99 (ms) | 키→실제 카드 paint p95 / p99 (ms) |
| --- | --- | --- |
| Xvfb 기준, 키·팬·확대·출력 | 48.024 / 48.050 | 기준 카메라 미지원 |
| Xvfb 후보, 키·팬·확대·출력 | 48.023 / 48.045 | 45.091 / 45.589 |
| Xvfb 기준, 출력만 | 48.024 / 48.044 | 입력 없음 |
| Xvfb 후보, 출력만 | 48.026 / 48.061 | 입력 없음 |

후보는 출력 12,000건과 키 300건을 모두 처리했다. 키 300건 모두 대응하는 카드의 실제 paint와 매칭됐다. 중심 오차는 각 축 최대 0.5px였다. 전체 레이아웃 2회, 마운트 노드 최대 5개, 구독 최대 3개, 화면 프리뷰 보유량 최대 333 bytes였다. 5분 RSS는 194,002,944 → 223,940,608 bytes로 28.6 MiB 증가했다. 닫기·재열기·다시 닫기 구독 0 → 3 → 0을 확인했으나 이 Xvfb 실행으로 장기 메모리 안정성을 확정할 수 없다.

### 60Hz Wayland

GNOME Shell 50.1의 headless Wayland 가상 모니터 `1440x900@60`에서 `LIBGL_ALWAYS_SOFTWARE=1`로 별도 실행했다. 기준과 후보에서 GPUI가 감지한 주사 주기는 모두 16,666µs였다. `frame_duration_snapshot`의 시작·종료 히스토그램 차로 예열을 제외했다. 실제 화면에 그린 프레임만 있는 이 실행에서 애니메이션 프레임 사이의 `presentInterval`은 표본이 0개였다.

| 조건 | draw p95 / p99 (ms) | dirty→present p95 / p99 (ms) | 키→실제 카드 paint p95 / p99 (ms) | 프레임 콜백 간격 p95 / p99 (ms) |
| --- | --- | --- | --- | --- |
| 기준, 키·팬·확대·출력 | 2.568 / 3.225 | 45.318 / 48.234 | 기준 카메라 미지원 | 48.673 / 49.078 |
| 후보, 키·팬·확대·출력 | 2.179 / 2.676 | 45.055 / 47.415 | 42.774 / 44.264 | 47.949 / 48.801 |

후보의 draw 표본은 1,327개, dirty→present는 1,266개다. 60초 동안 출력 12,000건과 키 300건을 처리했다. 키 300건 모두 포커스 카드의 paint와 매칭됐고, 중심 오차는 두 축 각각 최대 0.5px였다. 전체 레이아웃은 3회, 활성 구간에서 동시 마운트는 최대 5개, 구독은 최대 3개였다. GPUI draw p95와 키 지연은 제안 예산 안에 들었고, dirty→present p95는 16.7ms를 초과했다. 대표 실물 장치 측정은 남아 있다.

이어서 5분 동안 마운트 최대 6개, 프리뷰 최대 571 bytes였다. 프로세스 RSS 300개 표본은 227,090,432 → 251,523,072 bytes(+23.3 MiB)로 증가했다. 닫기·재열기·다시 닫기 순서로 구독은 0 → 3 → 0, RSS는 251,502,592 → 253,190,144 → 253,165,568 bytes였다. 구독 해제 후에도 RSS가 유지돼 장기 메모리 안정성은 확인하지 못했다. 세부값은 `wayland-candidate.json`과 `wayland-baseline.json`에 있다.

## 화면

`root`, `child`, `fit`는 일반 세션 포커스, 해당 세션에서 생성한 서브에이전트 포커스, 전체 맞춤을 각각 표시한다. 데스크톱은 실제 격리 tmux 프로세스와 연결한 GPUI 1440×900 창에서, 모바일은 같은 역할별 데이터를 사용한 Flutter 위젯에서 390×844와 320×568로 캡처했다. 첨부한 7개 원본과 7개 `-overlay.png`는 각각 같은 크기의 참조와 왼쪽 위를 맞춰 50%로 합성했다.

## 재실행

같은 빌드의 실제 위젯과 GPUI 뷰에 테스트 데이터를 등록한다. 소스에서 Android profile APK를 빌드한 후 연결한 대상의 시리얼을 전달한다. 장치의 화면 크기·DPR·주사율은 비교하는 두 실행에서 동일하게 설정한다.

```sh
cd mobile
fvm flutter build apk --profile --target benchmark/session_graph.dart
python3 benchmark/run_session_graph.py --serial emulator-5582 \
  --apk build/app/outputs/flutter-apk/app-profile.apk --output candidate.json
```

키보드 후보 실행은 시작할 때 그래프 포커스 대상을 확인하며 활성 구간에서 키→래스터 매칭을 요구한다. 실패하면 원본 진단을 `status: unmeasured`로 저장하고 0이 아닌 코드로 종료한다. 키 탐색 도입 전 기준으로 비교할 때만 `--baseline-without-keyboard-navigation`을 추가한다. `--driver output`은 키·포인터 주입을 끈다. Rust는 앱 패키지의 opt-in 예제를 사용한다.

```sh
cargo run --release -p kanvibe-app --features session-graph-profile \
  --example session_graph_profile
```

Rust에서 `GRAPH_DRIVER=output`은 동일 출력 전용 조건이며 `GRAPH_ACTIVE_SECONDS`, `GRAPH_RETENTION_SECONDS`로 구간을 지정할 수 있다. 기준 b45dbbdd의 별도 checkout에서 `git apply --unidiff-zero /path/to/baseline-profile.patch`를 실행하면 실제 프리뷰에 관측 코드와 같은 1,000개 노드 fixture를 붙여 재현할 수 있다. Android 기준은 후보의 `mobile/benchmark` 디렉터리를 기준 checkout에 복사해 같은 방식으로 실행한다.
