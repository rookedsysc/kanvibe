//! 채팅 도구 카드의 셸 명령 한 덩어리를 터미널의 구문 강조처럼 칠한다.
//! highlight.js bash 규칙은 `echo` 같은 내장 명령만 칠해 `git`·`cargo` 같은 일반 명령이 드러나지 않으므로,
//! 파이프라인마다 첫 단어(실제로 실행되는 명령)를 찾는 작은 토크나이저를 따로 둔다.

use super::{HighlightClass, HighlightSpan};

/// 앞에 붙어도 다음 단어가 실제 명령인 감싸기 명령
const COMMAND_WRAPPERS: [&str; 7] = ["sudo", "env", "time", "nohup", "exec", "command", "builtin"];

/// 두 글자짜리를 먼저 맞춰 보는 연산자
const OPERATORS: [&str; 11] = ["&&", "||", ">>", "<<", "|", ";", "&", ">", "<", "(", ")"];

/// 칠할 역할. 색은 앱 테마의 `syntax_role` 연결을 그대로 따른다
const COMMAND_CLASS: HighlightClass = HighlightClass::BuiltIn;
const OPTION_CLASS: HighlightClass = HighlightClass::Keyword;
const STRING_CLASS: HighlightClass = HighlightClass::String;
const VARIABLE_CLASS: HighlightClass = HighlightClass::Number;
const MUTED_CLASS: HighlightClass = HighlightClass::Comment;

/// 명령 한 덩어리를 칠한 구간으로 나눈다. 모든 구간의 `text`를 이으면 원문이다.
///
/// 줄바꿈·파이프·`&&`·`;`·`$(` 뒤의 첫 단어를 명령으로 보고, `sudo`·`env` 같은 감싸기 명령과 `A=b` 대입 뒤에서는 다음 단어까지 명령 자리로 둔다
pub fn highlight_shell_command(command: &str) -> Vec<HighlightSpan> {
    let mut tokenizer = ShellTokenizer {
        source: command,
        position: 0,
        is_command_position: true,
        spans: Vec::new(),
    };
    while tokenizer.position < command.len() {
        tokenizer.read_next_token();
    }
    tokenizer.spans
}

struct ShellTokenizer<'source> {
    source: &'source str,
    position: usize,
    is_command_position: bool,
    spans: Vec<HighlightSpan>,
}

impl<'source> ShellTokenizer<'source> {
    fn rest(&self) -> &'source str {
        &self.source[self.position..]
    }

    fn read_next_token(&mut self) {
        let rest = self.rest();
        let first = rest.chars().next().unwrap_or_default();
        if first == '\n' {
            self.is_command_position = true;
            self.push(first.len_utf8(), None);
        } else if first.is_whitespace() {
            let length = rest
                .find(|character: char| !character.is_whitespace() || character == '\n')
                .unwrap_or(rest.len());
            self.push(length, None);
        } else if first == '#' {
            self.push(rest.find('\n').unwrap_or(rest.len()), Some(MUTED_CLASS));
        } else if first == '\'' || first == '"' {
            self.push(quoted_length(rest), Some(STRING_CLASS));
        } else if rest.starts_with("$(") {
            self.is_command_position = true;
            self.push(2, Some(VARIABLE_CLASS));
        } else if first == '$' {
            self.push(variable_length(rest), Some(VARIABLE_CLASS));
        } else if let Some(length) = operator_length(rest) {
            self.is_command_position = true;
            self.push(length, Some(MUTED_CLASS));
        } else {
            self.read_word();
        }
    }

    /// 따옴표·변수·연산자가 아닌 낱말. 명령 자리면 명령, `-`로 시작하면 옵션이다
    fn read_word(&mut self) {
        let length = word_length(self.rest());
        let word = &self.rest()[..length];
        let is_assignment = word
            .split_once('=')
            .is_some_and(|(name, _)| !name.is_empty() && name.chars().all(is_name_character));
        let class = if self.is_command_position && is_assignment {
            None
        } else if self.is_command_position {
            self.is_command_position = COMMAND_WRAPPERS.contains(&word);
            Some(COMMAND_CLASS)
        } else if word.starts_with('-') {
            Some(OPTION_CLASS)
        } else {
            None
        };
        self.push(length, class);
    }

    /// 앞 구간과 역할이 같으면 이어 붙여 구간 수를 줄인다
    fn push(&mut self, length: usize, class: Option<HighlightClass>) {
        let rest = self.rest();
        let length = (length.clamp(1, rest.len())..=rest.len())
            .find(|end| rest.is_char_boundary(*end))
            .unwrap_or(rest.len());
        let text = &rest[..length];
        match self.spans.last_mut() {
            Some(previous) if previous.class.is_none() && class.is_none() => {
                previous.text.push_str(text);
            }
            _ => self.spans.push(HighlightSpan {
                text: text.to_string(),
                class,
            }),
        }
        self.position += length;
    }
}

fn is_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// 여는 따옴표부터 닫는 따옴표까지. 닫히지 않으면 끝까지 문자열로 본다. 작은따옴표 안에서는 `\`가 이스케이프가 아니다
fn quoted_length(rest: &str) -> usize {
    let mut characters = rest.char_indices();
    let Some((_, quote)) = characters.next() else {
        return 0;
    };
    while let Some((index, character)) = characters.next() {
        if character == '\\' && quote == '"' {
            characters.next();
        } else if character == quote {
            return index + character.len_utf8();
        }
    }
    rest.len()
}

/// `$NAME`, `${…}`, `$?`·`$1` 같은 특수 변수
fn variable_length(rest: &str) -> usize {
    let after_dollar = &rest[1..];
    if after_dollar.starts_with('{') {
        return after_dollar.find('}').map_or(rest.len(), |end| end + 2);
    }
    let name_length = after_dollar
        .find(|character: char| !is_name_character(character))
        .unwrap_or(after_dollar.len());
    if name_length > 0 {
        return 1 + name_length;
    }
    match after_dollar.chars().next() {
        Some(special) if "?!#$@*-".contains(special) => 1 + special.len_utf8(),
        _ => 1,
    }
}

/// 연산자와 `2>&1`·`2>`처럼 앞에 파일 번호가 붙은 리다이렉션
fn operator_length(rest: &str) -> Option<usize> {
    let digit_length = rest
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(rest.len());
    let after_digits = &rest[digit_length..];
    if digit_length > 0 && !(after_digits.starts_with('>') || after_digits.starts_with('<')) {
        return None;
    }
    let operator = OPERATORS
        .iter()
        .find(|operator| after_digits.starts_with(**operator))?;
    let mut length = digit_length + operator.len();
    let after_operator = &rest[length..];
    if operator.starts_with('>') && after_operator.starts_with('&') {
        let target_length = after_operator[1..]
            .find(|character: char| !(character.is_ascii_digit() || character == '-'))
            .unwrap_or(after_operator.len() - 1);
        length += 1 + target_length;
    }
    Some(length)
}

/// 공백·따옴표·연산자·`$`가 나오기 전까지. `\` 뒤 글자는 낱말에 포함한다
fn word_length(rest: &str) -> usize {
    let mut characters = rest.char_indices().peekable();
    while let Some((index, character)) = characters.next() {
        let is_boundary = character.is_whitespace()
            || matches!(
                character,
                '\'' | '"' | '$' | '|' | '&' | ';' | '<' | '>' | '(' | ')'
            );
        if is_boundary && index > 0 {
            return index;
        }
        if character == '\\' {
            characters.next();
        }
    }
    rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colored(command: &str) -> Vec<(String, HighlightClass)> {
        highlight_shell_command(command)
            .into_iter()
            .filter_map(|span| span.class.map(|class| (span.text, class)))
            .collect()
    }

    fn joined(command: &str) -> String {
        highlight_shell_command(command)
            .into_iter()
            .map(|span| span.text)
            .collect()
    }

    #[test]
    fn commands_options_strings_variables_operators_and_comments_get_their_roles() {
        let command = r#"git log --oneline | head -5 > "out.txt" && echo $HOME # c"#;

        assert_eq!(
            colored(command),
            vec![
                ("git".to_string(), HighlightClass::BuiltIn),
                ("--oneline".to_string(), HighlightClass::Keyword),
                ("|".to_string(), HighlightClass::Comment),
                ("head".to_string(), HighlightClass::BuiltIn),
                ("-5".to_string(), HighlightClass::Keyword),
                (">".to_string(), HighlightClass::Comment),
                ("\"out.txt\"".to_string(), HighlightClass::String),
                ("&&".to_string(), HighlightClass::Comment),
                ("echo".to_string(), HighlightClass::BuiltIn),
                ("$HOME".to_string(), HighlightClass::Number),
                ("# c".to_string(), HighlightClass::Comment),
            ]
        );
        assert_eq!(joined(command), command);
    }

    #[test]
    fn wrappers_and_assignments_keep_the_next_word_a_command() {
        let commands: Vec<String> = colored("FOO=1 sudo env A=b cargo test; cd /tmp")
            .into_iter()
            .filter(|(_, class)| *class == HighlightClass::BuiltIn)
            .map(|(text, _)| text)
            .collect();

        assert_eq!(commands, ["sudo", "env", "cargo", "cd"]);
    }

    #[test]
    fn each_line_and_substitution_starts_a_new_command() {
        let commands: Vec<String> = colored("ls\nmake build 2>&1\necho \"$(date)\" $(whoami)")
            .into_iter()
            .filter(|(_, class)| *class == HighlightClass::BuiltIn)
            .map(|(text, _)| text)
            .collect();

        assert_eq!(commands, ["ls", "make", "echo", "whoami"]);
    }

    #[test]
    fn unfinished_quotes_and_escapes_keep_the_original_text() {
        for command in [
            r#"echo "unterminated"#,
            "echo 'a",
            r"printf a\ b\",
            "",
            "\\",
        ] {
            assert_eq!(joined(command), command);
        }
    }
}
