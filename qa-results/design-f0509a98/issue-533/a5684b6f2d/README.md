# PR #549 실행 화면과 디자인 비교

구현 `a5684b6f2d88dae6cf653b6bfc6532766eb543f2` · 디자인 `f0509a98`

Linux GPUI에서 1,000개 노드를 띄우고 60초간 출력 12,000건과 키 입력 300건을 동시에 처리했습니다. 포커스 중심 오차의 최댓값은 가로·세로 각각 0.5 논리 픽셀이었고, 300건 모두 입력과 paint를 대응시켰습니다. 입력→포커스 paint p95는 37.294ms입니다. 프레임 콜백 간격 p95는 42.871ms, draw p95는 2.012ms, dirty→present p95는 41.385ms였습니다. 16.7ms 프레임 목표 충족은 확인되지 않았습니다. 이 Wayland 경로에서 present 간격 표본은 0개였습니다.

1440×900 가상 60Hz GNOME Wayland·소프트웨어 렌더링에서 실행했고, 창이 매핑된 뒤 검사한 74회 모두 벤치마크 창이 전면이었습니다. 5분간 프로세스 RSS가 19.68MiB 증가했고 창 닫기·다시 열기·닫기에서 구독은 0→3→0이었습니다.

Android 15 에뮬레이터의 320·390 세로 및 844 가로에서 자식 카드로 키보드 이동한 직후 두 축의 오차는 모두 0dp였습니다. 전체 맞춤은 그래프 전체를 중앙에 놓고, 다음 키보드 이동에서 선택된 카드가 중앙으로 돌아왔습니다. Android와 Linux에서 측정한 앱 소스는 a5684b6f입니다. 후속 abb4bc32는 Android 벤치마크 계측만 변경합니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| root-390 | Android 15 profile · 390×844 · 실제 키보드 포커스 및 맞춤 버튼 | [원본](design-root-390-1.png) | [앱 화면](app-root-390-1.png) |
| child-390 | Android 15 profile · 390×844 · 실제 키보드 포커스 및 맞춤 버튼 | [원본](design-child-390-2.png) | [앱 화면](app-child-390-2.png) |
| fit-390 | Android 15 profile · 390×844 · 실제 키보드 포커스 및 맞춤 버튼 | [원본](design-fit-390-3.png) | [앱 화면](app-fit-390-3.png) |
| child-320 | Android 15 profile · 320×568 · 키보드로 선택한 동일 하위 에이전트 | [원본](design-child-320-4.png) | [앱 화면](app-child-320-4.png) |

[Linux 네이티브 측정 JSON](linux/navigation.json) · [Android 화면별 좌표](android-focus-rectangles.json) · [Android 가로 화면](android-landscape.png)

![Wayland 전면 창](linux/navigation-wayland.png)
