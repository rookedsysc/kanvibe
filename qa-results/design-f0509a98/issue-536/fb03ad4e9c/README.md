# PR #542 실행 화면과 디자인 비교

구현 `fb03ad4e9c99696069c5478e73354817075df57d` · 디자인 `f0509a98`

390×844 Android 앱을 실제 임시 데스크톱과 페어링해 검수했습니다. 보드 서랍의 +가 프로젝트 관리의 등록 버튼과 동일한 중앙 대화상자를 엽니다. 등록한 저장소를 홈 상대 경로로 찾아도 목록과 폴더 안에 ‘이미 등록됨’이 보이고, 이름을 입력한 상태에서도 중복 등록 버튼은 비활성입니다. 설정 → 모바일 연결 → PC 추가 → 뒤로 두 번을 통과했고 네 하단 탭이 유지됐습니다.

등록 창·설정 목록·데스크톱 관리·페어링 화면을 디자인에 대조했습니다. 등록 창의 배치와 설정의 목적지는 일치합니다. 테스트 데스크톱 1대의 이름이 실제 주소로 보이고, 실사용 페어링 폼은 주소와 포트 입력을 제공합니다. Flutter 회귀 테스트 118개와 경로·프로토콜 관련 Rust 테스트 373개가 통과했습니다. SSH 호스트 전환은 자동화 응답으로 검증했습니다.

![디자인과 앱](comparison.jpg)

| 화면 | 실행 환경 | 디자인 | 앱 |
|---|---|---|---|
| home-registered | Android 15 x86_64 · Flutter profile | [원본](design-home-registered-1.png) | [앱 화면](app-home-registered-1.png) |
| runtime-settings-390 | Android 15 x86_64 · Flutter profile | [원본](design-runtime-settings-390-2.png) | [앱 화면](app-runtime-settings-390-2.png) |
| runtime-desktops-390 | Android 15 x86_64 · Flutter profile | [원본](design-runtime-desktops-390-3.png) | [앱 화면](app-runtime-desktops-390-3.png) |
| runtime-pair-390 | Android 15 x86_64 · Flutter profile | [원본](design-runtime-pair-390-4.png) | [앱 화면](app-runtime-pair-390-4.png) |

![등록 상태 확인과 데스크톱 관리](registration-flow.jpg)

[이미 등록된 폴더 안에서 비활성화된 등록 버튼](existing-selected.png)
