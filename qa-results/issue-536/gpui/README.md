# #536 GPUI 데스크톱 검수

Linux Xvfb, 1440 × 900, 한국어 다크 테마. 검수 전용 로컬 데이터베이스에서 등록, 삭제 확인, 데스크톱 연결 설정과 일회성 코드 발급을 열었습니다. 촬영 후 코드를 즉시 폐기했고 공개 이미지에서는 값을 가렸습니다.

| 화면 | GPUI | 50% 기준 오버레이 |
|---|---|---|
| registry | [원본](registry-1440.png) | [비교](registry-overlay-1440.png) |
| register | [원본](register-1440.png) | [비교](register-overlay-1440.png) |
| delete | [원본](delete-1440.png) | [비교](delete-overlay-1440.png) |
| desktops | [원본](desktops-1440.png) | [비교](desktops-overlay-1440.png) |
| pair | [원본](pair-1440.png) | [비교](pair-overlay-1440.png) |

참조 커밋은 `c98e4409`입니다. 글꼴, 데이터, 컨트롤 렌더링 차이는 각 오버레이에 남아 있습니다.
