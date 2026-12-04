# 네이티브 실행 화면과 디자인 검수

모바일과 데스크톱에서 촬영한 화면을 기준 디자인 `f0509a98`와 대조했습니다. 각 항목에서 디자인 원본, 앱 캡처, 조작 결과와 남은 차이를 확인할 수 있습니다. macOS 단축키와 그래프 성능 자료에는 실제 실행 화면과 측정 원본이 있습니다.

| 이슈 | 검수 대상 | PR | 결과와 캡처 |
|---|---|---|---|
| [#526](https://github.com/rookedsysc/kanvibe/issues/526) | 내비게이션·서랍·오버레이 | [#539](https://github.com/rookedsysc/kanvibe/pull/539) | [원본](issue-526/21e1c54981/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/539#issuecomment-7399138353) |
| [#527](https://github.com/rookedsysc/kanvibe/issues/527) | 복수 필터·정렬 | [#538](https://github.com/rookedsysc/kanvibe/pull/538) | [원본](issue-527/293ebc6f83/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/538#issuecomment-7398237574) |
| [#528](https://github.com/rookedsysc/kanvibe/issues/528) | 칸반 카드·키보드 | [#546](https://github.com/rookedsysc/kanvibe/pull/546) | [원본](issue-528/82168e434c/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/546#issuecomment-7398023987) |
| [#529](https://github.com/rookedsysc/kanvibe/issues/529) | 모바일 리스트·상세 복귀 | [#547](https://github.com/rookedsysc/kanvibe/pull/547) | [원본](issue-529/e97df03c39/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/547#issuecomment-7398099325) |
| [#530](https://github.com/rookedsysc/kanvibe/issues/530) | 작업 탭·pane 터미널 | [#543](https://github.com/rookedsysc/kanvibe/pull/543) | [원본](issue-530/f8afd59c4f/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/543#issuecomment-7399028852) |
| [#531](https://github.com/rookedsysc/kanvibe/issues/531) | 채팅·대화 기록 | [#544](https://github.com/rookedsysc/kanvibe/pull/544) | [원본](issue-531/3843a51664/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/544#issuecomment-7398764520) |
| [#532](https://github.com/rookedsysc/kanvibe/issues/532) | 세션·서브에이전트 그래프 | [#548](https://github.com/rookedsysc/kanvibe/pull/548) | [원본](issue-532/9db1f6a116/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/548#issuecomment-7399198289) |
| [#533](https://github.com/rookedsysc/kanvibe/issues/533) | 키보드 중앙 정렬·1,000노드 성능 | [#549](https://github.com/rookedsysc/kanvibe/pull/549) | [원본](issue-533/abb4bc3213/android/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/549#issuecomment-7399090609) |
| [#534](https://github.com/rookedsysc/kanvibe/issues/534) | 모바일·데스크톱 설정 | [#540](https://github.com/rookedsysc/kanvibe/pull/540) | [원본](issue-534/3446b64dce/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/540#issuecomment-7398884500) |
| [#535](https://github.com/rookedsysc/kanvibe/issues/535) | 데스크톱 단축키·모바일 콤보 | [#545](https://github.com/rookedsysc/kanvibe/pull/545) | [원본](issue-535/d6d6dc248f/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/545#issuecomment-7398305458) |
| [#536](https://github.com/rookedsysc/kanvibe/issues/536) | 프로젝트 등록·데스크톱 관리 | [#542](https://github.com/rookedsysc/kanvibe/pull/542) | [원본](issue-536/fb03ad4e9c/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/542#issuecomment-7399247171) |
| [#537](https://github.com/rookedsysc/kanvibe/issues/537) | 계정별 사용량·리셋권 | [#541](https://github.com/rookedsysc/kanvibe/pull/541) | [원본](issue-537/88dbdc89cf/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/541#issuecomment-7397967679) |
| [#550](https://github.com/rookedsysc/kanvibe/issues/550) | macOS 창 닫기·단축키 | [#552](https://github.com/rookedsysc/kanvibe/pull/552) | [원본](issue-550/6b5bf43897/macos-47230672379/README.md) · [검수 코멘트](https://github.com/rookedsysc/kanvibe/pull/552#issuecomment-7396201467) |

## 세션 그래프 동시 부하

60초 동안 1,000개 노드에 출력을 갱신하면서 키보드 탐색을 수행했습니다. Flutter와 GPUI가 제공하는 프레임·입력 지표의 정의가 달라 각 행에 계측 지점을 표시했습니다.

| 환경 | 최대 중심 오차 X / Y | 프레임 p95 | 입력에서 포커스 표시까지 p95 | 대응 입력 |
|---|---:|---:|---:|---:|
| [Android 15 에뮬레이터](issue-533/abb4bc3213/android/README.md) | 0 / 0px | 22.142ms, vsync→래스터 | 42.982ms, 래스터 완료 | 292/298 |
| [Linux GPUI, 가상 Wayland](issue-533/a5684b6f2d/README.md) | 0.5 / 0.5px | 42.871ms, 콜백 간격 | 37.294ms, paint | 300/300 |
| [macOS GPUI, Apple M1 VM](issue-533/a5684b6f2d/macos-foreground/README.md) | 0.5 / 0.5px | 18.577ms, 콜백 간격 | 17.509ms, paint | 189/300 |

각 축 1px 이내의 중심 정렬을 확인했습니다. 동시 부하에서는 세 환경 모두 16.7ms 프레임 목표를 초과했습니다. macOS 입력 p95는 대응된 표본에 한정됩니다. 5분간 프로세스 RSS는 Android에서 0.83MiB, Linux에서 19.68MiB, macOS에서 119.64MiB 증가했습니다.

## 검수 범위

모바일은 Android 15 에뮬레이터에서 실행했습니다. #529와 #531은 캡처 후 테스트 코드만 수정했으며 각 PR 코멘트에 촬영 커밋을 기록했습니다. #550의 Cmd+Shift+W는 미국 영문·한국어 두벌식으로 보드 및 작업 터미널에서 검증했습니다. Cmd+Shift+R의 새로고침 대상은 미결정입니다.
