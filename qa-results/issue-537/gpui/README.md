# #537 GPUI 데스크톱 검수

Linux Xvfb, 1440 × 900, 한국어 다크 테마. 격리된 홈 디렉터리에서 실제 계정 추가 폼으로 로그인 화면을 열었습니다. 실제 사용자 계정이나 제공자의 온라인 사용량은 사용하지 않았습니다. 계정별 창과 리셋권의 값은 Flutter fixture와 서비스 테스트에서 확인했습니다.

| 화면 | GPUI | 50% 기준 오버레이 |
|---|---|---|
| accounts | [원본](accounts-1440.png) | [비교](accounts-overlay-1440.png) |
| provider | [원본](provider-1440.png) | [비교](provider-overlay-1440.png) |
| connect | [원본](connect-1440.png) | [비교](connect-overlay-1440.png) |
| task | [원본](task-1440.png) | [비교](task-overlay-1440.png) |

참조 커밋은 `c98e4409`입니다. 글꼴, 데이터, 컨트롤 렌더링 차이는 각 오버레이에 남아 있습니다.
