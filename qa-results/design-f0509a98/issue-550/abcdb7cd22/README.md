# PR #552 네이티브 화면 비교

구현 `abcdb7cd2234c070de62b3baa4a7e60aeb0cbe9d` · 디자인 `f0509a98`

보드와 터미널에서 포커스된 창만 닫히는 동작을 확인했습니다. Linux X11에서 macOS와 Linux 키 매핑을 각각 실행했습니다. 단축키 입력 전에는 두 창이 열려 있고, 입력 후에는 왼쪽 창이 유지됩니다. 실제 AppKit 메뉴와 한글 IME는 미검증입니다. Cmd+Shift+R의 새로고침 동작은 이슈에서 결정 대기 중입니다. 아래 첫 두 행은 디자인·앱 비교이며 뒤 두 행은 네이티브 실행 전·후입니다.

![디자인과 실행 화면 비교](comparison.jpg)

[board-before.png](board-before.png) · [board-after.png](board-after.png) · [terminal-before.png](terminal-before.png) · [terminal-after.png](terminal-after.png) · [board-1440.png](board-1440.png) · [terminal-1440.png](terminal-1440.png)
