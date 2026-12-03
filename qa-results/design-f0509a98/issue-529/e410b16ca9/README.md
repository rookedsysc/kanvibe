# PR #547 실행 화면과 디자인 비교

구현 `e410b16ca94b5b6ab77eedd48f3ab6f53bbf003d` · 디자인 `f0509a98`

320dp·390dp Android에서 리스트가 한 화면을 차지하고 작업을 열면 상세 화면으로 전환되는 것을 확인했습니다. 320dp에서도 ‘리스트’ 제목이 보이고, 브랜치 검색 후 뒤로 가기와 키보드 닫기도 동작했습니다. 390dp의 필터 결과는 한 행으로 좁혀졌습니다. Flutter 보드·상세 테스트 399개와 두 Maestro 경로가 통과했습니다.

이 커밋의 모바일 하단에는 알림을 포함해 다섯 탭이 남아 있습니다. 디자인의 네 탭과 작업 상세의 터미널 도크를 이 PR에도 통합하도록 되돌려 보냈습니다. 데스크톱 1440px 캡처는 기존 Linux GPUI 빌드에서 찍혔고 이번 수정은 Flutter 리스트 헤더에만 적용됐습니다. 원본 표에 각 촬영 커밋을 구분했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| split 320 | Android emulator | [원본](design-split-320-1.png) | [앱 화면](app-split-320-1.png) · [시스템 바 포함](device-split-320-1.png) |
| hidden 320 | Android emulator | [원본](design-hidden-320-2.png) | [앱 화면](app-hidden-320-2.png) · [시스템 바 포함](device-hidden-320-2.png) |
| split 390 | Android emulator | [원본](design-split-390-3.png) | [앱 화면](app-split-390-3.png) · [시스템 바 포함](device-split-390-3.png) |
| hidden 390 | Android emulator | [원본](design-hidden-390-4.png) | [앱 화면](app-hidden-390-4.png) · [시스템 바 포함](device-hidden-390-4.png) |
| search 390 | Android emulator | [원본](design-search-390-5.png) | [앱 화면](app-search-390-5.png) · [시스템 바 포함](device-search-390-5.png) |
| split 1440 | Linux GPUI · 촬영 커밋 `8282e33e74` | [원본](design-split-1440-6.png) | [앱 화면](app-split-1440-6.png) |
| hidden 1440 | Linux GPUI · 촬영 커밋 `8282e33e74` | [원본](design-hidden-1440-7.png) | [앱 화면](app-hidden-1440-7.png) |
| search 1440 | Linux GPUI · 촬영 커밋 `8282e33e74` | [원본](design-search-1440-8.png) | [앱 화면](app-search-1440-8.png) |
