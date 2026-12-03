# #531 GPUI 데스크톱 검수

Linux Xvfb, 1440 × 900, 한국어 다크 테마. 검수용 Claude 명령과 합성 JSONL을 격리된 tmux에서 실행했습니다. 라이브 메시지 렌더링과 아카이브 행 렌더링을 확인한 뒤 촬영했습니다.

| 화면 | GPUI | 50% 기준 오버레이 |
|---|---|---|
| live | [원본](live-1440.png) | [비교](live-overlay-1440.png) |
| tools | [원본](tools-1440.png) | [비교](tools-overlay-1440.png) |
| history | [원본](history-1440.png) | [비교](history-overlay-1440.png) |
| archive | [원본](archive-1440.png) | [비교](archive-overlay-1440.png) |

참조 커밋은 `c98e4409`입니다. 글꼴, 데이터, 컨트롤 렌더링 차이는 각 오버레이에 남아 있습니다.
