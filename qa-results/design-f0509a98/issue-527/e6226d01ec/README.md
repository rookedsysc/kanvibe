# PR #538 실행 화면과 디자인 비교

구현 `e6226d01ec29308722b6c60feed0072991b2249c` · 디자인 `f0509a98`

Android 390×844와 Linux GPUI 1440×900에서 다중 필터, 정렬 편집, 리스트 상태 메뉴를 같은 상태의 디자인 6장과 대조했습니다. 번호 1·2의 선택 순서, 두 정렬 기준의 방향·순서 조작, 취소·적용 배치는 일치합니다. Android 하단의 칸반·리스트·세션·설정도 디자인과 같은 y=791에서 시작합니다.

모바일 정렬 창의 폭은 양쪽 모두 356px이고 높이는 앱 384px, 디자인 382px입니다. 시스템 상단 여백으로 상태 필터와 리스트 메뉴가 45px 아래에 있습니다. 데스크톱 정렬 창은 앱 468×317px, 디자인 470×317px입니다. 배경의 칸반 카드 밀도와 테두리는 차이가 있어 카드 PR에서 따로 검수합니다. 해당 PR의 Flutter 테스트 124개와 Rust 보드 테스트 286개가 통과했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| ranked | Linux GPUI (X11) | [원본](design-ranked-1.png) | [원본](app-ranked-1.png) |
| sort | Linux GPUI (X11) | [원본](design-sort-2.png) | [원본](app-sort-2.png) |
| picker | Linux GPUI (X11) | [원본](design-picker-3.png) | [원본](app-picker-3.png) |
| ranked | Android 15 Flutter profile on emulator-5582 | [원본](design-ranked-4.png) | [원본](app-ranked-4.png) |
| sort | Android 15 Flutter profile on emulator-5582 | [원본](design-sort-5.png) | [원본](app-sort-5.png) |
| picker | Android 15 Flutter profile on emulator-5582 | [원본](design-picker-6.png) | [원본](app-picker-6.png) |
