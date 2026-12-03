# PR #544 실행 화면과 디자인 비교

구현 `ea471edd30c441f267dceb34e5ea70af8d14acaa` · 디자인 `f0509a98`

390×844에서 실시간 대화, 도구 호출 펼치기, 대화 기록 목록, 저장된 대화를 디자인과 대조했습니다. 라이브와 기록에서 내 메시지는 오른쪽에, 에이전트와 도구 결과는 왼쪽에 표시됩니다. 입력창·하단 탐색이 유지되고, 긴 도구 인자와 결과를 펼쳐도 선택한 행이 화면 위로 사라지지 않는 것을 확인했습니다. 도구를 여닫을 때 위치 변화가 1dp 이내인지 확인하는 회귀 테스트도 추가됐습니다.

320×568 원본에서는 대화가 아래쪽으로 스크롤된 상태여서 같은 메시지의 절대 위치를 비교할 수 없습니다. 390px에서는 하단 탐색이 앱·디자인 모두 y=791에서 시작합니다. 터미널 창·pane의 터치 행 높이 차이로 대화 본문 시작점은 앱이 15dp 낮습니다. 실제 Android 원본 5장, 앱 영역 비교본, Flutter 전체 테스트 906개 통과를 확인했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| live-390 | Android 15 x86_64 emulator, Flutter profile | [원본](design-live-390-1.png) | [앱 화면](app-live-390-1.png) · [시스템 바 포함](device-live-390-1.png) |
| tools-390 | Android 15 x86_64 emulator, Flutter profile | [원본](design-tools-390-2.png) | [앱 화면](app-tools-390-2.png) · [시스템 바 포함](device-tools-390-2.png) |
| history-390 | Android 15 x86_64 emulator, Flutter profile | [원본](design-history-390-3.png) | [앱 화면](app-history-390-3.png) · [시스템 바 포함](device-history-390-3.png) |
| archive-390 | Android 15 x86_64 emulator, Flutter profile | [원본](design-archive-390-4.png) | [앱 화면](app-archive-390-4.png) · [시스템 바 포함](device-archive-390-4.png) |
| live-320 | Android 15 x86_64 emulator, Flutter profile | [원본](design-live-320-5.png) | [앱 화면](app-live-320-5.png) · [시스템 바 포함](device-live-320-5.png) |
