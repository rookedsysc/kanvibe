### macOS 네이티브 검증

macOS 15.8.2에서 미국 영문·한국어 두벌식 입력으로 보드와 터미널에 실제 Cmd+Shift+W를 보냈습니다. 포커스된 창이 닫혔고, 두 창을 연 경우 기존 창이 남았습니다. 터미널 pane도 유지됐습니다. Window → Close Window의 AppKit 접근성 값은 `W, 1`로 읽혔습니다. 한국어 입력을 활성화한 뒤에도 각 화면에서 닫힌 것을 확인했습니다.

검증한 구현은 `abcdb7cd22`입니다. [macOS 실행 기록](https://github.com/rookedsysc/kanvibe/actions/runs/47226400342)

![네이티브 캡처](comparison.jpg)

[입력 소스·창 ID·메뉴 속성](gui-results.json) · [macOS 버전](platform.txt)

[Board before close](origin-board-before.png) · [Terminal before close](origin-terminal-before.png) · [Second window before close](origin-two-windows-focused.png) · [Window menu in US input](origin-window-menu.png) · [Board in Korean input](korean-board-before.png) · [Terminal in Korean input](korean-terminal-before.png) · [Window menu in Korean input](korean-window-menu.png)
