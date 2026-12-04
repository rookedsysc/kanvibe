# PR #540 실행 화면과 디자인 비교

구현 `3446b64dce9415ebd44cb47d11c7ffa096e8f926` · 디자인 `f0509a98`

모바일 설정을 세로 목록으로 열고, 320px 동기화 화면에서 자동 동기화 스위치·분 단위 입력·지금 동기화를 확인했습니다. 390px 일반에서 테마를 라이트로 바꿨다가 복원하고, 기존 세션 변경 확인을 열고 취소했습니다. 같은 화면에서 ‘Vim 키 바인딩 켜기’를 끄자 이미 열려 있던 GPUI 보드에서 / 검색이 비활성화됐고, 다시 켜자 검색 입력란이 열렸습니다.

여섯 화면을 디자인과 대조했습니다. 모바일 목록의 순서와 네 하단 목적지, 데스크톱 일반·동기화 페이지가 일치합니다. Android 시스템 바에 따른 세로 여백, 모바일 일반의 연결된 PC 안내와 화면·언어 행, 데스크톱 일반의 추가 옵션은 디자인과 다릅니다. 시스템 바를 포함한 Android 원본을 그대로 첨부했습니다. Flutter 관련 테스트 116개가 통과했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| index-320 | Android 15 · 시스템 바 포함 320×568 | [원본](design-index-320-1.png) | [앱 화면](app-index-320-1.png) |
| sync-off-320 | Android 15 · 시스템 바 포함 320×568 | [원본](design-sync-off-320-2.png) | [앱 화면](app-sync-off-320-2.png) |
| general-390 | Android 15 · 시스템 바 포함 390×844 | [원본](design-general-390-3.png) | [앱 화면](app-general-390-3.png) |
| general-1440 | Linux GPUI · 1440×900 | [원본](design-general-1440-4.png) | [앱 화면](app-general-1440-4.png) |
| sync-off-1440 | Linux GPUI · 1440×900 | [원본](design-sync-off-1440-5.png) | [앱 화면](app-sync-off-1440-5.png) |
| sync-on-1440 | Linux GPUI · 1440×900 | [원본](design-sync-on-1440-6.png) | [앱 화면](app-sync-on-1440-6.png) |
