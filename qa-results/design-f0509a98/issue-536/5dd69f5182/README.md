# PR #542 실행 화면과 디자인 비교

구현 `5dd69f5182d0ab7c6444de260553d6a57c967881` · 디자인 `f0509a98`

390×844 Android 15 기본 앱에 실제 임시 데스크톱을 페어링해 설정·데스크톱 목록·추가 폼에서 하단 4탭이 유지되는 것을 확인했습니다. 시스템 뒤로 가기로 데스크톱 목록, 설정 인덱스로 차례로 돌아왔습니다. fixture에서도 세 화면의 하단 탭 각각이 y791, 높이 53px로 확인됐습니다. GPUI에서 프로젝트 편집 모달의 바깥 사각형은 참조와 같은 (485,314), 470×272px입니다. 입력 검증과 DB 저장을 확인했습니다. 운영 입력 폼의 주소·포트와 아이콘 기능은 디자인 예시에 없는 제품 요구입니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| settings | Android 15 · 390×844 · 일반 앱과 임시 데스크톱 실페어링 | [원본](design-settings-1.png) | [앱 화면](app-settings-1.png) · [시스템 바 포함](device-settings-1.png) |
| desktops | Android 15 · 390×844 · 일반 앱과 임시 데스크톱 실페어링 | [원본](design-desktops-2.png) | [앱 화면](app-desktops-2.png) · [시스템 바 포함](device-desktops-2.png) |
| pair | Android 15 · 390×844 · 일반 앱과 임시 데스크톱 실페어링 | [원본](design-pair-3.png) | [앱 화면](app-pair-3.png) · [시스템 바 포함](device-pair-3.png) |
| registry | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-registry-4.png) | [앱 화면](app-registry-4.png) |
| edit | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-edit-5.png) | [앱 화면](app-edit-5.png) |
| register | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-register-6.png) | [앱 화면](app-register-6.png) |
| registry | Linux x86_64 GPUI/X11 Xvfb, DPR 1 | [원본](design-registry-7.png) | [앱 화면](app-registry-7.png) |
| edit | Linux x86_64 GPUI/X11 Xvfb, DPR 1 | [원본](design-edit-8.png) | [앱 화면](app-edit-8.png) |
| delete | Linux x86_64 GPUI/X11 Xvfb, DPR 1 | [원본](design-delete-9.png) | [앱 화면](app-delete-9.png) |
