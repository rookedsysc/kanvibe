# PR #543 실행 화면과 디자인 비교

구현 `f8afd59c4f39c03b3bd23f1252cab92e52dde6c5` · 디자인 `f0509a98`

Android 15의 390×844 화면에서 끊어진 pane 링크, 세션에서 터미널 열기, 닫기 확인·취소·완료를 차례로 검수했습니다. 상단 작업 탭, 그 아래 창과 pane 두 줄, 하단 명령 입력과 네 가지 목적지가 디자인과 같은 순서입니다. 비교 이미지에서 앱의 시스템 상단 여백과 키보드 버튼, 테스트용 두 번째 창의 이름·출력은 디자인과 다릅니다. 닫기를 취소하면 같은 bash pane이 보이고 닫으면 첫 번째 Codex pane이 다시 보입니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| session-pane-390 | Android 15 x86_64 · Flutter profile · 데모 연결 | [원본](design-session-pane-390-1.png) | [앱 화면](app-session-pane-390-1.png) |

별도 인증된 WebSocket 연결과 실제 tmux 두 세션에서도 확인했습니다. 등록된 작업의 두 번째 창만 닫혔습니다. 다른 세션의 창 요청에는 `pane-not-found`, 마지막 창에는 `last-tab`이 반환됐고 실제 tmux에 두 세션의 창이 각각 하나씩 남았습니다. 모바일 화면은 지정한 pane·응답을 주입한 프로필 앱에서 촬영했습니다. Flutter 전체 906개와 Rust 1,601개가 통과했습니다.

![닫기 순서](window-close/flow.jpg)

[Android 화면 녹화](window-close/session-route.mp4) · [실제 tmux 및 WebSocket 응답](window-close/result.json) · [전환한 pane 순서](window-close/pane-order.txt)
