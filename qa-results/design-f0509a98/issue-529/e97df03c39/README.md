# PR #547 실행 화면과 디자인 비교

구현 `e97df03c39776f2761bc85728f1f1168cf704daa` · 디자인 `f0509a98`

320×568과 390×844의 Android 목록에서 첫 진행 중 표시선이 디자인과 정확히 같은 색(#b99846)과 세로 위치(y207~353)로 그려졌습니다. 두 폭 모두 스크롤 후 상세에 들어갔다 돌아오면 표시선 위치 차이는 0px였습니다. 검색 결과와 복귀 화면에 Hook 설치 실패 배너가 나타나지 않았습니다. 1024px·1440px Linux GPUI에서도 어두운 테마의 다섯 상태 표시선 색을 원본 픽셀로 확인했습니다. 밝은 테마에서는 Android 다섯 상태와 GPUI 진행 중 표시선의 색을 확인했습니다. Android 390의 일부 배경 픽셀과 데스크톱 상세 헤더·상태 배지는 디자인과 차이가 있습니다.

촬영한 앱은 `e97df03c`입니다. 이후 테스트 기대 순서를 디자인에 맞춘 `c2a831e5`에서 Flutter 전체 914개와 GPUI 목록 단위 10개·통합 25개가 통과했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| split 320 | Android emulator | [원본](design-split-320-1.png) | [앱 화면](app-split-320-1.png) · [시스템 바 포함](device-split-320-1.png) |
| hidden 320 | Android emulator | [원본](design-hidden-320-2.png) | [앱 화면](app-hidden-320-2.png) · [시스템 바 포함](device-hidden-320-2.png) |
| search 320 | Android emulator | [원본](design-search-320-3.png) | [앱 화면](app-search-320-3.png) · [시스템 바 포함](device-search-320-3.png) |
| split 390 | Android emulator | [원본](design-split-390-4.png) | [앱 화면](app-split-390-4.png) · [시스템 바 포함](device-split-390-4.png) |
| hidden 390 | Android emulator | [원본](design-hidden-390-5.png) | [앱 화면](app-hidden-390-5.png) · [시스템 바 포함](device-hidden-390-5.png) |
| search 390 | Android emulator | [원본](design-search-390-6.png) | [앱 화면](app-search-390-6.png) · [시스템 바 포함](device-search-390-6.png) |
| split 1024 | Linux GPUI | [원본](design-split-1024-7.png) | [앱 화면](app-split-1024-7.png) · [시스템 바 포함](device-split-1024-7.png) |
| hidden 1024 | Linux GPUI | [원본](design-hidden-1024-8.png) | [앱 화면](app-hidden-1024-8.png) · [시스템 바 포함](device-hidden-1024-8.png) |
| search 1024 | Linux GPUI | [원본](design-search-1024-9.png) | [앱 화면](app-search-1024-9.png) · [시스템 바 포함](device-search-1024-9.png) |
| split 1440 | Linux GPUI | [원본](design-split-1440-10.png) | [앱 화면](app-split-1440-10.png) · [시스템 바 포함](device-split-1440-10.png) |
| hidden 1440 | Linux GPUI | [원본](design-hidden-1440-11.png) | [앱 화면](app-hidden-1440-11.png) · [시스템 바 포함](device-hidden-1440-11.png) |
| search 1440 | Linux GPUI | [원본](design-search-1440-12.png) | [앱 화면](app-search-1440-12.png) · [시스템 바 포함](device-search-1440-12.png) |
