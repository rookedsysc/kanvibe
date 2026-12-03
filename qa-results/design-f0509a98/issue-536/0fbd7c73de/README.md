# PR #542 실행 화면과 디자인 비교

구현 `0fbd7c73de2dd05aee873fcc0cb136cf6009ddf7` · 디자인 `f0509a98`

Android 390×844에서 프로젝트 목록과 등록·편집·삭제 화면, 데스크톱 목록, 페어링 화면을 대조했습니다. 프로젝트 편집 창의 폭은 디자인과 같은 356px로 수정됐고 프로젝트별 동작과 입력한 이름도 확인했습니다. Linux GPUI 1440×900에서도 등록 목록과 편집 상태를 비교했습니다.

화면 전체에는 수정할 차이가 남았습니다. Android 데스크톱 목록 위에는 가로 설정 탭이 남아 있고 페어링 화면에서는 하단 탐색이 사라집니다. GPUI 편집은 목록 안에서 열리지만 디자인은 중앙 대화상자입니다. 이 결과를 담당 작업에 반영했습니다. 주소와 포트는 실제 데스크톱 연결에 쓰이는 입력입니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| registry | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-registry-1.png) | [원본](app-registry-1.png) |
| edit | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-edit-2.png) | [원본](app-edit-2.png) |
| register | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-register-3.png) | [원본](app-register-3.png) |
| delete | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-delete-4.png) | [원본](app-delete-4.png) |
| desktops | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-desktops-5.png) | [원본](app-desktops-5.png) |
| pair | Android 15 API 35 profile app surface, emulator-5582, density 160 | [원본](design-pair-6.png) | [원본](app-pair-6.png) |
| registry | Linux x86_64 GPUI/X11 Xvfb, DPR 1 | [원본](design-registry-7.png) | [원본](app-registry-7.png) |
| edit | Linux x86_64 GPUI/X11 Xvfb, DPR 1 | [원본](design-edit-8.png) | [원본](app-edit-8.png) |
