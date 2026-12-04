# PR #546 실행 화면과 디자인 비교

구현 `82168e434c601f9c35b1137b6b6f0b80b0ec7dfc` · 디자인 `f0509a98`

Android 15에서 320×568과 390×844의 칸반 카드, 할 일·진행 중 열에서 연 작업 생성 창, 취소·만들기 버튼을 같은 상태의 디자인과 대조했습니다. 두 폭 모두 버튼이 한 줄이고, 320px에서 화면 키보드로 제목을 입력하고 키보드를 닫아도 입력값이 유지됐습니다. 320px에서 스크롤한 만들기 버튼의 상단은 앱과 디자인 모두 y463입니다. 390px에서는 앱이 디자인보다 아래쪽 11px, 오른쪽 4px입니다. 프로젝트·우선순위·세션의 기본 선택값은 테스트 데이터에 따라 다릅니다.

Flutter 전체 테스트 901개, 정적 분석, Android 두 폭의 Maestro 조작을 확인했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| cards 320 | Android emulator | [원본](design-cards-320-1.png) | [앱 화면](app-cards-320-1.png) · [시스템 바 포함](device-cards-320-1.png) |
| create 320 | Android emulator | [원본](design-create-320-2.png) | [앱 화면](app-create-320-2.png) · [시스템 바 포함](device-create-320-2.png) |
| create-progress 320 | Android emulator | [원본](design-create-progress-320-3.png) | [앱 화면](app-create-progress-320-3.png) · [시스템 바 포함](device-create-progress-320-3.png) |
| create-actions 320 | Android emulator | [원본](design-create-actions-320-4.png) | [앱 화면](app-create-actions-320-4.png) · [시스템 바 포함](device-create-actions-320-4.png) |
| cards 390 | Android emulator | [원본](design-cards-390-5.png) | [앱 화면](app-cards-390-5.png) · [시스템 바 포함](device-cards-390-5.png) |
| create 390 | Android emulator | [원본](design-create-390-6.png) | [앱 화면](app-create-390-6.png) · [시스템 바 포함](device-create-390-6.png) |
| create-progress 390 | Android emulator | [원본](design-create-progress-390-7.png) | [앱 화면](app-create-progress-390-7.png) · [시스템 바 포함](device-create-progress-390-7.png) |
| create-actions 390 | Android emulator | [원본](design-create-actions-390-8.png) | [앱 화면](app-create-actions-390-8.png) · [시스템 바 포함](device-create-actions-390-8.png) |
