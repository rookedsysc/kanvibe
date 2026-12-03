# PR #540 실행 화면과 디자인 비교

구현 `0c178dffc9df8306e52eb2cf2fe001f8b26e4408` · 디자인 `f0509a98`

모바일 320×568·390×844와 데스크톱 1440×900에서 설정 화면을 디자인과 대조했습니다. 모바일 설정은 세로 카테고리 목록이며 모바일 연결은 ‘연결 및 계정’에 있습니다. 양쪽 기기에서 ‘기기 설정’ 항목은 제거됐고 ‘Vim 키 바인딩 켜기’는 일반 설정에 있습니다.

동기화 화면에서 자동 동기화, 간격(1~1,440분), 마지막 동기화와 ‘지금 동기화’가 한 카드에 있고, 검토 결과는 별도 행으로 열립니다. Android에서 자동 동기화를 끈 뒤 수동 동기화를 눌러 완료 시각과 결과를 확인했습니다. 기본 간격은 10분입니다. 제목에 붙는 시스템 여백, 스위치 크기와 버튼 색은 디자인과 차이가 있습니다. Flutter 설정·알림 테스트 114개, GPUI 설정 테스트 22개, 동기화 서비스 테스트 20개가 통과했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| index-390 | Android 15, 390×844 | [원본](design-index-390-1.png) | [앱 화면](app-index-390-1.png) |
| sync-off-390 | Android 15, 390×844 | [원본](design-sync-off-390-2.png) | [앱 화면](app-sync-off-390-2.png) |
| sync-on-390 | Android 15, 390×844 | [원본](design-sync-on-390-3.png) | [앱 화면](app-sync-on-390-3.png) |
| index-320 | Android 15, 320×568 | [원본](design-index-320-4.png) | [앱 화면](app-index-320-4.png) |
| sync-off-320 | Android 15, 320×568 | [원본](design-sync-off-320-5.png) | [앱 화면](app-sync-off-320-5.png) |
| general-1440 | Linux GPUI, 1440×900 | [원본](design-general-1440-6.png) | [앱 화면](app-general-1440-6.png) |
| sync-off-1440 | Linux GPUI, 1440×900 | [원본](design-sync-off-1440-7.png) | [앱 화면](app-sync-off-1440-7.png) |
| sync-on-1440 | Linux GPUI, 1440×900 | [원본](design-sync-on-1440-8.png) | [앱 화면](app-sync-on-1440-8.png) |

[모바일 Vim 설정](android-general-390.png) · [자동 동기화를 끈 상태에서 수동 실행](android-sync-manual-390.png) · [모바일 연결](android-connections-390.png) · [데스크톱 동기화 결과](gpui-review-1440.png)
