#!/usr/bin/env bash
# macOS 개발 실행: 디버그 kanvibe를 최소 .app(번들 ID com.kanvibe.desktop.dev)에 넣어 open으로 띄운다.
#
# macOS 알림(UNUserNotificationCenter)은 번들 ID가 있는 앱에서만 뜬다. `cargo run`은 번들 밖의 바이너리라
# 알림이 모두 버려지므로, 개발 중에 실제 알림을 보려면 이 스크립트로 띄운다.
# 번들 ID는 릴리스(com.kanvibe.desktop)와 달라서 설치된 앱과 알림 권한·설정을 나눠 쓰지 않는다.
# `packaged` 기능 없이 빌드한 디버그 바이너리이므로 `cargo run -p kanvibe-app`과 같은 개발 데이터 디렉터리
# (<appData>/kanvibe-dev)와 hook 포트 19736을 쓴다. 설치된 앱 데이터는 `--data-source=application`을 넘길 때만 복사한다.
# 셸 환경 변수, 셸 시작 파일, 전역 설정은 건드리지 않는다.
#
# 사용: packaging/macos/run-dev-bundle.sh [-- <kanvibe 인자...>]
#   예: packaging/macos/run-dev-bundle.sh -- --data-source=application
# 이미 떠 있는 KanVibe Dev가 있으면 open은 그 창을 앞으로 가져올 뿐 새 빌드를 띄우지 않으므로, 먼저 종료한다.
# 실제 macOS에서는 실행해 보지 못했다(미검증). Linux에서 macOS 도구를 가짜로 바꿔 번들 조립만 확인했다.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# cargo가 쓰는 target 디렉터리. CARGO_TARGET_DIR이 있으면 그 경로에 산출물이 생긴다
cargo_target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
release_bundle_identifier="com.kanvibe.desktop"
dev_bundle_identifier="$release_bundle_identifier.dev"
app="$cargo_target_dir/debug/KanVibe-Dev.app"
app_arguments=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --) shift; app_arguments=("$@"); break ;;
    *) echo "unknown argument: $1 (pass app arguments after --)" >&2; exit 2 ;;
  esac
done

fail() {
  echo "[kanvibe] $*" >&2
  exit 1
}

run() {
  echo "[kanvibe] \$ $*"
  "$@"
}

# 릴리스 Info.plist 템플릿에서 번들 ID와 이름만 개발용으로 바꾼다. 개발 실행은 버전을 0.0.0으로 본다
render_dev_info_plist() {
  local plist_file="$1"
  sed -e 's/@VERSION@/0.0.0/g' \
    -e "s#<string>$release_bundle_identifier</string>#<string>$dev_bundle_identifier</string>#" \
    -e 's#<string>KanVibe</string>#<string>KanVibe Dev</string>#g' \
    "$repo_root/packaging/macos/Info.plist.in" > "$plist_file"
  grep -qF "<string>$dev_bundle_identifier</string>" "$plist_file" \
    || fail "Info.plist.in no longer contains CFBundleIdentifier $release_bundle_identifier"
  plutil -lint "$plist_file" >/dev/null
}

assemble_dev_app() {
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  install -m 0755 "$cargo_target_dir/debug/kanvibe" "$app/Contents/MacOS/kanvibe"
  # pane 셸의 codex 래퍼. 앱이 실행 파일 옆에서 찾는다
  install -m 0755 "$cargo_target_dir/debug/kanvibe-codex-shim" "$app/Contents/MacOS/kanvibe-codex-shim"
  render_dev_info_plist "$app/Contents/Info.plist"
  install -m 0644 "$repo_root/resources/icon.icns" "$app/Contents/Resources/icon.icns"
  # 알림 권한이 Info.plist와 묶이도록 임시(ad-hoc) 서명한다. 인증서는 쓰지 않는다
  run codesign --force --sign - "$app/Contents/MacOS/kanvibe-codex-shim"
  run codesign --force --sign - "$app"
}

main() {
  [[ "$(uname -s)" == Darwin ]] || fail "run-dev-bundle.sh requires macOS (open, codesign, plutil)"
  run cargo build -p kanvibe-app --bin kanvibe -p kanvibe-codex-shim --bin kanvibe-codex-shim \
    --manifest-path "$repo_root/Cargo.toml"
  assemble_dev_app
  echo "[kanvibe] bundle: $app ($dev_bundle_identifier)"
  run open "$app" --args ${app_arguments[@]+"${app_arguments[@]}"}
}

main
