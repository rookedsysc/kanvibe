# PR #546 실행 화면과 디자인 비교

구현 `c951773c9868d49c9df2479a5dd3a06817a4b029` · 디자인 `f0509a98`

Android에서 실제 보드를 열고 ‘할 일’과 ‘진행 중’ 각각의 열에서 작업 생성을 실행했습니다. 칸반 카드의 제목·프로젝트·브랜치·상태, 두 열의 경계, 네 개의 하단 메뉴를 확인했습니다. 생성 대화상자는 시작한 열의 상태를 유지하고, 390dp에서 폭 356dp·높이 658dp로 디자인의 356×657.5dp와 가깝습니다.

대화상자 안은 차이가 큽니다. 디자인의 취소·만들기 버튼은 한 줄이지만 앱에서는 취소 아래에 전체 너비 버튼이 뜹니다. 입력 높이와 라벨 배치, 일부 카드 배지와 말줄임도 다릅니다. 이 부분은 추가 수정 대상으로 넘겼습니다. ‘진행 중’은 디자인에서도 같은 상태를 선택해 비교했습니다. 실제 화면은 테스트용 데이터가 있는 Android 에뮬레이터에서 촬영했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| cards | Android 15, Flutter profile, 390dp | [원본](design-cards-1.png) | [앱 화면](app-cards-1.png) · [시스템 바 포함](device-cards-1.png) |
| create | Android 15, Flutter profile, 390dp | [원본](design-create-2.png) | [앱 화면](app-create-2.png) · [시스템 바 포함](device-create-2.png) |
| create-progress | Android 15, Flutter profile, 390dp | [원본](design-create-progress-3.png) | [앱 화면](app-create-progress-3.png) · [시스템 바 포함](device-create-progress-3.png) |
