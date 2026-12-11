//! 채팅 입력란에서 터미널로 넘길 멀티플렉서 prefix 키. 호스트와 세션 종류마다 설정을 한 번만 읽어 둔다.
//!
//! tmux는 `prefix`·`prefix2` 옵션, herdr는 설정 파일의 `[keys] prefix`(없으면 `ctrl+b`), zellij는 기본 모드에서
//! 다른 모드로 들어가는 키(preset과 leader 키, 사용자 설정의 bind)를 prefix로 본다.
//! Ctrl이나 Alt 없이 누르는 키는 채팅 글자 입력을 가로채므로 고르지 않는다.

use kanvibe_domain::shortcuts::notation::{ShortcutModifier, ShortcutParts};
use kanvibe_domain::task::SessionType;
use kanvibe_process::worktree::quote_for_posix_shell;

use super::{PaneChatError, PaneChatService, input_error, lock};

const TMUX_PREFIX_COMMAND: &str = "tmux show-options -gv prefix && tmux show-options -gv prefix2";
const HERDR_CONFIG_COMMAND: &str = r#"config_file="${HERDR_CONFIG_PATH:-${XDG_CONFIG_HOME:-$HOME/.config}/herdr/config.toml}"; if [ -f "$config_file" ]; then cat "$config_file"; fi"#;
const HERDR_DEFAULT_PREFIX: &str = "ctrl+b";
/// zellij가 직접 알려 주는 설정 파일 경로를 읽는다. 파일이 없으면 빈 출력이다
const ZELLIJ_CONFIG_COMMAND: &str = r#"config_file=$(zellij setup --check 2>/dev/null | sed -n 's/^\[LOOKING FOR CONFIG FILE FROM\]: "\(.*\)"$/\1/p'); if [ -n "$config_file" ] && [ -f "$config_file" ]; then cat "$config_file"; fi"#;
const ZELLIJ_DEFAULT_PRESET: &str = "default";
const ZELLIJ_DEFAULT_MODE: &str = "normal";

impl PaneChatService {
    /// 작업 세션의 멀티플렉서 prefix 키를 `Ctrl+B` 같은 단축키 표기로 돌려준다. 읽기에 실패하면 캐시하지 않는다
    pub fn get_pane_chat_terminal_prefixes(
        &self,
        task_id: &str,
    ) -> Result<Vec<String>, PaneChatError> {
        if task_id.is_empty() {
            return Err(input_error("태스크 식별자가 올바르지 않습니다."));
        }
        // 앱이 세션을 아직 만들기 전이면 tmux 서버도 없어 prefix를 읽을 수 없다. 빈 목록이 아니라 실패로 돌려 다시 읽게 한다
        let Some(surface) = self.surfaces.read_pane_chat_surface(task_id, None, false)? else {
            return Err(PaneChatError::Other(
                "작업 세션이 아직 없어 prefix를 읽을 수 없습니다.".to_string(),
            ));
        };
        let task = &surface.task;
        let Some(session_type) = task.session_type else {
            return Ok(Vec::new());
        };
        let ssh_host = task.ssh_host();
        let cache_key = (ssh_host.unwrap_or_default().to_string(), session_type);
        if let Some(cached) = lock(&self.terminal_prefixes).get(&cache_key) {
            return Ok(cached.clone());
        }
        let prefixes = match session_type {
            SessionType::Tmux => tmux_prefixes(&self.exec_probe(TMUX_PREFIX_COMMAND, ssh_host)?),
            SessionType::Herdr => herdr_prefixes(&self.exec_probe(HERDR_CONFIG_COMMAND, ssh_host)?),
            SessionType::Zellij => self.read_zellij_prefixes(ssh_host)?,
            SessionType::Terminal => Vec::new(),
        };
        lock(&self.terminal_prefixes).insert(cache_key, prefixes.clone());
        Ok(prefixes)
    }

    fn read_zellij_prefixes(&self, ssh_host: Option<&str>) -> Result<Vec<String>, PaneChatError> {
        let user_config = self.exec_probe(ZELLIJ_CONFIG_COMMAND, ssh_host)?;
        let user = ZellijUserConfig::parse(&user_config);
        if user.should_clear_defaults {
            return Ok(zellij_prefixes(None, &user));
        }
        // 0.46 미만은 preset을 따로 내보내지 못하므로, 기본 설정 전체에 들어 있는 keybinds를 읽는다
        let preset_command = format!(
            "zellij setup --dump-keybinds {} || zellij setup --dump-config",
            quote_for_posix_shell(user.preset.as_deref().unwrap_or(ZELLIJ_DEFAULT_PRESET))
        );
        let preset = self.exec_probe(&preset_command, ssh_host)?;
        Ok(zellij_prefixes(Some(&preset), &user))
    }
}

/// `show-options -gv prefix`·`prefix2` 출력(`C-b`, `None`)
fn tmux_prefixes(output: &str) -> Vec<String> {
    let prefixes = output.lines().filter_map(|line| {
        let mut key = line.trim();
        let mut modifier_names = Vec::new();
        while let Some((modifier, rest)) = key.split_at_checked(2)
            && !rest.is_empty()
        {
            let modifier_name = match modifier {
                "C-" => "Ctrl",
                "M-" => "Alt",
                "S-" => "Shift",
                _ => break,
            };
            modifier_names.push(modifier_name);
            key = rest;
        }
        chat_prefix_notation(&modifier_names, key)
    });
    unique(prefixes)
}

/// herdr `config.toml`의 `[keys]` 표에 있는 `prefix = "ctrl+b"`
fn herdr_prefixes(config: &str) -> Vec<String> {
    let mut section = "";
    let mut prefix = HERDR_DEFAULT_PREFIX.to_string();
    for line in config.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            section = name.trim();
            continue;
        }
        if section != "keys" {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if name.trim() == "prefix" {
            prefix = value.trim().trim_matches('"').to_string();
        }
    }
    let parts = ShortcutParts::parse(&prefix);
    let modifier_names: Vec<&str> = parts
        .modifiers
        .iter()
        .map(|modifier| modifier.as_str())
        .collect();
    unique(chat_prefix_notation(&modifier_names, &parts.key))
}

/// 사용자 `config.kdl`에서 prefix를 정하는 값
#[derive(Debug, Default)]
struct ZellijUserConfig {
    preset: Option<String>,
    leaders: Vec<(String, String)>,
    default_mode: Option<String>,
    should_clear_defaults: bool,
    keybinds: Vec<KdlNode>,
}

impl ZellijUserConfig {
    fn parse(config: &str) -> Self {
        let mut user = Self::default();
        for node in parse_kdl_nodes(config) {
            match node.tokens.first().map(String::as_str) {
                Some("default_mode") => user.default_mode = node.tokens.get(1).cloned(),
                Some("keybinds") => {
                    for (name, value) in
                        node.tokens[1..].iter().filter_map(|token| attribute(token))
                    {
                        match name {
                            "preset" => user.preset = Some(value.to_string()),
                            "clear-defaults" => user.should_clear_defaults = value == "true",
                            leader => user.leaders.push((leader.to_string(), value.to_string())),
                        }
                    }
                    user.keybinds = node.children;
                }
                _ => {}
            }
        }
        user
    }
}

/// 기본 모드에서 다른 모드로 들어가는 bind의 키. preset 값 위에 사용자 설정을 얹는다
fn zellij_prefixes(preset: Option<&str>, user: &ZellijUserConfig) -> Vec<String> {
    let preset_nodes = preset.map(parse_kdl_nodes).unwrap_or_default();
    let preset_settings = preset_nodes.iter().find(|node| node.is_named("preset"));
    let preset_setting = |name: &str| {
        preset_settings
            .and_then(|settings| settings.child(name))
            .and_then(|setting| setting.tokens.get(1).cloned())
    };
    let base_mode = user
        .default_mode
        .clone()
        .or_else(|| preset_setting("default_mode"))
        .unwrap_or_else(|| ZELLIJ_DEFAULT_MODE.to_string());
    let mut leaders: Vec<(String, String)> = preset_settings
        .and_then(|settings| settings.child("defaults"))
        .map(|defaults| {
            defaults
                .children
                .iter()
                .filter_map(|leader| {
                    Some((
                        leader.tokens.first()?.clone(),
                        leader.tokens.get(1)?.clone(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    for (name, value) in &user.leaders {
        leaders.retain(|(preset_name, _)| preset_name != name);
        leaders.push((name.clone(), value.clone()));
    }
    let preset_sections = preset_nodes
        .iter()
        .filter(|node| node.is_named("keybinds"))
        .flat_map(|keybinds| &keybinds.children);
    let keys = preset_sections
        .chain(&user.keybinds)
        .filter(|section| section_applies_to_mode(&section.tokens, &base_mode))
        .flat_map(|section| &section.children)
        .filter(|bind| bind.is_named("bind") && switches_away_from(bind, &base_mode))
        .flat_map(|bind| {
            bind.tokens[1..]
                .iter()
                .filter(|token| attribute(token).is_none())
        })
        .filter_map(|key| zellij_key_notation(&substitute_leaders(key, &leaders)));
    unique(keys)
}

fn section_applies_to_mode(tokens: &[String], mode: &str) -> bool {
    let Some((section, modes)) = tokens.split_first() else {
        return false;
    };
    let lists_mode = modes.iter().any(|listed| listed.eq_ignore_ascii_case(mode));
    match section.as_str() {
        "shared" => true,
        "shared_except" => !lists_mode,
        "shared_among" => lists_mode,
        single_mode => single_mode.eq_ignore_ascii_case(mode),
    }
}

fn switches_away_from(bind: &KdlNode, mode: &str) -> bool {
    bind.children.iter().any(|action| {
        action.is_named("SwitchToMode")
            && action
                .tokens
                .get(1)
                .is_some_and(|target| !target.eq_ignore_ascii_case(mode))
    })
}

fn substitute_leaders(key: &str, leaders: &[(String, String)]) -> String {
    leaders.iter().fold(key.to_string(), |key, (name, value)| {
        key.replace(&format!("{{{name}}}"), value)
    })
}

/// zellij 키 표기(`Ctrl p`, `Alt Shift x`)
fn zellij_key_notation(key: &str) -> Option<String> {
    let words: Vec<&str> = key.split_whitespace().collect();
    let (key, modifier_names) = words.split_last()?;
    let modifier_names: Vec<&str> = modifier_names
        .iter()
        .map(|name| if *name == "Super" { "Meta" } else { name })
        .collect();
    chat_prefix_notation(&modifier_names, key)
}

/// Ctrl이나 Alt가 들어간 키만 정규 단축키 표기로 돌려준다
fn chat_prefix_notation(modifier_names: &[&str], key: &str) -> Option<String> {
    let mut tokens = modifier_names.to_vec();
    tokens.push(key);
    let parts = ShortcutParts::parse(&tokens.join("+"));
    let has_chord_modifier = parts.has(ShortcutModifier::Ctrl) || parts.has(ShortcutModifier::Alt);
    if parts.key.is_empty() || !has_chord_modifier {
        return None;
    }
    let mut notation: Vec<&str> = parts
        .modifiers
        .iter()
        .map(|modifier| modifier.as_str())
        .collect();
    notation.push(&parts.key);
    Some(notation.join("+"))
}

fn unique(prefixes: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut unique_prefixes = Vec::new();
    for prefix in prefixes {
        if !unique_prefixes.contains(&prefix) {
            unique_prefixes.push(prefix);
        }
    }
    unique_prefixes
}

/// `name=value` 꼴의 속성. `=`나 `Alt =` 같은 키는 속성이 아니다
fn attribute(token: &str) -> Option<(&str, &str)> {
    let (name, value) = token.split_once('=')?;
    let is_name = !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        });
    (is_name && !value.is_empty()).then_some((name, value))
}

/// prefix를 고르는 데 필요한 만큼만 읽는 KDL 노드. 따옴표를 벗긴 이름·인자와 자식 노드다
#[derive(Debug, Default)]
struct KdlNode {
    tokens: Vec<String>,
    children: Vec<KdlNode>,
}

impl KdlNode {
    fn is_named(&self, name: &str) -> bool {
        self.tokens.first().is_some_and(|first| first == name)
    }

    fn child(&self, name: &str) -> Option<&KdlNode> {
        self.children.iter().find(|child| child.is_named(name))
    }
}

fn parse_kdl_nodes(text: &str) -> Vec<KdlNode> {
    let mut characters = text.chars().peekable();
    parse_kdl_children(&mut characters)
}

/// `}`나 글 끝까지 노드를 읽는다. 줄 주석(`//`)은 건너뛰고, 따옴표 안의 글자는 토큰 그대로 둔다
fn parse_kdl_children(characters: &mut std::iter::Peekable<std::str::Chars>) -> Vec<KdlNode> {
    let mut nodes = Vec::new();
    let mut node = KdlNode::default();
    let mut token = String::new();
    let mut is_token_started = false;
    let finish_token = |node: &mut KdlNode, token: &mut String, is_token_started: &mut bool| {
        if std::mem::take(is_token_started) {
            node.tokens.push(std::mem::take(token));
        }
    };
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                is_token_started = true;
                while let Some(quoted) = characters.next() {
                    match quoted {
                        '"' => break,
                        '\\' => token.extend(characters.next()),
                        other => token.push(other),
                    }
                }
            }
            '/' if characters.peek() == Some(&'/') => {
                for skipped in characters.by_ref() {
                    if skipped == '\n' {
                        break;
                    }
                }
                finish_token(&mut node, &mut token, &mut is_token_started);
                if !node.tokens.is_empty() {
                    nodes.push(std::mem::take(&mut node));
                }
            }
            '{' => {
                finish_token(&mut node, &mut token, &mut is_token_started);
                node.children = parse_kdl_children(characters);
                nodes.push(std::mem::take(&mut node));
            }
            '}' => break,
            ';' | '\n' => {
                finish_token(&mut node, &mut token, &mut is_token_started);
                if !node.tokens.is_empty() {
                    nodes.push(std::mem::take(&mut node));
                }
            }
            whitespace if whitespace.is_whitespace() => {
                finish_token(&mut node, &mut token, &mut is_token_started);
            }
            other => {
                is_token_started = true;
                token.push(other);
            }
        }
    }
    finish_token(&mut node, &mut token, &mut is_token_started);
    if !node.tokens.is_empty() {
        nodes.push(node);
    }
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tmux_prefixes_keep_modified_keys_and_skip_none_or_plain_keys() {
        assert_eq!(tmux_prefixes("C-b\nNone\n"), ["Ctrl+B"]);
        assert_eq!(tmux_prefixes("C-a\nM-Space\n"), ["Ctrl+A", "Alt+Space"]);
        assert_eq!(tmux_prefixes("C-M-x\n`\n"), ["Ctrl+Alt+X"]);
        assert_eq!(tmux_prefixes("C--\n"), ["Ctrl+-"]);
    }

    #[test]
    fn herdr_prefix_comes_from_the_keys_table_or_defaults_to_ctrl_b() {
        assert_eq!(herdr_prefixes(""), ["Ctrl+B"]);
        assert_eq!(
            herdr_prefixes("[ui]\nprefix = \"ctrl+x\"\n[keys]\nprefix = \"ctrl+a\"\n"),
            ["Ctrl+A"]
        );
        assert_eq!(
            herdr_prefixes("[keys]\nprefix = \"x\"\n"),
            Vec::<String>::new()
        );
    }

    const DEFAULT_PRESET: &str = r#"preset {
    name "Default"
    defaults {
        primary "Ctrl"
        secondary "Alt"
    }
}
keybinds {
    normal {
        // bind "Alt c" { Copy; }
    }
    locked {
        bind "{primary} g" { SwitchToMode "Normal"; }
    }
    pane {
        bind "{primary} p" { SwitchToMode "Normal"; }
        bind "h" "Left" { MoveFocus "Left"; }
    }
    shared_except "locked" {
        bind "{primary} g" { SwitchToMode "Locked"; }
        bind "{secondary} n" { NewPane; }
    }
    shared_except "normal" "locked" {
        bind "Enter" "Esc" { SwitchToMode "Normal"; }
    }
    shared_except "pane" "locked" {
        bind "{primary} p" { SwitchToMode "Pane"; }
    }
    shared_except "tab" "locked" {
        bind "{primary} t" { SwitchToMode "Tab"; }
    }
}
"#;

    const UNLOCK_FIRST_PRESET: &str = r#"preset {
    name "Unlock first"
    default_mode "locked"
    defaults {
        primary "Ctrl"
        secondary "Alt"
        unlock "Ctrl g"
    }
}
keybinds {
    locked {
        bind "{unlock}" { SwitchToMode "Normal"; }
    }
    shared_except "locked" "renametab" {
        bind "{unlock}" { SwitchToMode "Locked"; }
    }
    shared_except "pane" "locked" {
        bind "p" { SwitchToMode "Pane"; }
    }
    shared_among "normal" "locked" {
        bind "{secondary} n" { NewPane; }
    }
}
"#;

    #[test]
    fn zellij_default_preset_uses_mode_keys_from_normal_mode() {
        let user = ZellijUserConfig::parse("");
        assert_eq!(
            zellij_prefixes(Some(DEFAULT_PRESET), &user),
            ["Ctrl+G", "Ctrl+P", "Ctrl+T"]
        );
    }

    #[test]
    fn zellij_leaders_and_user_binds_apply_on_top_of_the_preset() {
        let user = ZellijUserConfig::parse(
            "// keybinds primary=\"Alt\" {\nkeybinds primary=\"Alt\" {\n    normal {\n        bind \"Ctrl y\" {\n            SwitchToMode \"Scroll\"\n        }\n    }\n}\n",
        );
        assert_eq!(
            zellij_prefixes(Some(DEFAULT_PRESET), &user),
            ["Alt+G", "Alt+P", "Alt+T", "Ctrl+Y"]
        );
    }

    #[test]
    fn zellij_unlock_first_starts_locked_and_uses_the_unlock_key() {
        let user =
            ZellijUserConfig::parse("keybinds preset=\"unlock-first\" unlock=\"Ctrl a\" {\n}\n");
        assert_eq!(user.preset.as_deref(), Some("unlock-first"));
        assert_eq!(
            zellij_prefixes(Some(UNLOCK_FIRST_PRESET), &user),
            ["Ctrl+A"]
        );
    }

    #[test]
    fn zellij_clear_defaults_uses_only_the_user_binds() {
        let user = ZellijUserConfig::parse(
            "default_mode \"normal\"\nkeybinds clear-defaults=true {\n    shared_except \"locked\" {\n        bind \"Ctrl o\" { SwitchToMode \"Session\"; }\n        bind \"o\" { SwitchToMode \"Session\"; }\n    }\n}\n",
        );
        assert!(user.should_clear_defaults);
        assert_eq!(zellij_prefixes(None, &user), ["Ctrl+O"]);
    }
}
