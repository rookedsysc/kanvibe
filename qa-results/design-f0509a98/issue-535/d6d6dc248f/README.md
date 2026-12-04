# PR #545 실행 화면과 디자인 비교

구현 `d6d6dc248fa29b9ce86b3cab312404da6f6523cc` · 디자인 `f0509a98`

320×568과 390×844 Android에서 tmux·zellij·herdr·terminal 선택지가 이제 한 줄에 들어갑니다. 콤보 편집 화면에서 Ctrl과 r을 골라 저장하고, 실제 tmux 터미널의 콤보 버튼을 눌러 셸 기록 검색이 열린 것을 두 폭에서 확인했습니다. 390px 밝은 테마에서도 같은 동작이 통과했습니다. Linux GPUI에서는 키보드 단축키 목록, 직접 입력, 충돌 안내, 실제 키 녹화를 확인했습니다. 데스크톱 Vim 토글은 일반 설정에 있습니다.

실행한 소스는 `d6d6dc24`입니다. 관련 Flutter 테스트 49개, GPUI 단축키 테스트 27개가 통과했습니다. 비교판에서 Android의 시스템 바와 스위치 색, 입력 필드 높이 및 일부 간격은 디자인과 차이가 있습니다. 320px 편집 디자인은 동일한 디자인 원본을 해당 크기로 렌더링했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| terminal-combos-catalog-390-dark | Android 15 x86_64 profile APK | [원본](design-terminal-combos-catalog-390-dark-1.png) | [앱 화면](app-terminal-combos-catalog-390-dark-1.png) |
| terminal-combos-record-390-dark | Android 15 x86_64 profile APK | [원본](design-terminal-combos-record-390-dark-2.png) | [앱 화면](app-terminal-combos-record-390-dark-2.png) |
| terminal-combos-catalog-320-dark | Android 15 x86_64 profile APK | [원본](design-terminal-combos-catalog-320-dark-3.png) | [앱 화면](app-terminal-combos-catalog-320-dark-3.png) |
| terminal-combos-record-320-dark | Android 15 x86_64 profile APK | [원본](design-terminal-combos-record-320-dark-4.png) | [앱 화면](app-terminal-combos-record-320-dark-4.png) |
| GPUI catalog | Linux GPUI/X11 | [원본](design-GPUI-catalog-5.png) | [앱 화면](app-GPUI-catalog-5.png) |
| GPUI record | Linux GPUI/X11 | [원본](design-GPUI-record-6.png) | [앱 화면](app-GPUI-record-6.png) |
| GPUI conflict | Linux GPUI/X11 | [원본](design-GPUI-conflict-7.png) | [앱 화면](app-GPUI-conflict-7.png) |
| GPUI captured-chord | Linux GPUI/X11 | [원본](design-GPUI-captured-chord-8.png) | [앱 화면](app-GPUI-captured-chord-8.png) |
