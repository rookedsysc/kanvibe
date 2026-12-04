# PR #548 실행 화면과 디자인 비교

구현 `8b3266cee2826dbf3ded993197441464a2d2a760` · 디자인 `f0509a98`

Android 15 프로필 빌드(390×844)에서 전체 세션, 활동, 자식 세션, 작업 상세의 네 화면을 디자인과 대조했습니다. 전체 세션에는 실행 중 3개와 대기 중 1개가 표시됐고, 대기 필터를 직접 누르면 처음에 보이지 않던 디자인 시스템 작업의 Claude pane `%4`를 볼 수 있었습니다. 하단 탭 네 개와 Codex 카드 244×420dp를 확인했습니다. 자식 카드의 높이와 표시 내용, 작업 상세 헤더, Android 시스템 영역 45dp는 디자인과 차이가 있습니다.

구현 `8b3266ce`에서 세션 테스트 12개, 대상 정적 분석, Android 프로필 빌드와 Maestro 필터 검증 1개가 통과했습니다. 같은 Rust 변경의 AI 테스트 530개, 보드·상세 테스트 297개와 그래프 서비스 테스트 1개가 통과했습니다. [대기 필터 화면과 실행 동영상](https://github.com/rookedsysc/kanvibe/tree/9edfa169/qa-results/issue-532/android)

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| canvas | Android 15, 390 × 844 | [원본](design-canvas-1.png) | [앱 화면](app-canvas-1.png) |
| activity | Android 15, 390 × 844 | [원본](design-activity-2.png) | [앱 화면](app-activity-2.png) |
| child | Android 15, 390 × 844 | [원본](design-child-3.png) | [앱 화면](app-child-3.png) |
| task | Android 15, 390 × 844 | [원본](design-task-4.png) | [앱 화면](app-task-4.png) |
