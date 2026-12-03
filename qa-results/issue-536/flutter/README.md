# #536 Flutter 화면 검수

390 × 844 논리 픽셀, DPR 1, 한국어 다크 테마. Flutter 위젯 테스트가 실제 화면을 렌더링하며 네트워크와 저장 데이터에 검수용 응답을 사용합니다.

각 원본 옆에 기준 이미지와 50%로 합성한 비교 이미지를 첨부합니다. 기준 커밋은 `c98e4409a62723b02b44fd3384457685193d6339`입니다.

| 화면 | Flutter | 기준 오버레이 |
|---|---|---|
| registry | [원본](registry-390.png) | [비교](registry-overlay-390.png) |
| register | [원본](register-390.png) | [비교](register-overlay-390.png) |
| delete | [원본](delete-390.png) | [비교](delete-overlay-390.png) |
| desktops | [원본](desktops-390.png) | [비교](desktops-overlay-390.png) |
| pair | [원본](pair-390.png) | [비교](pair-overlay-390.png) |

분기 별 fixture의 실제 내용, 플랫폼 글꼴과 플랫폼별 컨트롤 차이가 포함됩니다. 전체 픽셀 일치 판정은 별도입니다.
