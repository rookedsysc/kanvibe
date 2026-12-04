# PR #539 실행 화면과 디자인 비교

구현 `910b7a14bed0b3e94442bf7762b086cc080171ff` · 디자인 `f0509a98`

Android 15 에뮬레이터에서 보드의 ‘현재 보드에서 찾기’에 board를 입력한 뒤 키보드를 닫고 세션으로 이동했습니다. 두 폭 모두 검색 입력과 결과 이동 버튼이 사라졌고, 칸반으로 돌아오면 검색어와 1/1 표시가 복원됐습니다. 복귀 후 처음 보이는 열은 Todo입니다. 검색 전후·세션 전환 원본은 아래 갤러리에서 확인할 수 있습니다.

하단에 칸반·리스트·세션·설정이 있고 프로젝트 서랍에 중복 목적지가 없는 것을 확인했습니다. 빠른 검색과 알림 모달의 구조는 디자인과 일치합니다. 검색 결과의 줄바꿈, 첫 보드의 카드 폭·필터 밀도에는 차이가 있습니다. 320px 실행 앱 영역은 320×568, 390px은 시스템 바를 제외한 390×836이고 해당 디자인은 390×844입니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| chrome-320 | Android 15 · 320×568 | [원본](design-chrome-320-1.png) | [앱 화면](app-chrome-320-1.png) · [시스템 바 포함](device-chrome-320-1.png) |
| drawer-390 | Android 15 · 390×836 | [원본](design-drawer-390-2.png) | [앱 화면](app-drawer-390-2.png) · [시스템 바 포함](device-drawer-390-2.png) |
| notifications-390 | Android 15 · 390×836 | [원본](design-notifications-390-3.png) | [앱 화면](app-notifications-390-3.png) · [시스템 바 포함](device-notifications-390-3.png) |
| search-320 | Android 15 · 320×568 | [원본](design-search-320-4.png) | [앱 화면](app-search-320-4.png) · [시스템 바 포함](device-search-320-4.png) |
| search-390 | Android 15 · 390×836 | [원본](design-search-390-5.png) | [앱 화면](app-search-390-5.png) · [시스템 바 포함](device-search-390-5.png) |

## 보드 검색 전환

![320·390 모바일에서 입력, 세션 이동, 복귀](finder.jpg)

[find-board-320](find-board-320.png) · [find-board-390](find-board-390.png) · [find-restored-320](find-restored-320.png) · [find-restored-390](find-restored-390.png) · [find-sessions-320](find-sessions-320.png) · [find-sessions-390](find-sessions-390.png)
