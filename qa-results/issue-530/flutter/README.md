# #530 Flutter 화면 검수

390 × 844 논리 픽셀, DPR 1, 한국어 다크 테마. Flutter 위젯 테스트가 실제 화면을 렌더링하며 네트워크와 저장 데이터에 검수용 응답을 사용합니다.

각 원본 옆에 기준 이미지와 50%로 합성한 비교 이미지를 첨부합니다. 기준 커밋은 `c98e4409a62723b02b44fd3384457685193d6339`입니다.

| 화면 | Flutter | 기준 오버레이 |
|---|---|---|
| terminal | [원본](terminal-390.png) | [비교](terminal-overlay-390.png) |
| overview | [원본](overview-390.png) | [비교](overview-overlay-390.png) |
| pr | [원본](pr-390.png) | [비교](pr-overlay-390.png) |
| changes | [원본](changes-390.png) | [비교](changes-overlay-390.png) |
| hooks | [원본](hooks-390.png) | [비교](hooks-overlay-390.png) |

390px에서 터미널 표면은 (0, 110), 390 × 681px이며 기준 네 좌표와 일치합니다. 하단 내비게이션의 상단은 y=792px입니다. 320 × 568에서는 표면이 y=515px에서 끝나고 내비게이션이 y=516px에서 시작합니다.

분기 별 fixture의 실제 내용, 플랫폼 글꼴과 플랫폼별 컨트롤 차이가 포함됩니다. 전체 픽셀 일치 판정은 별도입니다.
