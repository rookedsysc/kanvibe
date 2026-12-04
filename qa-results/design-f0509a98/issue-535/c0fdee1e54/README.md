# PR #545 실행 화면과 디자인 비교

구현 `c0fdee1e54b0858353fa68bc9296af82aef35f52` · 디자인 `f0509a98`

Android 390×844에서 설정 → 터미널 콤보 → tmux로 이동해 Ctrl+r 조합을 직접 만들었습니다. 폼을 다시 열어 저장된 값이 복원되는지 확인하고 실제 터미널 입력 바에서 콤보를 눌렀습니다. 연결한 tmux pane이 Bash의 역방향 기록 검색에 들어갔습니다. Linux GPUI에서는 직접 입력·키 녹화와 이미 쓰는 조합의 충돌 안내를 확인했습니다.

비교한 구현은 c0fdee1e54, 디자인은 f0509a98입니다. 설정 목록과 편집 화면 모두 하단 칸반·리스트·세션·설정 탭을 유지합니다. 네이티브의 모바일 세션 선택은 분리된 칩이고, 미리보기 키 영역의 구분선과 일부 행 높이·배경색, 편집 특수 키 줄바꿈도 디자인과 달라 수정 대상으로 전달했습니다. 데스크톱 녹화 창은 기준보다 약 28px 낮습니다. Flutter 기능 테스트 48개, Rust 단축키·설정·라우팅 테스트 91개가 통과했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| mobile-catalog-390 | Android 15 profile · 390×844 · 저장한 tmux 콤보 | [원본](design-mobile-catalog-390-1.png) | [앱 화면](app-mobile-catalog-390-1.png) |
| mobile-record-390 | Android 15 profile · 390×844 · 저장한 tmux 콤보 | [원본](design-mobile-record-390-2.png) | [앱 화면](app-mobile-record-390-2.png) |
| GPUI catalog | Linux GPUI/X11 | [원본](design-GPUI-catalog-3.png) | [앱 화면](app-GPUI-catalog-3.png) |
| GPUI record | Linux GPUI/X11 | [원본](design-GPUI-record-4.png) | [앱 화면](app-GPUI-record-4.png) |
| GPUI conflict | Linux GPUI/X11 | [원본](design-GPUI-conflict-5.png) | [앱 화면](app-GPUI-conflict-5.png) |

[기기 캡처 중 실제 입력 바와 소프트 키보드 영역](terminal-bar-keyboard.png) · [Ctrl+r 전달 결과](terminal-check.json)
