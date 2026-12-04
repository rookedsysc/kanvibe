# PR #539 실행 화면과 디자인 비교

구현 `21e1c54981bd3d1d658745edaf4c53935e148afd` · 디자인 `f0509a98`

Android 15에서 320·390px 두 폭을 확인했습니다. 칸반에서 `board`를 찾으면 Progress 열의 ‘작업 보드 렌더링 성능 개선’ 카드가 선택됩니다. 세션으로 이동하면 찾기 필드가 사라지고, 칸반으로 돌아오면 검색어·1/1 결과·선택 카드·Progress 열의 가로 위치가 함께 복원됩니다. 두 폭에서 이동 전후 캡처를 대조했고 보드 회귀 테스트 34개가 통과했습니다.

빠른 검색 두 폭, 390px 알림과 프로젝트 서랍도 디자인과 나란히 비교했습니다. 서랍에는 하단 목적지와 중복되는 항목이 없습니다. 네 가지 하단 탭 순서, 두 알림, 검색 결과의 작업 제목을 확인했습니다. 프로토타입은 검색 입력에 포커스 테두리를 표시하고, Android는 필드를 누른 뒤 표시합니다. 프로젝트 행 순서는 검수 데이터의 정렬에 따릅니다. 이동 전·후 원본을 함께 첨부했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| notifications-390 | Android 15 x86_64 · Flutter profile | [원본](design-notifications-390-1.png) | [앱 화면](app-notifications-390-1.png) · [시스템 바 포함](device-notifications-390-1.png) |
| search-390 | Android 15 x86_64 · Flutter profile | [원본](design-search-390-2.png) | [앱 화면](app-search-390-2.png) · [시스템 바 포함](device-search-390-2.png) |
| drawer-390 | Android 15 x86_64 · Flutter profile | [원본](design-drawer-390-3.png) | [앱 화면](app-drawer-390-3.png) · [시스템 바 포함](device-drawer-390-3.png) |
| search-320 | Android 15 x86_64 · Flutter profile | [원본](design-search-320-4.png) | [앱 화면](app-search-320-4.png) · [시스템 바 포함](device-search-320-4.png) |

![보드 찾기, 세션, 열 위치 복귀](finder/flow.jpg)

[390px 복귀 원본](finder/find-restored-390.png) · [320px 복귀 원본](finder/find-restored-320.png)
