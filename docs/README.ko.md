<!-- docs-site/scripts/generate-readme.mjs가 만든 파일입니다. 직접 고치지 말고 docs-site 홈 문구를 고친 뒤 다시 실행하세요. -->

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../public/branding/kanvibe-logo-light.png">
  <img src="../public/branding/kanvibe-logo.png" alt="KanVibe" width="320" height="87">
</picture>

<sub>TERMINAL-FIRST KANBAN FOR AI CODING AGENTS</sub>

# 터미널은 그대로,<br>작업은 칸반으로.

KanVibe는 tmux, zellij, Herdr 세션 위에 칸반 보드를 얹습니다. 작업마다 브랜치와 git worktree, 터미널 세션을 하나씩 묶고, Claude Code나 Codex 같은 CLI는 쓰던 터미널에서 그대로 실행합니다. 가벼운 Rust 네이티브 앱이고, 보드부터 터미널까지 키보드로 오갑니다.

[설치](#설치) · [문서](https://kanvibe.rookedsysc.com/ko) · [기여하기](#open-source)

<sub>Rust + GPUI 네이티브 앱 · AGPL-3.0 오픈소스 · macOS · Linux</sub>

[EN](../README.md) | [ZH](./README.zh.md)

</div>

<img src="../docs-site/public/screenshots/board.png" alt="할 일부터 완료까지 다섯 열로 작업 카드가 놓인 KanVibe 칸반 보드" width="100%">

---

## 설치

```bash
# macOS
brew install --cask rookedsysc/kanvibe/kanvibe

# Linux (Debian·Ubuntu): Releases에서 받은 .deb
sudo apt install ./kanvibe_<version>_amd64.deb
```

다른 Linux 배포판은 [Releases](https://github.com/rookedsysc/kanvibe/releases)의 `tar.gz`를 풀어 `bin/kanvibe`를 실행합니다.

---

<sub>01 · BOARD</sub>

## 작업 하나에 카드 하나, 브랜치 하나.

브랜치 이름을 넣어 카드를 만들면 KanVibe가 git worktree를 만들고, 고른 세션 종류로 터미널을 엽니다. 에이전트가 일하는 동안 카드는 에이전트 hook을 따라 스스로 열을 옮깁니다.

| | |
| --- | --- |
| **열** | 할 일 · 진행 중 · 대기 중 · 검토 중 · 완료 |
| **카드** | 프로젝트, 브랜치, 세션 종류, 실행 중인 에이전트, PR, 우선순위 |
| **상태** | Claude Code, Codex, Gemini CLI, OpenCode의 hook이 카드를 진행 중, 대기 중, 검토 중으로 옮깁니다 |
| **머신** | 로컬 프로젝트와 SSH 호스트의 프로젝트를 같은 보드에 |

---

<sub>02 · TASK LIST + TERMINAL</sub>

## 작업 목록은 왼쪽에, 터미널은 오른쪽에.

보드로 돌아가지 않고 다음 작업으로 넘어갑니다. 왼쪽 목록에서 작업을 고르면 오른쪽 터미널이 그 작업의 세션으로 바뀝니다.

[![왼쪽 작업 목록과 오른쪽에 선택한 작업의 터미널이 열린 화면](../docs-site/public/videos/worktree-view-arrow-keys.jpg)](../docs-site/public/videos/worktree-view-arrow-keys.mp4)

<sub>이미지를 누르면 영상이 재생됩니다</sub>

| | |
| --- | --- |
| **이동** | ↑ ↓로 작업을 고르고 Enter로 터미널에 포커스 |
| **검색** | 빠른 검색으로 완료된 작업까지 찾아 바로 열기 |
| **상세** | 작업 상세 화면에서도 왼쪽 사이드바에 같은 목록 |

---

<sub>03 · NOTIFICATIONS</sub>

## 알림 센터만 보고 있으면 됩니다.

에이전트를 여러 작업에 돌려 두고 알림 센터를 봅니다. 답을 기다리거나 일을 끝낸 작업이 알림으로 오고, 알림을 열면 그 작업의 터미널에서 알림을 보낸 pane이 바로 열립니다. 알림 버튼과 사용량은 보드와 상세 화면 어디서나 상단에 있습니다.

[![알림 센터를 열고 Enter로 알림을 보낸 Claude pane으로 이동하는 화면](../docs-site/public/videos/notification-open.jpg)](../docs-site/public/videos/notification-open.mp4)

<sub>이미지를 누르면 영상이 재생됩니다</sub>

| | |
| --- | --- |
| **알림** | 프로젝트와 브랜치, 머신(로컬이나 SSH 호스트), 바뀐 상태, 작업 설명, 에이전트의 마지막 답변 |
| **이동** | Enter로 그 작업의 탭과 pane으로, Shift+Enter로 새 창에서. Space는 읽음만 표시 |
| **배지** | 읽지 않은 알림 수가 칸반 카드와 작업 목록에 붙습니다 |
| **사용량** | 상단에 Claude와 Codex의 5시간 사용량이 늘 보이고, 누르면 계정별 상세로 |

---

<sub>04 · TERMINAL FIRST</sub>

## 쓰던 멀티플렉서를 그대로 씁니다.

KanVibe는 자체 터미널 세계를 만들지 않습니다. 작업 세션은 tmux, zellij, Herdr의 진짜 세션이고, 앱을 닫아도 계속 돌아갑니다. 같은 세션에 평소 쓰는 터미널로 붙어도 됩니다.

<table>
<tr>
<td width="33%" valign="top"><img src="../docs-site/public/screenshots/session-tmux.png" alt="tmux 세션을 pane 두 개로 나눈 작업 터미널" width="100%"><h3>tmux</h3>

tmux window와 KanVibe 탭이 양쪽으로 맞춰집니다. 밖에서 `tmux new-window`로 연 창도 탭 바에 나타납니다.

</td>
<td width="33%" valign="top"><img src="../docs-site/public/screenshots/session-zellij.png" alt="zellij 세션을 연 작업 터미널" width="100%"><h3>zellij</h3>

zellij 탭이 KanVibe 탭이 됩니다. 분할한 pane도 그대로 보입니다.

</td>
<td width="33%" valign="top"><img src="../docs-site/public/screenshots/session-herdr.png" alt="Herdr workspace를 연 작업 터미널" width="100%"><h3>Herdr</h3>

기본 세션 종류입니다. 작업마다 workspace를 만들고, `herdr session attach kanvibe`로 다른 터미널에서 같은 workspace를 엽니다.

</td>
</tr>
</table>

[![KanVibe 밖에서 tmux new-window로 만든 창이 KanVibe 탭 바에 나타나는 화면](../docs-site/public/videos/tmux-window-sync.jpg)](../docs-site/public/videos/tmux-window-sync.mp4)

<sub>이미지를 누르면 영상이 재생됩니다</sub>

| | |
| --- | --- |
| **CLI** | 터미널에서 실행되는 CLI는 모두 그대로 씁니다. 상태 hook은 Claude Code, Codex, Gemini CLI, OpenCode에 자동 설치 |
| **plain** | 멀티플렉서 없이 KanVibe가 셸을 직접 띄우는 terminal 세션도 고를 수 있습니다 |
| **SSH** | SSH 호스트의 프로젝트도 그 호스트의 세션으로 엽니다 |

---

<sub>05 · PANE CHAT</sub>

## 터미널 속 CLI와 채팅 화면으로.

pane에서 실행 중인 Claude Code, Codex, Gemini CLI, OpenCode의 대화를 채팅 화면으로 읽고, 그 CLI에 메시지를 보냅니다. 터미널은 그대로 남아 있어 언제든 돌아갈 수 있습니다.

[![pane 채팅에서 메시지를 보내고 답을 받는 화면](../docs-site/public/videos/pane-chat-send.jpg)](../docs-site/public/videos/pane-chat-send.mp4)

<sub>이미지를 누르면 영상이 재생됩니다</sub>

| | |
| --- | --- |
| **도구** | 명령 실행과 파일 수정은 접히는 카드로, 실패는 빨간 표시로 |
| **입력** | 사진·파일 첨부, 모델 선택, 응답 중단 |
| **new chat** | 터미널 없이 Claude·Codex 대화 탭을 열고, 파일 쓰기와 명령 실행을 카드에서 승인 |

---

<sub>06 · KEYBOARD</sub>

## 단축키 하나, 또는 팔레트 한 줄.

단축키로 하는 일은 모두 커맨드 팔레트에도 있고, 팔레트는 지금 지정된 키를 함께 보여 줍니다.

<img src="../docs-site/public/screenshots/command-palette.png" alt="명령과 지정된 단축키가 함께 보이는 커맨드 팔레트" width="100%">

| | |
| --- | --- |
| <kbd>Mod</kbd> + <kbd>Alt</kbd> + <kbd>1…</kbd> | **작업 dock 이동** 개요, hook 상태, 터미널, 채팅, 변경 사항 순서. PR은 open pr로 연다. |
| <kbd>Mod</kbd> + <kbd>1…</kbd> | **터미널 탭 전환** 탭과 pane 이름은 팔레트의 rename 명령으로 바꿉니다. |
| <kbd>h</kbd> + <kbd>j</kbd> + <kbd>k</kbd> + <kbd>l</kbd> | **Vim 방식 보드** / 로 찾고, :move progress 로 옮깁니다. |

<sub>Mod는 macOS에서 Cmd, Linux에서 Ctrl입니다.</sub>

---

<sub>07 · MOBILE · IOS · ANDROID</sub>

## 자리를 비워도 같은 터미널.

> 앱스토어 · 플레이스토어 배포 준비 중

휴대폰에서 보드를 보고, PC에서 돌던 작업 터미널과 채팅에 그대로 입력합니다. 저장소와 프로세스는 PC에 남습니다. 스토어 배포 전까지는 소스에서 빌드해 연결합니다.

<table>
<tr>
<td width="25%"><img src="../docs-site/public/screenshots/mobile-board.png" alt="휴대폰에서 본 KanVibe 작업 보드"></td>
<td width="25%"><img src="../docs-site/public/screenshots/mobile-terminal.png" alt="휴대폰에서 연 작업 터미널"></td>
<td width="25%"><img src="../docs-site/public/screenshots/mobile-chat.png" alt="휴대폰에서 연 pane 채팅"></td>
<td width="25%"><img src="../docs-site/public/screenshots/mobile-notifications.png" alt="휴대폰의 KanVibe 알림 목록"></td>
</tr>
</table>

1. `mobile/` 폴더에서 Flutter 앱을 빌드합니다.
2. Desktop 설정의 모바일 연결에서 PC 주소, 포트, 일회용 코드를 확인해 입력합니다.
3. 같은 네트워크나 Tailscale로 PC에 닿으면 연결됩니다.

[모바일 빌드·연결 가이드](https://kanvibe.rookedsysc.com/ko/mobile)

---

<sub>08 · ELECTRON → RUST</sub>

## Electron에서 Rust로 다시 썼습니다.

데스크톱 앱을 Electron·TypeScript에서 Rust와 GPUI 네이티브 앱으로 옮겼습니다. 두 앱을 같은 데이터, 같은 화면 크기, 같은 머신에서 번갈아 실행해 쟀습니다.

| | Electron | Rust | |
| --- | --- | --- | --- |
| 터미널 키 입력 → 화면 에코 | 33.1 ms | 19.8 ms | **1.7배 빠름** |
| 실행 중 메모리 (프로세스 전체 PSS) | 339.1 MiB | 222.5 MiB | **34% 적음** |
| 60초 유휴 CPU (코어 1개 기준) | 1.091% | 0.225% | **4.8배 적음** |

느려진 항목도 있습니다. 앱을 켜서 첫 보드가 그려지기까지 751ms → 931ms, 보드에서 키를 눌러 화면이 바뀌기까지 15.9ms → 19.8ms로 Electron이 더 빨랐습니다. GPU 없는 Linux VM에서 잰 값입니다.

[측정 방법과 전체 결과](https://kanvibe.rookedsysc.com/ko/performance)

---

<sub>09 · COMPARE</sub>

## Paseo, Orca, cmux, Vibe Kanban과 나란히.

KanVibe가 하는 것과 아직 못 하는 것을 같은 표에 둡니다. 터미널에서 모든 작업을 처리하고 싶다면 KanVibe가 맞고, 내장 브라우저나 음성 입력이 필요하면 다른 도구가 맞을 수 있습니다.

| 항목 | KanVibe | Paseo | Orca | cmux | Vibe Kanban |
| --- | --- | --- | --- | --- | --- |
| 데스크톱 OS | macOS · Linux. Windows 없음 | macOS · Windows · Linux | macOS · Windows · Linux | macOS만 | macOS · Windows · Linux. `npx vibe-kanban`으로 띄워 브라우저에서 사용 (`--desktop` 앱도 있음) |
| 모바일 앱 | iOS · Android. 스토어 배포 준비 중, 지금은 소스 빌드 | App Store · Play Store | App Store · Google Play | iOS TestFlight 베타(유료 플랜), Android 없음 | 없음. 휴대폰 브라우저 접속은 자체 호스팅 서버와 relay가 필요 |
| 칸반 보드 | 있음. 다섯 열, 직접 옮기거나 에이전트 hook이 옮김 | 없음. 사이드바가 에이전트 상태별로 자동으로 묶음 | 실험 기능 Agent Dashboard(새 사용자에게 미제공), GitHub·Linear 이슈 목록 | 없음. 세로 탭 사이드바 | 있음. 다만 2026년 4월 호스팅 클라우드 종료 후 이슈 보드는 자체 호스팅 서버가 필요 |
| 작업별 git worktree | 있음. 브랜치 이름을 넣으면 생성 | 선택 (새 worktree · 기존 worktree · 프로젝트 폴더) | 있음. 작업공간 하나가 worktree 하나 | 기본 기능 아님. 사용자 명령으로 구성 | 있음. 작업공간마다 브랜치와 worktree 생성 |
| tmux | 세션을 만들고 붙음. window와 탭을 양방향 동기화 | 없음 (자체 PTY) | 자체 터미널. 그 안에서 띄운 tmux의 에이전트 상태만 추적 | 세션을 만들고 붙음. 원격 tmux는 베타 | 없음 (내장 터미널) |
| zellij | 세션을 만들고 붙음. 탭 동기화 | 없음 | 없음 | 세션을 만들고 붙음 | 없음 |
| Herdr | 기본 세션 종류. 작업마다 workspace | 없음 | 없음 | 터미널 안의 Herdr에 다시 붙는 코드가 저장소에 있음 (릴리스 노트에는 없음) | 없음 |
| 채팅 화면 | pane에서 실행 중인 CLI의 대화를 채팅으로(4종), 터미널 없는 new chat(Claude·Codex) | Paseo가 SDK·app-server·ACP로 에이전트를 직접 실행 | 직접 통신 채팅(20종)과 터미널 에이전트 대화 보기 | 베타, 기본 꺼짐 | Vibe Kanban이 에이전트를 직접 실행하고 대화를 채팅으로 |
| 내장 브라우저 | 없음 | 있음 | 있음 | 있음 | 있음 (데스크톱·모바일 크기, inspect, devtools) |
| 외부 트리거 | 없음. `.kanvibe/task.sh`로 스크립트에서 작업 생성 | Paseo Hub: GitHub · Linear · Slack · Discord · 스케줄 · 웹훅 | Orca Bots: Slack · GitHub · Linear · 웹훅, 스케줄 | 앱 내부 이벤트 규칙. 외부 서비스 트리거 없음 | 없음. GitHub · Azure Repos는 PR 생성 연동 |
| 기술 | Rust + GPUI | Electron + Expo | Electron | Swift + AppKit (libghostty) | Rust + React (브라우저, Tauri 데스크톱) |
| 라이선스 · 가격 | AGPL-3.0, 무료 | Apache-2.0, 앱 무료 · Hub 유료 플랜 | MIT, 무료 | GPL-3.0(앱) · BUSL-1.1(서버), 무료 + 유료 플랜 | Apache-2.0, 무료. 개발사가 2026년 4월 회사 종료를 알렸고 커뮤니티가 유지 |

**KanVibe가 아직 못 하는 것**

- Windows 미지원
- 모바일 앱 스토어 미출시 (배포 준비 중)
- 웹 클라이언트 · 내장 브라우저 · 음성 입력 없음
- Slack · Linear · GitHub · 스케줄 트리거 없음
- pane 채팅과 상태 hook은 Claude Code · Codex · Gemini CLI · OpenCode 4종만
- zellij pane 채팅 입력은 KanVibe가 그 pane의 CLI 프로세스를 정확히 찾았을 때만 켜짐

[항목별 설명과 출처](https://kanvibe.rookedsysc.com/ko/compare)

---

<a id="open-source"></a>

<sub>10 · OPEN SOURCE</sub>

## 기여를 환영합니다.

KanVibe는 AGPL-3.0 오픈소스입니다. 버그 제보, 문서 수정, 번역, 기능 제안, 코드 모두 받습니다. 처음이라면 이슈를 하나 고르고 PR을 열어 주세요.

1. 저장소를 fork하고 `cargo run -p kanvibe-app`으로 앱을 띄웁니다.
2. 고친 뒤 `cargo fmt`, `cargo clippy`, `cargo nextest`를 통과시킵니다.
3. 바뀐 화면의 스크린샷과 함께 PR을 엽니다. 모바일 화면이 바뀌면 모바일도 같이 맞춥니다.

[기여 가이드 읽기](./CONTRIBUTING.ko.md) · [열린 이슈 보기](https://github.com/rookedsysc/kanvibe/issues)

**후원**: 코드 대신 커피 한 잔으로 응원할 수도 있습니다. [Buy Me a Coffee](https://buymeacoffee.com/rookedsysc)

---

## 프로젝트 통계

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/downloads-chart-monthly.svg" alt="KanVibe 다운로드 추이 (월간)" width="100%">

다운로드 수, 전체 기간 월별 추이입니다. GitHub Release 파일의 다운로드 수를 매일 모아 반영합니다.

<details>
<summary>최근 30일</summary>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/downloads-chart.svg" alt="KanVibe 다운로드 추이 (최근 30일)" width="100%">

</details>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/star-history-chart-monthly.svg" alt="KanVibe GitHub 스타 추이 (월간)" width="100%">

GitHub 스타 수, 전체 기간 월별 추이입니다.

<details>
<summary>최근 30일</summary>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/star-history-chart.svg" alt="KanVibe GitHub 스타 추이 (최근 30일)" width="100%">

</details>

---

## 라이선스

[AGPL-3.0](../LICENSE)

---

## Inspired By

- [workmux](https://github.com/raine/workmux) — tmux workspace manager
- [vibe-kanban](https://github.com/BloopAI/vibe-kanban) — AI-powered Kanban board
