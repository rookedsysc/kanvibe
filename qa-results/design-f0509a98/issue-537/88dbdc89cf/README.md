# PR #541 실행 화면과 디자인 비교

구현 `88dbdc89cfbc3682a36b84850e748d7400cce975` · 디자인 `f0509a98`

390×844 Android 앱과 1440×900 Linux GPUI에서 계정 목록, 제공자 사용량, 프로필 연결, 작업별 사용량을 디자인과 직접 대조했습니다. Android 프로필 연결 화면은 상단 표시줄 하나와 하단 네 탭을 유지하며 설정이 선택됩니다. 폼의 하단 탭은 화면 y791~844이고 각 너비는 97.5dp입니다. 기본 계정의 28%·73%가 두 사용량 막대에 표시됩니다. Android 시스템 여백, 카드 간격과 데스크톱 사이드바 폭에 차이가 있습니다.

실제 앱 소스는 `2c64ca34`, 검수 테스트가 포함된 PR 커밋은 `88dbdc89`입니다. 계정 화면 Flutter 테스트 14개와 관련 Rust 테스트 46개가 통과했습니다. 계정 수치와 로그인 경로는 테스트 계정 데이터로 검증했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| accounts-390 | Android 15 emulator, Flutter profile, DPR 1 · 촬영 커밋 `2c64ca340f` | [원본](design-accounts-390-1.png) | [앱 화면](app-accounts-390-1.png) |
| provider-390 | Android 15 emulator, Flutter profile, DPR 1 · 촬영 커밋 `2c64ca340f` | [원본](design-provider-390-2.png) | [앱 화면](app-provider-390-2.png) |
| connect-390 | Android 15 emulator, Flutter profile, DPR 1 · 촬영 커밋 `2c64ca340f` | [원본](design-connect-390-3.png) | [앱 화면](app-connect-390-3.png) |
| task-390 | Android 15 emulator, Flutter profile, DPR 1 · 촬영 커밋 `2c64ca340f` | [원본](design-task-390-4.png) | [앱 화면](app-task-390-4.png) |
| accounts-1440 | Linux GPUI, X11, DPR 1 · 촬영 커밋 `2c64ca340f` | [원본](design-accounts-1440-5.png) | [앱 화면](app-accounts-1440-5.png) |
| provider-1440 | Linux GPUI, X11, DPR 1 · 촬영 커밋 `2c64ca340f` | [원본](design-provider-1440-6.png) | [앱 화면](app-provider-1440-6.png) |
| connect-1440 | Linux GPUI, X11, DPR 1 · 촬영 커밋 `2c64ca340f` | [원본](design-connect-1440-7.png) | [앱 화면](app-connect-1440-7.png) |
| task-1440 | Linux GPUI, X11, DPR 1 · 촬영 커밋 `2c64ca340f` | [원본](design-task-1440-8.png) | [앱 화면](app-task-1440-8.png) |
