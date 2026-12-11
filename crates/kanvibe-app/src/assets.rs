//! 앱이 번들하는 아이콘·브랜드 이미지. GPUI Kit 컴포넌트가 쓰는 기본 아이콘은 그 뒤에서 찾는다.
//! 아이콘 SVG는 TS 컴포넌트의 인라인 SVG 경로를 그대로 옮겼다(파일 이름이 원래 쓰인 자리를 말한다).

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

pub mod icon_paths {
    /// Board 헤더 프로젝트 스캔 버튼
    pub const FOLDER_PLUS: &str = "icons/kanvibe/folder-plus.svg";
    /// Board 헤더 설정 버튼
    pub const SETTINGS: &str = "icons/kanvibe/settings.svg";
    /// `NotificationCenterButton`
    pub const BELL: &str = "icons/kanvibe/bell.svg";
    /// `BoardSortPicker` 정렬 아이콘
    pub const SORT_LINES: &str = "icons/kanvibe/sort-lines.svg";
    /// `DesktopFilter` 모니터 아이콘
    pub const MONITOR: &str = "icons/kanvibe/monitor.svg";
    /// `ProjectSelector`·`DesktopFilter`의 12px 펼침 표시
    pub const CHEVRON_DOWN_SMALL: &str = "icons/kanvibe/chevron-down-small.svg";
    /// 채팅 도구 묶음·도구 카드·생각 줄의 꺾쇠. 펼친 정도만큼 돌려 그린다
    pub const CHEVRON_RIGHT: &str = "icons/kanvibe/chevron-right.svg";
    /// 실패한 도구 호출
    pub const CIRCLE_ALERT: &str = "icons/kanvibe/circle-alert.svg";
    /// 채팅 생각 줄과 "생각 N초"
    pub const BRAIN: &str = "icons/kanvibe/brain.svg";
    /// 채팅 웹 호출 카드
    pub const GLOBE: &str = "icons/kanvibe/globe.svg";
    /// 채팅 하위 에이전트 카드
    pub const BOT: &str = "icons/kanvibe/bot.svg";
    /// 채팅 할 일 카드와 변화 줄
    pub const LIST_CHECKS: &str = "icons/kanvibe/list-checks.svg";
    /// 채팅 계획 카드
    pub const MAP: &str = "icons/kanvibe/map.svg";
    /// 채팅 대화 압축 줄
    pub const FOLD_VERTICAL: &str = "icons/kanvibe/fold-vertical.svg";
    /// 채팅 경고 알림 줄
    pub const TRIANGLE_ALERT: &str = "icons/kanvibe/triangle-alert.svg";
    /// 채팅 알림 줄
    pub const INFO: &str = "icons/kanvibe/info.svg";
    /// 채팅 중단 줄
    pub const SQUARE_STOP: &str = "icons/kanvibe/square-stop.svg";
}

/// AI provider 색 아이콘(TS `AiProviderIcon`, `@lobehub/icons-static-svg`). 색이 있어 `svg()`가 아니라 `img()`로 그린다
pub mod provider_icon_paths {
    pub const CLAUDE: &str = "icons/providers/claude-color.svg";
    pub const CODEX: &str = "icons/providers/codex-color.svg";
    /// 흰 바탕 사각형을 뺀 한 색 로고. 글자색으로 칠하는 자리(에이전트 설정)에 쓴다
    pub const CODEX_MONO: &str = "icons/providers/codex-mono.svg";
    pub const GEMINI: &str = "icons/providers/gemini-color.svg";
    pub const OPENCODE: &str = "icons/providers/opencode.svg";
}

pub mod image_paths {
    /// 라이트 테마 로고(원본)
    pub const LOGO: &str = "branding/kanvibe-logo.png";
    /// 다크 테마 로고. CSS `filter: invert(1)`과 같게 RGB만 뒤집고 알파는 둔 파일이다
    pub const LOGO_INVERTED: &str = "branding/kanvibe-logo-inverted.png";
}

const BUNDLED_ASSETS: [(&str, &[u8]); 24] = [
    (
        icon_paths::FOLDER_PLUS,
        include_bytes!("../assets/icons/folder-plus.svg"),
    ),
    (
        icon_paths::SETTINGS,
        include_bytes!("../assets/icons/settings.svg"),
    ),
    (icon_paths::BELL, include_bytes!("../assets/icons/bell.svg")),
    (
        icon_paths::SORT_LINES,
        include_bytes!("../assets/icons/sort-lines.svg"),
    ),
    (
        icon_paths::MONITOR,
        include_bytes!("../assets/icons/monitor.svg"),
    ),
    (
        icon_paths::CHEVRON_DOWN_SMALL,
        include_bytes!("../assets/icons/chevron-down-small.svg"),
    ),
    (
        icon_paths::CHEVRON_RIGHT,
        include_bytes!("../assets/icons/chevron-right.svg"),
    ),
    (
        icon_paths::CIRCLE_ALERT,
        include_bytes!("../assets/icons/circle-alert.svg"),
    ),
    (
        icon_paths::BRAIN,
        include_bytes!("../assets/icons/brain.svg"),
    ),
    (
        icon_paths::GLOBE,
        include_bytes!("../assets/icons/globe.svg"),
    ),
    (icon_paths::BOT, include_bytes!("../assets/icons/bot.svg")),
    (
        icon_paths::LIST_CHECKS,
        include_bytes!("../assets/icons/list-checks.svg"),
    ),
    (icon_paths::MAP, include_bytes!("../assets/icons/map.svg")),
    (
        icon_paths::FOLD_VERTICAL,
        include_bytes!("../assets/icons/fold-vertical.svg"),
    ),
    (
        icon_paths::TRIANGLE_ALERT,
        include_bytes!("../assets/icons/triangle-alert.svg"),
    ),
    (icon_paths::INFO, include_bytes!("../assets/icons/info.svg")),
    (
        icon_paths::SQUARE_STOP,
        include_bytes!("../assets/icons/square-stop.svg"),
    ),
    (
        provider_icon_paths::CLAUDE,
        include_bytes!("../assets/icons/providers/claude-color.svg"),
    ),
    (
        provider_icon_paths::CODEX,
        include_bytes!("../assets/icons/providers/codex-color.svg"),
    ),
    (
        provider_icon_paths::CODEX_MONO,
        include_bytes!("../assets/icons/providers/codex-mono.svg"),
    ),
    (
        provider_icon_paths::GEMINI,
        include_bytes!("../assets/icons/providers/gemini-color.svg"),
    ),
    (
        provider_icon_paths::OPENCODE,
        include_bytes!("../assets/icons/providers/opencode.svg"),
    ),
    (
        image_paths::LOGO,
        include_bytes!("../assets/branding/kanvibe-logo.png"),
    ),
    (
        image_paths::LOGO_INVERTED,
        include_bytes!("../assets/branding/kanvibe-logo-inverted.png"),
    ),
];

gpui_kit::assets::icon_assets!(
    NavigationIcons,
    [
        Activity,
        Columns3,
        LocateFixed,
        Pin,
        Smartphone,
        Users,
        Keyboard,
        PanelsTopLeft,
        Monitor,
        ListFilter,
        Shield,
        ShieldCheck,
        ShieldPlus,
        ShieldOff,
        ShieldEllipsis,
        Brain,
        Zap,
        Workflow,
        X,
        ChevronUp
    ]
);

/// 앱 번들 자산을 먼저 찾고, 없으면 GPUI Kit 기본 자산으로 넘긴다
pub struct KanvibeAssets {
    kit_assets: gpui_kit::assets::Assets,
}

impl KanvibeAssets {
    pub fn new() -> Self {
        Self {
            kit_assets: gpui_kit::assets::Assets::new(""),
        }
    }
}

impl Default for KanvibeAssets {
    fn default() -> Self {
        Self::new()
    }
}

impl AssetSource for KanvibeAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = BUNDLED_ASSETS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        if let Some(bytes) = NavigationIcons.load(path)? {
            return Ok(Some(bytes));
        }
        self.kit_assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = BUNDLED_ASSETS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect();
        names.extend(NavigationIcons.list(path)?);
        names.extend(self.kit_assets.list(path)?);
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_icons_are_available_to_native_windows() {
        let assets = KanvibeAssets::new();
        for path in [
            "icons/activity.svg",
            "icons/folder.svg",
            "icons/search.svg",
            "icons/plus.svg",
            "icons/columns-3.svg",
            "icons/locate-fixed.svg",
            "icons/pin.svg",
            "icons/smartphone.svg",
            "icons/users.svg",
            "icons/keyboard.svg",
            "icons/panels-top-left.svg",
            "icons/monitor.svg",
            "icons/list-filter.svg",
            "icons/shield.svg",
            "icons/shield-check.svg",
            "icons/shield-plus.svg",
            "icons/shield-off.svg",
            "icons/shield-ellipsis.svg",
            "icons/brain.svg",
            "icons/zap.svg",
            "icons/workflow.svg",
            "icons/x.svg",
            "icons/chevron-up.svg",
            "icons/chevron-right.svg",
            "icons/chevron-down.svg",
            "icons/arrow-left.svg",
            "icons/bot.svg",
        ] {
            let bytes = assets.load(path).expect("asset lookup").expect(path);
            assert!(
                std::str::from_utf8(&bytes).unwrap().contains("<svg"),
                "{path}"
            );
        }
    }
}
