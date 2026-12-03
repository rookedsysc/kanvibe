# PR #539 실행 화면과 디자인 비교

구현 `ea75212321a5d98e9a0239bfe994113cee10795d` · 디자인 `f0509a98`

Android 15에서 실제 작업 카드가 로드된 뒤 320×568과 390×844로 확인했습니다. 두 폭 모두 칸반 제목과 첫 작업이 보이고 하단은 칸반·리스트·세션·설정 네 항목입니다. 서랍에는 프로젝트 선택과 관리만 보입니다. 알림 센터에는 모바일 연결 설정이 없고 알림 설정으로 바로 이동할 수 있습니다.

디자인과 대조하면 390px에서 알림 모달의 내부 경계는 네 변 모두 일치했습니다. 검색 모달은 두 폭에서 각 변의 차이가 최대 1 논리 픽셀입니다. 검색 결과 제목의 줄바꿈, 보드 카드와 필터 밀도에는 차이가 있습니다. 아래 비교는 시스템 바를 제외한 앱 영역이며 원본 기기 캡처도 첨부했습니다. Flutter 전체 테스트 897개와 Maestro 두 시나리오가 통과했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| chrome-320 | Android 15 x86_64 emulator, Flutter profile APK, real paired desktop | [원본](design-chrome-320-1.png) | [앱 화면](app-chrome-320-1.png) · [시스템 바 포함](device-chrome-320-1.png) |
| chrome-390 | Android 15 x86_64 emulator, Flutter profile APK, real paired desktop | [원본](design-chrome-390-2.png) | [앱 화면](app-chrome-390-2.png) · [시스템 바 포함](device-chrome-390-2.png) |
| drawer-390 | Android 15 x86_64 emulator, Flutter profile APK, real paired desktop | [원본](design-drawer-390-3.png) | [앱 화면](app-drawer-390-3.png) · [시스템 바 포함](device-drawer-390-3.png) |
| notifications-390 | Android 15 x86_64 emulator, Flutter profile APK, real paired desktop | [원본](design-notifications-390-4.png) | [앱 화면](app-notifications-390-4.png) · [시스템 바 포함](device-notifications-390-4.png) |
| search-320 | Android 15 x86_64 emulator, Flutter profile APK, real paired desktop | [원본](design-search-320-5.png) | [앱 화면](app-search-320-5.png) · [시스템 바 포함](device-search-320-5.png) |
| search-390 | Android 15 x86_64 emulator, Flutter profile APK, real paired desktop | [원본](design-search-390-6.png) | [앱 화면](app-search-390-6.png) · [시스템 바 포함](device-search-390-6.png) |
