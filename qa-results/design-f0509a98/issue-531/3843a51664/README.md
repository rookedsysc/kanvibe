# PR #544 실행 화면과 디자인 비교

구현 `3843a51664b9ed089d0e0549bda3d9533e59e935` · 디자인 `f0509a98`

실제 Android 앱의 작업 상세에서 라이브 대화, 도구 상세, 대화 목록, 보관한 대화를 열었습니다. 나중 행이 표시된 상태에서 먼저 실행된 도구의 결과를 갱신해도 같은 행에 남았습니다. 시험용 데스크톱 응답으로 동일한 대화를 재현했습니다.

390×844에서는 대화 입력창과 네 항목 하단 탐색이 디자인과 같은 위치에 있고, 창과 pane 선택 행 때문에 대화 시작점은 디자인보다 15dp 낮습니다. 320×568은 스크롤 위치가 달라 다른 메시지가 먼저 보입니다. 두 구현의 도구 상세는 펼쳐진 항목 수와 인자·복사 버튼 표시가 다릅니다.

Rust 538개와 Flutter 관련 테스트 477개 통과, Flutter 분석 완료. 촬영 앱의 소스는 3843a516이며 현재 PR 84b6caaa와의 차이는 테스트 종료 처리 한 줄입니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| live-390 | Android 15 x86_64 emulator, Flutter profile | [원본](design-live-390-1.png) | [앱 화면](app-live-390-1.png) · [시스템 바 포함](device-live-390-1.png) |
| tools-390 | Android 15 x86_64 emulator, Flutter profile | [원본](design-tools-390-2.png) | [앱 화면](app-tools-390-2.png) · [시스템 바 포함](device-tools-390-2.png) |
| history-390 | Android 15 x86_64 emulator, Flutter profile | [원본](design-history-390-3.png) | [앱 화면](app-history-390-3.png) · [시스템 바 포함](device-history-390-3.png) |
| archive-390 | Android 15 x86_64 emulator, Flutter profile | [원본](design-archive-390-4.png) | [앱 화면](app-archive-390-4.png) · [시스템 바 포함](device-archive-390-4.png) |
| live-320 | Android 15 x86_64 emulator, Flutter profile | [원본](design-live-320-5.png) | [앱 화면](app-live-320-5.png) · [시스템 바 포함](device-live-320-5.png) |
