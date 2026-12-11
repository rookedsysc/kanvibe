<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../public/branding/kanvibe-logo-light.png">
  <img src="../public/branding/kanvibe-logo.png" alt="KanVibe" width="320" height="87">
</picture>

# KanVibe Mobile

KanVibe 데스크탑에 연결해 보드를 보고, 태스크의 터미널 pane을 그대로 비추는 Flutter 클라이언트.

보드의 **데스크톱 필터**(모니터 아이콘)를 누르면 로컬과 SSH 호스트를 여러 개 고를 수 있고, 선택한 호스트의 태스크를 함께 표시한다. 아이콘의 무채색 숫자 배지는 선택한 데스크톱 개수를 표시하며 전체 보기에서는 숨긴다. 선택 목록도 중립색 체크 표시로 구분하며 강조색은 쓰지 않는다. 프로젝트 필터와 함께 적용되고, 데스크톱을 고르면 프로젝트 필터 후보도 그 데스크톱의 프로젝트로 좁혀지며 다른 데스크톱 프로젝트 선택은 지워진다. 선택 상태는 연결한 PC별로 분리된다. `features/board/application/board_desktop_filter_controller.dart`가 선택을 관리하고, `data/board_snapshot.dart`가 목록을 필터링하며, `presentation/widgets/desktop_filter_button.dart`가 목록을 표시한다.

연결 화면의 가로형 로고와 Android·iOS 앱 아이콘은 공통 브랜드 원본에서 생성한다. 원본 위치, 해상도와 재생성 명령은 [브랜드 자산 안내](../resources/branding/README.md)를 따른다.

## 화면

| | 폰 | 태블릿 |
| --- | --- | --- |
| 첫 화면 | 상태별 세로 구획 목록 | 칸반 또는 Workspace |
| 태스크 상세 | 고른 pane이 전체 화면 | 선택한 탭의 분할 pane 동시 표시 |

보드는 너비 768dp에서 배치가 바뀐다(`AppSizes.tabletBreakpoint`). 폰에서는 pane 하나씩 표시하고, 넓은 터미널 영역에서는 선택한 탭의 pane 배치를 함께 표시한다. 태블릿 보드의 Workspace에서는 태스크 목록과 상세를 나란히 열 수 있다. tmux와 일반 terminal은 14sp 글자 크기를 유지하면서 모바일의 가용 영역에 맞춰 원본 터미널의 행·열을 조정한다. 화면을 회전하거나 키보드를 열면 새 영역을 반영하며, 이전 출력은 위아래 스크롤로 읽는다. 정확한 행·열 지정을 지원하지 않는 Herdr, Zellij와 이전 데스크탑 버전은 원본 격자를 유지하고 좌우·위아래 스크롤을 제공한다.

새 태스크 폼은 펼친 폴드 화면에서도 중앙에 배치되며, 긴 프로젝트·베이스 브랜치 이름은 선택란 폭 안에서 생략 표시한다. 프로젝트와 브랜치가 연결된 태스크에 세션 정보가 없으면 데스크톱의 기존 세션 연결 경로로 복구한다. 프로젝트나 브랜치가 없는 태스크는 안내를 유지한다.

터미널은 일반 출력에서 손가락으로 이전 출력과 최신 출력을 오갈 수 있다. 마우스 입력을 받는 전체 화면 프로그램에서는 상하 스와이프를 휠 입력으로 전달한다.

소프트 키보드 입력은 `TerminalSoftKeyboard`가 IME 변경분으로 전달한다. 한 번의 갱신에 선택·삭제·재삽입이 함께 오거나 한국어 조합 영역이 통째로 교체되어도 같은 앞글자는 보존하고 바뀐 끝부분만 보내므로, 단어 전체를 지웠다가 다시 입력하지 않는다.

상단에는 프로젝트 배지와 브랜치를 함께 표시하며, **새 태스크**는 정보·상태·PR 아이콘과 같은 줄에 있다. 탭 바 오른쪽의 **+**를 누르면 현재 태스크의 셸 탭을 추가하고 바로 선택한다. 탭이 많아도 **+**는 고정되어 있으며, 생성에 실패하면 현재 터미널을 유지한다.

폰 너비(768dp 미만)에서는 탭 줄과 pane 줄을 한 줄로 합친다(`TerminalSurfaceBar`). 지금 탭은 탭 칩과 그 pane 칩을 데스크톱과 같은 brand 틴트 상자(`AppColors.brandSubtle`, 왼쪽 `brandPrimary` 막대)로 묶어 보이고, 다른 탭은 이름 뒤에 pane 수를 붙여 접는다. pane 칩의 ×(`close-terminal-tab-<paneId>`)는 그 pane만 닫고, pane이 하나인 탭은 칩의 ×가 곧 탭 닫기다. 탭 전체를 pane째 닫으려면 탭 이름(`terminal-window-<windowId>`)을 길게 누른다. 유휴 탭이어도 늘 확인을 묻고, 탭이 하나뿐이면 길게 눌러도 닫지 않는다. 이 동작은 화면에 보이지 않으므로 탭 이름의 Semantics에 길게 누르기 힌트(`탭 닫기`)를 달고, 같은 닫기를 탭 개요 시트 카드의 ×로도 둔다. 태블릿 탭 줄도 같은 길게 누르기를 쓴다. 묶음 상자는 줄과 함께 밀리므로, 나뉜 탭을 볼 때는 터미널 바로 위에 `탭 › pane` 이름표(`terminal-current-pane-label`)를 둬 줄을 밀어도 지금 묶음이 보이게 한다. 접힌 탭을 누르면 그 탭에서 마지막으로 고른 pane을 연다. 줄 끝의 개요 버튼(`terminal-tab-overview`, 탭 수 표시)은 루트 내비게이터에 `CupertinoSheetRoute`로 탭 개요 시트(`terminal_tab_overview_sheet.dart`)를 띄운다. 카드는 pane 좌표(`left`·`top`·`width`·`height`)를 줄여 분할 모양을 그리고, 좌표가 없는 세션은 위아래로 같은 높이로 쌓는다(`paneMinimapRects`). 칸과 탭 줄의 pane 칩은 실행 명령을 보이지 않고 pane 이름(`MirrorPane.displayName`: 붙인 이름, 없으면 데스크탑 머리글처럼 `Pane N`)만 보인다. 이름 없는 pane은 라벨이 이미 번호라 번호 접두어(`N ·`)를 붙이지 않는다. 칸을 누르거나 카드의 ×·**새 탭**을 누르면 시트를 먼저 닫고 동작을 넘기므로, 닫기 확인 창은 터미널 화면 위에 뜬다. 폰에서 탭 전체를 닫는 보이는 버튼(×)은 이 시트의 카드에 있다. 태블릿은 탭 줄과 pane 줄을 나눠 둔 예전 배치를 유지한다.

tmux·일반 terminal의 실시간 출력에서 원격 Vim 등이 **OSC 52로 복사**하면 선택한 내용이 iOS·Android 클립보드에 들어가 다른 앱에도 붙여넣을 수 있다. 휴대폰 클립보드를 원격 프로그램으로 읽어 보내는 요청에는 응답하지 않는다. 화면 덤프로 전달되는 Zellij와 화면 프레임으로 전달되는 Herdr에서는 OSC 52 복사를 전달하지 않는다.

일반 Vim의 `y`는 Vim 내부에만 저장되므로 원격 서버의 Vim 설정이 필요하다. 예를 들어 [vim-oscyank](https://github.com/ojroques/vim-oscyank)를 설치하고 원격 `~/.vimrc`에 다음을 추가하면 `yy`와 비주얼 선택 후 `y`로 휴대폰에 복사한다.

```vim
augroup KanVibeClipboard
  autocmd!
  autocmd TextYankPost * if v:event.operator ==# 'y'
        \ | call OSCYankRegister('"')
        \ | endif
augroup END
```

연결된 터미널에서 `printf '\033]52;c;aGVsbG8=\007'`를 실행한 뒤 메모 앱에 붙여넣어 `hello`가 나오면 연동된 것이다. 터미널 안에서 다른 SSH·tmux에 다시 접속했다면 중간 연결도 OSC 52를 전달해야 한다. KanVibe는 사용자가 지정한 tmux 클립보드 설정을 덮어쓰지 않는다.

프로젝트 색상은 데스크탑 지정 색상을 사용하며, 지정하지 않았으면 데스크탑과 같은 이름 해시 팔레트를 사용한다. 보드 카드의 테두리·프로젝트 표시와 터미널 헤더에 반영한다. 프로젝트 이름 글자는 데스크탑처럼 같은 색조를 유지하되, 밝은 배경에서는 대비가 4.5 이상이 될 때까지 어둡게 칠한다(`common/constants/project_colors.dart`의 `projectNameColor`).

보드 상단의 **프로젝트 필터**에서 이름·경로·호스트의 문자를 순서대로 입력해 프로젝트를 검색하고 여러 개 선택할 수 있다(예: `kvb` → `kanvibe`). 입력은 300ms 뒤 로컬 목록에 적용하며 검색을 위한 추가 요청은 보내지 않는다. 연속 보드 갱신 이벤트도 300ms 동안 모아 한 번 조회하고, 갱신 중에는 기존 검색 결과를 유지한다. 본 프로젝트를 선택하면 같은 호스트의 연결된 worktree 태스크도 함께 표시한다. **전체 프로젝트**를 선택하면 필터를 해제한다. 선택은 앱 실행 중 PC마다 따로 유지되므로 상세 화면을 다녀오거나 다른 PC로 전환해도 해당 PC의 선택을 복원한다.

연결된 PC 목록에서 각 PC의 **이름 수정** 버튼을 누르면 모바일에 표시할 별칭을 바꿀 수 있다. 이름을 비우면 주소를 표시하며, 저장한 별칭은 앱을 다시 실행해도 유지된다. 화면은 `features/connection/presentation/desktop_connections_screen.dart`, 저장은 `ConnectionController.rename()`과 `SavedConnections.rename()`이 담당한다.

## 터미널 단축키

터미널 아래의 단축키 바는 소프트 키보드 바로 위에 붙으며, 설정에서 체크한 기본 세팅과 콤보를 표시한다. 처음에는 아무것도 체크되지 않아 **단축키 추가**가 표시된다. 오른쪽 **접기**를 누르면 바가 즉시 사라지고 터미널 공간이 늘어난다. 키보드는 열린 상태로 유지되며 터미널 오른쪽 아래의 **펼치기**로 바를 다시 연다.

바는 기본 글자 배율에서 약 37dp 높이로 표시하며, 글자 크기를 키우면 내용에 맞춰 높이가 늘어난다. 일시 접힘과 설정의 **단축키 바 표시**는 별개다.

바 오른쪽 **설정**은 전체 화면 설정 페이지를 연다. 목록에는 현재 세션 종류의 기본 세팅(공통 키와 tmux·Zellij·Herdr 동작, `기본` 태그)과 내 콤보(`콤보` 태그)가 바 순서대로 섞여 있다. 표시 여부를 체크하고 손잡이로 순서를 바꾼 뒤 하단 **적용**을 누른다. 기본 세팅은 메뉴에서 삭제할 수 있고, 오른쪽 위 **기본값 복원**은 지운 기본 세팅만 체크 해제 상태로 되살리며 콤보는 그대로 둔다. 표시 여부·순서·삭제한 기본 세팅·콤보는 이 기기의 일반 terminal / tmux / Zellij / Herdr별로 저장한다. 설정을 닫으면 적용하지 않은 변경은 버린다.

바 왼쪽에는 지금 보고 있는 세션 종류(**tmux / zellij / herdr / 키**)가 표시된다. 터미널에서 쓸 수 있는 단축키는 바에 올린 것뿐이며, 다른 키가 필요하면 설정에서 체크하거나 다른 세션에서 가져온다. 동작 설명은 길게 눌러 확인한다. 세션 동작은 기존 pane 제어 API를 사용한다. 바의 Ctrl·Alt는 다음 키 한 번에 적용된다.

설정의 **단축키 바 미리보기**는 체크한 단축키 순서를 보여 준다. 목록 아래 **콤보 추가**는 전체 화면 편집기를 연다. 편집기 위쪽 **특수 키**에서 Ctrl·Alt·Shift와 Esc·Tab·Enter·Backspace·방향키·Home/End·PgUp/PgDn·Insert/Delete·F1–F12를 여러 개 고르고, 아래 **일반 키** 입력란에 글자를 여러 개 입력한다. 고른 키는 모두 한 번에 누르는 조합이며, 키 하나만 골라도 된다. 예를 들어 `Ctrl+b`, `Ctrl+Shift+↑`, `Ctrl+a+b`, `F5`를 등록할 수 있다.

터미널은 보조 키와 키 하나를 한 입력으로 받으므로, 여러 키를 함께 누르면 각 키가 같은 보조 키와 묶여 차례로 전달된다. Ctrl을 누른 채 a와 b를 누른 것과 같다(`Ctrl+a+b` → `\x01\x02`). 같은 글자를 두 번 입력하면 한 번으로 친다.

설정 아래 **다른 세션에서 가져오기**는 다른 세션 종류(예: tmux)의 저장된 설정을 현재 세션 종류(예: Zellij)로 복사한다. **합치기**는 원본이 바에 띄운 기본 세팅을 체크하고(지웠다면 되살린다), 같은 키 조합이 없는 콤보를 12개까지 더한다. **덮어쓰기**는 콤보·바 순서·삭제한 기본 세팅을 원본과 같게 바꾸고 표시 여부만 지킨다. 어느 쪽이든 현재 세션 종류에 없는 기본 세팅은 건너뛰며, **적용**해야 저장된다.

Enter와 Backspace는 입력란으로 받을 수 없어 특수 키에서 고른다. Shift는 영문 소문자와 US 기호 키에 적용된다. 터미널에서 구분할 수 없는 조합(예: Ctrl+c와 Ctrl+Shift+c)은 같은 제어 문자를 보낸다.

콤보는 세션 종류당 12개, 콤보 하나에 보조 키를 빼고 8개 키까지 등록한다. 설정 목록의 메뉴에서 편집·삭제한 뒤 **적용**하면 저장된다. 이전 저장 형식(v1·v2)의 단일 키 조합은 키 하나짜리 콤보로 이전되며, v1의 여러 단계 콤보는 실행 목록에서 제외한다. 이전 원본 설정은 보존한다.

| 세션 | 추가 단축키 |
| --- | --- |
| terminal | 공통 키 |
| tmux | 좌우·상하 분할, pane 확대, 복사 모드, 이전·다음 출력, 맨 아래 |
| Zellij | 좌우·상하 분할, pane 확대, 선택 pane의 플로팅 전환, 이전·다음 출력, 맨 아래 |
| Herdr | 좌우·상하 분할, pane 확대. 지난 출력은 손가락 스크롤로 읽는다 |

세션 제어는 키 접두사 대신 인증된 `POST /api/mobile/tasks/:taskId/panes/:paneId/shortcuts`의 허용된 동작을 실행하므로 사용자 키 바인딩과 무관하다. tmux 복사·스크롤 화면은 응답의 캡처로 갱신하며 **맨 아래**로 복귀한다. Zellij 분할은 선택 pane이 속한 탭에 새 pane을 생성하고 PC의 포커스는 유지한다. Zellij는 기존 미러링과 같은 pane ID 지원 버전이 필요하다. 이전 데스크톱 앱에 세션 제어 API가 없으면 실패 안내를 표시한다.

단축키 정의는 `features/task_detail/domain/terminal_shortcut.dart`, 저장은 `data/terminal_shortcut_store.dart`, 공유 설정 상태는 `application/terminal_shortcut_controller.dart`, 버튼과 설정 페이지는 `presentation/widgets/terminal_shortcut_*`에 있다. `TerminalShortcutSettingsPage`가 적용 전 초안과 세션 간 가져오기를, `TerminalShortcutComboEditor`가 보조 키·특수 키·일반 키 초안을 소유한다. 두 화면의 제목·카드·하단 버튼 골격은 `terminal_shortcut_settings_layout.dart`가 공유한다. `TerminalSoftKeyboard`가 IME·일시 접힘·바의 Ctrl/Alt를 소유하고 `PaneTerminalView`가 스트림과 세션 제어 결과를 반영한다.

## 준비

Flutter 버전은 `.fvmrc`에 고정되어 있다.

```bash
fvm install          # .fvmrc에 적힌 버전을 받는다
fvm flutter pub get
```

## 실행

```bash
fvm flutter run
```

## 데스크탑에 연결하기

1. 데스크탑 KanVibe에서 **설정 → 모바일 연결 → 연결 코드 만들기**를 누른다.
2. 앱에 데스크탑 주소와 포트, 화면에 뜬 6자리 코드를 입력한다.
   포트는 설치된 앱이 `9746`, 소스에서 띄운 빌드(`cargo run -p kanvibe-app`, `--release` 포함)가 `19746`이다. TLS 전용 포트이며 페어링 때 데스크탑 인증서의 지문을 고정한다.
3. 한 번 연결하면 기기에 열쇠가 저장되어 다음부터는 바로 보드가 열린다.

다른 PC를 추가하려면 보드 상단의 현재 PC 이름을 누른 뒤 **PC 추가**를 선택한다. PC마다 구분할
이름을 붙일 수 있고, 주소·포트·연결 토큰은 기기의 보안 저장소에 함께 보관된다. 목록에서 PC를
누르면 해당 PC의 보드로 전환된다. 이전 PC의 연결은 유지되므로 다시 코드를 입력할 필요가 없다.
폰과 태블릿에서 같은 방식으로 전환한다. PC가 꺼져 있어도 목록에서 선택할 수 있으며, 보드에서
연결 오류가 나면 상단의 PC 이름으로 돌아가 다른 PC를 고르면 된다.

코드는 5분 뒤 만료되고 한 번 쓰면 사라진다.
PC 연결을 끊으려면 **연결된 PC** 목록에서 해당 PC의 삭제 버튼을 누른다. 앱에서 삭제하면 그
PC의 기기 목록에서도 이 기기가 지워지며, 다른 PC의 연결은 유지된다. PC에 닿지 못한 경우에는
앱이 그 사실을 알려 주고, 해당 PC의 설정에서 이 기기를 한 번 더 지워야 한다. 현재 PC를 삭제해도
다른 PC로 자동 전환하지 않으므로 목록에서 다음 PC를 고른다.

## 모바일에서 프로젝트 등록

보드 우측 상단 **보드 메뉴(⋮) → 프로젝트 등록**에서 연결된 PC의 폴더를 탐색한다. **폴더 경로**에 절대 경로나 `~/Documents`를 입력하고 **경로 열기**를 누르거나, 목록의 폴더를 눌러 내려가고 **상위 폴더**로 돌아간다. 휴대폰 저장소가 아니라 화면에 표시된 PC의 로컬 폴더를 사용한다.

**이 폴더에서 프로젝트 등록**은 선택 폴더와 하위 Git 저장소를 데스크톱과 같은 방식으로 스캔한다. 신규 프로젝트·worktree 등록, 이미 등록된 항목, 저장소별 실패를 결과로 보여 준다. 등록 후 보드로 돌아가면 새 프로젝트가 반영된다. 요청 실패 시 안내를 확인하고 직접 다시 시도하며, 이 API가 없는 데스크톱에는 업데이트 안내를 표시한다.

홈 상단에는 알림과 보드 메뉴가 있고, 프로젝트 필터는 보드 본문 상단에 있다. 새로고침은 보드 메뉴 또는 목록을 아래로 당겨 실행한다.

| API | 동작 |
| --- | --- |
| `GET /api/mobile/directories?path=~` | 인증된 PC의 직속 하위 폴더 이름 조회 |
| `POST /api/mobile/projects/scan` | `{rootPath}` 아래 Git 저장소 스캔·등록, 중복·오류 결과 반환 |

화면과 경로 입력은 `features/project_registry/presentation/project_registry_screen.dart`, 탐색·등록 상태와 액션은 `application/project_registry_controller.dart`, 스캔 응답 변환은 `data/project_scan_result.dart`가 담당한다. 전송은 공통 `DesktopClient`를 사용한다. 화면 진입 시 선택한 PC에 요청하며, 등록 중 경로 이동·중복 요청·뒤로 가기를 막는다.

기기 검증은 `python3 e2e/fixtures/prepare_project_registration_desktop.py --run-dir <새 폴더>`가 띄운 격리된 Rust 데스크톱(hook 20736, 모바일 20746, probe 20737)과 `project-registration` Maestro 흐름으로 폴더 탐색, 신규 등록, 중복 등록, 보드 반영을 확인한다.

## 데스크톱 알림함

보드 상단의 **알림**에서 현재 선택한 PC의 데스크톱 알림함을 확인한다. 배지는 읽지 않은 알림 수이며 **전체 / 안 읽음**, 개별 **읽음 처리**, **모두 읽음**을 지원한다. 목록은 데스크톱이 저장하는 최근 100개 알림을 사용하고 읽음 상태도 공유한다. 데스크톱에서 읽거나 새 알림이 생기면 전경 모바일 목록이 갱신되며, 재연결·앱 복귀 시에도 다시 조회한다.

알림을 누르면 읽음 처리한 뒤 최신 태스크를 조회해 연다. 삭제된 태스크는 안내를 표시하고, 동기화 검토 알림에서는 등록된 worktree·pull·실패·병합 PR 결과를 확인하고 선택한 태스크를 삭제할 수 있다. 그 밖에 태스크가 없는 일반 알림은 내용을 확인한다. 목록·읽음 처리에 실패하면 다시 시도할 수 있다. 이 기능을 사용하려면 해당 API가 포함된 데스크톱 앱이 필요하다.

| API | 동작 |
| --- | --- |
| `GET /api/mobile/notifications` | 인증된 PC의 알림 목록·읽음 상태 조회 |
| `PATCH /api/mobile/notifications/:id/read` | 해당 알림을 읽음 처리, 없는 알림은 404 |
| `POST /api/mobile/notifications/read-all` | 전체 읽음 처리 |
| `/api/mobile/events`의 `notifications-changed` | 저장소 변경 후 목록 재조회 신호 |

필터 상태는 `features/board/application/board_project_filter_controller.dart`, 필터 UI는 `features/board/presentation/widgets/project_filter_button.dart`가 관리한다. 알림함의 조회·읽음 상태는 `features/notifications/application/notification_inbox_controller.dart`, 목록과 배지는 `features/notifications/presentation/notification_center_screen.dart`에 있다. 기존 푸시 구독용 `PUT/DELETE /api/mobile/notifications`도 계속 사용한다.

실제 데스크톱과의 기기 검증은 `python3 e2e/fixtures/prepare_notification_desktop.py --run-dir <새 폴더>`로 격리된 Rust 데스크톱과 PC 데이터를 준비한 뒤 `project-filter-notifications` Maestro 흐름을 실행한다. 이 흐름은 프로젝트·worktree 필터와 데스크톱·모바일 양쪽 읽음 상태, 새 알림 수신, 최신 태스크 이동을 확인한다.

## Hook 상태 알림

앱을 사용하는 동안 저장된 모든 PC의 `/api/mobile/events`에 인증된 WebSocket으로 연결한다. hook 상태 변경을 받으면 보드와 열려 있는 태스크의 상태를 갱신하고 시스템 알림을 표시한다. 다른 PC의 알림도 받을 수 있으며, WebSocket과 전경 푸시로 같은 이벤트가 오면 한 번만 표시한다.

알림을 누르면 알림을 보낸 PC를 선택하고 `/api/mobile/tasks/:id`에서 최신 태스크를 조회한 뒤 상세 화면을 연다. 보드의 첫 페이지에 없는 태스크와 앱이 종료된 상태에서 누른 알림도 같은 방식으로 처리한다. 태스크가 삭제되었거나 PC 연결이 해제되었으면 안내를 표시한다.

백그라운드와 화면 잠금에서는 이벤트·터미널 소켓을 닫고 FCM/APNs의 시스템 알림을 사용한다. 앱으로 돌아오면 다시 연결해 보드를 조회한다. Android의 설정에서 강제 종료한 앱은 다시 열기 전까지 푸시를 받지 못하며, iOS의 백그라운드 코드 실행도 보장되지 않는다. 백그라운드에서 앱 코드가 상시 동작하는 것을 전제로 하지 않는다. [FCM 수신 공식 문서](https://firebase.google.com/docs/cloud-messaging/flutter/receive-messages)

### 백그라운드 알림 설정

Firebase 설정 없이도 앱과 전경 WebSocket 알림은 동작한다. **백그라운드 수신에는 모바일 Firebase 설정과 데스크탑의 푸시 중계 연결이 모두 필요하다.**

1. 같은 Firebase 프로젝트에 Android 앱 `com.kanvibe.kanvibe_mobile`과 iOS 앱 `com.kanvibe.kanvibeMobile`을 등록한다. iOS는 Firebase에 APNs 인증 키를 등록하고, Apple Developer의 App ID와 서명 프로파일에도 Push Notifications를 활성화한다. Xcode의 Debug는 development, Profile/Release는 production APNs 환경을 사용한다. [FCM Flutter 설정 공식 문서](https://firebase.google.com/docs/cloud-messaging/flutter/get-started)
2. [Android 설정 예시](config/firebase.android.example.json) 또는 [iOS 설정 예시](config/firebase.ios.example.json)를 `config/firebase.android.local.json` 또는 `config/firebase.ios.local.json`으로 복사하고 해당 앱의 실제 Firebase 공개 설정값을 넣는다. Android와 iOS의 앱 ID·API 키는 각 앱에 맞는 값을 사용한다. 이 파일에 서비스 계정 비밀 키나 중계 인증 비밀값을 넣지 않는다.
3. 모바일 디렉터리에서 플랫폼에 맞게 빌드하고 OS의 알림 권한을 허용한다.

```bash
fvm flutter run --dart-define-from-file=config/firebase.android.local.json
fvm flutter build apk --release --dart-define-from-file=config/firebase.android.local.json
fvm flutter run --dart-define-from-file=config/firebase.ios.local.json
```

Android는 같은 빌드 설정을 네이티브 Firebase 리소스에도 반영하므로 앱 프로세스가 없는 상태에서도 시스템 알림을 받을 수 있다. iOS는 Firebase Messaging 17의 FlutterAppDelegate 알림 처리 수정이 필요하여 Firebase iOS SDK 13을 사용한다. iOS 최소 버전은 기존과 같은 15.0이며, **빌드에는 Xcode 26.2 이상이 필요하다.** Xcode 26.0.1에서는 Swift 패키지 해석 단계에서 실패한다. [Firebase iOS 요구사항](https://firebase.google.com/docs/ios/setup), [알림 처리 수정](https://github.com/firebase/flutterfire/pull/18701)

4. [푸시 중계 서버 설정](../services/mobile-push-relay/README.md)에 따라 서비스 계정을 서버에만 설정한다. 데스크탑 KanVibe를 실행하는 프로세스에 `KANVIBE_MOBILE_PUSH_RELAY_URL`과 `KANVIBE_MOBILE_PUSH_RELAY_TOKEN`을 제공한다. URL은 `/notifications`까지 포함하며 비밀값은 중계 서버의 `relayToken`과 같아야 한다. `.env.example`은 예시이고 데스크탑이 자동으로 읽지 않는다.

```bash
KANVIBE_MOBILE_PUSH_RELAY_URL=http://127.0.0.1:4890/notifications \
KANVIBE_MOBILE_PUSH_RELAY_TOKEN='<relay-config-secret>' cargo run -p kanvibe-app
```

위 명령은 저장소 루트에서 실행한다. 외부 중계 서버는 HTTPS 주소를 사용한다. 푸시 토큰은 모바일이 페어링된 PC마다 인증 후 등록하고 갱신하며, PC 연결을 해제하면 해당 PC의 수신 정보도 함께 제거한다. 중계 요청은 페어링 인증 토큰을 포함하지 않는다.

시스템 푸시 수신은 인터넷을 통해 이뤄지지만, 알림을 누른 뒤의 태스크 조회와 터미널 연결은 저장한 PC 주소로 직접 접속한다. 외부 네트워크에서 사용하려면 Tailscale 등으로 해당 주소에 도달할 수 있어야 한다. PC의 KanVibe가 실행 중이어야 새 hook 이벤트를 발송할 수 있다.

### 수신 구조와 확인 방법

- `features/notifications/data/mobile_notifications.dart`: Firebase·네이티브 알림 표시와 초기/전경 클릭을 처리한다.
- `features/notifications/application/mobile_notification_controller.dart`: PC별 이벤트 구독·재연결·푸시 토큰 갱신·중복 수신을 처리한다.
- `features/notifications/application/notification_navigation_controller.dart`: 저장된 연결에서만 클릭 목적지를 찾고 최신 태스크를 조회한다.
- `PUT/DELETE /api/mobile/notifications`: 현재 인증된 기기의 푸시 수신 정보를 등록·제거한다.

실기기에서는 앱 실행 중, 다른 앱 사용 중, 화면 잠금, 앱 종료 후의 네 경우에 PC hook으로 상태를 변경하고 알림 수신·클릭 이동을 확인한다. 다른 PC를 선택해 둔 상태에서도 같은 확인을 한다. 앱을 다시 열었을 때 보드가 최신 상태인지, 삭제된 태스크와 해제된 PC의 알림이 안내로 처리되는지도 확인한다. Firebase/APNs와 실기기가 없는 자동 테스트는 실제 푸시 전달을 검증하지 않는다.

태스크 화면의 pane 탭 아래 `터미널` / `채팅` 아이콘으로 선택한 pane의 표시 모드를 바꾼다. 외부 키보드에서는 macOS·iOS `⌘⇧J`, Android 등에서는 `Ctrl+Shift+J`를 사용한다. 모드와 초안은 pane별로 유지하며, 상단 `대화 기록`은 기존 히스토리를 연다. `TaskDetailScreen`이 모드를 소유하고 `PaneTerminalView`는 단축키를 CLI 입력보다 먼저 처리한다. 키 조합은 `presentation/pane_chat_shortcut.dart`에서 공유한다.

채팅 모드에서 에이전트가 일하는 동안 대화 맨 아래에 `작업 중…`과 경과 초를 표시하고, 입력이 비어 있으면 전송 버튼을 `응답 중단`으로 바꾼다. 작업 여부는 데스크탑이 CLI 화면으로 판정해 스냅샷의 `agentActivity`(`working`·`idle`·`unknown`)로 보내며, `unknown`이면 보낸 메시지가 기록에 나타날 때까지만 작업 중으로 본다. 판정은 `paneChatAgentWorkingProvider`가 모아 `PaneChatTranscriptList`와 `PaneChatComposer`가 함께 쓴다.

Claude Code·Codex 입력줄에 보내지 않은 글이 남아 있으면 데스크탑이 스냅샷의 `inputDraft`로 그 글을 보낸다. 채팅 입력창이 비어 있고 첨부도 없을 때만 `PaneChatComposerController.importTerminalDraft`가 그 글을 한 번 넣고 `터미널 입력줄의 초안을 가져왔습니다. 보내면 터미널의 초안은 지워집니다.`를 보인다. 같은 초안은 다시 넣지 않고, 이미 쓰던 글은 덮지 않는다. 그 글을 보낼 때는 prompt 본문에 `importedInputDraft`를 함께 보내고, 데스크탑은 입력줄이 그 초안 그대로일 때만 지운 뒤 채팅 글을 보낸다. 지우지 못하면 보내지 않고 오류를 돌려준다. `inputDraft`를 보내지 않는 예전 데스크탑에서는 지금처럼 `CLI에서 응답을 기다리고 있습니다` 안내와 함께 전송을 막는다. 흐름은 `e2e/mobile/flows/pane-chat-draft-import.yaml`이다.

연속된 도구 호출 묶음은 데스크탑과 같은 요약(`명령 2개 실행, 파일 1개 읽음`)을 머리줄에 쓰고, 카드마다 `Shell`·`Edit`·`Read` 같은 종류 이름과 대상을 보인다. 셸 카드를 펼치면 실행한 명령을 `$ 명령` 형태로 구문 강조하고 그 아래에 결과를 보인다. 종류·대상·명령·결과 위치는 데스크탑이 메시지의 `toolActivity`로 보내며(`chat_history/domain/chat_history.dart`의 `ChatToolActivity`), 이 값을 보내지 않는 데스크탑의 도구 호출은 `다른 도구`로 센다. 요약 계산은 `chat_tool_run_summary.dart`, 명령 강조는 데스크탑 `kanvibe_markdown::highlight::shell_command`와 같은 규칙의 `shell_command_highlight.dart`가 맡는다.

도구와 글 사이에는 데스크탑과 같은 타임라인 줄이 끼어든다. 할 일 목록은 대화에서 처음 나올 때만 전체 카드(`할 일 0/3`)로 보이고, 그 뒤 바뀐 목록은 `'write' 끝남 · 'test' 시작 · 할 일 1/3` 같은 한 줄로 접혀 누르면 펼쳐진다. 대화 압축은 `자동 압축 · 303k → 35k` 구분선, CLI 알림은 아이콘과 단계 이름(`안내`·`경고`·`오류`), 사용자 중단은 흐린 `사용자가 중단함` 한 줄이다. 웹 조회·하위 에이전트·계획은 접히는 카드로 보이며, 승인을 기다리는 계획은 처음부터 펼쳐 둔다. 웹 호출은 묶음 요약에서 `웹 N번`으로 따로 센다. 하위 에이전트 카드의 `하위 대화 전체 보기`는 읽기 전용 시트를 열고 `GET /api/mobile/tasks/:taskId/pane-chat/sub-agent?targetToken=&linkKey=`로 그 하위 대화를 읽는다. 값은 데스크탑이 메시지의 `notice`와 `toolActivity.detail`로 보내며(`ChatNotice`·`ChatToolDetail`), 이 값을 보내지 않는 예전 데스크탑에서는 지금처럼 보통 도구 카드로 보이고, 하위 대화 경로를 모르면(404) 시트에 `하위 대화 기록을 찾지 못했습니다`를 보인다. 줄 위젯은 `chat_timeline_rows.dart`, 시트는 `chat_sub_agent_sheet.dart`에 있다.

### 새 채팅 탭

데스크탑의 **New chat** 탭은 터미널 탭 뒤에 CLI 색 아이콘과 대화 제목(시작 전에는 `새 채팅`)으로 보인다. 탭 줄의 `+`에서 **셸 탭**과 **새 채팅**을 고르며(채팅 탭을 보는 중에 셸 탭을 만들면 채팅 화면을 내리고 새 셸 탭을 고른다), 새 채팅은 데스크탑이 마지막으로 쓴 CLI로 열리고 첫 메시지를 보내기 전까지만 Claude·Codex를 바꿀 수 있다. 채팅 탭은 터미널 없이 데스크탑 CLI와 대화하며, 허용 요청은 `허용`·`거절` 카드로, 응답 중에는 `중단` 버튼으로 보인다. 닫으면 확인을 받은 뒤 데스크탑 CLI를 멈춘다. 데스크탑 창과 앱은 같은 탭 목록(`kanvibe-services`의 `ChatTabRegistry`, `DesktopRuntime`이 하나만 소유)을 쓰므로 한쪽에서 만들거나 닫은 탭이 다른 쪽에도 보인다. API는 `/api/mobile/tasks/:taskId/chat-tabs`(`GET` 목록·`POST` 생성)와 `/chat-tabs/:tabId`(`GET` 대화·`PATCH` CLI·`DELETE` 닫기·`POST .../prompt`·`.../interrupt`·`.../approval`)이고, 변화는 소켓 명령 `set-chat-tab-subscription`(`taskIds`)으로 구독해 `chat-tabs-changed` 이벤트로 받는다. `chat-tabs-changed`는 알림 컨트롤러가 여는 상태 소켓으로 들어와 `desktopSocketEventsProvider`로 넘어가므로, 탭을 다시 고르지 않아도 답·작업 중 표시·탭 제목(첫 메시지)이 바뀐다. 구독을 모르는 데스크탑에서는 주기 조회로 동작하고, 구독 중이어도 답을 기다리는 동안에는 5초마다 한 번 대화를 다시 읽어 push를 놓쳐도 작업 중에 머물지 않는다. 경로를 모르는(404) 데스크탑에서는 채팅 탭을 숨기고 `+`가 바로 셸 탭을 만든다. 첫 메시지 전 탭은 대화를 읽는 동안에도 빈 대화와 입력창을 그대로 보이고, 다시 읽는 동안에는 가진 대화를 유지해 본문이 불러오는 표시로 깜빡이지 않는다. 탭 줄은 고른 탭이 잘려 있을 때만 가까운 끝에 맞춰 움직이고, 다 보이는 탭을 고르면 움직이지 않는다. 앱 쪽 코드는 `features/chat_tabs/`에 있다.

입력창 위의 설정 버튼은 Paseo식 **에이전트 설정** 시트를 연다. 모델 줄을 누르면 Claude·Codex 묶음(접기, 아래 `모든 모델 검색...`)으로 모델을 고르고, 홈에서는 사고 강도 슬라이더, Fast·Ultracode 스위치(모델이 받을 때만), 권한 모드 목록(Bypass·Full access는 경고 색)을 바꾼다. 값은 데스크탑이 확인한 뒤에 반영되고 데스크탑 채팅 탭의 모델 버튼과 같은 값이다. 대화 중에 바꾼 값은 다음 메시지부터 적용되고, 다른 CLI의 모델은 첫 메시지 전에만 고를 수 있다(그때 CLI도 함께 바뀐다). API는 `/chat-tabs/:tabId/agent-settings`(`GET` 설정과 두 CLI의 선택지, `PUT` 변경)이고, 탭 목록의 `agentSettings`가 없는 데스크탑에서는 설정 버튼을 숨긴다.

## 원격 Herdr 터미널 연결

A에 등록된 원격 B의 Herdr pane은 A의 인증된 TLS API로 연결 권한을 받은 뒤 B에 직접 연결한다. B의 포트에 닿지 않으면 같은 B 스트림을 A가 중계한다. 연결 뒤 전송한 키는 재접속 때 다시 보내지 않으며, 화면을 떠나거나 앱이 배경으로 가면 준비 중인 요청과 소켓도 취소한다.

`POST /api/mobile/tasks/:taskId/panes/:paneId/connection`은 일회 연결 권한과 B의 주소·인증서 지문을 돌려준다. 이 응답은 저장한 PC 페어링에 기록하지 않는다. B에는 task/pane capability만 보내고 A의 페어링 토큰은 전달하지 않는다. 직접 연결이 실패하면 기존 A의 `/api/mobile/stream`에 `grantId`를 붙여 연결한다. 권한 만료는 서버가 판단하므로 모바일 시계 차이로 거절하지 않는다. 이전 A의404/405, 로컬·지원하지 않는 세션과 평문 페어링은 기존 연결 경로를 사용한다.

`common/network/pane_connection.dart`가 응답을 검증하고, `DesktopClient.openPaneStream`이 경로 선택과 취소를 맡는다. `pinned_http_client.dart`는 HTTP 인증 헤더를 보내기 전에 실제 TLS peer의 SHA256 지문을 확인한다. 위젯은 기다리던 연결 결과가 현재 화면의 것인지 확인하고 지난 결과는 닫는다.

기기 검증은 `remote-terminal-transport` Maestro 흐름을 사용한다. 이 흐름이 쓰던 TS fixture(`remoteTerminalFixture.cjs`)는 TS 원격 agent와 모바일 라우트를 직접 불러 가짜 B를 만들었으므로 TS 코드와 함께 지웠고, Rust 데스크톱용 fixture는 아직 없다.

## 검증

```bash
fvm flutter analyze
fvm dart format --output=none --set-exit-if-changed lib test
fvm flutter test
fvm flutter build apk --debug
fvm flutter build apk --release
```

릴리스 빌드까지 확인하는 이유는, 권한과 평문 트래픽 설정이 debug 매니페스트에만 있어도 `--debug`는
그대로 통과하기 때문이다. 릴리스에서만 요청이 막히는 결함은 여기서만 드러난다.

`flutter_secure_storage`가 API 37 이상을 요구해서 `android/app/build.gradle.kts`의 `compileSdk`를
Flutter 기본값보다 한 단계 올려 두었다.

### 기기 E2E용 데스크톱 fixture

Maestro 흐름은 `e2e/fixtures/`의 Python 3(표준 라이브러리만) fixture가 띄운 격리 Rust 데스크톱을 상대한다.
fixture는 `target/release/kanvibe`(다른 경로는 `--app`)를 자체 Xvfb 화면에서 자동 QA 모드로 띄우고,
`--run-dir`(새 폴더)에 DB·로그·데스크톱 화면·probe 관측 기록을 남긴다. HOME·XDG·tmux 소켓은 짧은 임시 폴더로
따로 두므로 사용자의 `~/.kanvibe`, tmux 기본 서버, herdr는 건드리지 않는다. 흐름이 끝나면 fixture에 Ctrl+C(SIGINT)를 보내
앱·tmux·herdr·Xvfb를 정리한다.

```bash
cargo build --release -p kanvibe-app
python3 e2e/fixtures/prepare_qa_desktop.py --run-dir <새 폴더> [--default-session-type herdr]
maestro test -e APP_ID=com.kanvibe.kanvibe_mobile e2e/mobile/flows/mobile-journey.yaml
```

`python3 e2e/run.py mobile`은 아래 표대로 fixture를 띄우고 흐름을 돌린 뒤 fixture를 정리하기를 흐름마다 반복하고 결과를 한 표로 모은다(`e2e/README.md`).

| fixture | 흐름 |
| --- | --- |
| `prepare_qa_desktop.py` | mobile-journey, herdr-terminal, terminal-*, task-* 등 hook 39736·probe 19737 흐름. terminal-tab-overview-sheet는 `--split-pane-title qa-reviewer`로 첫 창을 나누고 오른쪽 pane에 이름을 붙인다. chat-tabs는 `--fake-chat-cli`로 New chat 탭의 `claude`를 정해진 답을 보내는 가짜 CLI(`e2e/fixtures/fake_chat_tab_claude.py`)로 바꾼다 |
| `prepare_notification_desktop.py` | project-filter-notifications, task-detail-notification-read |
| `prepare_project_registration_desktop.py` | project-registration |
| `prepare_chat_history_desktop.py` | chat-history(`--run-dir`에 포트를 맞춘 사본), pane-chat-*(`--pane-chat`, `--live-cli`, `--draft-import`), session-graph-open-pane·session-graph-card-resize(`--pane-chat`). `fixture.json`의 `maestroEnv`를 `-e`로 넘긴다 |
| `multi_pc_fixture.py` | multi-pc, chat-history-multi-pc의 가짜 PC 둘 |

## 배포용 서명 (Android)

`android/key.properties`가 있으면 릴리스 빌드가 그 키로 서명되고, 없으면 debug 키로 떨어진다.
Play는 debug 키로 서명된 AAB를 받지 않으므로 배포 전에 업로드 키를 한 번 만들어 둔다.

```bash
keytool -genkeypair -v -keystore ~/kanvibe-upload.jks -storetype PKCS12 \
  -keyalg RSA -keysize 2048 -validity 10000 -alias upload
```

```properties
# android/key.properties — 저장소에 올라가지 않는다(android/.gitignore)
storePassword=<위에서 정한 비밀번호>
keyPassword=<위에서 정한 비밀번호>
keyAlias=upload
storeFile=/home/<사용자>/kanvibe-upload.jks
```

`storeFile`의 상대 경로는 `android/`를 기준으로 읽는다. 항목이 하나라도 빠지면 gradle이 그 자리에서
멈춘다 — 조용히 debug 키로 떨어지면 Play가 거절할 때까지 서명이 잘못된 줄 모르기 때문이다.
확인은 `cd android && ./gradlew :app:signingReport`의 `Variant: release` 항목이 `Config: release`인지로 한다.

**이 keystore를 잃으면 같은 앱을 다시 올릴 수 없다.** 비밀번호와 함께 따로 보관한다.

Play에 올릴 때마다 `pubspec.yaml`의 `version:` 뒤 빌드 번호(`0.1.0+1`의 `+1`)를 올려야 한다.
같은 versionCode는 두 번 받지 않는다. iOS는 `flutter build ipa`가 export 단계에서
App Store Connect를 조회해 `CFBundleVersion`을 스스로 올리므로 손댈 것이 없다.

## 모바일 접속 중 터미널 크기

모바일에서 터미널을 보고 있는 동안 PC의 같은 터미널 크기도 바뀐다. 탭을 벗어나거나 앱을 배경으로 보내거나 연결을 닫으면 PC의 크기로 돌아간다. 여러 모바일이 같은 tmux 창이나 terminal을 보고 있다면 마지막으로 크기를 보낸 기기를 우선하고, 그 기기가 나가면 남은 기기의 크기를 적용한다.

tmux는 창 크기 정책과 분할 배치를 함께 보관했다가 마지막 모바일 연결이 끝날 때 복원한다. Herdr는 pane마다 `terminal session control`로 실제 프로그램 크기를 바꾸고, `terminal.release`로 최신 PC 크기에 돌려놓는다. 이미 다른 controller가 제어 중이면 강제로 빼앗지 않는다. 관찰 스트림도 같은 행·열을 사용한다.

Zellij는 모바일에서 선택한 pane의 탭을 PC에서도 활성화한 뒤, KanVibe가 소유한 task 연결의 PTY 크기를 조정한다. pane의 테두리·분할 비율·상태바를 제외한 실제 프로그램 행·열이 맞는지 다시 확인하므로, 여러 탭과 분할 pane도 화면 맞춤을 지원한다. 마지막 모바일 연결이 끝나면 가장 최근 PC 크기를 적용하고 PC 탭은 마지막으로 선택한 탭을 유지한다. floating pane은 절대 행·열로 조정하고 원래 좌표와 크기로 복원한다. 같은 탭에 붙은 다른 클라이언트가 더 작은 화면을 요구하면 Zellij가 크기를 제한할 수 있다.

출력은 tmux의 `capture-pane`/`pipe-pane`, Zellij의 pane id를 지정한 `dump-screen`, Herdr의 `pane read`/`terminal session observe`로 읽는다. Herdr는 출력이 잠잠해질 때 늘어난 이력을 다시 받는다. 마우스 모드가 프레임에 없어 스와이프는 항상 화면만 스크롤한다. wire의 text 프레임은 키 입력, binary JSON의 `type: resize`는 크기 조정으로 구분한다. 모바일 화면 맞춤에는 이 기능을 지원하는 데스크탑 빌드도 필요하다.

터미널의 Powerline/Nerd Font 기호는 [Nerd Fonts Symbols Only v3.5.1](https://github.com/ryanoasis/nerd-fonts/tree/v3.5.1/patched-fonts/NerdFontsSymbolsOnly)을 보조 글꼴로 사용한다. 원본 파일과 MIT 라이선스를 `assets/fonts/`에 포함한다.

탭 추가는 인증된 `POST /api/mobile/tasks/:taskId/tabs`를 사용한다. 데스크탑의 기존 탭 생성 서비스를 재사용하며 tmux·Zellij·Herdr·일반 terminal 및 원격 SSH 대상의 worktree에서 셸을 연다. 탭 추가를 지원하는 데스크탑 빌드가 필요하다. 모바일 목록과 추가 요청 상태는 `common/providers.dart`의 `TaskSurfacesController`가 관리한다.

### 태스크 삭제와 탭 닫기

보드 카드를 길게 누르면 태스크를 삭제하고, 터미널 탭의 닫기(×) 버튼은 누른 탭 하나만 닫는다. 두 동작은 HTTP가 아니라 상태 WebSocket(`/api/mobile/events`)으로 데스크탑에 명령을 보낸다. 상태 시트의 삭제도 같은 경로를 쓴다.

- 앱 → 데스크탑: `{type:"command", requestId, command, ...}`. `command`는 `delete-task`(`taskId`, `isForced`), `get-tab-close-info`(`taskId`, `paneId`), `close-tab`(`taskId`, `paneId`), `get-pane-chat-modes`(`taskId`), `set-pane-chat-mode`(`taskId`, `paneId`, `isEnabled`)다. 마지막 두 명령은 pane별 채팅 모드를 데스크탑 앱 설정에 읽고 쓴다.
- 데스크탑 → 앱: 요청한 소켓에만 `{type:"command-result", requestId, ok, ...}`를 보낸다. 실패는 `code`(`dirty-worktree`, `task-not-found`, `pane-not-found`, `last-tab`, `session-unavailable`, `invalid-command`, `unsupported-command`, `server-error`)와 한국어 `error`를 싣는다.
- 데스크탑은 `connected` 이벤트의 `commands`로 지원하는 명령을 알린다. 이 목록이 없거나 명령이 빠져 있으면 앱은 아무것도 보내지 않고 "데스크탑 앱을 업데이트해 주세요"를 보여 준다. 이벤트 소켓이 열려 있지 않으면 즉시 연결 끊김 안내를 보여 준다.
- 탭이 하나뿐이면 닫기 버튼이 비활성이고 데스크탑도 `last-tab`으로 거절한다. 실행 중인 프로세스가 있으면(`bash`·`zsh` 같은 유휴 셸 제외) 이름을 보여 주며 한 번 더 묻고, 조회가 실패해도 묻는다.

파일 구성은 `common/network/desktop_command.dart`(명령 값과 예외), `common/network/desktop_client.dart`의 `runCommand`(requestId 매칭과 타임아웃), `common/providers.dart`의 `TaskSurfacesController.closeTab`(탭 목록 상태), `features/board/application/task_deletion.dart`(삭제 결과를 화면 안내로 바꿈)다. 데스크탑 쪽은 `electron/mobileCommands.js`가 명령을 검증해 `mobileBridgeService`에 넘긴다. 태스크 삭제용 HTTP `DELETE /api/mobile/tasks/:id`는 없앴고, 소켓 명령만 쓴다. 기기 검증은 `.maestro/flows/task-delete-tab-close.yaml`이며, 격리 데스크탑 fixture가 필요하다.

### 알림 상태 선택

**알림 → 알림 설정**에서 현재 PC의 상태 변경 알림을 켜거나 끄고 Todo, Progress, Pending, Review, Done 중 받을 상태를 선택한다. 기본 선택은 Progress·Pending·Review이며, 전체 알림을 꺼도 선택한 상태는 유지한다. 선택한 상태가 없으면 상태 변경 알림을 받지 않는다. 설정은 현재 PC의 데스크탑과 모바일이 공유하고 앱을 다시 열어도 유지된다. 다른 PC는 해당 PC의 설정을 사용한다.

설정은 전경 시스템 알림과 백그라운드 푸시에 적용한다. 알림을 끈 상태도 보드와 열린 태스크는 계속 갱신된다. 기존 알림함과 읽음 상태는 그대로 사용할 수 있다. 백그라운드 푸시는 위의 Firebase·중계 설정이 필요하다.

인증된 `GET/PATCH /api/mobile/notification-settings`는 기존 데스크탑 AppSettings를 읽고 쓴다. PATCH는 `isEnabled: boolean`과 `enabledStatuses: string[]`를 받으며 잘못된 상태는 400으로 거절한다. 구버전 PC에서 설정 조회가 실패하면 데스크탑을 업데이트한다. 설정 화면은 `features/notifications/presentation/notification_settings_screen.dart`, 비동기 상태와 저장은 `application/notification_settings_controller.dart`, 불변 설정 값은 `domain/notification_settings.dart`가 소유한다.

모바일에 연결하기 전에 쌓인 출력도 스크롤할 수 있도록 tmux는 이전 2000줄을 함께 가져오고, Herdr는 `pane read --source recent`로 이전 출력을 가져온다. Zellij는 `dump-screen`으로 지금 보이는 화면만 가져오고 이전 출력은 Zellij 자체 스크롤로 본다. Zellij는 기존 pane 지정 덤프 API를 지원하는 버전이 필요하며 모바일 터미널은 최대 2000줄을 보관한다. 스크롤 중 화면 덤프가 갱신되어도 기존 xterm 스크롤 위치를 유지한다. tmux는 화면 크기를 바꾼 뒤 새 크기의 화면을 다시 받아 마지막 출력과 커서 위치도 유지한다.

격리 데스크탑 fixture(`python3 e2e/fixtures/prepare_qa_desktop.py --run-dir <새 폴더>`)에 이전 출력을 준비하고 모바일을 페어링해 보드를 연 뒤 `e2e/mobile/flows/terminal-notification-settings.yaml`로 설정 저장·재진입과 터미널 스와이프를 검증한다. 녹화는 흐름 안의 `startRecording`을 사용한다.

Herdr 세션은 같은 fixture에서 `e2e/mobile/flows/herdr-terminal.yaml`로 생성·입력·손가락 스크롤·단축키 구성을 검증한다. fixture에 `--default-session-type herdr`를 주고, fixture를 띄우는 셸의 `PATH`에 `herdr`가 있어야 한다.

## 터미널 글자 선택과 복사

터미널 글자를 길게 누르면 그 단어가 선택되고, 손을 떼면 선택 양끝에 손잡이가, 선택 근처에 **복사**·**붙여넣기** 버튼 줄이 나타난다. 손잡이를 끌어 글자 단위로 범위를 늘리거나 줄인 다음 **복사**를 누르면 휴대폰 클립보드에 저장한다. 한글과 여러 줄을 함께 복사할 수 있고 터미널 격자 크기는 바뀌지 않는다. tmux, Zellij, Herdr, 일반 터미널에서 같은 방식으로 동작한다.

**붙여넣기**는 휴대폰 클립보드의 글자를 지금 열린 터미널에 입력으로 보낸다. 글자가 없는 곳을 길게 누르면 붙여넣기만 있는 버튼 줄이 뜬다. 줄바꿈이 들어 있는 글자는 원격 셸이 그대로 받으므로 여러 줄 명령은 붙여넣는 즉시 실행될 수 있다.

손잡이를 화면 가장자리로 끌어도 화면이 따라 스크롤되지는 않는다. 보이는 범위보다 넓게 선택하려면 화면을 민 뒤 손잡이를 다시 끈다. 터미널 밖을 누르면 버튼 줄만 내려가고, 터미널을 짧게 누르면 선택이 풀린다. 선택 범위는 `features/task_detail/presentation/widgets/pane_terminal_view.dart`의 기존 터미널 컨트롤러가 가지고, 손잡이와 버튼 줄은 같은 폴더의 `terminal_selection_overlay.dart`가 그린다.

손가락으로 위아래로 밀면 이전 출력과 최신 출력 사이를 스크롤한다. 전체 화면 프로그램이 떠 있거나 Zellij·Herdr pane이면 밀기를 화살표 키로 바꾸지 않고 마우스 휠로 멀티플렉서에 넘겨, 멀티플렉서가 자기 휠 규칙대로 처리하게 한다. tmux는 기본 휠 바인딩처럼 마우스 보고를 켠 프로그램에는 휠을 넘기고, 켜지 않은 전체 화면 프로그램에는 아무것도 보내지 않으며, copy-mode에서는 5줄씩 움직인다. Zellij는 데스크탑에 붙은 Zellij 클라이언트에 실제 휠을 넣으므로 Zellij의 마우스 설정과 규칙(전체 화면 프로그램에는 화살표 키, 그 밖에는 자체 스크롤백)을 그대로 따른다. tmux와 Herdr는 접속 전의 이력도 가져오며 모바일에는 최근 2,000줄까지 보관한다. Zellij 화면이 갱신돼도 선택 중인 글자는 유지하고, 복사하거나 선택을 해제하면 최신 화면을 적용한다. 이력·모드 복원에는 이 기능이 포함된 데스크탑 빌드가 필요하다.

## 태스크 상단 메뉴

앱 표시 폭이 768 미만이면 태스크 상단의 **태스크 메뉴(⋮)**에서 새 태스크, 채팅 History, 정보, 상태 옮기기, 세션 종류 바꾸기, PR 열기를 선택한다. PR 항목은 저장 링크 또는 브랜치가 있을 때 나타나며, 링크가 없으면 PC에서 PR을 찾아 연다. 데스크탑과 같이 태스크 dock에는 PR 탭이 없고, PR은 이 항목으로만 연다. 실행 중 AI 세션·변경 파일·터미널 관리·정보 수정·관련 작업도 메뉴에서 연다. 768 이상인 태블릿이나 펼친 폴더블에서는 기존 상단 아이콘을 유지한다. 기기 종류가 아니라 실제 사용 가능한 화면 폭을 기준으로 전환하므로 분할 화면·회전·접힘에도 반영된다. 액션 정의와 분기는 `features/task_detail/presentation/task_detail_screen.dart`가 소유하며 기존 동작·상태 provider는 유지한다. Maestro의 `opens-task-menu.yaml`은 좁은 화면에서만 메뉴를 열어 같은 selector를 사용한다.


## Desktop 기능과 모바일 기능 맞추기

보드 메뉴에서 **기기 설정**, **PC 설정**, **AI 계정**, **AI 사용량**, **Pane 레이아웃**, **프로젝트 등록**을 연다. 기기 설정의 언어(한국어·영어·중국어)와 테마(시스템·라이트·다크)는 이 기기에만 저장한다. PC 설정의 기본 세션·정렬·동기화 설정은 현재 선택한 PC와 공유한다.

**알림함** 상단과 **PC 설정**의 동기화 카드는 같은 PC 실행 상태를 사용한다. worktree 탐색, PR 확인, 변경 가져오기의 실제 단계를 표시하며, 실행 중에는 시작 버튼을 잠근다. 다른 화면을 사용해도 PC에서 처리는 계속되고 재연결하면 최신 상태를 읽는다. **탐지 항목 N개**를 누르면 검토 대화상자를 연다. 삭제 대상을 확인하면 대화상자를 즉시 닫고 백그라운드에서 순차 정리한다. 같은 버튼은 **정리 중**으로 바뀌며, 다시 눌러 진행과 결과를 확인할 수 있다. 검토 창을 닫아도 정리는 계속되며 성공한 항목은 탐지 수에서 제외한다. `notifications/application/background_sync_controller.dart`가 연결별 상태와 중복 시작을 관리하고, `data/background_sync_repository.dart`가 `GET /api/mobile/sync/status`와 즉시 응답하는 `POST /api/mobile/sync/start`를 호출한다. `presentation/background_sync_card.dart`는 알림함과 PC 설정이 함께 사용한다.

- 보드 전체 검색, 현재 보드 찾기, 프로젝트 본체/일반 태스크 필터, 복수 정렬 기준, 완료 태스크 더보기를 제공한다. 카드에는 설명·프로젝트 아이콘·세션·AI 실행 수·변경량을 표시한다. 데스크탑 카드처럼 상태 줄과 수정 시각은 두지 않고, 우선순위는 제목 옆 기호로, 실행 머신(로컬 또는 SSH host)은 카드 아래 줄에 표시한다. 리스트 레일 행도 미읽음 알림 수와 원격 작업의 실행 머신을 표시한다. 보드 상단 사용량은 5시간 창을 우선 표시하고, 5시간 창이 없는 계정은 모델 구분 없는 7일 창을 `7일 N%`로 표시한다.
- 태스크 설명·우선순위·프로젝트 색상을 편집하고, 관련 작업과 기준 브랜치 작업을 연다. 생성 시 세션 종류를 고를 수 있고, 브랜치 없는 기존 태스크를 같은 ID의 브랜치 작업으로 전환한다. Done 안내는 리소스 보존을 설명하며 다시 묻지 않기를 저장한다.
- 변경 파일 목록에서 원본과 현재 내용을 비교하고 텍스트 파일을 편집·저장한다. Viewed 표시는 열린 검토 화면의 로컬 상태다. 저장하지 않은 편집은 나가기 전에 확인한다.
- 터미널 관리에서 탭 이름·순서와 선택한 pane의 이름을 바꾸고, 원격 태스크에서 클립보드 이미지를 전송한다. 지원 이미지는 PNG/JPEG이며 전송 크기는 2MiB, 이미지 크기는 16MP 이하다. pane 이름은 tmux·Zellij·Herdr pane에 붙이며(`PATCH /api/mobile/tasks/:taskId/panes/:paneId`), pane 탭에서 실행 명령 대신 표시되고 데스크탑 pane 머리글에도 같은 이름이 보인다. 이름이 없는 plain 터미널에는 이 버튼이 없다.
- AI 실행 세션과 호출 그래프·타임라인, 여러 provider의 대화, 메시지 역할 필터·본문 검색, Markdown·표·Mermaid를 제공한다. 계정 로그인은 연결된 PC의 CLI를 사용하므로 provider가 지원하는 로그인 방식이 필요하다.
- 보드의 세션 그래프는 tmux·Zellij·Herdr pane과 KanVibe 자체 터미널 탭에서 도는 에이전트를 카드로 보인다. 카드의 터미널 열기는 그 pane이 든 탭을 연다. Zellij와 자체 터미널의 카드는 이 수집을 지원하는 데스크탑 버전에서만 나타나며, 예전 데스크탑에서는 tmux·Herdr 카드만 보인다. 에이전트 카드의 아래 모서리를 끌면 그 카드 높이가, 오른쪽 모서리를 끌면 에이전트 열 전체 폭이 바뀐다(기본 폭 244dp부터 900dp까지). 데스크탑 그래프도 같은 규칙이다.
- 프로젝트 등록에서 PC 로컬 또는 설정된 SSH host를 탐색한다. 등록 삭제는 연결된 태스크의 DB 등록도 삭제하며, Git 저장소와 폴더는 보존한다.
- 태스크 상세가 보일 때 관련 알림을 읽음 처리하고, hook 대상 누락·설치 실패 같은 운영 경고를 표시한다.

Mermaid 원문은 페어링된 PC의 `POST /api/mobile/diagrams/render`로 전송해 최고 품질 JPEG로 받는다. 다이어그램의 라이트·다크 배경은 불투명하게 렌더링한다. 모바일은 응답 MIME과 이미지 헤더·크기를 검증하며 기존 PNG 응답도 지원한다. 응답의 `naturalWidth`가 화면보다 넓으면 그 너비(최대 1200)로 한 번 더 받아 줄이지 않고 옆으로 밀어 읽게 하며, 이 값을 보내지 않는 데스크탑에서는 화면 너비 이미지 하나만 쓴다. 실제 이미지 프레임이 준비된 뒤 준비 완료를 표시하고, 확대·원문 보기·복사와 실패 시 재시도를 제공한다. PC 렌더링 API를 지원하는 데스크탑 버전이 필요하다.

실제 OAuth·SSH·푸시와 iOS 검증 여부는 해당 실행의 QA 보고서에서 확인한다.

정리 상태는 `notifications/application/sync_review_controller.dart`가 알림별 선택·성공·실패를 보존하고, `sync_review_cleanup_controller.dart`가 현재 PC의 정리 작업을 공유한다. 정리를 시작한 검토만 화면이 닫힌 뒤에도 보존하며 PC나 토큰이 바뀌면 이전 작업의 표시 상태를 버린다. `presentation/sync_review_button.dart`와 `sync_review_screen.dart`는 탐지 버튼·검토 대화상자를 구성하고 알림함과 PC 설정에서 같은 작업을 다시 연다.
