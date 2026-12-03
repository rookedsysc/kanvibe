# #530 GPUI 데스크톱 검수

Linux Xvfb, 1440 × 900, 한국어 다크 테마. 작업 도크 5개 화면은 실제 격리된 tmux 세션과 작업 데이터를 사용합니다. 터미널 영역은 (213, 83), 1223×814 논리 픽셀로 기준 네 좌표와 일치합니다.

| 화면 | GPUI | 50% 기준 오버레이 |
|---|---|---|
| terminal | [원본](terminal-1440.png) | [비교](terminal-overlay-1440.png) |
| overview | [원본](overview-1440.png) | [비교](overview-overlay-1440.png) |
| pr | [원본](pr-1440.png) | [비교](pr-overlay-1440.png) |
| changes | [원본](changes-1440.png) | [비교](changes-overlay-1440.png) |
| hooks | [원본](hooks-1440.png) | [비교](hooks-overlay-1440.png) |

참조 커밋은 `c98e4409`입니다. 글꼴, 데이터, 컨트롤 렌더링 차이는 각 오버레이에 남아 있습니다.
