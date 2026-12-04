# PR #538 실행 화면과 디자인 비교

구현 `293ebc6f83da208ad2b1583564c59a3a3164697a` · 디자인 `f0509a98`

390×844 Android 앱과 1440×900 Linux GPUI에서 복수 상태 필터, 정렬 편집, 상태 선택기를 디자인과 대조했습니다. 기준과 방향 메뉴를 열어도 정렬 창 위치와 크기가 그대로였습니다. Android의 창 범위는 x17·y252.5, 356×384dp이고 GPUI는 x486·y291, 468×317px입니다. 실제 조작으로 전역 세션의 첫 항목이 Codex에서 실행 중인 Claude로 바뀌었고, 작업 안에서도 상태 정렬 순서를 확인했습니다. 보드 카드의 배경·간격과 데스크톱 사이드바는 디자인과 차이가 있습니다.

Flutter 테스트 115개, GPUI 보드 테스트 287개와 도메인 정렬 테스트 8개가 통과했습니다. Android 촬영은 `293ebc6f`, GPUI 촬영은 `05e6fb43`입니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| ranked | Linux GPUI, X11 · 촬영 커밋 `05e6fb43e2` | [원본](design-ranked-1.png) | [앱 화면](app-ranked-1.png) |
| sort | Linux GPUI, X11 · 촬영 커밋 `05e6fb43e2` | [원본](design-sort-2.png) | [앱 화면](app-sort-2.png) |
| picker | Linux GPUI, X11 · 촬영 커밋 `05e6fb43e2` | [원본](design-picker-3.png) | [앱 화면](app-picker-3.png) |
| ranked | Android 15, Flutter profile | [원본](design-ranked-4.png) | [앱 화면](app-ranked-4.png) |
| sort | Android 15, Flutter profile | [원본](design-sort-5.png) | [앱 화면](app-sort-5.png) |
| picker | Android 15, Flutter profile | [원본](design-picker-6.png) | [앱 화면](app-picker-6.png) |
