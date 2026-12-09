# KanVibe 기여 가이드

[EN](../CONTRIBUTING.md) | [ZH](./CONTRIBUTING.zh.md)

KanVibe에 관심을 가져주셔서 감사합니다! 이 가이드가 시작하는 데 도움이 될 것입니다.

---

## 개발 환경 설정

### 사전 요구사항

- Rust stable과 `rustfmt`, `clippy` (edition 2024)
- [cargo-nextest](https://nexte.st/)
- Herdr, tmux 또는 zellij (터미널 기능용)
- Linux에서만: GPUI와 WebKitGTK 개발 패키지. Ubuntu 예:
  `pkg-config libfontconfig-dev libfreetype-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libwebkit2gtk-4.1-dev`

### 시작하기

```bash
# 저장소 클론
git clone https://github.com/rookedsysc/kanvibe.git
cd kanvibe

# 소스로 데스크톱 앱 실행 (디버그 빌드, 개발 DB)
cargo run -p kanvibe-app
```

소스 빌드는 debug와 release 모두 개발 데이터 디렉터리와 hook 포트 `19736`을 씁니다. [데스크톱 앱 실행](../CONTRIBUTING.md#running-the-desktop-app)(영어)을 참고하세요.

macOS에서 `cargo run`은 앱 번들 밖의 바이너리로 떠서 데스크톱 알림이 뜨지 않습니다. 디버그 빌드에서 알림을 보려면 `packaging/macos/run-dev-bundle.sh`를 실행하세요(앱 인자는 `--` 뒤에 넘깁니다). 디버그 바이너리를 번들 ID `com.kanvibe.desktop.dev`인 `target/debug/KanVibe-Dev.app`에 넣어 같은 개발 데이터 디렉터리로 엽니다.

### 릴리스 빌드

```bash
# Linux: dist/에 tarball과 .deb (--verify는 풀어 낸 번들을 한 번 실행해 확인,
# --allow-missing-agents는 이 머신에서 빌드할 수 없는 원격 agent 대상을 건너뜀)
packaging/linux/build-linux.sh --verify

# macOS: 서명·공증한 KanVibe.app과 dist/KanVibe-${version}.dmg
packaging/macos/build-macos.sh
```

두 스크립트는 `kanvibe-app`을 `packaged` cargo 기능으로 빌드합니다. 이 바이너리만 설치된 앱의 데이터 디렉터리와 hook 포트 `9736`을 쓰고, 기능 없이 만든 `cargo build --release`는 소스 빌드(`<appData>/kanvibe-dev`, 포트 `19736`)로 뜹니다.

버전은 루트 `Cargo.toml`의 `workspace.package.version`에서 읽습니다. `build-macos.sh`는 서명 자격 증명을 환경 변수나 `.env.example`에 적힌 키에서 읽고, `--unsigned`는 자격 증명 없이 로컬 확인용으로 빌드합니다.

- macOS 산출물: `dist/KanVibe-${version}.dmg`
- Homebrew cask: `Casks/kanvibe.rb` 갱신

---

## Pull Request 가이드

### 제출 전 확인사항

1. **모든 체크가 통과해야 합니다:**
   ```bash
   cargo fmt --all --check                                  # 포맷
   cargo clippy --workspace --all-targets -- -D warnings    # 린트
   cargo nextest run --workspace                            # 테스트
   cargo build --workspace --release                        # 릴리스 빌드
   ```

2. **동작하는 스크린샷 또는 GIF를 첨부하세요.** 기능 동작을 시각적으로 증명하지 않은 PR은 머지되지 않습니다.

3. **기존 코드 스타일을 따르세요.** 프로젝트에서 사용하는 규칙:
   - `crates/` 아래 Rust workspace (계층별 crate: `kanvibe-domain`, `kanvibe-db`, `kanvibe-services`, `kanvibe-app`, ...)
   - 의미 기반 테마 토큰(`crates/kanvibe-app/src/theme.rs`)을 쓰는 GPUI 뷰
   - 모든 사용자 텍스트는 `messages/*.json`
   - `rusqlite`로 접근하는 내장 SQLite (`kanvibe-db`)

### PR 프로세스

1. 저장소를 Fork
2. `main`에서 feature 브랜치 생성
3. 변경 사항 작성
4. 모든 체크 실행 (위 참고)
5. [Conventional Commits](https://www.conventionalcommits.org/) 형식으로 커밋
6. Push 후 Pull Request 생성
7. 동작하는 기능의 스크린샷/GIF 첨부

### 커밋 메시지 형식

```
feat(scope): 새 기능 추가
fix(scope): 특정 버그 수정
docs: 문서 업데이트
refactor(scope): 코드 구조 개선
```

---

## 국제화 (i18n)

모든 사용자 대면 문자열은 번역이 필요합니다. UI 텍스트를 추가하거나 수정할 때:

1. `messages/ko.json`에 키/값 추가
2. `messages/en.json`과 `messages/zh.json`에 번역 추가
3. 뷰에서는 `kanvibe_domain::i18n`(`Translator::translate` 또는 `translate`)으로 읽기

---

## 데이터베이스 변경

KanVibe는 내장 SQLite 데이터베이스(`crates/kanvibe-db`)를 사용합니다. 테이블 구조를 바꿀 때는:

1. `crates/kanvibe-db/src/migrations/mod.rs`의 `MIGRATIONS`에 마이그레이션 추가
2. 옛 DB도 같은 스키마에 이르도록 `crates/kanvibe-db/src/schema/`의 멱등 스키마 복구 갱신

---

## 문서 업데이트

사용자 대면 동작에 영향을 주는 변경을 할 때는 해당 문서도 함께 업데이트하세요:

| 변경 내용 | 업데이트 대상 |
|-----------|--------------|
| 기능 또는 UI | `docs-site/content/{en,ko,zh}/*.mdx`. docs-site 홈 문구(`docs-site/components/landing/*.mjs`)가 바뀌면 `node docs-site/scripts/generate-readme.mjs`로 `README.md`, `docs/README.ko.md`, `docs/README.zh.md`를 다시 만듭니다. 이 세 파일은 직접 고치지 않습니다 |
| 기여 프로세스 | `docs/CONTRIBUTING.md`, `docs/CONTRIBUTING.ko.md`, `docs/CONTRIBUTING.zh.md` |
| 환경변수 | `.env.example` + 모든 CONTRIBUTING 파일의 개발자 참고 |
| Hook API | 모든 CONTRIBUTING 파일의 AI 에이전트 Hooks 섹션 |

세 가지 언어 버전 (EN, KO, ZH)은 항상 함께 업데이트해야 합니다.

---

## 다음 단계 & 로드맵

### Gemini Hooks / Codex Hooks 지원 (개발 중)

현재 KanVibe는 자동 상태 추적을 위해 **Claude Code Hooks**를 지원합니다. **Gemini Hooks**와 **Codex Hooks** 지원은 계획 중이며 개발 진행 중입니다.

멀티 에이전트 hook 지원에 대해 더 좋은 방향이나 아키텍처 아이디어가 있다면, 먼저 [Discussion](https://github.com/rookedsysc/kanvibe/discussions)을 열어주세요. 구현 전에 함께 최적의 방향을 찾고 싶습니다.

### 토큰 사용량 대시보드

다음 주요 기능 목표는 **토큰 사용량 추적 대시보드**입니다 - 태스크와 세션별 AI 에이전트 토큰 소비량을 모니터링합니다.

### 새 기능 제안 방법

중요한 변경이나 새 기능의 경우:
1. [Discussion](https://github.com/rookedsysc/kanvibe/discussions)에서 아이디어를 공유
2. 커뮤니티와 메인테이너의 피드백을 받기
3. 방향이 합의되면 Issue를 생성하고 PR 제출

---

## 개발자 참고

README가 제품 소개로 바뀌면서 아래 내용을 이 가이드로 옮겼습니다. 동작이 바뀌면 이 가이드에서 고칩니다. 소스 실행과 데이터 폴더는 [영어 가이드](../CONTRIBUTING.md#running-the-desktop-app)에 있고, 원격 호스트 연결은 [원격 호스트 연결·터미널 수명·hook 전달과 업그레이드 안내](./remote-host-transport.ko.md)에 있습니다.

### AI 에이전트 Hooks - 자동 상태 추적
KanVibe는 **Claude Code Hooks**, **Gemini CLI Hooks**, **Codex CLI**, **OpenCode**와 연동하여 태스크 상태를 자동 추적합니다. 태스크는 5가지 상태로 관리됩니다:

| 상태 | 설명 |
|------|------|
| **TODO** | 태스크 생성 시 초기 상태 |
| **PROGRESS** | AI가 태스크를 적극적으로 작업 중인 상태 |
| **PENDING** | AI가 후속 질문을 하여 사용자 응답을 기다리는 상태(Claude Code만 지원) |
| **REVIEW** | AI 작업이 완료되어 리뷰 대기 중인 상태 |
| **DONE** | 작업 완료 — 태스크 삭제 전까지 브랜치·worktree·터미널 세션을 보존합니다 |

#### Claude Code
```
사용자가 프롬프트 전송     → PROGRESS
AI가 재질문 (AskUser)     → PENDING
사용자가 답변             → PROGRESS
AI 응답 완료              → REVIEW
```

#### Gemini CLI
```
BeforeAgent (사용자 프롬프트) → PROGRESS
AfterAgent (에이전트 완료)   → REVIEW
```

> Gemini CLI에는 Claude Code의 `AskUserQuestion`에 대응하는 이벤트가 없어 PENDING 상태는 지원되지 않습니다.

#### Codex CLI
```
UserPromptSubmit              → PROGRESS
PermissionRequest (Bash 전용) → PENDING
PreToolUse (Bash 전용)        → PROGRESS
Stop                          → REVIEW
```

KanVibe는 이제 Codex 최신 lifecycle hooks 방식인 `.codex/hooks.json`과 `.codex/config.toml`의 `[features].hooks = true` 조합을 사용합니다:

- https://developers.openai.com/codex/hooks
- https://developers.openai.com/codex/config-reference

Codex는 신뢰된 프로젝트/worktree 경로에서만 project-local `.codex/` hooks를 로드합니다. 태스크가 생성된 worktree에서 실행된다면 local hook 파일이 실행되기 전에 해당 worktree를 Codex에서 신뢰 상태로 설정해야 합니다.

> 현재 Codex의 `PermissionRequest`와 `PreToolUse` 매처는 Bash 범위에 한정되므로, `PENDING`은 모든 대화형 재질문이 아니라 승인 대기 상태를 의미합니다.

#### OpenCode
```
사용자 메시지 전송 (message.updated, role=user) → PROGRESS
AI 질문 대기 (question.asked)                   → PENDING
사용자 질문 답변 (question.replied)             → PROGRESS
세션 대기 (session.idle)                        → REVIEW
```

OpenCode는 셸 스크립트 hooks 대신 자체 [플러그인 시스템](https://opencode.ai/docs/plugins/)을 사용합니다. KanVibe는 `.opencode/plugins/kanvibe-plugin.ts`에 TypeScript 플러그인을 생성하여 `@opencode-ai/plugin` SDK를 통해 OpenCode의 네이티브 이벤트 hooks(`message.updated`, `question.asked`, `question.replied`, `session.idle`)를 구독합니다. 외부 셸 명령을 실행하지 않고 프로세스 내에서 상태 업데이트를 처리합니다.

모든 에이전트 Hook은 KanVibe 디렉터리 스캔으로 프로젝트를 등록하거나 worktree와 함께 태스크를 생성하면 **자동 설치**됩니다. 태스크 상세 페이지에서 개별 설치도 가능합니다.

| 에이전트 | Hook 디렉터리 | 설정 파일 |
|---------|--------------|----------|
| Claude Code | `.claude/hooks/` | `.claude/settings.json` |
| Gemini CLI | `.gemini/hooks/` | `.gemini/settings.json` |
| Codex CLI | `.codex/hooks/` | `.codex/config.toml`, `.codex/hooks.json` |
| OpenCode | `.opencode/plugins/` | 플러그인 자동 탐색 |

#### 브라우저 알림

AI 에이전트 Hooks를 통한 태스크 상태 변경이 **브라우저 알림**으로 전달됩니다. 프로젝트명, 브랜치명, 변경된 상태를 표시하며, **알림을 클릭하면 해당 태스크 상세 페이지로 이동**합니다.

- **실시간 알림** — 태스크 상태 변경 시 즉시 알림 수신
- **백그라운드 모드** — KanVibe가 포커스되지 않아도 알림 수신
- **스마트 네비게이션** — 알림 클릭 → 태스크 상세 페이지(현재 언어 유지)
- **커스터마이징 가능** — 프로젝트별 알림 활성화/비활성화 및 상태별 필터링 지원(PROGRESS, PENDING, REVIEW, DONE)

설정: 최초 접속 시 브라우저 알림 권한을 허용해 주세요. **프로젝트 설정** → **알림**에서 상태별 필터를 조정할 수 있습니다.

#### Hook API 엔드포인트

| 엔드포인트 | 메서드 | 설명 |
|-----------|--------|------|
| `/api/hooks/status` | POST | `taskId` + `status`로 태스크 상태를 변경하며, 대상을 못 찾으면 상태는 바꾸지 않고 브라우저 알림만 보낸 뒤 `404`를 반환. `Authorization: Bearer <task 토큰>`이 없거나 틀리면 `401` |
| `/api/cli/tasks` | POST | task CLI 태스크 생성과 세션 준비. `Authorization: Bearer <task 토큰>` 필요 |
| `/api/cli/tasks/list` | POST | 같은 프로젝트의 태스크 목록(세션 정보 포함) |
| `/api/cli/tasks/session` | POST | 태스크의 tmux·zellij·herdr 세션을 준비하고 접속 정보를 반환 |
| `/api/cli/tasks/delete` | POST | task CLI 태스크 삭제. `confirmed: true`가 없으면 `400`, 기본 브랜치 태스크면 `403`, 커밋하지 않은 변경이 있으면 `force` 없이 `409` |
| `/api/cli/tasks/register` | POST | 다른 데스크탑이 만든 태스크를 이 데스크탑에 등록만 함(worktree를 새로 만들지 않음) |

#### task CLI - 태스크 생성·조회·세션 준비·삭제

hook이 설치된 worktree에는 `.kanvibe/task.sh`가 함께 설치됩니다. 에이전트나 사용자가 터미널(SSH 원격 포함)에서 태스크를 만들고, 조회하고, 세션을 준비하고, 지울 수 있습니다. `bash`, `git`, `curl` 7.55 이상이 필요합니다.

```bash

### 기술 스택

| 카테고리 | 기술 |
|----------|------|
| Desktop app | Rust workspace (`crates/`) + GPUI (`gpui-kit`) |
| Database | SQLite + rusqlite (`kanvibe-db`) |
| Hook / mobile server | hyper + rustls, 앱 프로세스 안에서 실행 (`kanvibe-server`) |
| Terminal | alacritty_terminal + portable-pty (`kanvibe-terminal`) |
| Markdown / Mermaid | 네이티브 렌더러 (`kanvibe-markdown`, `kanvibe-diagram`) |
| HTML preview | gpui-webview (macOS WKWebView, Linux WebKitGTK) |
| SSH | system ssh binary |
| i18n | `messages/*.json` (`kanvibe-domain` i18n) |
| Desktop Packaging | `packaging/linux/build-linux.sh` (tarball, .deb), `packaging/macos/build-macos.sh` (.app, DMG) |
| Mobile | Flutter + xterm.dart |

---

## 라이센스

KanVibe에 기여함으로써, 귀하의 기여가 [AGPL-3.0 라이센스](../LICENSE)에 따라 라이선스됨에 동의합니다.
